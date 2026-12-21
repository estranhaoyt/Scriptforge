use serde::{Deserialize, Serialize};
use std::fmt;
use uuid::Uuid;

/// Identificador estável de qualquer entidade (UUIDv7: ordenável por criação).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Id(Uuid);

impl Id {
    pub fn new() -> Self {
        Id(Uuid::now_v7())
    }
    /// Útil em testes e importadores determinísticos.
    pub fn from_u128(v: u128) -> Self {
        Id(Uuid::from_u128(v))
    }
    pub fn parse(s: &str) -> Option<Self> {
        Uuid::parse_str(s).ok().map(Id)
    }
}

impl Default for Id {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
