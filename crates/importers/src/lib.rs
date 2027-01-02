//! Importadores: transformam um ficheiro externo num `ImportPlan` neutro.
pub mod fdx_in;
pub mod fixture;
pub mod fountain_in;
pub mod plan;
pub mod starc;
pub mod text;

pub use plan::*;
