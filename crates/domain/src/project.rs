use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Uma entidade guardada, com versão e estado de lixo.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub rev: u64,
    pub deleted: bool,
    pub entity: Entity,
    /// Etiquetas livres, iguais para todos os tipos. Projetos antigos não as têm.
    #[serde(default)]
    pub tags: Vec<String>,
}

/// Limpa uma lista de etiquetas: sem vazias, sem repetidas (ignora maiúsculas), por ordem alfabética.
pub fn normalize_tags(tags: &[String]) -> Result<Vec<String>, DomainError> {
    const MAX: usize = 30;
    let mut out: Vec<String> = Vec::new();
    for t in tags {
        let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
        let t: String = t.chars().take(40).collect();
        if t.is_empty() || out.iter().any(|o| o.to_lowercase() == t.to_lowercase()) {
            continue;
        }
        out.push(t);
    }
    if out.len() > MAX {
        return Err(DomainError::TooManyTags(MAX));
    }
    out.sort_by_key(|t| t.to_lowercase());
    Ok(out)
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
    Slide { slide: Id },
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

    /// Leva a entidade de `target.before` para `target.after` a partir do estado *atual*, que pode já ter mudado
    /// por mão de outras pessoas. Se a entidade está exatamente como `target.before`, fica exatamente como
    /// `target.after` (o undo de quem trabalha sozinho). Se é um guião que mudou, re-aplica-se só a
    /// diferença, bloco a bloco. Nos outros casos há conflito e nada é alterado.
    pub fn rebase(&mut self, target: &Change) -> Result<Option<Change>, DomainError> {
        let id = target.id;
        let current = self.entries.get(&id).cloned();
        if current == target.before {
            return Ok(self.set_entry(id, current, target.after.clone()));
        }
        if let (Some(cur), Some(b), Some(a)) = (&current, &target.before, &target.after) {
            if let (Entity::Script(s0), Entity::Script(s1), Entity::Script(sc)) =
                (&b.entity, &a.entity, &cur.entity)
            {
                if !cur.deleted && !b.deleted && !a.deleted {
                    let mut next = cur.clone();
                    next.entity = Entity::Script(crate::rebase::rebase_script(s0, s1, sc));
                    next.rev = cur.rev + 1;
                    if next.entity == cur.entity {
                        return Ok(None);
                    }
                    return Ok(self.set_entry(id, current, Some(next)));
                }
            }
        }
        Err(DomainError::Conflict(id))
    }

    fn set_entry(&mut self, id: Id, before: Option<Entry>, after: Option<Entry>) -> Option<Change> {
        match &after {
            Some(e) => {
                self.entries.insert(id, e.clone());
            }
            None => {
                self.entries.remove(&id);
            }
        }
        (before != after).then_some(Change { id, before, after })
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
                Entity::Presentation(p) => {
                    for sl in &p.slides {
                        let hit = sl.items.iter().any(|it| match it {
                            SlideItem::Entity { target: t } => *t == target,
                            SlideItem::Image { media } => *media == target,
                            SlideItem::Text { .. } => false,
                        });
                        if hit {
                            out.push(Backlink {
                                source: *id,
                                place: Place::Slide { slide: sl.id },
                            });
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
                Entity::Character(Character { gallery, .. })
                | Entity::Location(Location { gallery, .. })
                    if gallery.iter().any(|g| g.media == target) =>
                {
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

    /// Existe (viva ou no lixo). Referências a entidades no lixo continuam válidas: ficam "em falta".
    fn script_kind(&self, id: Id) -> Result<ScriptKind, DomainError> {
        match self.entries.get(&id).map(|e| &e.entity) {
            Some(Entity::Script(s)) => Ok(s.kind),
            Some(_) => Err(DomainError::WrongKind {
                id,
                expected: EntityKind::Script,
            }),
            None => Err(DomainError::NotFound(id)),
        }
    }

    /// Tipo de bloco permitido, timecode válido e menções que existem.
    fn check_block(&self, kind: ScriptKind, b: &Block) -> Result<(), DomainError> {
        if !kind.profile().allows(&b.kind) {
            return Err(DomainError::UnknownBlockKind(b.kind.clone()));
        }
        if let Some(tc) = &b.tc {
            check_tc(tc)?;
        }
        for i in &b.content {
            if let Inline::Ref { target } = i {
                self.exists(*target)?;
            }
        }
        Ok(())
    }

    fn exists(&self, id: Id) -> Result<(), DomainError> {
        if self.entries.contains_key(&id) {
            Ok(())
        } else {
            Err(DomainError::NotFound(id))
        }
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
            tags: Vec::new(),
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
        if after.entity == before.entity {
            return Ok(()); // sem alteração real: não cria versão nem passo de undo
        }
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
                        gallery: vec![],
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
                        groups: vec![],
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
            Command::UpdateLocation { id, description } => self.edit(*id, ch, |e| match e {
                Entity::Location(l) => {
                    if let Some(d) = description {
                        l.description = d.clone();
                    }
                    Ok(())
                }
                _ => Err(DomainError::WrongKind {
                    id: *id,
                    expected: EntityKind::Location,
                }),
            }),
            Command::UpdateNote { id, body } => self.edit(*id, ch, |e| match e {
                Entity::Note(n) => {
                    if let Some(b) = body {
                        n.body = b.clone();
                    }
                    Ok(())
                }
                _ => Err(DomainError::WrongKind {
                    id: *id,
                    expected: EntityKind::Note,
                }),
            }),
            Command::AddToGallery {
                owner,
                media,
                section,
            } => {
                self.live_of_kind(*media, EntityKind::Media)?;
                self.edit(*owner, ch, |e| {
                    let g = gallery_of(e, *owner)?;
                    if g.iter().any(|g| g.media == *media) {
                        return Err(DomainError::AlreadyInGallery(*media));
                    }
                    g.push(GalleryItem {
                        media: *media,
                        section: section.clone(),
                    });
                    Ok(())
                })
            }
            Command::RemoveFromGallery { owner, media } => self.edit(*owner, ch, |e| {
                let g = gallery_of(e, *owner)?;
                let before = g.len();
                g.retain(|g| g.media != *media);
                if g.len() == before {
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
                            self.exists(*target)?;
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
            Command::CreatePresentation { id, name } => {
                let name = non_empty(name)?;
                self.create(
                    *id,
                    Entity::Presentation(Presentation {
                        name,
                        slides: vec![],
                    }),
                    ch,
                )
            }
            Command::SetSlides { id, slides } => {
                for sl in slides {
                    for it in &sl.items {
                        match it {
                            SlideItem::Entity { target } => self.exists(*target)?,
                            SlideItem::Image { media } => {
                                self.exists(*media)?;
                                if !matches!(
                                    self.entries.get(media).map(|e| &e.entity),
                                    Some(Entity::Media(_))
                                ) {
                                    return Err(DomainError::NotAnImage(*media));
                                }
                            }
                            SlideItem::Text { .. } => {}
                        }
                    }
                }
                self.edit(*id, ch, |e| {
                    let Entity::Presentation(p) = e else {
                        return Err(DomainError::WrongKind {
                            id: *id,
                            expected: EntityKind::Presentation,
                        });
                    };
                    let mut seen = std::collections::BTreeSet::new();
                    for sl in slides {
                        if !seen.insert(sl.id) {
                            return Err(DomainError::Duplicate(sl.id));
                        }
                    }
                    p.slides = slides.clone();
                    Ok(())
                })
            }
            Command::SetTags { id, tags } => {
                let tags = normalize_tags(tags)?;
                let before = self
                    .entries
                    .get(id)
                    .cloned()
                    .ok_or(DomainError::NotFound(*id))?;
                if before.deleted {
                    return Err(DomainError::InTrash(*id));
                }
                if matches!(before.entity, Entity::Media(_)) {
                    return Err(DomainError::WrongKind {
                        id: *id,
                        expected: EntityKind::Character,
                    });
                }
                if before.tags == tags {
                    return Ok(());
                }
                let mut after = before.clone();
                after.tags = tags;
                after.rev += 1;
                self.entries.insert(*id, after.clone());
                ch.push(Change {
                    id: *id,
                    before: Some(before),
                    after: Some(after),
                });
                Ok(())
            }
            Command::SetUnits { script, units } => {
                for u in units {
                    for b in &u.blocks {
                        for i in &b.content {
                            if let Inline::Ref { target } = i {
                                self.exists(*target)?;
                            }
                        }
                    }
                }
                self.edit(*script, ch, |e| {
                    let s = as_script(e, *script)?;
                    let profile = s.kind.profile();
                    let mut unit_ids = std::collections::BTreeSet::new();
                    let mut block_ids = std::collections::BTreeSet::new();
                    for u in units {
                        if !unit_ids.insert(u.id) {
                            return Err(DomainError::Duplicate(u.id));
                        }
                        for b in &u.blocks {
                            if !profile.allows(&b.kind) {
                                return Err(DomainError::UnknownBlockKind(b.kind.clone()));
                            }
                            if !block_ids.insert(b.id) {
                                return Err(DomainError::Duplicate(b.id));
                            }
                            if let Some(tc) = &b.tc {
                                check_tc(tc)?;
                            }
                        }
                    }
                    s.units = units.clone();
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
            Command::InsertUnit {
                script,
                unit,
                after,
            } => {
                let kind = self.script_kind(*script)?;
                for b in &unit.blocks {
                    self.check_block(kind, b)?;
                }
                self.edit(*script, ch, |e| {
                    let s = as_script(e, *script)?;
                    if s.units.iter().any(|u| u.id == unit.id) {
                        return Err(DomainError::Duplicate(unit.id));
                    }
                    let mut ids = all_block_ids(s);
                    for b in &unit.blocks {
                        if !ids.insert(b.id) {
                            return Err(DomainError::Duplicate(b.id));
                        }
                    }
                    let at = slot(&s.units, *after, |u| u.id);
                    s.units.insert(at, unit.clone());
                    Ok(())
                })
            }
            Command::MoveUnit {
                script,
                unit,
                after,
            } => self.edit(*script, ch, |e| {
                let s = as_script(e, *script)?;
                let Some(from) = s.units.iter().position(|u| u.id == *unit) else {
                    return Ok(());
                };
                let u = s.units.remove(from);
                let at = if *after == Some(*unit) {
                    from.min(s.units.len())
                } else {
                    slot(&s.units, *after, |x| x.id)
                };
                s.units.insert(at, u);
                Ok(())
            }),
            Command::InsertBlock {
                script,
                unit,
                block,
                after,
            } => {
                let kind = self.script_kind(*script)?;
                self.check_block(kind, block)?;
                self.edit(*script, ch, |e| {
                    let s = as_script(e, *script)?;
                    if all_block_ids(s).contains(&block.id) {
                        return Err(DomainError::Duplicate(block.id));
                    }
                    let u = s
                        .units
                        .iter_mut()
                        .find(|u| u.id == *unit)
                        .ok_or(DomainError::UnitNotFound(*unit))?;
                    let at = slot(&u.blocks, *after, |b| b.id);
                    u.blocks.insert(at, block.clone());
                    Ok(())
                })
            }
            Command::UpdateBlock {
                script,
                block,
                kind,
                content,
                base,
                tc,
                ..
            } => {
                let sk = self.script_kind(*script)?;
                if let Some(k) = kind {
                    if !sk.profile().allows(k) {
                        return Err(DomainError::UnknownBlockKind(k.clone()));
                    }
                }
                if let Some(TcPatch::Set(t)) = tc {
                    check_tc(t)?;
                }
                for i in content.iter().flatten() {
                    if let Inline::Ref { target } = i {
                        self.exists(*target)?;
                    }
                }
                self.edit(*script, ch, |e| {
                    let s = as_script(e, *script)?;
                    // o bloco pode já ter mudado de cena ou desaparecido: procura-se pelo ID
                    let Some((ui, bi)) = find_block(s, *block) else {
                        return Ok(());
                    };
                    let b = &mut s.units[ui].blocks[bi];
                    if let Some(k) = kind {
                        b.kind = k.clone();
                    }
                    if let Some(new) = content {
                        b.content = match base {
                            Some(base) if normalize(&b.content) != normalize(base) => {
                                merge3(base, &b.content, new)
                            }
                            _ => normalize(new),
                        };
                    }
                    match tc {
                        Some(TcPatch::Clear) => b.tc = None,
                        Some(TcPatch::Set(t)) => b.tc = Some(*t),
                        None => {}
                    }
                    Ok(())
                })
            }
            Command::RemoveBlock { script, block, .. } => self.edit(*script, ch, |e| {
                let s = as_script(e, *script)?;
                if let Some((ui, bi)) = find_block(s, *block) {
                    s.units[ui].blocks.remove(bi);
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
                        self.exists(*target)?;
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
                        tc: None,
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
                    directed: true,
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
                        gallery: vec![],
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

            Command::RemoveMindNode { map, node } => self.edit(*map, ch, |e| {
                let m = as_map(e, *map)?;
                let before = m.nodes.len();
                m.nodes.retain(|n| n.id != *node);
                if m.nodes.len() == before {
                    return Err(DomainError::NodeNotFound(*node));
                }
                // as ligações do nó apagado não podem ficar penduradas
                m.edges.retain(|x| x.from != *node && x.to != *node);
                Ok(())
            }),
            Command::RemoveMindEdge { map, edge } => self.edit(*map, ch, |e| {
                let m = as_map(e, *map)?;
                let before = m.edges.len();
                m.edges.retain(|x| x.id != *edge);
                if m.edges.len() == before {
                    return Err(DomainError::NodeNotFound(*edge));
                }
                Ok(())
            }),
            Command::SetMindNodeText { map, node, text } => self.edit(*map, ch, |e| {
                let m = as_map(e, *map)?;
                let n = m
                    .nodes
                    .iter_mut()
                    .find(|n| n.id == *node)
                    .ok_or(DomainError::NodeNotFound(*node))?;
                match &mut n.target {
                    NodeTarget::Free { text: t } => {
                        *t = text.clone();
                        Ok(())
                    }
                    NodeTarget::Ref { .. } => Err(DomainError::NotFreeNode(*node)),
                }
            }),
            Command::SetMindEdgeLabel { map, edge, label } => self.edit(*map, ch, |e| {
                let m = as_map(e, *map)?;
                let x = m
                    .edges
                    .iter_mut()
                    .find(|x| x.id == *edge)
                    .ok_or(DomainError::NodeNotFound(*edge))?;
                x.label = label.clone().filter(|l| !l.trim().is_empty());
                Ok(())
            }),
            Command::SetMindEdgeDirected {
                map,
                edge,
                directed,
            } => self.edit(*map, ch, |e| {
                let m = as_map(e, *map)?;
                m.edges
                    .iter_mut()
                    .find(|x| x.id == *edge)
                    .ok_or(DomainError::NodeNotFound(*edge))?
                    .directed = *directed;
                Ok(())
            }),
            Command::AddMindGroup {
                map,
                group,
                name,
                x,
                y,
                w,
                h,
            } => self.edit(*map, ch, |e| {
                let m = as_map(e, *map)?;
                if m.groups.iter().any(|g| g.id == *group) {
                    return Err(DomainError::Duplicate(*group));
                }
                m.groups.push(MindGroup {
                    id: *group,
                    name: name.trim().to_string(),
                    x: *x,
                    y: *y,
                    w: w.max(MindGroup::MIN_W),
                    h: h.max(MindGroup::MIN_H),
                });
                Ok(())
            }),
            Command::MoveMindGroup { map, group, x, y } => self.edit(*map, ch, |e| {
                let m = as_map(e, *map)?;
                let g = m
                    .groups
                    .iter()
                    .find(|g| g.id == *group)
                    .cloned()
                    .ok_or(DomainError::GroupNotFound(*group))?;
                let (dx, dy) = (x - g.x, y - g.y);
                // Quem estava dentro (pelo centro do cartão) vai com a moldura.
                for n in m.nodes.iter_mut().filter(|n| {
                    let (cx, cy) = (n.x + NODE_W / 2.0, n.y + NODE_H / 2.0);
                    cx >= g.x && cx <= g.x + g.w && cy >= g.y && cy <= g.y + g.h
                }) {
                    n.x += dx;
                    n.y += dy;
                }
                for other in m.groups.iter_mut() {
                    if other.id == *group {
                        other.x = *x;
                        other.y = *y;
                    }
                }
                Ok(())
            }),
            Command::ResizeMindGroup { map, group, w, h } => self.edit(*map, ch, |e| {
                let m = as_map(e, *map)?;
                let g = m
                    .groups
                    .iter_mut()
                    .find(|g| g.id == *group)
                    .ok_or(DomainError::GroupNotFound(*group))?;
                g.w = w.max(MindGroup::MIN_W);
                g.h = h.max(MindGroup::MIN_H);
                Ok(())
            }),
            Command::RenameMindGroup { map, group, name } => self.edit(*map, ch, |e| {
                let m = as_map(e, *map)?;
                m.groups
                    .iter_mut()
                    .find(|g| g.id == *group)
                    .ok_or(DomainError::GroupNotFound(*group))?
                    .name = name.trim().to_string();
                Ok(())
            }),
            Command::RemoveMindGroup { map, group } => self.edit(*map, ch, |e| {
                let m = as_map(e, *map)?;
                let before = m.groups.len();
                m.groups.retain(|g| g.id != *group);
                if m.groups.len() == before {
                    return Err(DomainError::GroupNotFound(*group));
                }
                Ok(())
            }),
            Command::Purge { id } => {
                let before = self
                    .entries
                    .get(id)
                    .cloned()
                    .ok_or(DomainError::NotFound(*id))?;
                if !before.deleted {
                    return Err(DomainError::NotInTrash(*id));
                }
                self.entries.remove(id);
                ch.push(Change {
                    id: *id,
                    before: Some(before),
                    after: None,
                });
                Ok(())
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

/// Galeria de uma personagem ou de um local.
fn gallery_of(e: &mut Entity, id: Id) -> Result<&mut Vec<GalleryItem>, DomainError> {
    match e {
        Entity::Character(c) => Ok(&mut c.gallery),
        Entity::Location(l) => Ok(&mut l.gallery),
        _ => Err(DomainError::WrongKind {
            id,
            expected: EntityKind::Character,
        }),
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
fn check_tc(tc: &crate::model::Timecode) -> Result<(), DomainError> {
    let end_ok = tc.end_ms.is_none_or(|e| e >= tc.start_ms);
    let max = crate::model::MAX_TIMECODE_MS;
    if !end_ok || tc.start_ms > max || tc.end_ms.is_some_and(|e| e > max) {
        return Err(DomainError::InvalidTimecode);
    }
    Ok(())
}

/// Onde inserir: depois de `after`; sem âncora no início; âncora que desapareceu, no fim.
fn slot<T>(items: &[T], after: Option<Id>, id_of: impl Fn(&T) -> Id) -> usize {
    match after {
        None => 0,
        Some(a) => items
            .iter()
            .position(|x| id_of(x) == a)
            .map_or(items.len(), |i| i + 1),
    }
}

fn all_block_ids(s: &Script) -> std::collections::BTreeSet<Id> {
    s.units
        .iter()
        .flat_map(|u| u.blocks.iter().map(|b| b.id))
        .collect()
}

fn find_block(s: &mut Script, block: Id) -> Option<(usize, usize)> {
    s.units.iter().enumerate().find_map(|(ui, u)| {
        u.blocks
            .iter()
            .position(|b| b.id == block)
            .map(|bi| (ui, bi))
    })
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
/// Tamanho dos cartões do mapa, para saber que nós estão dentro de uma moldura.
const NODE_W: f64 = 176.0;
const NODE_H: f64 = 64.0;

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
            owner: id(1),
            media: id(20),
            section: GallerySection::Wardrobe,
        })
        .unwrap();
        assert_eq!(
            p.apply(&Command::AddToGallery {
                owner: id(1),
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
                owner: id(1),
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
                tc: None,
            },
            Block {
                id: id(31),
                kind: "dialogue".into(),
                content: vec![text("Olá")],
                tc: None,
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
            tc: None,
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
            tc: None,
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

    #[test]
    fn set_units_replaces_structure_and_noop_creates_no_change() {
        let mut p = base();
        let units = vec![
            Unit {
                id: id(40),
                title: "A".into(),
                blocks: vec![Block {
                    id: id(41),
                    kind: "action".into(),
                    content: vec![text("x")],
                    tc: None,
                }],
            },
            Unit {
                id: id(42),
                title: "B".into(),
                blocks: vec![],
            },
        ];
        let ch = p
            .apply(&Command::SetUnits {
                script: id(2),
                units: units.clone(),
            })
            .unwrap();
        assert_eq!(ch.len(), 1);
        // repetir o mesmo estado não gera mudança (nem passo de undo)
        let ch = p
            .apply(&Command::SetUnits {
                script: id(2),
                units: units.clone(),
            })
            .unwrap();
        assert!(ch.is_empty());
        // ids repetidos entre cenas e blocos inválidos são recusados e nada muda
        let snap = p.clone();
        let mut dup = units.clone();
        dup[1].id = id(40);
        assert_eq!(
            p.apply(&Command::SetUnits {
                script: id(2),
                units: dup
            })
            .unwrap_err(),
            DomainError::Duplicate(id(40))
        );
        let mut bad = units.clone();
        bad[0].blocks[0].kind = "panel".into();
        assert!(p
            .apply(&Command::SetUnits {
                script: id(2),
                units: bad
            })
            .is_err());
        assert_eq!(p, snap);
    }

    #[test]
    fn mentions_of_trashed_entities_can_still_be_saved() {
        let mut p = base();
        p.apply(&Command::Delete { id: id(1) }).unwrap();
        let units = vec![Unit {
            id: id(3),
            title: "x".into(),
            blocks: vec![Block {
                id: id(4),
                kind: "character".into(),
                content: vec![Inline::Ref { target: id(1) }, text(" ")],
                tc: None,
            }],
        }];
        p.apply(&Command::SetUnits {
            script: id(2),
            units,
        })
        .unwrap();
        // mas uma referência a um ID que nunca existiu continua a ser erro
        let bad = vec![Unit {
            id: id(3),
            title: "x".into(),
            blocks: vec![Block {
                id: id(4),
                kind: "character".into(),
                content: vec![Inline::Ref { target: id(999) }],
                tc: None,
            }],
        }];
        assert_eq!(
            p.apply(&Command::SetUnits {
                script: id(2),
                units: bad
            })
            .unwrap_err(),
            DomainError::NotFound(id(999))
        );
    }

    #[test]
    fn mind_map_edit_remove_and_labels() {
        let mut p = Project::new("t");
        p.apply(&Command::CreateCharacter {
            id: id(10),
            name: "Maria".into(),
        })
        .unwrap();
        p.apply(&Command::CreateMindMap {
            id: id(1),
            name: "Mapa".into(),
        })
        .unwrap();
        let add = |p: &mut Project, node: u128, target: NodeTarget| {
            p.apply(&Command::AddMindNode {
                map: id(1),
                node: id(node),
                target,
                x: 0.0,
                y: 0.0,
            })
            .unwrap();
        };
        add(&mut p, 2, NodeTarget::Ref { entity: id(10) });
        add(
            &mut p,
            3,
            NodeTarget::Free {
                text: "ideia".into(),
            },
        );
        p.apply(&Command::AddMindEdge {
            map: id(1),
            edge: id(4),
            from: id(2),
            to: id(3),
            label: None,
        })
        .unwrap();
        p.apply(&Command::SetMindEdgeLabel {
            map: id(1),
            edge: id(4),
            label: Some("conhece".into()),
        })
        .unwrap();
        p.apply(&Command::SetMindNodeText {
            map: id(1),
            node: id(3),
            text: "outra".into(),
        })
        .unwrap();
        // O mapa conta como "aparece em" da personagem.
        assert_eq!(p.backlinks(id(10)).len(), 1);
        // Tirar um nó leva as ligações dele; a entidade fica intacta.
        p.apply(&Command::RemoveMindNode {
            map: id(1),
            node: id(2),
        })
        .unwrap();
        match p.resolve(id(1)) {
            Resolved::Live(Entity::MindMap(m)) => {
                assert_eq!(m.nodes.len(), 1);
                assert!(m.edges.is_empty());
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(p.resolve(id(10)), Resolved::Live(_)));
        assert!(p.backlinks(id(10)).is_empty());
        // Texto de nós de referência não se edita: o nome vem da ficha.
        add(&mut p, 5, NodeTarget::Ref { entity: id(10) });
        assert!(p
            .apply(&Command::SetMindNodeText {
                map: id(1),
                node: id(5),
                text: "x".into()
            })
            .is_err());
    }

    #[test]
    fn purge_only_from_trash_and_location_gallery() {
        let mut p = Project::new("t");
        p.apply(&Command::CreateLocation {
            id: id(1),
            name: "Praia".into(),
        })
        .unwrap();
        p.apply(&Command::AddMedia {
            id: id(2),
            hash: "ab".repeat(32),
            name: "praia.png".into(),
            mime: "image/png".into(),
        })
        .unwrap();
        p.apply(&Command::AddToGallery {
            owner: id(1),
            media: id(2),
            section: GallerySection::References,
        })
        .unwrap();
        match p.resolve(id(1)) {
            Resolved::Live(Entity::Location(l)) => assert_eq!(l.gallery.len(), 1),
            other => panic!("{other:?}"),
        }
        assert!(p.backlinks(id(2)).iter().any(|b| b.place == Place::Gallery));
        assert_eq!(
            p.apply(&Command::Purge { id: id(1) }).unwrap_err(),
            DomainError::NotInTrash(id(1))
        );
        p.apply(&Command::Delete { id: id(1) }).unwrap();
        p.apply(&Command::Purge { id: id(1) }).unwrap();
        assert!(matches!(p.resolve(id(1)), Resolved::Unknown));
    }

    #[test]
    fn groups_move_their_nodes_in_one_step_and_edges_default_to_arrows() {
        let mut p = Project::new("t");
        p.apply(&Command::CreateMindMap {
            id: id(1),
            name: "Mapa".into(),
        })
        .unwrap();
        for (n, x) in [(2u128, 10.0), (3, 600.0)] {
            p.apply(&Command::AddMindNode {
                map: id(1),
                node: id(n),
                target: NodeTarget::Free { text: "i".into() },
                x,
                y: 10.0,
            })
            .unwrap();
        }
        p.apply(&Command::AddMindGroup {
            map: id(1),
            group: id(9),
            name: " Acto 1 ".into(),
            x: 0.0,
            y: 0.0,
            w: 300.0,
            h: 200.0,
        })
        .unwrap();
        p.apply(&Command::AddMindEdge {
            map: id(1),
            edge: id(4),
            from: id(2),
            to: id(3),
            label: None,
        })
        .unwrap();
        let ch = p
            .apply(&Command::MoveMindGroup {
                map: id(1),
                group: id(9),
                x: 100.0,
                y: 50.0,
            })
            .unwrap();
        assert_eq!(ch.len(), 1, "um único passo de histórico");
        let Resolved::Live(Entity::MindMap(m)) = p.resolve(id(1)) else {
            panic!()
        };
        assert_eq!(m.groups[0].name, "Acto 1");
        assert_eq!(
            (m.nodes[0].x, m.nodes[0].y),
            (110.0, 60.0),
            "o nó de dentro foi com o grupo"
        );
        assert_eq!(
            (m.nodes[1].x, m.nodes[1].y),
            (600.0, 10.0),
            "o nó de fora ficou"
        );
        assert!(m.edges[0].directed);
        p.apply(&Command::SetMindEdgeDirected {
            map: id(1),
            edge: id(4),
            directed: false,
        })
        .unwrap();
        p.apply(&Command::ResizeMindGroup {
            map: id(1),
            group: id(9),
            w: 10.0,
            h: 10.0,
        })
        .unwrap();
        let Resolved::Live(Entity::MindMap(m)) = p.resolve(id(1)) else {
            panic!()
        };
        assert!(!m.edges[0].directed);
        assert_eq!(
            (m.groups[0].w, m.groups[0].h),
            (MindGroup::MIN_W, MindGroup::MIN_H)
        );
        p.apply(&Command::RemoveMindGroup {
            map: id(1),
            group: id(9),
        })
        .unwrap();
        assert_eq!(
            p.apply(&Command::RemoveMindGroup {
                map: id(1),
                group: id(9)
            })
            .unwrap_err(),
            DomainError::GroupNotFound(id(9))
        );
        let Resolved::Live(Entity::MindMap(m)) = p.resolve(id(1)) else {
            panic!()
        };
        assert_eq!(m.nodes.len(), 2, "tirar o grupo não apaga os nós");
    }

    #[test]
    fn old_maps_without_groups_or_directed_still_load() {
        let old = r#"{"name":"Velho","nodes":[],"edges":[{"id":"00000000-0000-7000-8000-000000000001","from":"00000000-0000-7000-8000-000000000002","to":"00000000-0000-7000-8000-000000000003","label":null}]}"#;
        let m: MindMap = serde_json::from_str(old).unwrap();
        assert!(m.groups.is_empty());
        assert!(m.edges[0].directed);
    }

    #[test]
    fn tags_are_normalized_undoable_per_entry_and_old_entries_load() {
        let mut p = Project::new("t");
        p.apply(&Command::CreateCharacter {
            id: id(1),
            name: "Maria".into(),
        })
        .unwrap();
        let ch = p
            .apply(&Command::SetTags {
                id: id(1),
                tags: vec![
                    " Protagonista ".into(),
                    "protagonista".into(),
                    "".into(),
                    "Ato   1".into(),
                ],
            })
            .unwrap();
        assert_eq!(ch.len(), 1);
        assert_eq!(
            p.entries().find(|(i, _)| **i == id(1)).unwrap().1.tags,
            vec!["Ato 1", "Protagonista"]
        );
        assert!(
            p.apply(&Command::SetTags {
                id: id(1),
                tags: vec!["Ato 1".into(), "Protagonista".into()]
            })
            .unwrap()
            .is_empty(),
            "o mesmo conjunto não é mudança"
        );
        p.apply(&Command::AddMedia {
            id: id(5),
            hash: "ab".repeat(32),
            name: "a.png".into(),
            mime: "image/png".into(),
        })
        .unwrap();
        assert!(p
            .apply(&Command::SetTags {
                id: id(5),
                tags: vec!["x".into()]
            })
            .is_err());
        let old = r#"{"rev":1,"deleted":false,"entity":{"entity":"note","title":"n","body":""}}"#;
        let e: Entry = serde_json::from_str(old).unwrap();
        assert!(e.tags.is_empty());
    }

    #[test]
    fn presentations_reference_project_things_and_count_as_backlinks() {
        let mut p = Project::new("t");
        p.apply(&Command::CreateCharacter {
            id: id(1),
            name: "Maria".into(),
        })
        .unwrap();
        p.apply(&Command::AddMedia {
            id: id(2),
            hash: "cd".repeat(32),
            name: "m.png".into(),
            mime: "image/png".into(),
        })
        .unwrap();
        p.apply(&Command::CreatePresentation {
            id: id(3),
            name: "Pitch".into(),
        })
        .unwrap();
        let slide = |sid: u128, items: Vec<SlideItem>| Slide {
            id: id(sid),
            layout: SlideLayout::Grid,
            title: "S".into(),
            items,
        };
        p.apply(&Command::SetSlides {
            id: id(3),
            slides: vec![slide(
                10,
                vec![
                    SlideItem::Entity { target: id(1) },
                    SlideItem::Image { media: id(2) },
                    SlideItem::Text {
                        text: "olá".into()
                    },
                ],
            )],
        })
        .unwrap();
        assert!(p
            .backlinks(id(1))
            .iter()
            .any(|b| matches!(b.place, Place::Slide { .. })));
        assert!(p
            .backlinks(id(2))
            .iter()
            .any(|b| matches!(b.place, Place::Slide { .. })));
        // só imagens (media) e coisas que existem
        assert_eq!(
            p.apply(&Command::SetSlides {
                id: id(3),
                slides: vec![slide(11, vec![SlideItem::Image { media: id(1) }])]
            })
            .unwrap_err(),
            DomainError::NotAnImage(id(1))
        );
        assert_eq!(
            p.apply(&Command::SetSlides {
                id: id(3),
                slides: vec![slide(11, vec![SlideItem::Entity { target: id(99) }])]
            })
            .unwrap_err(),
            DomainError::NotFound(id(99))
        );
        assert!(
            p.apply(&Command::SetSlides {
                id: id(3),
                slides: vec![slide(11, vec![]), slide(11, vec![])]
            })
            .is_err(),
            "ids de slide repetidos"
        );
        // apagar a personagem não parte a apresentação: o slide fica com a referência "em falta"
        p.apply(&Command::Delete { id: id(1) }).unwrap();
        assert!(matches!(
            p.resolve(id(3)),
            Resolved::Live(Entity::Presentation(_))
        ));
    }

    #[test]
    fn timecode_validated_and_round_trips() {
        use crate::model::{Timecode, MAX_TIMECODE_MS};
        let mut p = Project::new("t");
        let sid = id(2);
        p.apply(&Command::CreateScript {
            id: sid,
            name: "D".into(),
            kind: ScriptKind::Dubbing,
        })
        .unwrap();
        let mk = |tc: Option<Timecode>| {
            vec![Unit {
                id: id(30),
                title: "Take 1".into(),
                blocks: vec![Block {
                    id: id(31),
                    kind: "line".into(),
                    content: vec![],
                    tc,
                }],
            }]
        };
        let ok = Some(Timecode {
            start_ms: 1000,
            end_ms: Some(3500),
        });
        p.apply(&Command::SetUnits {
            script: sid,
            units: mk(ok),
        })
        .unwrap();
        let e = p.get(sid).unwrap().entity.clone();
        let json = serde_json::to_string(&e).unwrap();
        let back: Entity = serde_json::from_str(&json).unwrap();
        assert_eq!(back, e);
        assert!(json.contains("\"start_ms\":1000"));
        for bad in [
            Timecode {
                start_ms: 5000,
                end_ms: Some(1000),
            },
            Timecode {
                start_ms: MAX_TIMECODE_MS + 1,
                end_ms: None,
            },
            Timecode {
                start_ms: 0,
                end_ms: Some(MAX_TIMECODE_MS + 1),
            },
        ] {
            let snap = p.clone();
            assert_eq!(
                p.apply(&Command::SetUnits {
                    script: sid,
                    units: mk(Some(bad))
                })
                .unwrap_err(),
                DomainError::InvalidTimecode
            );
            assert_eq!(p, snap);
        }
        // sem tc continua válido (compatibilidade com projetos antigos)
        p.apply(&Command::SetUnits {
            script: sid,
            units: mk(None),
        })
        .unwrap();
    }

    // ---- comandos de bloco (colaboração) ----

    fn film_with_scenes() -> (Project, Id, Vec<Id>) {
        let mut p = Project::new("t");
        let sc = Id::new();
        p.apply(&Command::CreateScript {
            id: sc,
            name: "F".into(),
            kind: ScriptKind::Film,
        })
        .unwrap();
        let units: Vec<Id> = (0..3).map(|_| Id::new()).collect();
        for (n, u) in units.iter().enumerate() {
            p.apply(&Command::InsertUnit {
                script: sc,
                unit: Unit {
                    id: *u,
                    title: format!("Cena {n}"),
                    blocks: vec![],
                },
                after: units.get(n.wrapping_sub(1)).copied().filter(|_| n > 0),
            })
            .unwrap();
        }
        (p, sc, units)
    }

    fn blk(kind: &str, text: &str) -> Block {
        Block {
            id: Id::new(),
            kind: kind.into(),
            content: vec![Inline::Text { text: text.into() }],
            tc: None,
        }
    }

    fn script_of(p: &Project, sc: Id) -> Script {
        match p.get(sc).unwrap().entity.clone() {
            Entity::Script(s) => s,
            _ => unreachable!(),
        }
    }

    fn texts(p: &Project, sc: Id, unit: Id) -> Vec<String> {
        script_of(p, sc)
            .units
            .iter()
            .find(|u| u.id == unit)
            .unwrap()
            .blocks
            .iter()
            .map(|b| match &b.content[..] {
                [Inline::Text { text }] => text.clone(),
                [] => String::new(),
                other => format!("{other:?}"),
            })
            .collect()
    }

    #[test]
    fn insert_unit_and_move_unit_positions() {
        let (mut p, sc, u) = film_with_scenes();
        let order = |p: &Project| {
            script_of(p, sc)
                .units
                .iter()
                .map(|x| x.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(order(&p), u);
        // no início
        let first = Id::new();
        p.apply(&Command::InsertUnit {
            script: sc,
            unit: Unit {
                id: first,
                title: "0".into(),
                blocks: vec![],
            },
            after: None,
        })
        .unwrap();
        assert_eq!(order(&p)[0], first);
        // âncora que desapareceu: vai para o fim
        let last = Id::new();
        p.apply(&Command::InsertUnit {
            script: sc,
            unit: Unit {
                id: last,
                title: "fim".into(),
                blocks: vec![],
            },
            after: Some(Id::new()),
        })
        .unwrap();
        assert_eq!(*order(&p).last().unwrap(), last);
        // mover a primeira para depois da segunda original
        p.apply(&Command::MoveUnit {
            script: sc,
            unit: first,
            after: Some(u[1]),
        })
        .unwrap();
        let o = order(&p);
        assert_eq!(&o[..3], &[u[0], u[1], first]);
        // mover uma cena que já não existe não faz nada
        let before = p.get(sc).unwrap().rev;
        p.apply(&Command::MoveUnit {
            script: sc,
            unit: Id::new(),
            after: None,
        })
        .unwrap();
        assert_eq!(p.get(sc).unwrap().rev, before);
        // ids duplicados
        let dup = p.apply(&Command::InsertUnit {
            script: sc,
            unit: Unit {
                id: u[0],
                title: "x".into(),
                blocks: vec![],
            },
            after: None,
        });
        assert_eq!(dup.unwrap_err(), DomainError::Duplicate(u[0]));
    }

    #[test]
    fn insert_update_remove_block() {
        let (mut p, sc, u) = film_with_scenes();
        let a = blk("action", "A");
        let b = blk("action", "B");
        let c = blk("action", "C");
        for (blk, after) in [(&a, None), (&c, Some(a.id)), (&b, Some(a.id))] {
            p.apply(&Command::InsertBlock {
                script: sc,
                unit: u[0],
                block: blk.clone(),
                after,
            })
            .unwrap();
        }
        assert_eq!(texts(&p, sc, u[0]), ["A", "B", "C"]);
        // mesmo id noutra cena: recusado
        assert!(matches!(
            p.apply(&Command::InsertBlock {
                script: sc,
                unit: u[1],
                block: a.clone(),
                after: None
            }),
            Err(DomainError::Duplicate(_))
        ));
        // tipo que o perfil não permite
        assert!(matches!(
            p.apply(&Command::InsertBlock {
                script: sc,
                unit: u[0],
                block: blk_kind("vinheta"),
                after: None
            }),
            Err(DomainError::UnknownBlockKind(_))
        ));
        // cena que não existe
        assert!(matches!(
            p.apply(&Command::InsertBlock {
                script: sc,
                unit: Id::new(),
                block: blk("action", "x"),
                after: None
            }),
            Err(DomainError::UnitNotFound(_))
        ));
        // atualizar texto e tipo
        p.apply(&Command::UpdateBlock {
            script: sc,
            unit: u[0],
            block: b.id,
            kind: Some("dialogue".into()),
            content: Some(vec![Inline::Text { text: "B2".into() }]),
            base: None,
            tc: None,
        })
        .unwrap();
        assert_eq!(texts(&p, sc, u[0]), ["A", "B2", "C"]);
        assert_eq!(script_of(&p, sc).units[0].blocks[1].kind, "dialogue");
        // remover; remover outra vez é um no-op que não cria versão
        p.apply(&Command::RemoveBlock {
            script: sc,
            unit: u[0],
            block: b.id,
        })
        .unwrap();
        let rev = p.get(sc).unwrap().rev;
        let ch = p
            .apply(&Command::RemoveBlock {
                script: sc,
                unit: u[0],
                block: b.id,
            })
            .unwrap();
        assert!(ch.is_empty());
        assert_eq!(p.get(sc).unwrap().rev, rev);
        assert_eq!(texts(&p, sc, u[0]), ["A", "C"]);
    }

    fn blk_kind(kind: &str) -> Block {
        blk(kind, "x")
    }

    #[test]
    fn update_of_a_removed_block_is_dropped_and_block_is_found_in_its_new_scene() {
        let (mut p, sc, u) = film_with_scenes();
        let a = blk("action", "A");
        p.apply(&Command::InsertBlock {
            script: sc,
            unit: u[0],
            block: a.clone(),
            after: None,
        })
        .unwrap();
        // a outra pessoa moveu o bloco para a cena 2 (remove + insere com o mesmo id)
        p.apply(&Command::RemoveBlock {
            script: sc,
            unit: u[0],
            block: a.id,
        })
        .unwrap();
        p.apply(&Command::InsertBlock {
            script: sc,
            unit: u[1],
            block: a.clone(),
            after: None,
        })
        .unwrap();
        // a minha edição ainda aponta para a cena 1, mas o bloco encontra-se pelo ID
        p.apply(&Command::UpdateBlock {
            script: sc,
            unit: u[0],
            block: a.id,
            kind: None,
            content: Some(vec![Inline::Text { text: "A!".into() }]),
            base: None,
            tc: None,
        })
        .unwrap();
        assert_eq!(texts(&p, sc, u[1]), ["A!"]);
        // bloco apagado: a edição desaparece sem erro
        p.apply(&Command::RemoveBlock {
            script: sc,
            unit: u[1],
            block: a.id,
        })
        .unwrap();
        let ch = p
            .apply(&Command::UpdateBlock {
                script: sc,
                unit: u[1],
                block: a.id,
                kind: None,
                content: Some(vec![Inline::Text {
                    text: "fantasma".into(),
                }]),
                base: None,
                tc: None,
            })
            .unwrap();
        assert!(ch.is_empty());
    }

    #[test]
    fn concurrent_edits_to_the_same_block_are_merged() {
        let (mut p, sc, u) = film_with_scenes();
        let a = blk("action", "O cais ao amanhecer");
        p.apply(&Command::InsertBlock {
            script: sc,
            unit: u[0],
            block: a.clone(),
            after: None,
        })
        .unwrap();
        let base = a.content.clone();
        let edit = |text: &str| Command::UpdateBlock {
            script: sc,
            unit: u[0],
            block: a.id,
            kind: None,
            content: Some(vec![Inline::Text { text: text.into() }]),
            base: Some(base.clone()),
            tc: None,
        };
        // a Ana escreve no início, o Rui no fim, os dois a partir da mesma base
        p.apply(&edit("Ext. O cais ao amanhecer")).unwrap();
        p.apply(&edit("O cais ao amanhecer, vazio")).unwrap();
        assert_eq!(texts(&p, sc, u[0]), ["Ext. O cais ao amanhecer, vazio"]);
        // sem base: a última escrita ganha (comportamento antigo)
        p.apply(&Command::UpdateBlock {
            script: sc,
            unit: u[0],
            block: a.id,
            kind: None,
            content: Some(vec![Inline::Text {
                text: "limpo".into(),
            }]),
            base: None,
            tc: None,
        })
        .unwrap();
        assert_eq!(texts(&p, sc, u[0]), ["limpo"]);
    }

    #[test]
    fn block_commands_validate_refs_and_timecodes_atomically() {
        let (mut p, sc, u) = film_with_scenes();
        let a = blk("action", "A");
        p.apply(&Command::InsertBlock {
            script: sc,
            unit: u[0],
            block: a.clone(),
            after: None,
        })
        .unwrap();
        // menção a uma entidade que não existe
        let ghost = Id::new();
        let bad = p.apply(&Command::UpdateBlock {
            script: sc,
            unit: u[0],
            block: a.id,
            kind: None,
            content: Some(vec![Inline::Ref { target: ghost }]),
            base: None,
            tc: None,
        });
        assert_eq!(bad.unwrap_err(), DomainError::NotFound(ghost));
        // timecode inválido
        let bad_tc = p.apply(&Command::UpdateBlock {
            script: sc,
            unit: u[0],
            block: a.id,
            kind: None,
            content: None,
            base: None,
            tc: Some(TcPatch::Set(Timecode {
                start_ms: 5000,
                end_ms: Some(1000),
            })),
        });
        assert_eq!(bad_tc.unwrap_err(), DomainError::InvalidTimecode);
        assert_eq!(texts(&p, sc, u[0]), ["A"]);
        // timecode válido e limpar
        let set = Command::UpdateBlock {
            script: sc,
            unit: u[0],
            block: a.id,
            kind: None,
            content: None,
            base: None,
            tc: Some(TcPatch::Set(Timecode {
                start_ms: 1000,
                end_ms: Some(2500),
            })),
        };
        p.apply(&set).unwrap();
        assert_eq!(
            script_of(&p, sc).units[0].blocks[0].tc,
            Some(Timecode {
                start_ms: 1000,
                end_ms: Some(2500)
            })
        );
        p.apply(&Command::UpdateBlock {
            script: sc,
            unit: u[0],
            block: a.id,
            kind: None,
            content: None,
            base: None,
            tc: Some(TcPatch::Clear),
        })
        .unwrap();
        assert_eq!(script_of(&p, sc).units[0].blocks[0].tc, None);
        // JSON dos comandos (o que a interface envia)
        let json = serde_json::to_string(&set).unwrap();
        assert!(
            json.contains("\"cmd\":\"update_block\"") && json.contains("\"op\":\"set\""),
            "{json}"
        );
        let back: Command = serde_json::from_str(&json).unwrap();
        assert_eq!(back, set);
        let minimal: Command = serde_json::from_str(&format!(
            r#"{{"cmd":"update_block","script":"{sc}","unit":"{}","block":"{}","content":[]}}"#,
            u[0], a.id
        ))
        .unwrap();
        assert!(matches!(
            minimal,
            Command::UpdateBlock {
                kind: None,
                base: None,
                tc: None,
                ..
            }
        ));
    }
}
