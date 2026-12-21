//! Núcleo do domínio: entidades, IDs estáveis, comandos e invariantes.
//! Não faz I/O, não tem relógio nem aleatoriedade escondida (os IDs vêm nos comandos).

mod command;
mod error;
mod id;
mod model;
mod profile;
mod project;

pub use command::{Command, PromoteTo};
pub use error::DomainError;
pub use id::Id;
pub use model::*;
pub use profile::{Profile, ScriptKind};
pub use project::{Backlink, Change, Entry, Place, Project, Resolved};
