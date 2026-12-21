use crate::{EntityKind, Id};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum DomainError {
    #[error("entidade {0} não existe")]
    NotFound(Id),
    #[error("entidade {0} está no lixo")]
    InTrash(Id),
    #[error("entidade {id} não é do tipo {expected:?}")]
    WrongKind { id: Id, expected: EntityKind },
    #[error("o id {0} já existe")]
    Duplicate(Id),
    #[error("o nome não pode estar vazio")]
    EmptyName,
    #[error("o tipo de bloco \"{0}\" não existe neste perfil de guião")]
    UnknownBlockKind(String),
    #[error("a unidade {0} não existe no guião")]
    UnitNotFound(Id),
    #[error("o nó {0} não existe no mapa")]
    NodeNotFound(Id),
    #[error("o nó {0} não é um nó livre")]
    NotFreeNode(Id),
    #[error("o media {0} não está na galeria")]
    NotInGallery(Id),
    #[error("o media {0} já está na galeria")]
    AlreadyInGallery(Id),
}
