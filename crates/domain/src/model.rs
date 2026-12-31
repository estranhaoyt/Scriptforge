use crate::{Id, ScriptKind};
use serde::{Deserialize, Serialize};

/// Conteúdo em linha: texto ou referência a uma entidade POR ID (nunca por nome).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Inline {
    Text { text: String },
    Ref { target: Id },
}

/// Marcação de tempo de um bloco (dobragem, vídeo...), em milissegundos: não depende dos fotogramas
/// por segundo, que são uma definição de apresentação.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timecode {
    pub start_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_ms: Option<u64>,
}

/// 100 horas: acima disto é quase de certeza um engano ao escrever.
pub const MAX_TIMECODE_MS: u64 = 100 * 3_600_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Block {
    pub id: Id,
    /// Validado contra o perfil do guião.
    pub kind: String,
    pub content: Vec<Inline>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tc: Option<Timecode>,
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
    /// Projetos criados na Fase 1 não tinham galeria de locais.
    #[serde(default)]
    pub gallery: Vec<GalleryItem>,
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
    /// Com seta (de `from` para `to`) ou só uma linha. Projetos antigos não têm o campo: tinham sempre seta.
    #[serde(default = "yes")]
    pub directed: bool,
}

fn yes() -> bool {
    true
}

/// Moldura que agrupa nós no mapa mental. Os nós "dentro" são os que estão geometricamente dentro dela:
/// não há lista de membros para manter em sincronia.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MindGroup {
    pub id: Id,
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl MindGroup {
    pub const MIN_W: f64 = 120.0;
    pub const MIN_H: f64 = 80.0;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MindMap {
    pub name: String,
    pub nodes: Vec<MindNode>,
    pub edges: Vec<MindEdge>,
    #[serde(default)]
    pub groups: Vec<MindGroup>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlideLayout {
    /// Título grande, com texto por baixo.
    Title,
    /// Grelha de itens (moodboard).
    Grid,
    /// Um item em destaque, com os outros ao lado.
    Focus,
}

/// O que cabe num slide: entidades e imagens que já existem no projeto, ou texto.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SlideItem {
    Entity { target: Id },
    Image { media: Id },
    Text { text: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Slide {
    pub id: Id,
    pub layout: SlideLayout,
    pub title: String,
    pub items: Vec<SlideItem>,
}

/// Apresentação ou moodboard: monta-se com coisas do projeto, não guarda cópias delas.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Presentation {
    pub name: String,
    pub slides: Vec<Slide>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntityKind {
    Character,
    Location,
    Note,
    Script,
    MindMap,
    Presentation,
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
            EntityKind::Presentation => "presentations",
            EntityKind::Media => "media",
        }
    }
    pub const ALL: [EntityKind; 7] = [
        EntityKind::Character,
        EntityKind::Location,
        EntityKind::Note,
        EntityKind::Script,
        EntityKind::MindMap,
        EntityKind::Presentation,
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
    Presentation(Presentation),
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
            Entity::Presentation(_) => EntityKind::Presentation,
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
            Entity::Presentation(p) => &p.name,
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
            Entity::Presentation(p) => p.name = name,
            Entity::Media(m) => m.name = name,
        }
    }
}
