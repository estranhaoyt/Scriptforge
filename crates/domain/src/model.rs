use crate::{Id, ScriptKind};
use serde::{Deserialize, Serialize};

/// Conteúdo em linha: texto ou referência a uma entidade POR ID (nunca por nome).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Inline {
    Text { text: String },
    Ref { target: Id },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Block {
    pub id: Id,
    /// Validado contra o perfil do guião.
    pub kind: String,
    pub content: Vec<Inline>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unit {
    pub id: Id,
    pub title: String,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Script {
    pub name: String,
    pub kind: ScriptKind,
    pub units: Vec<Unit>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GallerySection {
    References,
    Expressions,
    Wardrobe,
    Other(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GalleryItem {
    pub media: Id,
    pub section: GallerySection,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Character {
    pub name: String,
    pub description: String,
    pub arc: String,
    pub gallery: Vec<GalleryItem>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Location {
    pub name: String,
    pub description: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub title: String,
    pub body: String,
}

/// Ficheiro de media; os bytes vivem fora, endereçados pelo hash do conteúdo.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaItem {
    pub hash: String,
    pub name: String,
    pub mime: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NodeTarget {
    /// Nó que mostra uma entidade do projeto (personagem, local, nota, media...).
    Ref { entity: Id },
    /// Nó livre: só texto, pode ser promovido a entidade.
    Free { text: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MindNode {
    pub id: Id,
    pub target: NodeTarget,
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MindEdge {
    pub id: Id,
    pub from: Id,
    pub to: Id,
    pub label: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MindMap {
    pub name: String,
    pub nodes: Vec<MindNode>,
    pub edges: Vec<MindEdge>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntityKind {
    Character,
    Location,
    Note,
    Script,
    MindMap,
    Media,
}

impl EntityKind {
    /// Nome da pasta usada pela persistência em ficheiros.
    pub fn dir(self) -> &'static str {
        match self {
            EntityKind::Character => "characters",
            EntityKind::Location => "locations",
            EntityKind::Note => "notes",
            EntityKind::Script => "scripts",
            EntityKind::MindMap => "mindmaps",
            EntityKind::Media => "media",
        }
    }
    pub const ALL: [EntityKind; 6] = [
        EntityKind::Character,
        EntityKind::Location,
        EntityKind::Note,
        EntityKind::Script,
        EntityKind::MindMap,
        EntityKind::Media,
    ];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "entity", rename_all = "snake_case")]
pub enum Entity {
    Character(Character),
    Location(Location),
    Note(Note),
    Script(Script),
    MindMap(MindMap),
    Media(MediaItem),
}

impl Entity {
    pub fn kind(&self) -> EntityKind {
        match self {
            Entity::Character(_) => EntityKind::Character,
            Entity::Location(_) => EntityKind::Location,
            Entity::Note(_) => EntityKind::Note,
            Entity::Script(_) => EntityKind::Script,
            Entity::MindMap(_) => EntityKind::MindMap,
            Entity::Media(_) => EntityKind::Media,
        }
    }
    pub fn name(&self) -> &str {
        match self {
            Entity::Character(c) => &c.name,
            Entity::Location(l) => &l.name,
            Entity::Note(n) => &n.title,
            Entity::Script(s) => &s.name,
            Entity::MindMap(m) => &m.name,
            Entity::Media(m) => &m.name,
        }
    }
    pub(crate) fn set_name(&mut self, name: String) {
        match self {
            Entity::Character(c) => c.name = name,
            Entity::Location(l) => l.name = name,
            Entity::Note(n) => n.title = name,
            Entity::Script(s) => s.name = name,
            Entity::MindMap(m) => m.name = name,
            Entity::Media(m) => m.name = name,
        }
    }
}
