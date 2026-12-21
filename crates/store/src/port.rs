use domain::{Change, Project};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum RepoError {
    #[error("erro de E/S: {0}")]
    Io(String),
    #[error("dados inválidos: {0}")]
    Corrupt(String),
    #[error("media {0} não encontrado")]
    MissingAsset(String),
}

/// Porta de persistência. O store só conhece isto; pasta, SQLite ou cloud
/// são adaptadores que a implementam.
pub trait ProjectRepository {
    /// `None` se ainda não existe projeto neste repositório.
    fn load(&self) -> Result<Option<Project>, RepoError>;
    /// Grava o projeto inteiro (criação, exportação, "guardar como").
    fn save_all(&self, project: &Project) -> Result<(), RepoError>;
    /// Grava só o que mudou: o estado `after` de cada mudança (ou apaga se for `None`).
    fn write_changes(&self, changes: &[Change]) -> Result<(), RepoError>;
    /// Guarda bytes endereçados pelo hash do conteúdo e devolve o hash. Idempotente.
    fn put_asset(&self, bytes: &[u8]) -> Result<String, RepoError>;
    fn get_asset(&self, hash: &str) -> Result<Vec<u8>, RepoError>;
}
