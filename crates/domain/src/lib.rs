//! Núcleo do domínio: entidades, IDs estáveis, comandos e invariantes.
//! Não faz I/O, não tem relógio nem aleatoriedade escondida (os IDs vêm nos comandos).

mod command;
mod error;
mod id;
mod merge;
mod model;
mod profile;
mod project;
mod rebase;

pub use command::{Command, PromoteTo, TcPatch};
pub use error::DomainError;
pub use id::Id;
pub use merge::{merge3, normalize};
pub use model::*;
pub use profile::{Profile, ScriptKind};
pub use project::{Backlink, Change, Entry, Place, Project, Resolved};
