use crate::{ProjectRepository, RepoError};
use domain::{Change, Id, Project};
use std::cell::RefCell;
use std::collections::BTreeMap;

/// Repositório em memória, para testes e para a pré-visualização de importações.
#[derive(Default)]
pub struct MemRepo {
    inner: RefCell<Inner>,
}

#[derive(Default)]
struct Inner {
    name: Option<String>,
    entries: BTreeMap<Id, domain::Entry>,
    assets: BTreeMap<String, Vec<u8>>,
    pub writes: usize,
}

impl MemRepo {
    pub fn writes(&self) -> usize {
        self.inner.borrow().writes
    }
}

impl ProjectRepository for MemRepo {
    fn load(&self) -> Result<Option<Project>, RepoError> {
        let i = self.inner.borrow();
        Ok(i.name
            .clone()
            .map(|n| Project::from_parts(n, i.entries.clone())))
    }
    fn save_all(&self, project: &Project) -> Result<(), RepoError> {
        let mut i = self.inner.borrow_mut();
        i.name = Some(project.name().to_string());
        i.entries = project.entries().map(|(k, v)| (*k, v.clone())).collect();
        i.writes += 1;
        Ok(())
    }
    fn write_changes(&self, changes: &[Change]) -> Result<(), RepoError> {
        let mut i = self.inner.borrow_mut();
        for c in changes {
            match &c.after {
                Some(e) => {
                    i.entries.insert(c.id, e.clone());
                }
                None => {
                    i.entries.remove(&c.id);
                }
            }
        }
        i.writes += 1;
        Ok(())
    }
    fn put_asset(&self, bytes: &[u8]) -> Result<String, RepoError> {
        // Hash simples só para testes; o adaptador real usa SHA-256.
        let h = format!(
            "mem{:x}-{}",
            bytes
                .iter()
                .fold(0u64, |a, b| a.wrapping_mul(31).wrapping_add(*b as u64)),
            bytes.len()
        );
        self.inner
            .borrow_mut()
            .assets
            .insert(h.clone(), bytes.to_vec());
        Ok(h)
    }
    fn get_asset(&self, hash: &str) -> Result<Vec<u8>, RepoError> {
        self.inner
            .borrow()
            .assets
            .get(hash)
            .cloned()
            .ok_or_else(|| RepoError::MissingAsset(hash.into()))
    }
}
