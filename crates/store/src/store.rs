use crate::{ProjectRepository, RepoError};
use domain::{Change, Command, DomainError, Id, Project};
use thiserror::Error;

/// Limites do histórico: muitos passos, mas com teto de memória (cada passo guarda cópias
/// das entidades que mudou, e um guião longo é uma entidade grande).
const DEFAULT_MAX_STEPS: usize = 10_000;
const DEFAULT_MAX_BYTES: usize = 256 * 1024 * 1024;

struct Group {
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
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn subscribe(&mut self, f: impl FnMut(&Event) + Send + 'static) {
        self.listeners.push(Box::new(f));
    }

    pub fn dispatch(&mut self, cmd: Command) -> Result<Event, StoreError> {
        self.transaction(vec![cmd])
    }

    /// Vários comandos como um só passo de undo. Se um falha, nada fica aplicado.
    pub fn transaction(&mut self, cmds: Vec<Command>) -> Result<Event, StoreError> {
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
        };
        if !all.is_empty() {
            let bytes = weigh(&all);
            self.push_undo(Group {
                changes: all,
                bytes,
            });
            self.redo.clear();
        }
        self.emit(&event);
        Ok(event)
    }

    pub fn undo(&mut self) -> Result<Option<Event>, StoreError> {
        let Some(group) = self.undo.pop() else {
            return Ok(None);
        };
        self.undo_bytes -= group.bytes;
        let inverse: Vec<Change> = group.changes.iter().rev().map(Change::inverted).collect();
        self.project.revert_changes(&group.changes);
        if let Err(e) = self.repo.write_changes(&inverse) {
            self.project.apply_changes(&group.changes);
            self.undo_bytes += group.bytes;
            self.undo.push(group);
            return Err(e.into());
        }
        let event = Event {
            changed: ids(&group.changes),
            origin: Origin::Undo,
        };
        self.redo.push(group);
        self.emit(&event);
        Ok(Some(event))
    }

    pub fn redo(&mut self) -> Result<Option<Event>, StoreError> {
        let Some(group) = self.redo.pop() else {
            return Ok(None);
        };
        self.project.apply_changes(&group.changes);
        if let Err(e) = self.repo.write_changes(&group.changes) {
            self.project.revert_changes(&group.changes);
            self.redo.push(group);
            return Err(e.into());
        }
        let event = Event {
            changed: ids(&group.changes),
            origin: Origin::Redo,
        };
        self.push_undo(group);
        self.emit(&event);
        Ok(Some(event))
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
}
