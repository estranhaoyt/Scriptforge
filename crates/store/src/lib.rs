//! Store central: estado único + barramento de comandos + undo/redo + eventos.
//! Define a porta de persistência; os adaptadores vivem noutros crates.

mod mem;
mod port;
mod store;

pub use mem::MemRepo;
pub use port::{ProjectRepository, RepoError};
pub use store::{Author, Event, Origin, Store, StoreError, LOCAL};
