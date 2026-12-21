use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Uma entidade guardada, com versão e estado de lixo.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub rev: u64,
    pub deleted: bool,
    pub entity: Entity,
}

/// Diferença atómica de uma entidade: base do undo/redo, dos eventos e da persistência.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub id: Id,
    pub before: Option<Entry>,
    pub after: Option<Entry>,
}

impl Change {
    pub fn inverted(&self) -> Change {
        Change {
            id: self.id,
            before: self.after.clone(),
            after: self.before.clone(),
        }
    }
}

/// Resultado de resolver uma referência por ID.
#[derive(Debug, PartialEq)]
pub enum Resolved<'a> {
    Live(&'a Entity),
    /// No lixo: a referência mostra-se como "em falta" mas pode ser restaurada.
    Trashed(&'a Entity),
    Unknown,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    ScriptBlock { unit: Id, block: Id },
    MindNode { node: Id },
    Gallery,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Backlink {
    pub source: Id,
    pub place: Place,
}

/// Fonte única de verdade do projeto.
#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    name: String,
    entries: BTreeMap<Id, Entry>,
}

impl Project {
    pub fn new(name: impl Into<String>) -> Self {
        Project {
            name: name.into(),
            entries: BTreeMap::new(),
        }
    }
    pub fn from_parts(name: String, entries: BTreeMap<Id, Entry>) -> Self {
        Project { name, entries }
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn entries(&self) -> impl Iterator<Item = (&Id, &Entry)> {
        self.entries.iter()
    }
    pub fn get(&self, id: Id) -> Option<&Entry> {
        self.entries.get(&id)
    }
    pub fn resolve(&self, id: Id) -> Resolved<'_> {
        match self.entries.get(&id) {
            Some(e) if e.deleted => Resolved::Trashed(&e.entity),
            Some(e) => Resolved::Live(&e.entity),
            None => Resolved::Unknown,
        }
    }

    pub fn apply_changes(&mut self, changes: &[Change]) {
        for c in changes {
            match &c.after {
                Some(e) => {
                    self.entries.insert(c.id, e.clone());
                }
                None => {
                    self.entries.remove(&c.id);
                }
            }
        }
    }

    pub fn revert_changes(&mut self, changes: &[Change]) {
        for c in changes.iter().rev() {
            match &c.before {
                Some(e) => {
                    self.entries.insert(c.id, e.clone());
                }
                None => {
                    self.entries.remove(&c.id);
                }
            }
        }
    }

    /// Aplica um comando de forma atómica: ou tudo, ou nada.
    pub fn apply(&mut self, cmd: &Command) -> Result<Vec<Change>, DomainError> {
        let mut ch = Vec::new();
        match self.apply_inner(cmd, &mut ch) {
            Ok(()) => Ok(ch),
            Err(e) => {
                self.revert_changes(&ch);
                Err(e)
            }
        }
    }

    /// Onde é que `target` aparece (guiões, mapas mentais, galerias). Só entidades vivas.
    /// Índice derivado: nunca é guardado, recalcula-se a partir do estado.
    pub fn backlinks(&self, target: Id) -> Vec<Backlink> {
        let mut out = Vec::new();
        for (id, entry) in &self.entries {
            if entry.deleted {
                continue;
            }
            match &entry.entity {
                Entity::Script(s) => {
                    for u in &s.units {
                        for b in &u.blocks {
                            let hit = b
                                .content
                                .iter()
                                .any(|i| matches!(i, Inline::Ref { target: t } if *t == target));
                            if hit {
                                out.push(Backlink {
                                    source: *id,
                                    place: Place::ScriptBlock {
                                        unit: u.id,
                                        block: b.id,
                                    },
                                });
                            }
                        }
                    }
                }
                Entity::MindMap(m) => {
                    for n in &m.nodes {
                        if matches!(&n.target, NodeTarget::Ref { entity } if *entity == target) {
                            out.push(Backlink {
                                source: *id,
                                place: Place::MindNode { node: n.id },
                            });
                        }
                    }
                }
                Entity::Character(c) if c.gallery.iter().any(|g| g.media == target) => {
                    out.push(Backlink {
                        source: *id,
                        place: Place::Gallery,
                    });
                }
                _ => {}
            }
        }
        out
    }

    // ---- internos -------------------------------------------------------

    fn live_of_kind(&self, id: Id, kind: EntityKind) -> Result<(), DomainError> {
        let e = self.entries.get(&id).ok_or(DomainError::NotFound(id))?;
        if e.deleted {
            return Err(DomainError::InTrash(id));
        }
        if e.entity.kind() != kind {
            return Err(DomainError::WrongKind { id, expected: kind });
        }
        Ok(())
    }

    fn live(&self, id: Id) -> Result<(), DomainError> {
        let e = self.entries.get(&id).ok_or(DomainError::NotFound(id))?;
        if e.deleted {
            Err(DomainError::InTrash(id))
        } else {
            Ok(())
        }
    }

    fn create(&mut self, id: Id, entity: Entity, ch: &mut Vec<Change>) -> Result<(), DomainError> {
        if self.entries.contains_key(&id) {
            return Err(DomainError::Duplicate(id));
        }
        let entry = Entry {
            rev: 1,
            deleted: false,
            entity,
        };
        self.entries.insert(id, entry.clone());
        ch.push(Change {
            id,
            before: None,
            after: Some(entry),
        });
        Ok(())
    }

    fn edit(
        &mut self,
        id: Id,
        ch: &mut Vec<Change>,
        f: impl FnOnce(&mut Entity) -> Result<(), DomainError>,
    ) -> Result<(), DomainError> {
        let before = self
            .entries
            .get(&id)
            .cloned()
            .ok_or(DomainError::NotFound(id))?;
        if before.deleted {
            return Err(DomainError::InTrash(id));
        }
        let mut after = before.clone();
        f(&mut after.entity)?;
        after.rev += 1;
        self.entries.insert(id, after.clone());
        ch.push(Change {
            id,
            before: Some(before),
            after: Some(after),
        });
        Ok(())
    }

    fn set_deleted(
        &mut self,
        id: Id,
        deleted: bool,
        ch: &mut Vec<Change>,
    ) -> Result<(), DomainError> {
        let before = self
            .entries
            .get(&id)
            .cloned()
            .ok_or(DomainError::NotFound(id))?;
        if before.deleted == deleted {
            return Ok(());
        }
        let mut after = before.clone();
        after.deleted = deleted;
        after.rev += 1;
        self.entries.insert(id, after.clone());
        ch.push(Change {
            id,
            before: Some(before),
            after: Some(after),
        });
        Ok(())
    }

    fn apply_inner(&mut self, cmd: &Command, ch: &mut Vec<Change>) -> Result<(), DomainError> {
        match cmd {
            Command::CreateCharacter { id, name } => {
                let name = non_empty(name)?;
                self.create(
                    *id,
                    Entity::Character(Character {
                        name,
                        description: String::new(),
                        arc: String::new(),
                        gallery: vec![],
                    }),
                    ch,
                )
            }
            Command::CreateLocation { id, name } => {
                let name = non_empty(name)?;
                self.create(
                    *id,
                    Entity::Location(Location {
                        name,
                        description: String::new(),
                    }),
                    ch,
                )
            }
            Command::CreateNote { id, title } => {
                let title = non_empty(title)?;
                self.create(
                    *id,
                    Entity::Note(Note {
                        title,
                        body: String::new(),
                    }),
                    ch,
                )
            }
            Command::CreateScript { id, name, kind } => {
                let name = non_empty(name)?;
                self.create(
                    *id,
                    Entity::Script(Script {
                        name,
                        kind: *kind,
                        units: vec![],
                    }),
                    ch,
                )
            }
            Command::CreateMindMap { id, name } => {
                let name = non_empty(name)?;
                self.create(
                    *id,
                    Entity::MindMap(MindMap {
                        name,
                        nodes: vec![],
                        edges: vec![],
                    }),
                    ch,
                )
            }
            Command::AddMedia {
                id,
                hash,
                name,
                mime,
            } => {
                let name = non_empty(name)?;
                self.create(
                    *id,
                    Entity::Media(MediaItem {
                        hash: hash.clone(),
                        name,
                        mime: mime.clone(),
                    }),
                    ch,
                )
            }

            Command::Rename { id, name } => {
                let name = non_empty(name)?;
                self.edit(*id, ch, |e| {
                    e.set_name(name);
                    Ok(())
                })
            }
            Command::UpdateCharacter {
                id,
                description,
                arc,
            } => self.edit(*id, ch, |e| {
                let c = as_character(e, *id)?;
                if let Some(d) = description {
                    c.description = d.clone();
                }
                if let Some(a) = arc {
                    c.arc = a.clone();
                }
                Ok(())
            }),
            Command::AddToGallery {
                character,
                media,
                section,
            } => {
                self.live_of_kind(*media, EntityKind::Media)?;
                self.edit(*character, ch, |e| {
                    let c = as_character(e, *character)?;
                    if c.gallery.iter().any(|g| g.media == *media) {
                        return Err(DomainError::AlreadyInGallery(*media));
                    }
                    c.gallery.push(GalleryItem {
                        media: *media,
                        section: section.clone(),
                    });
                    Ok(())
                })
            }
            Command::RemoveFromGallery { character, media } => self.edit(*character, ch, |e| {
                let c = as_character(e, *character)?;
                let before = c.gallery.len();
                c.gallery.retain(|g| g.media != *media);
                if c.gallery.len() == before {
                    return Err(DomainError::NotInGallery(*media));
                }
                Ok(())
            }),

            Command::AddUnit {
                script,
                unit,
                title,
            } => self.edit(*script, ch, |e| {
                let s = as_script(e, *script)?;
                if s.units.iter().any(|u| u.id == *unit) {
                    return Err(DomainError::Duplicate(*unit));
                }
                s.units.push(Unit {
                    id: *unit,
                    title: title.clone(),
                    blocks: vec![],
                });
                Ok(())
            }),
            Command::SetBlocks {
                script,
                unit,
                blocks,
            } => {
                for b in blocks {
                    for i in &b.content {
                        if let Inline::Ref { target } = i {
                            self.live(*target)?;
                        }
                    }
                }
                self.edit(*script, ch, |e| {
                    let s = as_script(e, *script)?;
                    let profile = s.kind.profile();
                    let mut seen = std::collections::BTreeSet::new();
                    for b in blocks {
                        if !profile.allows(&b.kind) {
                            return Err(DomainError::UnknownBlockKind(b.kind.clone()));
                        }
                        if !seen.insert(b.id) {
                            return Err(DomainError::Duplicate(b.id));
                        }
                    }
                    let u = s
                        .units
                        .iter_mut()
                        .find(|u| u.id == *unit)
                        .ok_or(DomainError::UnitNotFound(*unit))?;
                    if u.blocks == *blocks {
                        return Ok(());
                    }
                    u.blocks = blocks.clone();
                    Ok(())
                })
            }
            Command::RemoveUnit { script, unit } => self.edit(*script, ch, |e| {
                let s = as_script(e, *script)?;
                let before = s.units.len();
                s.units.retain(|u| u.id != *unit);
                if s.units.len() == before {
                    return Err(DomainError::UnitNotFound(*unit));
                }
                Ok(())
            }),
            Command::RenameUnit {
                script,
                unit,
                title,
            } => self.edit(*script, ch, |e| {
                let s = as_script(e, *script)?;
                let u = s
                    .units
                    .iter_mut()
                    .find(|u| u.id == *unit)
                    .ok_or(DomainError::UnitNotFound(*unit))?;
                u.title = title.clone();
                Ok(())
            }),
            Command::AddBlock {
                script,
                unit,
                block,
                kind,
                content,
            } => {
                for i in content {
                    if let Inline::Ref { target } = i {
                        self.live(*target)?;
                    }
                }
                self.edit(*script, ch, |e| {
                    let s = as_script(e, *script)?;
                    if !s.kind.profile().allows(kind) {
                        return Err(DomainError::UnknownBlockKind(kind.clone()));
                    }
                    let u = s
                        .units
                        .iter_mut()
                        .find(|u| u.id == *unit)
                        .ok_or(DomainError::UnitNotFound(*unit))?;
                    if u.blocks.iter().any(|b| b.id == *block) {
                        return Err(DomainError::Duplicate(*block));
                    }
                    u.blocks.push(Block {
                        id: *block,
                        kind: kind.clone(),
                        content: content.clone(),
                    });
                    Ok(())
                })
            }

            Command::AddMindNode {
                map,
                node,
                target,
                x,
                y,
            } => {
                if let NodeTarget::Ref { entity } = target {
                    self.live(*entity)?;
                }
                self.edit(*map, ch, |e| {
                    let m = as_map(e, *map)?;
                    if m.nodes.iter().any(|n| n.id == *node) {
                        return Err(DomainError::Duplicate(*node));
                    }
                    m.nodes.push(MindNode {
                        id: *node,
                        target: target.clone(),
                        x: *x,
                        y: *y,
                    });
                    Ok(())
                })
            }
            Command::MoveMindNode { map, node, x, y } => self.edit(*map, ch, |e| {
                let m = as_map(e, *map)?;
                let n = m
                    .nodes
                    .iter_mut()
                    .find(|n| n.id == *node)
                    .ok_or(DomainError::NodeNotFound(*node))?;
                n.x = *x;
                n.y = *y;
                Ok(())
            }),
            Command::AddMindEdge {
                map,
                edge,
                from,
                to,
                label,
            } => self.edit(*map, ch, |e| {
                let m = as_map(e, *map)?;
                for end in [from, to] {
                    if !m.nodes.iter().any(|n| n.id == *end) {
                        return Err(DomainError::NodeNotFound(*end));
                    }
                }
                if m.edges.iter().any(|x| x.id == *edge) {
                    return Err(DomainError::Duplicate(*edge));
                }
                m.edges.push(MindEdge {
                    id: *edge,
                    from: *from,
                    to: *to,
                    label: label.clone(),
                });
                Ok(())
            }),
            Command::PromoteNode {
                map,
                node,
                entity,
                to,
            } => {
                self.live_of_kind(*map, EntityKind::MindMap)?;
                let text = match self.entries.get(map).map(|e| &e.entity) {
                    Some(Entity::MindMap(m)) => {
                        let n = m
                            .nodes
                            .iter()
                            .find(|n| n.id == *node)
                            .ok_or(DomainError::NodeNotFound(*node))?;
                        match &n.target {
                            NodeTarget::Free { text } => text.clone(),
                            NodeTarget::Ref { .. } => return Err(DomainError::NotFreeNode(*node)),
                        }
                    }
                    _ => return Err(DomainError::NotFound(*map)),
                };
                let name = non_empty(&text)?;
                let new = match to {
                    PromoteTo::Character => Entity::Character(Character {
                        name,
                        description: String::new(),
                        arc: String::new(),
                        gallery: vec![],
                    }),
                    PromoteTo::Location => Entity::Location(Location {
                        name,
                        description: String::new(),
                    }),
                    PromoteTo::Note => Entity::Note(Note {
                        title: name,
                        body: String::new(),
                    }),
                };
                self.create(*entity, new, ch)?;
                self.edit(*map, ch, |e| {
                    let m = as_map(e, *map)?;
                    if let Some(n) = m.nodes.iter_mut().find(|n| n.id == *node) {
                        n.target = NodeTarget::Ref { entity: *entity };
                    }
                    Ok(())
                })
            }

            Command::Delete { id } => self.set_deleted(*id, true, ch),
            Command::Restore { id } => self.set_deleted(*id, false, ch),
        }
    }
}

fn non_empty(s: &str) -> Result<String, DomainError> {
    let t = s.trim();
    if t.is_empty() {
        Err(DomainError::EmptyName)
    } else {
        Ok(t.to_string())
    }
}

fn as_character(e: &mut Entity, id: Id) -> Result<&mut Character, DomainError> {
    match e {
        Entity::Character(c) => Ok(c),
        _ => Err(DomainError::WrongKind {
            id,
            expected: EntityKind::Character,
        }),
    }
}
fn as_script(e: &mut Entity, id: Id) -> Result<&mut Script, DomainError> {
    match e {
        Entity::Script(s) => Ok(s),
        _ => Err(DomainError::WrongKind {
            id,
            expected: EntityKind::Script,
        }),
    }
}
fn as_map(e: &mut Entity, id: Id) -> Result<&mut MindMap, DomainError> {
    match e {
        Entity::MindMap(m) => Ok(m),
        _ => Err(DomainError::WrongKind {
            id,
            expected: EntityKind::MindMap,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u128) -> Id {
        Id::from_u128(n)
    }
    fn text(t: &str) -> Inline {
        Inline::Text { text: t.into() }
    }

    fn base() -> Project {
        let mut p = Project::new("t");
        p.apply(&Command::CreateCharacter {
            id: id(1),
            name: "Maria".into(),
        })
        .unwrap();
        p.apply(&Command::CreateScript {
            id: id(2),
            name: "Filme".into(),
            kind: ScriptKind::Film,
        })
        .unwrap();
        p.apply(&Command::AddUnit {
            script: id(2),
            unit: id(3),
            title: "INT. CASA - DIA".into(),
        })
        .unwrap();
        p.apply(&Command::AddBlock {
            script: id(2),
            unit: id(3),
            block: id(4),
            kind: "dialogue".into(),
            content: vec![Inline::Ref { target: id(1) }, text(": Olá.")],
        })
        .unwrap();
        p
    }

    #[test]
    fn rename_is_seen_through_every_reference() {
        let mut p = base();
        p.apply(&Command::CreateMindMap {
            id: id(5),
            name: "Mapa".into(),
        })
        .unwrap();
        p.apply(&Command::AddMindNode {
            map: id(5),
            node: id(6),
            target: NodeTarget::Ref { entity: id(1) },
            x: 0.0,
            y: 0.0,
        })
        .unwrap();
        p.apply(&Command::Rename {
            id: id(1),
            name: "Maria José".into(),
        })
        .unwrap();
        // Só existe UM sítio com o nome; guião e mapa guardam apenas o ID.
        match p.resolve(id(1)) {
            Resolved::Live(e) => assert_eq!(e.name(), "Maria José"),
            other => panic!("{other:?}"),
        }
        let links = p.backlinks(id(1));
        assert_eq!(links.len(), 2);
        assert!(links
            .iter()
            .any(|l| matches!(l.place, Place::ScriptBlock { .. })));
        assert!(links
            .iter()
            .any(|l| matches!(l.place, Place::MindNode { .. })));
    }

    #[test]
    fn refs_must_exist_and_failed_commands_change_nothing() {
        let mut p = base();
        let snapshot = p.clone();
        let err = p
            .apply(&Command::AddBlock {
                script: id(2),
                unit: id(3),
                block: id(9),
                kind: "dialogue".into(),
                content: vec![Inline::Ref { target: id(99) }],
            })
            .unwrap_err();
        assert_eq!(err, DomainError::NotFound(id(99)));
        assert_eq!(p, snapshot);
    }

    #[test]
    fn profile_validates_block_kinds() {
        let mut p = base();
        let err = p
            .apply(&Command::AddBlock {
                script: id(2),
                unit: id(3),
                block: id(9),
                kind: "panel".into(),
                content: vec![],
            })
            .unwrap_err();
        assert_eq!(err, DomainError::UnknownBlockKind("panel".into()));
        p.apply(&Command::CreateScript {
            id: id(10),
            name: "BD".into(),
            kind: ScriptKind::Comic,
        })
        .unwrap();
        p.apply(&Command::AddUnit {
            script: id(10),
            unit: id(11),
            title: "Página 1".into(),
        })
        .unwrap();
        p.apply(&Command::AddBlock {
            script: id(10),
            unit: id(11),
            block: id(12),
            kind: "panel".into(),
            content: vec![],
        })
        .unwrap();
    }

    #[test]
    fn trash_keeps_references_as_missing_and_restore_heals_them() {
        let mut p = base();
        p.apply(&Command::Delete { id: id(1) }).unwrap();
        assert!(matches!(p.resolve(id(1)), Resolved::Trashed(_)));
        // O guião continua a apontar para o ID: só o estado muda para "em falta".
        assert_eq!(p.backlinks(id(1)).len(), 1);
        // Editar uma entidade no lixo é recusado.
        assert_eq!(
            p.apply(&Command::Rename {
                id: id(1),
                name: "X".into()
            })
            .unwrap_err(),
            DomainError::InTrash(id(1))
        );
        p.apply(&Command::Restore { id: id(1) }).unwrap();
        assert!(matches!(p.resolve(id(1)), Resolved::Live(_)));
    }

    #[test]
    fn promote_free_node_creates_entity_and_links_it() {
        let mut p = Project::new("t");
        p.apply(&Command::CreateMindMap {
            id: id(1),
            name: "Mapa".into(),
        })
        .unwrap();
        p.apply(&Command::AddMindNode {
            map: id(1),
            node: id(2),
            target: NodeTarget::Free {
                text: "Capitão Rui".into(),
            },
            x: 1.0,
            y: 2.0,
        })
        .unwrap();
        let ch = p
            .apply(&Command::PromoteNode {
                map: id(1),
                node: id(2),
                entity: id(3),
                to: PromoteTo::Character,
            })
            .unwrap();
        assert_eq!(ch.len(), 2);
        match p.resolve(id(3)) {
            Resolved::Live(Entity::Character(c)) => assert_eq!(c.name, "Capitão Rui"),
            other => panic!("{other:?}"),
        }
        assert_eq!(p.backlinks(id(3)).len(), 1);
        // Promover outra vez falha: o nó já é uma referência.
        let err = p
            .apply(&Command::PromoteNode {
                map: id(1),
                node: id(2),
                entity: id(4),
                to: PromoteTo::Location,
            })
            .unwrap_err();
        assert_eq!(err, DomainError::NotFreeNode(id(2)));
        assert!(p.get(id(4)).is_none());
    }

    #[test]
    fn gallery_links_media_by_id_and_rejects_duplicates() {
        let mut p = base();
        p.apply(&Command::AddMedia {
            id: id(20),
            hash: "abc".into(),
            name: "ref.png".into(),
            mime: "image/png".into(),
        })
        .unwrap();
        p.apply(&Command::AddToGallery {
            character: id(1),
            media: id(20),
            section: GallerySection::Wardrobe,
        })
        .unwrap();
        assert_eq!(
            p.apply(&Command::AddToGallery {
                character: id(1),
                media: id(20),
                section: GallerySection::References
            })
            .unwrap_err(),
            DomainError::AlreadyInGallery(id(20))
        );
        assert_eq!(p.backlinks(id(20)).len(), 1);
        // Um Location não é um Media.
        p.apply(&Command::CreateLocation {
            id: id(21),
            name: "Casa".into(),
        })
        .unwrap();
        assert!(matches!(
            p.apply(&Command::AddToGallery {
                character: id(1),
                media: id(21),
                section: GallerySection::References
            }),
            Err(DomainError::WrongKind { .. })
        ));
    }

    #[test]
    fn empty_names_and_duplicate_ids_are_rejected() {
        let mut p = base();
        assert_eq!(
            p.apply(&Command::CreateCharacter {
                id: id(50),
                name: "  ".into()
            })
            .unwrap_err(),
            DomainError::EmptyName
        );
        assert_eq!(
            p.apply(&Command::CreateCharacter {
                id: id(1),
                name: "Outra".into()
            })
            .unwrap_err(),
            DomainError::Duplicate(id(1))
        );
    }

    #[test]
    fn entities_roundtrip_through_json() {
        let p = base();
        for (_, e) in p.entries() {
            let s = serde_json::to_string(e).unwrap();
            let back: Entry = serde_json::from_str(&s).unwrap();
            assert_eq!(&back, e);
        }
    }

    #[test]
    fn set_blocks_replaces_validates_and_is_undoable_as_one_change() {
        let mut p = base();
        let blocks = vec![
            Block {
                id: id(30),
                kind: "character".into(),
                content: vec![Inline::Ref { target: id(1) }],
            },
            Block {
                id: id(31),
                kind: "dialogue".into(),
                content: vec![text("Olá")],
            },
        ];
        let ch = p
            .apply(&Command::SetBlocks {
                script: id(2),
                unit: id(3),
                blocks: blocks.clone(),
            })
            .unwrap();
        assert_eq!(ch.len(), 1);
        match p.resolve(id(2)) {
            Resolved::Live(Entity::Script(s)) => assert_eq!(s.units[0].blocks, blocks),
            other => panic!("{other:?}"),
        }
        let bad = vec![Block {
            id: id(32),
            kind: "panel".into(),
            content: vec![],
        }];
        assert!(p
            .apply(&Command::SetBlocks {
                script: id(2),
                unit: id(3),
                blocks: bad
            })
            .is_err());
        let dup = vec![blocks[0].clone(), blocks[0].clone()];
        assert_eq!(
            p.apply(&Command::SetBlocks {
                script: id(2),
                unit: id(3),
                blocks: dup
            })
            .unwrap_err(),
            DomainError::Duplicate(id(30))
        );
        let missing = vec![Block {
            id: id(33),
            kind: "character".into(),
            content: vec![Inline::Ref { target: id(77) }],
        }];
        assert_eq!(
            p.apply(&Command::SetBlocks {
                script: id(2),
                unit: id(3),
                blocks: missing
            })
            .unwrap_err(),
            DomainError::NotFound(id(77))
        );
    }
}
