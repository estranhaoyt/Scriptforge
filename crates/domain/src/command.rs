use crate::{Block, GallerySection, Id, Inline, NodeTarget, ScriptKind, Slide, Unit};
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
    CreatePresentation {
        id: Id,
        name: String,
    },
    /// Substitui todos os slides de uma vez: um único passo de undo, com as referências validadas.
    SetSlides {
        id: Id,
        slides: Vec<Slide>,
    },
    /// Etiquetas de qualquer item (personagem, local, nota, guião, mapa, apresentação).
    SetTags {
        id: Id,
        tags: Vec<String>,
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
    UpdateLocation {
        id: Id,
        description: Option<String>,
    },
    UpdateNote {
        id: Id,
        body: Option<String>,
    },
    AddToGallery {
        /// Personagem ou local. (`character` é o nome antigo do campo.)
        #[serde(alias = "character")]
        owner: Id,
        media: Id,
        section: GallerySection,
    },
    RemoveFromGallery {
        #[serde(alias = "character")]
        owner: Id,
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
    /// Substitui toda a estrutura do guião (cenas e blocos). É o que o editor contínuo envia.
    SetUnits {
        script: Id,
        units: Vec<Unit>,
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

    RemoveMindNode {
        map: Id,
        node: Id,
    },
    RemoveMindEdge {
        map: Id,
        edge: Id,
    },
    SetMindNodeText {
        map: Id,
        node: Id,
        text: String,
    },
    SetMindEdgeLabel {
        map: Id,
        edge: Id,
        label: Option<String>,
    },
    SetMindEdgeDirected {
        map: Id,
        edge: Id,
        directed: bool,
    },
    AddMindGroup {
        map: Id,
        group: Id,
        name: String,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
    },
    /// Move a moldura e, no mesmo passo de histórico, os nós que estavam dentro dela.
    MoveMindGroup {
        map: Id,
        group: Id,
        x: f64,
        y: f64,
    },
    ResizeMindGroup {
        map: Id,
        group: Id,
        w: f64,
        h: f64,
    },
    RenameMindGroup {
        map: Id,
        group: Id,
        name: String,
    },
    /// Tira a moldura; os nós ficam onde estão.
    RemoveMindGroup {
        map: Id,
        group: Id,
    },
    /// Apaga de vez uma entidade que já está no lixo (as referências passam a "em falta").
    Purge {
        id: Id,
    },

    /// Soft delete: a entidade vai para o lixo e as referências ficam "em falta".
    Delete {
        id: Id,
    },
    Restore {
        id: Id,
    },
}
