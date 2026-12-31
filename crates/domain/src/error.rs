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
    #[error("a entidade {0} não está no lixo")]
    NotInTrash(Id),
    #[error("o nome não pode estar vazio")]
    EmptyName,
    #[error("o tipo de bloco \"{0}\" não existe neste perfil de guião")]
    UnknownBlockKind(String),
    #[error("a unidade {0} não existe no guião")]
    UnitNotFound(Id),
    #[error("o nó {0} não existe no mapa")]
    NodeNotFound(Id),
    #[error("só se pode pôr imagens nos slides: {0} não é uma imagem")]
    NotAnImage(Id),
    #[error("timecode inválido: o fim tem de ser depois do início e ficar abaixo de 100 horas")]
    InvalidTimecode,
    #[error("outra pessoa alterou {0} entretanto, por isso não dá para desfazer ou refazer isto")]
    Conflict(Id),
    #[error("máximo de {0} etiquetas por item")]
    TooManyTags(usize),
    #[error("o grupo {0} não existe no mapa")]
    GroupNotFound(Id),
    #[error("o nó {0} não é um nó livre")]
    NotFreeNode(Id),
    #[error("o media {0} não está na galeria")]
    NotInGallery(Id),
    #[error("o media {0} já está na galeria")]
    AlreadyInGallery(Id),
}
