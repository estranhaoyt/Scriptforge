use crate::{ProjectRepository, RepoError};
use domain::{Change, Command, DomainError, Id, Project};
use thiserror::Error;

const MAX_UNDO: usize = 500;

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
    undo: Vec<Vec<Change>>,
    redo: Vec<Vec<Change>>,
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
            redo: vec![],
            listeners: vec![],
        }
    }

    pub fn project(&self) -> &Project {
        &self.project
    }
    pub fn repo(&self) -> &R {
        &self.repo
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
            self.undo.push(all);
            if self.undo.len() > MAX_UNDO {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
        self.emit(&event);
        Ok(event)
    }

    pub fn undo(&mut self) -> Result<Option<Event>, StoreError> {
        let Some(group) = self.undo.pop() else {
            return Ok(None);
        };
        let inverse: Vec<Change> = group.iter().rev().map(Change::inverted).collect();
        self.project.revert_changes(&group);
        if let Err(e) = self.repo.write_changes(&inverse) {
            self.project.apply_changes(&group);
            self.undo.push(group);
            return Err(e.into());
        }
        let event = Event {
            changed: ids(&group),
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
        self.project.apply_changes(&group);
        if let Err(e) = self.repo.write_changes(&group) {
            self.project.revert_changes(&group);
            self.redo.push(group);
            return Err(e.into());
        }
        let event = Event {
            changed: ids(&group),
            origin: Origin::Redo,
        };
        self.undo.push(group);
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
}
