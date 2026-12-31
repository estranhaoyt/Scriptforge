use crate::{ProjectRepository, RepoError};
use domain::{Change, Command, DomainError, Id, Project};
use thiserror::Error;

/// Limites do histórico: muitos passos, mas com teto de memória (cada passo guarda cópias
/// das entidades que mudou, e um guião longo é uma entidade grande).
const DEFAULT_MAX_STEPS: usize = 10_000;
const DEFAULT_MAX_BYTES: usize = 256 * 1024 * 1024;

/// Quem fez uma alteração. A pessoa que está a usar a app é sempre `LOCAL`; os convidados têm números próprios.
pub type Author = u32;
pub const LOCAL: Author = 0;

struct Group {
    author: Author,
    changes: Vec<Change>,
    bytes: usize,
}

fn weigh(changes: &[Change]) -> usize {
    let size = |e: &Option<domain::Entry>| {
        e.as_ref()
            .map_or(0, |e| serde_json::to_vec(e).map_or(0, |v| v.len()))
    };
    changes
        .iter()
        .map(|c| size(&c.before) + size(&c.after))
        .sum()
}

#[derive(Debug, Error)]
pub enum StoreError {
    #[error(transparent)]
    Domain(#[from] DomainError),
    #[error(transparent)]
    Repo(#[from] RepoError),
    #[error("não há projeto neste repositório")]
    NoProject,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Command,
    Undo,
    Redo,
}

/// Emitido depois de o estado e a persistência estarem atualizados.
/// As vistas subscrevem e voltam a ler o que lhes interessa.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub changed: Vec<Id>,
    pub origin: Origin,
    pub author: Author,
}

type Listener = Box<dyn FnMut(&Event) + Send>;

pub struct Store<R: ProjectRepository> {
    project: Project,
    repo: R,
    undo: Vec<Group>,
    undo_bytes: usize,
    redo: Vec<Group>,
    max_steps: usize,
    max_bytes: usize,
    listeners: Vec<Listener>,
}

impl<R: ProjectRepository> Store<R> {
    /// Cria um projeto novo e grava-o.
    pub fn create(repo: R, name: &str) -> Result<Self, StoreError> {
        let project = Project::new(name);
        repo.save_all(&project)?;
        Ok(Self::with(project, repo))
    }

    pub fn open(repo: R) -> Result<Self, StoreError> {
        let project = repo.load()?.ok_or(StoreError::NoProject)?;
        Ok(Self::with(project, repo))
    }

    fn with(project: Project, repo: R) -> Self {
        Store {
            project,
            repo,
            undo: vec![],
            undo_bytes: 0,
            redo: vec![],
            max_steps: DEFAULT_MAX_STEPS,
            max_bytes: DEFAULT_MAX_BYTES,
            listeners: vec![],
        }
    }

    pub fn project(&self) -> &Project {
        &self.project
    }
    pub fn repo(&self) -> &R {
        &self.repo
    }
    /// Quantos passos há para desfazer (e para refazer).
    pub fn history_len(&self) -> (usize, usize) {
        (self.undo.len(), self.redo.len())
    }
    /// Só para testes e definições avançadas.
    pub fn set_history_limits(&mut self, max_steps: usize, max_bytes: usize) {
        self.max_steps = max_steps.max(1);
        self.max_bytes = max_bytes.max(1);
        self.trim();
    }
    fn push_undo(&mut self, g: Group) {
        self.undo_bytes += g.bytes;
        self.undo.push(g);
        self.trim();
    }
    /// Descarta os passos mais antigos até caber no orçamento (o mais recente fica sempre).
    fn trim(&mut self) {
        while self.undo.len() > 1
            && (self.undo.len() > self.max_steps || self.undo_bytes > self.max_bytes)
        {
            let old = self.undo.remove(0);
            self.undo_bytes -= old.bytes;
        }
    }
    pub fn can_undo(&self) -> bool {
        self.can_undo_by(LOCAL)
    }
    pub fn can_redo(&self) -> bool {
        self.can_redo_by(LOCAL)
    }

    pub fn subscribe(&mut self, f: impl FnMut(&Event) + Send + 'static) {
        self.listeners.push(Box::new(f));
    }

    pub fn dispatch(&mut self, cmd: Command) -> Result<Event, StoreError> {
        self.transaction(vec![cmd])
    }

    pub fn dispatch_as(&mut self, author: Author, cmd: Command) -> Result<Event, StoreError> {
        self.transaction_as(author, vec![cmd])
    }

    /// Vários comandos como um só passo de undo. Se um falha, nada fica aplicado.
    pub fn transaction(&mut self, cmds: Vec<Command>) -> Result<Event, StoreError> {
        self.transaction_as(LOCAL, cmds)
    }

    /// Como `transaction`, mas o passo de undo fica a pertencer a `author`.
    pub fn transaction_as(
        &mut self,
        author: Author,
        cmds: Vec<Command>,
    ) -> Result<Event, StoreError> {
        let mut all: Vec<Change> = Vec::new();
        for cmd in &cmds {
            match self.project.apply(cmd) {
                Ok(ch) => all.extend(ch),
                Err(e) => {
                    self.project.revert_changes(&all);
                    return Err(e.into());
                }
            }
        }
        if let Err(e) = self.repo.write_changes(&all) {
            self.project.revert_changes(&all);
            return Err(e.into());
        }
        let event = Event {
            changed: ids(&all),
            origin: Origin::Command,
            author,
        };
        if !all.is_empty() {
            let bytes = weigh(&all);
            self.push_undo(Group {
                author,
                changes: all,
                bytes,
            });
            // uma alteração nova só invalida o "refazer" de quem a fez
            self.redo.retain(|g| g.author != author);
        }
        self.emit(&event);
        Ok(event)
    }

    pub fn undo(&mut self) -> Result<Option<Event>, StoreError> {
        self.undo_by(LOCAL)
    }

    pub fn redo(&mut self) -> Result<Option<Event>, StoreError> {
        self.redo_by(LOCAL)
    }

    pub fn can_undo_by(&self, author: Author) -> bool {
        self.undo.iter().any(|g| g.author == author)
    }

    pub fn can_redo_by(&self, author: Author) -> bool {
        self.redo.iter().any(|g| g.author == author)
    }

    /// Desfaz o último passo de `author`, mesmo que outras pessoas tenham feito passos depois. Num guião
    /// reverte-se só o que esta pessoa mudou; se outra pessoa mexeu depois na mesma coisa (que não é um
    /// guião), dá conflito e nada muda. Sem passos para desfazer, devolve `None`.
    pub fn undo_by(&mut self, author: Author) -> Result<Option<Event>, StoreError> {
        let Some(idx) = self.undo.iter().rposition(|g| g.author == author) else {
            return Ok(None);
        };
        let targets: Vec<Change> = self.undo[idx]
            .changes
            .iter()
            .rev()
            .map(Change::inverted)
            .collect();
        let produced = self.rebase_all(&targets)?;
        let group = self.undo.remove(idx);
        self.undo_bytes -= group.bytes;
        let event = Event {
            changed: ids(&produced),
            origin: Origin::Undo,
            author,
        };
        self.redo.push(group);
        self.emit(&event);
        Ok(Some(event))
    }

    pub fn redo_by(&mut self, author: Author) -> Result<Option<Event>, StoreError> {
        let Some(idx) = self.redo.iter().rposition(|g| g.author == author) else {
            return Ok(None);
        };
        let targets = self.redo[idx].changes.clone();
        let produced = self.rebase_all(&targets)?;
        let group = self.redo.remove(idx);
        let event = Event {
            changed: ids(&produced),
            origin: Origin::Redo,
            author,
        };
        self.push_undo(group);
        self.emit(&event);
        Ok(Some(event))
    }

    /// Aplica as alterações ao estado atual e grava-as; se algo falha, volta tudo atrás.
    fn rebase_all(&mut self, targets: &[Change]) -> Result<Vec<Change>, StoreError> {
        let mut produced: Vec<Change> = Vec::new();
        for t in targets {
            match self.project.rebase(t) {
                Ok(Some(c)) => produced.push(c),
                Ok(None) => {}
                Err(e) => {
                    self.project.revert_changes(&produced);
                    return Err(e.into());
                }
            }
        }
        if let Err(e) = self.repo.write_changes(&produced) {
            self.project.revert_changes(&produced);
            return Err(e.into());
        }
        Ok(produced)
    }

    /// Importa bytes para o repositório e devolve o hash a usar em `AddMedia`.
    pub fn put_asset(&self, bytes: &[u8]) -> Result<String, StoreError> {
        Ok(self.repo.put_asset(bytes)?)
    }

    fn emit(&mut self, e: &Event) {
        for l in &mut self.listeners {
            l(e);
        }
    }
}

fn ids(changes: &[Change]) -> Vec<Id> {
    let mut v: Vec<Id> = changes.iter().map(|c| c.id).collect();
    v.sort();
    v.dedup();
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MemRepo;
    use domain::{Entity, Resolved};
    use std::sync::{Arc, Mutex};

    fn id(n: u128) -> Id {
        Id::from_u128(n)
    }
    fn name_of(s: &Store<MemRepo>, i: Id) -> String {
        match s.project().resolve(i) {
            Resolved::Live(e) | Resolved::Trashed(e) => e.name().to_string(),
            Resolved::Unknown => "?".into(),
        }
    }
    fn store() -> Store<MemRepo> {
        Store::create(MemRepo::default(), "teste").unwrap()
    }

    #[test]
    fn undo_and_redo_roundtrip() {
        let mut s = store();
        s.dispatch(Command::CreateCharacter {
            id: id(1),
            name: "Maria".into(),
        })
        .unwrap();
        s.dispatch(Command::Rename {
            id: id(1),
            name: "Maria José".into(),
        })
        .unwrap();
        assert_eq!(name_of(&s, id(1)), "Maria José");
        s.undo().unwrap();
        assert_eq!(name_of(&s, id(1)), "Maria");
        s.undo().unwrap();
        assert_eq!(name_of(&s, id(1)), "?");
        assert!(s.undo().unwrap().is_none());
        s.redo().unwrap();
        s.redo().unwrap();
        assert_eq!(name_of(&s, id(1)), "Maria José");
        assert!(!s.can_redo());
    }

    #[test]
    fn new_command_clears_redo() {
        let mut s = store();
        s.dispatch(Command::CreateCharacter {
            id: id(1),
            name: "A".into(),
        })
        .unwrap();
        s.undo().unwrap();
        assert!(s.can_redo());
        s.dispatch(Command::CreateCharacter {
            id: id(2),
            name: "B".into(),
        })
        .unwrap();
        assert!(!s.can_redo());
    }

    #[test]
    fn transaction_is_one_undo_step_and_all_or_nothing() {
        let mut s = store();
        s.transaction(vec![
            Command::CreateCharacter {
                id: id(1),
                name: "A".into(),
            },
            Command::CreateLocation {
                id: id(2),
                name: "Casa".into(),
            },
        ])
        .unwrap();
        assert_eq!(name_of(&s, id(2)), "Casa");
        let before = s.project().clone();
        let err = s
            .transaction(vec![
                Command::Rename {
                    id: id(1),
                    name: "Novo".into(),
                },
                Command::Rename {
                    id: id(99),
                    name: "Falha".into(),
                },
            ])
            .unwrap_err();
        assert!(matches!(err, StoreError::Domain(DomainError::NotFound(_))));
        assert_eq!(s.project(), &before);
        s.undo().unwrap();
        assert_eq!(name_of(&s, id(1)), "?");
        assert_eq!(name_of(&s, id(2)), "?");
    }

    #[test]
    fn listeners_get_events_with_origin() {
        let mut s = store();
        let log: Arc<Mutex<Vec<Event>>> = Arc::default();
        let l = log.clone();
        s.subscribe(move |e| l.lock().unwrap().push(e.clone()));
        s.dispatch(Command::CreateCharacter {
            id: id(1),
            name: "A".into(),
        })
        .unwrap();
        s.undo().unwrap();
        s.redo().unwrap();
        let got = log.lock().unwrap();
        let origins: Vec<_> = got.iter().map(|e| e.origin).collect();
        assert_eq!(origins, vec![Origin::Command, Origin::Undo, Origin::Redo]);
        assert!(got.iter().all(|e| e.changed == vec![id(1)]));
    }

    #[test]
    fn failed_command_does_not_touch_history_or_repo() {
        let mut s = store();
        let writes = s.repo().writes();
        assert!(s
            .dispatch(Command::Rename {
                id: id(1),
                name: "x".into()
            })
            .is_err());
        assert!(!s.can_undo());
        assert_eq!(s.repo().writes(), writes);
    }

    #[test]
    fn repo_mirrors_state_after_undo() {
        let mut s = store();
        s.dispatch(Command::CreateCharacter {
            id: id(1),
            name: "A".into(),
        })
        .unwrap();
        s.dispatch(Command::Delete { id: id(1) }).unwrap();
        s.undo().unwrap();
        let reloaded = s.repo().load().unwrap().unwrap();
        assert_eq!(&reloaded, s.project());
        assert!(matches!(
            reloaded.resolve(id(1)),
            Resolved::Live(Entity::Character(_))
        ));
    }

    #[test]
    fn history_is_capped_by_steps_and_by_bytes_but_keeps_the_latest() {
        let mut s = store();
        s.set_history_limits(3, usize::MAX);
        for n in 0..10u128 {
            s.dispatch(Command::CreateNote {
                id: id(100 + n),
                title: format!("n{n}"),
            })
            .unwrap();
        }
        assert_eq!(s.history_len().0, 3);
        s.undo().unwrap();
        assert_eq!(name_of(&s, id(109)), "?");
        assert_eq!(name_of(&s, id(108)), "n8");

        let mut s = store();
        s.set_history_limits(usize::MAX, 1); // orçamento minúsculo: guarda só o passo mais recente
        s.dispatch(Command::CreateNote {
            id: id(1),
            title: "a".into(),
        })
        .unwrap();
        s.dispatch(Command::CreateNote {
            id: id(2),
            title: "b".into(),
        })
        .unwrap();
        assert_eq!(s.history_len().0, 1);
        s.undo().unwrap();
        assert_eq!(name_of(&s, id(2)), "?");
        assert_eq!(name_of(&s, id(1)), "a");
    }

    #[test]
    fn redoing_a_step_after_trimming_keeps_budget_consistent() {
        let mut s = store();
        s.set_history_limits(2, usize::MAX);
        for n in 0..4u128 {
            s.dispatch(Command::CreateNote {
                id: id(n + 1),
                title: "x".into(),
            })
            .unwrap();
        }
        s.undo().unwrap();
        s.undo().unwrap();
        assert!(!s.can_undo());
        s.redo().unwrap();
        s.redo().unwrap();
        assert_eq!(s.history_len(), (2, 0));
    }

    // ---- vários autores ----

    use domain::{Block, Inline, ScriptKind, Unit};
    const ANA: Author = 1;
    const RUI: Author = 2;

    fn text_block(i: u128, text: &str) -> Block {
        Block {
            id: id(i),
            kind: "action".into(),
            content: vec![Inline::Text { text: text.into() }],
            tc: None,
        }
    }

    /// Guião com duas cenas (ids 10 e 20), vazias.
    fn shared_script() -> Store<MemRepo> {
        let mut s = store();
        s.transaction(vec![
            Command::CreateScript {
                id: id(5),
                name: "F".into(),
                kind: ScriptKind::Film,
            },
            Command::InsertUnit {
                script: id(5),
                unit: Unit {
                    id: id(10),
                    title: "Um".into(),
                    blocks: vec![],
                },
                after: None,
            },
            Command::InsertUnit {
                script: id(5),
                unit: Unit {
                    id: id(20),
                    title: "Dois".into(),
                    blocks: vec![],
                },
                after: Some(id(10)),
            },
        ])
        .unwrap();
        s
    }

    fn scene_texts(s: &Store<MemRepo>, unit: u128) -> Vec<String> {
        let Resolved::Live(Entity::Script(sc)) = s.project().resolve(id(5)) else {
            panic!()
        };
        sc.units
            .iter()
            .find(|u| u.id == id(unit))
            .unwrap()
            .blocks
            .iter()
            .map(|b| match &b.content[..] {
                [Inline::Text { text }] => text.clone(),
                _ => String::new(),
            })
            .collect()
    }

    fn insert(
        s: &mut Store<MemRepo>,
        who: Author,
        unit: u128,
        b: u128,
        text: &str,
        after: Option<u128>,
    ) {
        s.dispatch_as(
            who,
            Command::InsertBlock {
                script: id(5),
                unit: id(unit),
                block: text_block(b, text),
                after: after.map(id),
            },
        )
        .unwrap();
    }

    fn persisted_matches(s: &Store<MemRepo>) {
        let loaded = s.repo().load().unwrap().unwrap();
        for e in s.project().entries() {
            assert_eq!(
                loaded.get(*e.0),
                s.project().get(*e.0),
                "persistência diverge"
            );
        }
    }

    #[test]
    fn undo_reverts_only_my_blocks_in_a_shared_script() {
        let mut s = shared_script();
        insert(&mut s, ANA, 10, 101, "da Ana", None);
        insert(&mut s, RUI, 20, 201, "do Rui", None);
        insert(&mut s, RUI, 10, 102, "do Rui na cena 1", Some(101));
        assert_eq!(scene_texts(&s, 10), ["da Ana", "do Rui na cena 1"]);

        // a Ana desfaz: só some o bloco dela; os do Rui ficam
        s.undo_by(ANA).unwrap().unwrap();
        assert_eq!(scene_texts(&s, 10), ["do Rui na cena 1"]);
        assert_eq!(scene_texts(&s, 20), ["do Rui"]);
        persisted_matches(&s);
        assert!(!s.can_undo_by(ANA) && s.can_redo_by(ANA));

        // o Rui continua a poder desfazer o dele, e o "refazer" da Ana não se perdeu
        insert(&mut s, RUI, 20, 202, "outro do Rui", Some(201));
        assert!(s.can_redo_by(ANA));
        s.redo_by(ANA).unwrap().unwrap();
        assert_eq!(
            scene_texts(&s, 10),
            ["da Ana", "do Rui na cena 1"],
            "volta ao sítio certo"
        );
        persisted_matches(&s);

        s.undo_by(RUI).unwrap().unwrap(); // o último do Rui: "outro do Rui"
        assert_eq!(scene_texts(&s, 20), ["do Rui"]);
        assert_eq!(scene_texts(&s, 10), ["da Ana", "do Rui na cena 1"]);
    }

    #[test]
    fn undo_of_a_text_edit_keeps_what_the_other_person_wrote_in_the_same_block() {
        let mut s = shared_script();
        insert(&mut s, ANA, 10, 101, "O cais ao amanhecer", None);
        let base = vec![Inline::Text {
            text: "O cais ao amanhecer".into(),
        }];
        let edit = |text: &str| Command::UpdateBlock {
            script: id(5),
            unit: id(10),
            block: id(101),
            kind: None,
            content: Some(vec![Inline::Text { text: text.into() }]),
            base: Some(base.clone()),
            tc: None,
        };
        s.dispatch_as(ANA, edit("EXT. O cais ao amanhecer"))
            .unwrap();
        s.dispatch_as(RUI, edit("O cais ao amanhecer, vazio"))
            .unwrap();
        assert_eq!(scene_texts(&s, 10), ["EXT. O cais ao amanhecer, vazio"]);
        s.undo_by(ANA).unwrap().unwrap();
        assert_eq!(scene_texts(&s, 10), ["O cais ao amanhecer, vazio"]);
        s.redo_by(ANA).unwrap().unwrap();
        assert_eq!(scene_texts(&s, 10), ["EXT. O cais ao amanhecer, vazio"]);
        persisted_matches(&s);
    }

    #[test]
    fn undo_of_a_removed_block_puts_it_back_in_place_and_skips_what_is_gone() {
        let mut s = shared_script();
        insert(&mut s, ANA, 10, 101, "a", None);
        insert(&mut s, ANA, 10, 102, "b", Some(101));
        insert(&mut s, ANA, 10, 103, "c", Some(102));
        s.dispatch_as(
            ANA,
            Command::RemoveBlock {
                script: id(5),
                unit: id(10),
                block: id(102),
            },
        )
        .unwrap();
        // o Rui acrescenta entretanto um bloco a seguir ao "a"
        insert(&mut s, RUI, 10, 104, "rui", Some(101));
        s.undo_by(ANA).unwrap().unwrap();
        // o "b" volta logo a seguir ao "a" (o bloco que estava antes dele); o do Rui fica depois
        assert_eq!(scene_texts(&s, 10), ["a", "b", "rui", "c"]);
        persisted_matches(&s);
    }

    #[test]
    fn undo_conflicts_when_someone_changed_the_same_non_script_entity() {
        let mut s = store();
        s.dispatch_as(
            ANA,
            Command::CreateCharacter {
                id: id(1),
                name: "Maria".into(),
            },
        )
        .unwrap();
        s.dispatch_as(
            ANA,
            Command::Rename {
                id: id(1),
                name: "Maria José".into(),
            },
        )
        .unwrap();
        s.dispatch_as(
            RUI,
            Command::Rename {
                id: id(1),
                name: "Mariana".into(),
            },
        )
        .unwrap();
        let err = s.undo_by(ANA).unwrap_err();
        assert!(
            matches!(err, StoreError::Domain(DomainError::Conflict(_))),
            "{err:?}"
        );
        // nada mudou, e o passo continua lá para tentar mais tarde
        assert_eq!(name_of(&s, id(1)), "Mariana");
        assert!(s.can_undo_by(ANA));
        // o Rui desfaz o dele; agora a Ana já consegue
        s.undo_by(RUI).unwrap().unwrap();
        assert_eq!(name_of(&s, id(1)), "Maria José");
        s.undo_by(ANA).unwrap().unwrap();
        assert_eq!(name_of(&s, id(1)), "Maria");
        persisted_matches(&s);
    }

    #[test]
    fn a_new_command_only_clears_my_own_redo() {
        let mut s = shared_script();
        insert(&mut s, ANA, 10, 101, "a", None);
        insert(&mut s, RUI, 20, 201, "r", None);
        s.undo_by(ANA).unwrap();
        s.undo_by(RUI).unwrap();
        assert!(s.can_redo_by(ANA) && s.can_redo_by(RUI));
        insert(&mut s, RUI, 20, 202, "r2", None);
        assert!(s.can_redo_by(ANA), "o refazer da Ana mantém-se");
        assert!(
            !s.can_redo_by(RUI),
            "o do Rui foi invalidado pela sua alteração nova"
        );
        // sem passos para desfazer: nada acontece
        assert!(s.undo_by(99).unwrap().is_none());
    }

    #[test]
    fn events_carry_the_author() {
        let mut s = shared_script();
        let seen = Arc::new(Mutex::new(vec![]));
        let sink = seen.clone();
        s.subscribe(move |e| sink.lock().unwrap().push((e.author, e.origin)));
        insert(&mut s, ANA, 10, 101, "a", None);
        s.undo_by(ANA).unwrap();
        s.redo_by(ANA).unwrap();
        assert_eq!(
            *seen.lock().unwrap(),
            [
                (ANA, Origin::Command),
                (ANA, Origin::Undo),
                (ANA, Origin::Redo)
            ]
        );
    }
}
