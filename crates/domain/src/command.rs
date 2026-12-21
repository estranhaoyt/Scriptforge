use crate::{Block, GallerySection, Id, Inline, NodeTarget, ScriptKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PromoteTo {
    Character,
    Location,
    Note,
}

/// Toda a escrita no projeto passa por um comando. Os IDs vêm no comando,
/// por isso aplicar o mesmo comando é determinístico (bom para diário, undo e sync).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Command {
    CreateCharacter {
        id: Id,
        name: String,
    },
    CreateLocation {
        id: Id,
        name: String,
    },
    CreateNote {
        id: Id,
        title: String,
    },
    CreateScript {
        id: Id,
        name: String,
        kind: ScriptKind,
    },
    CreateMindMap {
        id: Id,
        name: String,
    },
    AddMedia {
        id: Id,
        hash: String,
        name: String,
        mime: String,
    },

    /// Renomeia qualquer entidade; as referências por ID acompanham sozinhas.
    Rename {
        id: Id,
        name: String,
    },
    UpdateCharacter {
        id: Id,
        description: Option<String>,
        arc: Option<String>,
    },
    AddToGallery {
        character: Id,
        media: Id,
        section: GallerySection,
    },
    RemoveFromGallery {
        character: Id,
        media: Id,
    },

    AddUnit {
        script: Id,
        unit: Id,
        title: String,
    },
    /// Substitui todos os blocos de uma unidade (usado pelo editor de texto, que
    /// envia o estado da cena em vez de uma operação por tecla).
    SetBlocks {
        script: Id,
        unit: Id,
        blocks: Vec<Block>,
    },
    RemoveUnit {
        script: Id,
        unit: Id,
    },
    RenameUnit {
        script: Id,
        unit: Id,
        title: String,
    },
    AddBlock {
        script: Id,
        unit: Id,
        block: Id,
        kind: String,
        content: Vec<Inline>,
    },

    AddMindNode {
        map: Id,
        node: Id,
        target: NodeTarget,
        x: f64,
        y: f64,
    },
    MoveMindNode {
        map: Id,
        node: Id,
        x: f64,
        y: f64,
    },
    AddMindEdge {
        map: Id,
        edge: Id,
        from: Id,
        to: Id,
        label: Option<String>,
    },
    /// Transforma um nó livre numa entidade nova e passa o nó a referenciá-la.
    PromoteNode {
        map: Id,
        node: Id,
        entity: Id,
        to: PromoteTo,
    },

    /// Soft delete: a entidade vai para o lixo e as referências ficam "em falta".
    Delete {
        id: Id,
    },
    Restore {
        id: Id,
    },
}
