//! Importação de ficheiros externos (Starc, Fountain, txt) para o projeto aberto.
//!
//! O `importers` só produz um plano neutro, sem IDs. Aqui é que os nomes se ligam a entidades:
//! "MARIA" num diálogo passa a apontar (por ID) para a personagem Maria, criando-a se não
//! existir, e o local de "EXT. CAIS - DIA" para o local Cais. Tudo vai numa só transação,
//! por isso um único Desfazer reverte a importação inteira.

use super::*;
use domain::{Block, GallerySection, Inline, Unit};
use importers::{ImportError, ImportPlan, PlanBlock, PlanEntity};
use std::collections::{HashMap, HashSet};

const MAX_IMPORT: usize = 512 * 1024 * 1024;

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    Starc,
    Fountain,
    /// Final Draft (.fdx)
    Fdx,
    Text,
}

#[derive(Deserialize)]
pub struct ImportSource {
    /// Nome do ficheiro, para escolher o formato e dar nome ao guião.
    pub name: String,
    pub data_b64: String,
    #[serde(default)]
    pub format: Option<Format>,
}

#[derive(Deserialize)]
pub struct ImportOptions {
    /// Posições (na pré-visualização) dos guiões a importar. Ausente = todos; lista vazia = nenhum
    /// (só fichas e notas).
    #[serde(default)]
    pub scripts: Option<Vec<usize>>,
    /// Tipo de guião para Fountain e txt (o Starc traz o seu).
    #[serde(default)]
    pub kind: Option<ScriptKind>,
    #[serde(default = "yes")]
    pub characters: bool,
    #[serde(default = "yes")]
    pub locations: bool,
    #[serde(default = "yes")]
    pub notes: bool,
}

fn yes() -> bool {
    true
}

impl Default for ImportOptions {
    fn default() -> Self {
        ImportOptions {
            scripts: None,
            kind: None,
            characters: true,
            locations: true,
            notes: true,
        }
    }
}

fn detect(name: &str, bytes: &[u8]) -> Format {
    let lower = name.to_lowercase();
    if lower.ends_with(".starc") || bytes.starts_with(b"SQLite format 3\0") {
        Format::Starc
    } else if lower.ends_with(".fountain") || lower.ends_with(".spmd") {
        Format::Fountain
    } else if lower.ends_with(".fdx")
        || bytes[..bytes.len().min(2048)]
            .windows(11)
            .any(|w| w == b"<FinalDraft")
    {
        Format::Fdx
    } else {
        Format::Text
    }
}

fn stem(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    match base.rsplit_once('.') {
        Some((s, _)) if !s.is_empty() => s.to_string(),
        _ => base.to_string(),
    }
}

fn parse(src: &ImportSource, kind: Option<ScriptKind>) -> Result<(Format, ImportPlan), String> {
    use base64::Engine as _;
    if src.data_b64.len() > MAX_IMPORT * 4 / 3 + 16 {
        return Err("ficheiro demasiado grande (máximo 512 MB)".into());
    }
    let bytes = STANDARD
        .decode(src.data_b64.trim())
        .map_err(|e| format!("base64 inválido: {e}"))?;
    let format = src.format.unwrap_or_else(|| detect(&src.name, &bytes));
    let name = {
        let s = stem(&src.name);
        if s.trim().is_empty() {
            "Guião importado".to_string()
        } else {
            s
        }
    };
    let err = |e: ImportError| e.to_string();
    let plan = match format {
        Format::Starc => importers::starc::parse(&bytes).map_err(err)?,
        Format::Fdx => {
            let kind = match kind {
                Some(k @ (ScriptKind::Film | ScriptKind::Series | ScriptKind::Stage)) => k,
                _ => ScriptKind::Film,
            };
            let script = importers::fdx_in::parse(&bytes, kind, &name)
                .map_err(err)?
                .script;
            ImportPlan {
                scripts: vec![script],
                ..Default::default()
            }
        }
        Format::Fountain | Format::Text => {
            let kind = kind.unwrap_or(ScriptKind::Film);
            let script = if format == Format::Fountain {
                let text = importers::text::decode(&bytes).map_err(err)?;
                importers::fountain_in::parse(
                    &text,
                    if matches!(kind, ScriptKind::Film | ScriptKind::Series) {
                        kind
                    } else {
                        ScriptKind::Film
                    },
                    &name,
                )
                .script
            } else {
                importers::text::parse(&bytes, kind, &name).map_err(err)?
            };
            ImportPlan {
                scripts: vec![script],
                ..Default::default()
            }
        }
    };
    Ok((format, plan))
}

/// Chave de comparação de nomes: sem diferenças de maiúsculas nem de espaços.
fn key(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

const PARTICLES: [&str; 11] = [
    "de", "da", "do", "das", "dos", "e", "di", "du", "van", "von", "la",
];

/// "MARIA DA SILVA" -> "Maria da Silva". Texto que já tem minúsculas fica como está.
fn display_name(s: &str) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s != s.to_uppercase() {
        return s;
    }
    s.split(' ')
        .enumerate()
        .map(|(i, w)| {
            let lw = w.to_lowercase();
            if i > 0 && PARTICLES.contains(&lw.as_str()) {
                return lw;
            }
            let mut c = lw.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// "MARIA (V.O.)" -> ("MARIA", " (V.O.)")
fn split_cue(s: &str) -> (String, String) {
    let s = s.trim();
    match s.find('(') {
        Some(i) if i > 0 => (
            s[..i].trim().trim_end_matches(':').trim().to_string(),
            format!(" {}", s[i..].trim()),
        ),
        _ => (s.trim_end_matches(':').trim().to_string(), String::new()),
    }
}

/// "EXT. CAIS - DIA" -> ("EXT. ", "CAIS", " - DIA")
fn split_heading(s: &str) -> Option<(String, String, String)> {
    let s = s.trim();
    let up = s.to_uppercase();
    let mut prefix_len = None;
    for p in [
        "INT./EXT.",
        "EXT./INT.",
        "INT/EXT",
        "EXT/INT",
        "I/E",
        "INT.",
        "EXT.",
        "EST.",
        "INT ",
        "EXT ",
        "EST ",
    ] {
        if up.starts_with(p) {
            prefix_len = Some(p.len());
            break;
        }
    }
    if prefix_len.is_none() {
        // outras línguas: "INNEN.", "ИНТ." — uma palavra curta terminada em ponto
        let first = s.split_whitespace().next()?;
        if first.ends_with('.') && first.chars().count() <= 8 && s.len() > first.len() {
            prefix_len = Some(first.len());
        }
    }
    let plen = prefix_len?;
    let rest = &s[plen..];
    let rest_trim = rest.trim_start();
    let prefix = format!("{}{}", &s[..plen], &rest[..rest.len() - rest_trim.len()]);
    let seps = [" - ", " – ", " — "];
    let cut = seps.iter().filter_map(|sep| rest_trim.rfind(sep)).max();
    let (loc, suffix) = match cut {
        Some(i) => (&rest_trim[..i], &rest_trim[i..]),
        None => (rest_trim, ""),
    };
    let loc = loc.trim();
    if loc.is_empty() {
        return None;
    }
    Some((prefix, loc.to_string(), suffix.to_string()))
}

fn text(t: impl Into<String>) -> Inline {
    Inline::Text { text: t.into() }
}

#[derive(Serialize)]
struct ScriptPreview {
    index: usize,
    name: String,
    kind: ScriptKind,
    units: usize,
    blocks: usize,
    words: usize,
}

struct Builder<'a> {
    cmds: Vec<Command>,
    chars: HashMap<String, Id>,
    locs: HashMap<String, Id>,
    created_chars: usize,
    created_locs: usize,
    media_by_hash: HashMap<String, Id>,
    gallery_done: HashSet<(Id, Id)>,
    /// Imagens que as fichas já existentes têm na galeria (repetir daria `AlreadyInGallery`).
    owned: HashSet<(Id, Id)>,
    images: usize,
    reused_chars: usize,
    reused_locs: usize,
    store: &'a dyn Fn(&[u8]) -> Result<String, String>,
}

impl Builder<'_> {
    fn character(&mut self, name: &str) -> Id {
        let k = key(name);
        if let Some(id) = self.chars.get(&k) {
            return *id;
        }
        let id = Id::new();
        self.cmds.push(Command::CreateCharacter {
            id,
            name: display_name(name),
        });
        self.chars.insert(k, id);
        self.created_chars += 1;
        id
    }

    fn location(&mut self, name: &str) -> Id {
        let k = key(name);
        if let Some(id) = self.locs.get(&k) {
            return *id;
        }
        let id = Id::new();
        self.cmds.push(Command::CreateLocation {
            id,
            name: display_name(name),
        });
        self.locs.insert(k, id);
        self.created_locs += 1;
        id
    }

    fn images(
        &mut self,
        owner: Id,
        e: &PlanEntity,
        existing_media: &HashMap<String, Id>,
    ) -> Result<(), String> {
        for img in &e.images {
            let hash = (self.store)(&img.bytes)?;
            let media = if let Some(id) = self
                .media_by_hash
                .get(&hash)
                .or_else(|| existing_media.get(&hash))
            {
                *id
            } else {
                let id = Id::new();
                self.cmds.push(Command::AddMedia {
                    id,
                    hash: hash.clone(),
                    name: img.name.clone(),
                    mime: img.mime.clone(),
                });
                self.media_by_hash.insert(hash, id);
                id
            };
            if !self.owned.contains(&(owner, media)) && self.gallery_done.insert((owner, media)) {
                self.cmds.push(Command::AddToGallery {
                    owner,
                    media,
                    section: GallerySection::References,
                });
                self.images += 1;
            }
        }
        Ok(())
    }

    fn block(&mut self, kind: ScriptKind, b: &PlanBlock) -> Option<Block> {
        let t = b.text.trim();
        if t.is_empty() {
            return None;
        }
        let content = match b.kind.as_str() {
            "character" => {
                let (name, ext) = split_cue(t);
                if name.is_empty() {
                    vec![text(t)]
                } else {
                    let id = self.character(&name);
                    let mut v = vec![Inline::Ref { target: id }];
                    if !ext.is_empty() {
                        v.push(text(ext));
                    }
                    v
                }
            }
            "heading" if matches!(kind, ScriptKind::Film | ScriptKind::Series) => {
                match split_heading(t) {
                    Some((prefix, loc, suffix)) => {
                        let id = self.location(&loc);
                        let mut v = Vec::new();
                        if !prefix.is_empty() {
                            v.push(text(prefix));
                        }
                        v.push(Inline::Ref { target: id });
                        if !suffix.is_empty() {
                            v.push(text(suffix));
                        }
                        v
                    }
                    None => vec![text(t)],
                }
            }
            _ => vec![text(t)],
        };
        Some(Block {
            id: Id::new(),
            kind: b.kind.clone(),
            content,
            tc: None,
        })
    }
}

impl<R: ProjectRepository> Session<R> {
    pub(crate) fn import_preview(&mut self, src: ImportSource) -> Result<Option<Value>, String> {
        let (format, plan) = parse(&src, None)?;
        let scripts: Vec<ScriptPreview> = plan
            .scripts
            .iter()
            .enumerate()
            .map(|(index, s)| ScriptPreview {
                index,
                name: s.name.clone(),
                kind: s.kind,
                units: s.units.len(),
                blocks: s.block_count(),
                words: s.word_count(),
            })
            .collect();
        Ok(Some(json!({
            "format": format,
            "scripts": scripts,
            "characters": plan.characters.len(),
            "locations": plan.locations.len(),
            "notes": plan.notes.len(),
            "images": plan.characters.iter().chain(plan.locations.iter()).map(|e| e.images.len()).sum::<usize>(),
            "warnings": plan.warnings,
        })))
    }

    pub(crate) fn import_apply(
        &mut self,
        src: ImportSource,
        opts: ImportOptions,
    ) -> Result<Option<Value>, String> {
        let (_, plan) = parse(&src, opts.kind)?;
        let selected: HashSet<usize> = match &opts.scripts {
            None => (0..plan.scripts.len()).collect(),
            Some(v) => v.iter().copied().collect(),
        };

        // O que já existe no projeto (vivo) é reutilizado por nome.
        let p = self.store.project();
        let mut chars = HashMap::new();
        let mut locs = HashMap::new();
        let mut media = HashMap::new();
        let mut owned: HashSet<(Id, Id)> = HashSet::new();
        for (id, e) in p.entries() {
            if e.deleted {
                continue;
            }
            match &e.entity {
                Entity::Character(c) => {
                    chars.entry(key(&c.name)).or_insert(*id);
                    owned.extend(c.gallery.iter().map(|g| (*id, g.media)));
                }
                Entity::Location(l) => {
                    locs.entry(key(&l.name)).or_insert(*id);
                    owned.extend(l.gallery.iter().map(|g| (*id, g.media)));
                }
                Entity::Media(m) => {
                    media.entry(m.hash.clone()).or_insert(*id);
                }
                _ => {}
            }
        }
        let existing_chars: HashSet<Id> = chars.values().copied().collect();
        let existing_locs: HashSet<Id> = locs.values().copied().collect();

        let put = |b: &[u8]| self.store.put_asset(b).map_err(|e| e.to_string());
        let mut b = Builder {
            cmds: Vec::new(),
            chars,
            locs,
            created_chars: 0,
            created_locs: 0,
            media_by_hash: HashMap::new(),
            gallery_done: HashSet::new(),
            owned,
            images: 0,
            reused_chars: 0,
            reused_locs: 0,
            store: &put,
        };

        // Fichas do Starc primeiro, para o guião apontar para elas.
        if opts.characters {
            for e in &plan.characters {
                let id = b.character(&e.name);
                if existing_chars.contains(&id) {
                    b.reused_chars += 1;
                } else if !e.description.is_empty() {
                    b.cmds.push(Command::UpdateCharacter {
                        id,
                        description: Some(e.description.clone()),
                        arc: None,
                    });
                }
                b.images(id, e, &media)?;
            }
        }
        if opts.locations {
            for e in &plan.locations {
                let id = b.location(&e.name);
                if existing_locs.contains(&id) {
                    b.reused_locs += 1;
                } else if !e.description.is_empty() {
                    b.cmds.push(Command::UpdateLocation {
                        id,
                        description: Some(e.description.clone()),
                    });
                }
                b.images(id, e, &media)?;
            }
        }
        let mut notes = 0;
        if opts.notes {
            for n in &plan.notes {
                let id = Id::new();
                b.cmds.push(Command::CreateNote {
                    id,
                    title: n.title.clone(),
                });
                if !n.body.is_empty() {
                    b.cmds.push(Command::UpdateNote {
                        id,
                        body: Some(n.body.clone()),
                    });
                }
                notes += 1;
            }
        }

        let mut scripts = 0;
        let mut script_ids: Vec<Id> = Vec::new();
        for (i, s) in plan.scripts.iter().enumerate() {
            if !selected.contains(&i) {
                continue;
            }
            let mut units = Vec::new();
            for u in &s.units {
                let blocks: Vec<Block> = u
                    .blocks
                    .iter()
                    .filter_map(|pb| b.block(s.kind, pb))
                    .collect();
                units.push(Unit {
                    id: Id::new(),
                    title: u.title.clone(),
                    blocks,
                });
            }
            let id = Id::new();
            b.cmds.push(Command::CreateScript {
                id,
                name: s.name.clone(),
                kind: s.kind,
            });
            b.cmds.push(Command::SetUnits { script: id, units });
            script_ids.push(id);
            scripts += 1;
        }
        if b.cmds.is_empty() {
            return Err("não há nada para importar".into());
        }

        let summary = json!({
            "scripts": scripts,
            "script_ids": script_ids,
            "characters": b.created_chars,
            "locations": b.created_locs,
            "notes": notes,
            "images": b.images,
            "reused": b.reused_chars + b.reused_locs,
            "warnings": plan.warnings,
        });
        let cmds = b.cmds;
        self.store.transaction(cmds).map_err(|e| e.to_string())?;
        Ok(Some(summary))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_headings() {
        assert_eq!(display_name("MARIA DA SILVA"), "Maria da Silva");
        assert_eq!(display_name("mcCoy"), "mcCoy");
        assert_eq!(
            split_cue("MARIA (V.O.)"),
            ("MARIA".into(), " (V.O.)".into())
        );
        assert_eq!(split_cue("ZÉ:"), ("ZÉ".into(), "".into()));
        assert_eq!(
            split_heading("EXT. CAIS - DIA"),
            Some(("EXT. ".into(), "CAIS".into(), " - DIA".into()))
        );
        assert_eq!(
            split_heading("INT./EXT. CASA DA PRAIA – NOITE"),
            Some((
                "INT./EXT. ".into(),
                "CASA DA PRAIA".into(),
                " – NOITE".into()
            ))
        );
        assert_eq!(
            split_heading("INT. TASCA"),
            Some(("INT. ".into(), "TASCA".into(), "".into()))
        );
        assert_eq!(split_heading("MONTAGEM"), None);
        assert_eq!(stem("C:\\x\\Maré.final.fountain"), "Maré.final");
    }

    use domain::Command;
    use store::{MemRepo, Store};

    fn session() -> Session<MemRepo> {
        Session::new(Store::create(MemRepo::default(), "teste").unwrap())
    }

    fn b64(bytes: &[u8]) -> String {
        STANDARD.encode(bytes)
    }

    fn src(name: &str, bytes: &[u8]) -> ImportSource {
        ImportSource {
            name: name.into(),
            data_b64: b64(bytes),
            format: None,
        }
    }

    fn entries(s: &Session<MemRepo>) -> Vec<(Id, Entity)> {
        s.store
            .project()
            .entries()
            .filter(|(_, e)| !e.deleted)
            .map(|(i, e)| (*i, e.entity.clone()))
            .collect()
    }

    const FOUNTAIN: &str = "Title: Maré\n\nEXT. CAIS - DIA\n\nO vento.\n\nANA\nChegámos tarde.\n\nRUI (V.O.)\nNunca é tarde.\n\nINT. TASCA - NOITE\n\nANA\nOlá.\n\nEXT. CAIS - AMANHECER\n\nSilêncio.\n";

    #[test]
    fn fountain_import_links_names_to_entities_in_one_undo_step() {
        let mut s = session();
        let pre = s
            .import_preview(src("mare.fountain", FOUNTAIN.as_bytes()))
            .unwrap()
            .unwrap();
        assert_eq!(pre["scripts"][0]["name"], "Maré");
        assert_eq!(pre["scripts"][0]["units"], 3);

        let r = s
            .import_apply(
                src("mare.fountain", FOUNTAIN.as_bytes()),
                ImportOptions::default(),
            )
            .unwrap()
            .unwrap();
        assert_eq!(r["scripts"], 1);
        assert_eq!(r["characters"], 2, "Ana e Rui, sem duplicar a Ana");
        assert_eq!(r["locations"], 2, "Cais e Tasca, sem duplicar o Cais");

        let all = entries(&s);
        let ana = all
            .iter()
            .find_map(|(i, e)| matches!(e, Entity::Character(c) if c.name == "Ana").then_some(*i))
            .expect("Ana existe");
        let cais = all
            .iter()
            .find_map(|(i, e)| matches!(e, Entity::Location(l) if l.name == "Cais").then_some(*i))
            .expect("Cais existe");
        let Some(Entity::Script(sc)) = all
            .iter()
            .find_map(|(_, e)| matches!(e, Entity::Script(_)).then(|| e.clone()))
        else {
            panic!()
        };
        assert_eq!(sc.units.len(), 3);
        // o cabeçalho aponta para o local e conserva o texto à volta
        let h = &sc.units[0].blocks[0];
        assert_eq!(
            h.content,
            vec![text("EXT. "), Inline::Ref { target: cais }, text(" - DIA")]
        );
        assert_eq!(
            sc.units[2].blocks[0].content[1],
            Inline::Ref { target: cais }
        );
        // a personagem aponta por ID e a extensão fica em texto
        assert_eq!(
            sc.units[0].blocks[2].content,
            vec![Inline::Ref { target: ana }]
        );
        assert!(
            matches!(&sc.units[0].blocks[4].content[..], [Inline::Ref { .. }, Inline::Text { text }] if text == " (V.O.)")
        );
        assert_eq!(
            sc.units[1].blocks[1].content[0],
            Inline::Ref { target: ana }
        );

        // renomear a ficha muda o nome em todo o lado: o texto só guarda o ID
        s.store
            .dispatch(Command::Rename {
                id: ana,
                name: "Ana Maria".into(),
            })
            .unwrap();
        assert_eq!(s.name_of(ana).as_deref(), Some("Ana Maria"));

        // um único Desfazer reverte também a importação... depois do Rename
        s.store.undo().unwrap();
        s.store.undo().unwrap();
        assert!(
            entries(&s).is_empty(),
            "importar é um passo só no histórico"
        );
        s.store.redo().unwrap();
        assert_eq!(entries(&s).len(), 5);
    }

    #[test]
    fn second_import_reuses_existing_characters_and_locations() {
        let mut s = session();
        s.import_apply(
            src("a.fountain", FOUNTAIN.as_bytes()),
            ImportOptions::default(),
        )
        .unwrap();
        let r = s
            .import_apply(
                src(
                    "b.fountain",
                    "EXT. CAIS - DIA\n\nANA\nOutra vez.\n".as_bytes(),
                ),
                ImportOptions::default(),
            )
            .unwrap()
            .unwrap();
        assert_eq!(r["characters"], 0);
        assert_eq!(r["locations"], 0);
        let n = entries(&s)
            .iter()
            .filter(|(_, e)| matches!(e, Entity::Character(_)))
            .count();
        assert_eq!(n, 2);
    }

    #[test]
    fn plain_text_uses_the_chosen_kind_and_rejects_empty() {
        let mut s = session();
        let r = s
            .import_apply(
                src("ideias.txt", "Um.\n\nDois.\n".as_bytes()),
                ImportOptions {
                    kind: Some(ScriptKind::Comic),
                    ..Default::default()
                },
            )
            .unwrap()
            .unwrap();
        assert_eq!(r["scripts"], 1);
        let Some(Entity::Script(sc)) = entries(&s)
            .into_iter()
            .map(|(_, e)| e)
            .find(|e| matches!(e, Entity::Script(_)))
        else {
            panic!()
        };
        assert_eq!(sc.kind, ScriptKind::Comic);
        assert_eq!(sc.units[0].blocks[0].kind, "panel");
        assert!(s
            .import_apply(src("vazio.txt", b""), ImportOptions::default())
            .is_err());
        assert!(s
            .import_apply(
                src("x.starc", b"isto nao e starc"),
                ImportOptions {
                    ..Default::default()
                }
            )
            .is_err());
    }

    #[test]
    fn starc_import_creates_scripts_entities_notes_and_gallery_without_duplicating_images() {
        let mut s = session();
        let bytes = importers::fixture::synthetic_starc();
        let pre = s
            .import_preview(src("projeto.starc", &bytes))
            .unwrap()
            .unwrap();
        assert_eq!(pre["format"], "starc");
        assert_eq!(pre["scripts"].as_array().unwrap().len(), 2);
        assert_eq!(pre["images"], 1);

        let r = s
            .import_apply(src("projeto.starc", &bytes), ImportOptions::default())
            .unwrap()
            .unwrap();
        assert_eq!(r["scripts"], 2);
        assert_eq!(r["notes"], 1);
        assert_eq!(r["images"], 1);
        // Maria vem da ficha do Starc (com descrição e foto); o Zé só existia no guião
        let all = entries(&s);
        let maria = all
            .iter()
            .find(|(_, e)| matches!(e, Entity::Character(c) if c.name == "Maria"))
            .unwrap();
        let Entity::Character(c) = &maria.1 else {
            unreachable!()
        };
        assert!(c.description.starts_with("Capitã do cais."));
        assert_eq!(c.gallery.len(), 1);
        assert!(all
            .iter()
            .any(|(_, e)| matches!(e, Entity::Character(c) if c.name == "Zé")));
        assert_eq!(
            all.iter()
                .filter(|(_, e)| matches!(e, Entity::Character(c) if c.name == "Maria"))
                .count(),
            1
        );
        let backs = s.store.project().backlinks(maria.0);
        assert_eq!(
            backs.len(),
            2,
            "a Maria aparece no filme e na BD: {backs:?}"
        );
        let photo = c.gallery[0].media;
        assert_eq!(
            s.store.project().backlinks(photo).len(),
            1,
            "e a foto está na galeria dela"
        );

        // importar de novo não cria nem uma ficha nem uma imagem a mais
        let r2 = s
            .import_apply(
                src("projeto.starc", &bytes),
                ImportOptions {
                    scripts: None,
                    ..Default::default()
                },
            )
            .unwrap()
            .unwrap();
        assert_eq!(r2["characters"], 0);
        assert_eq!(
            r2["images"], 0,
            "a Maria já tem a imagem: não se repete na galeria"
        );
        let media = entries(&s)
            .iter()
            .filter(|(_, e)| matches!(e, Entity::Media(_)))
            .count();
        assert_eq!(media, 1, "e o ficheiro também não se duplica");
    }

    #[test]
    fn fountain_round_trip_keeps_structure_and_names() {
        let mut s = session();
        s.import_apply(
            src("mare.fountain", FOUNTAIN.as_bytes()),
            ImportOptions::default(),
        )
        .unwrap();
        let script = entries(&s)
            .into_iter()
            .find_map(|(i, e)| matches!(e, Entity::Script(_)).then_some(i))
            .unwrap();
        let exported = fountain::export(s.store.project(), script).unwrap();

        let mut t = session();
        t.import_apply(
            src("volta.fountain", exported.as_bytes()),
            ImportOptions::default(),
        )
        .unwrap();
        let flat = |sess: &Session<MemRepo>| -> Vec<(String, String)> {
            let (_, Entity::Script(sc)) = entries(sess)
                .into_iter()
                .find(|(_, e)| matches!(e, Entity::Script(_)))
                .unwrap()
            else {
                panic!()
            };
            sc.units
                .iter()
                .flat_map(|u| u.blocks.iter())
                .map(|b| {
                    let txt: String = b
                        .content
                        .iter()
                        .map(|c| match c {
                            Inline::Text { text } => text.clone(),
                            Inline::Ref { target } => sess.name_of(*target).unwrap(),
                        })
                        .collect();
                    (b.kind.clone(), txt)
                })
                .collect()
        };
        let a = flat(&s);
        let b = flat(&t);
        // o exportador escreve as personagens em maiúsculas e o importador volta a ligá-las à mesma ficha por nome
        let norm = |v: Vec<(String, String)>| {
            v.into_iter()
                .map(|(k, t)| (k, t.to_uppercase()))
                .collect::<Vec<_>>()
        };
        assert_eq!(norm(a), norm(b));
        assert_eq!(
            entries(&t)
                .iter()
                .filter(|(_, e)| matches!(e, Entity::Character(_)))
                .count(),
            2
        );
    }

    #[test]
    fn pdf_export_goes_through_the_api() {
        let mut s = session();
        s.import_apply(
            src("mare.fountain", FOUNTAIN.as_bytes()),
            ImportOptions::default(),
        )
        .unwrap();
        let script = entries(&s)
            .into_iter()
            .find_map(|(i, e)| matches!(e, Entity::Script(_)).then_some(i))
            .unwrap();
        let r = s.handle(Request::ExportPdf { script });
        assert_eq!(r["ok"], true, "{r}");
        let bytes = STANDARD
            .decode(r["data"]["data_b64"].as_str().unwrap())
            .unwrap();
        assert!(bytes.starts_with(b"%PDF-1.4"));
        let bad = s.handle(Request::ExportPdf { script: Id::new() });
        assert_eq!(bad["ok"], false);
        // contagem de páginas pela API: coincide com as páginas de texto do PDF
        let pdf = String::from_utf8_lossy(&bytes).into_owned();
        let pages = s.handle(Request::PageCount { script });
        assert_eq!(pages["ok"], true, "{pages}");
        assert_eq!(
            pages["data"]["pages"].as_u64().unwrap() as usize + 1,
            pdf.matches("/Type /Page ").count()
        );
        assert_eq!(
            s.handle(Request::PageCount { script: Id::new() })["ok"],
            false
        );
    }

    #[test]
    fn only_entities_when_no_script_is_selected() {
        let mut s = session();
        let bytes = importers::fixture::synthetic_starc();
        let r = s
            .import_apply(
                src("p.starc", &bytes),
                ImportOptions {
                    scripts: Some(vec![]),
                    ..Default::default()
                },
            )
            .unwrap()
            .unwrap();
        assert_eq!(r["scripts"], 0);
        assert_eq!(r["characters"], 1);
        assert!(!entries(&s)
            .iter()
            .any(|(_, e)| matches!(e, Entity::Script(_))));
        let r = s
            .import_apply(
                src("p.starc", &bytes),
                ImportOptions {
                    scripts: Some(vec![1]),
                    characters: false,
                    locations: false,
                    notes: false,
                    ..Default::default()
                },
            )
            .unwrap()
            .unwrap();
        assert_eq!(r["scripts"], 1, "só a BD");
        let Some(Entity::Script(sc)) = entries(&s)
            .into_iter()
            .map(|(_, e)| e)
            .find(|e| matches!(e, Entity::Script(_)))
        else {
            panic!()
        };
        assert_eq!(sc.name, "Tiras");
    }

    const FDX: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="no" ?>
<FinalDraft DocumentType="Script" Template="No" Version="5"><Content>
<Paragraph Type="Scene Heading"><SceneProperties Length="1/8" Page="1"/><Text>EXT. CAIS - DIA</Text></Paragraph>
<Paragraph Type="Action"><Text>O vento.</Text></Paragraph>
<Paragraph Type="Character"><Text>ANA</Text></Paragraph>
<Paragraph Type="Dialogue"><Text>Chegámos tarde.</Text></Paragraph>
<Paragraph Type="Character"><Text>RUI</Text></Paragraph>
<Paragraph Type="Parenthetical"><Text>(baixo)</Text></Paragraph>
<Paragraph Type="Dialogue"><Text>Nunca é tarde.</Text></Paragraph>
<Paragraph Type="Scene Heading"><Text>INT. TASCA - NOITE</Text></Paragraph>
<Paragraph Type="Character"><Text>ANA</Text></Paragraph>
<Paragraph Type="Dialogue"><Text>Olá.</Text></Paragraph>
</Content><TitlePage><Content><Paragraph><Text>Maré</Text></Paragraph></Content></TitlePage></FinalDraft>"#;

    #[test]
    fn fdx_is_detected_imported_linked_and_exported_back() {
        // por extensão e, sem extensão, pelo conteúdo
        assert_eq!(detect("x.fdx", b"qualquer"), Format::Fdx);
        assert_eq!(detect("guiao", FDX.as_bytes()), Format::Fdx);
        assert_eq!(
            detect(
                "guiao.txt",
                b"INT. CASA
"
            ),
            Format::Text
        );

        let mut s = session();
        let pre = s
            .import_preview(src("mare.fdx", FDX.as_bytes()))
            .unwrap()
            .unwrap();
        assert_eq!(pre["format"], "fdx");
        assert_eq!(pre["scripts"][0]["name"], "Maré");
        assert_eq!(pre["scripts"][0]["units"], 2);
        let r = s
            .import_apply(src("mare.fdx", FDX.as_bytes()), ImportOptions::default())
            .unwrap()
            .unwrap();
        assert_eq!(r["characters"], 2, "Ana e Rui, sem duplicar a Ana");
        assert_eq!(r["locations"], 2, "Cais e Tasca");

        // exportar e voltar a importar dá a mesma estrutura
        let script = entries(&s)
            .into_iter()
            .find_map(|(i, e)| matches!(e, Entity::Script(_)).then_some(i))
            .unwrap();
        let xml = fdx::export(s.store.project(), script).unwrap();
        let mut t = session();
        t.import_apply(src("volta.fdx", xml.as_bytes()), ImportOptions::default())
            .unwrap();
        let kinds = |sess: &Session<MemRepo>| -> Vec<String> {
            let (_, Entity::Script(sc)) = entries(sess)
                .into_iter()
                .find(|(_, e)| matches!(e, Entity::Script(_)))
                .unwrap()
            else {
                panic!()
            };
            sc.units
                .iter()
                .flat_map(|u| u.blocks.iter().map(|b| b.kind.clone()))
                .collect()
        };
        assert_eq!(kinds(&s), kinds(&t));
        assert_eq!(
            entries(&t)
                .iter()
                .filter(|(_, e)| matches!(e, Entity::Character(_)))
                .count(),
            2
        );
    }

    #[test]
    fn a_broken_fdx_fails_cleanly_and_stage_kind_is_kept() {
        let mut s = session();
        let e = s
            .import_preview(src("x.fdx", b"<FinalDraft><Content><Paragraph"))
            .unwrap_err();
        assert!(e.contains("Final Draft"), "{e}");
        assert!(s.import_preview(src("x.fdx", b"isto nao e xml")).is_err());
        // só aceita filme, série e teatro; BD cai para filme
        let r = s
            .import_apply(
                src("peca.fdx", FDX.as_bytes()),
                ImportOptions {
                    kind: Some(ScriptKind::Stage),
                    ..ImportOptions::default()
                },
            )
            .unwrap()
            .unwrap();
        assert_eq!(r["scripts"], 1);
        let kind = entries(&s)
            .into_iter()
            .find_map(|(_, e)| match e {
                Entity::Script(sc) => Some(sc.kind),
                _ => None,
            })
            .unwrap();
        assert_eq!(kind, ScriptKind::Stage);
    }
}
