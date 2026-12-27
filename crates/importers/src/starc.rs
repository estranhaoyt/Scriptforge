//! Importador de projetos Starc (`.starc`).
//!
//! Formato (lido do código do Starc 0.8.x): um ficheiro SQLite com a tabela
//! `documents(uuid, type, content)`. O documento de tipo 1 é a árvore do projeto (XML com
//! `<item uuid type name>` aninhados). Os textos de guião são XML com parágrafos
//! (`<scene_heading><v><![CDATA[...]]></v></scene_heading>`), as personagens e os locais são
//! XML com `<name>`, descrições e `<photos>`, e as imagens são documentos de tipo 101 com os
//! bytes do ficheiro.

use crate::plan::*;
use domain::ScriptKind;
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use rusqlite::{Connection, OpenFlags};
use std::collections::HashMap;
use std::io::Write;

const T_STRUCTURE: i64 = 1;

struct Item {
    uuid: String,
    mime: String,
    name: String,
    parent: Option<usize>,
}

pub fn parse(bytes: &[u8]) -> Result<ImportPlan, ImportError> {
    if bytes.is_empty() {
        return Err(ImportError::Empty);
    }
    if !bytes.starts_with(b"SQLite format 3\0") {
        return Err(ImportError::NotStarc(
            "o ficheiro não é uma base de dados SQLite".into(),
        ));
    }
    // O SQLite precisa de um caminho. O ficheiro temporário é escrito e FECHADO antes de o SQLite o
    // abrir (`into_temp_path`): no Windows um ficheiro ainda aberto pelo Rust pode ficar bloqueado.
    // Apaga-se sozinho quando `path` sai de âmbito.
    let mut tmp = tempfile::NamedTempFile::new().map_err(|e| ImportError::Io(e.to_string()))?;
    tmp.write_all(bytes)
        .map_err(|e| ImportError::Io(e.to_string()))?;
    tmp.flush().map_err(|e| ImportError::Io(e.to_string()))?;
    let path = tmp.into_temp_path();
    let conn = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| ImportError::NotStarc(e.to_string()))?;
    let plan = read(&conn);
    drop(conn);
    drop(path);
    plan
}

fn norm(u: &str) -> String {
    u.trim()
        .trim_matches(|c| c == '{' || c == '}')
        .to_lowercase()
}

fn read(conn: &Connection) -> Result<ImportPlan, ImportError> {
    let nsq = |e: rusqlite::Error| ImportError::NotStarc(e.to_string());
    let mut docs: HashMap<String, (String, i64)> = HashMap::new();
    {
        let mut st = conn
            .prepare("SELECT uuid, type FROM documents")
            .map_err(nsq)?;
        let rows = st
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
            .map_err(nsq)?;
        for r in rows {
            let (raw, ty) = r.map_err(nsq)?;
            docs.insert(norm(&raw), (raw, ty));
        }
    }
    let content = |uuid: &str| -> Option<Vec<u8>> {
        let (raw, _) = docs.get(&norm(uuid))?;
        conn.query_row(
            "SELECT content FROM documents WHERE uuid = ?1",
            [raw],
            |r| r.get::<_, Option<Vec<u8>>>(0),
        )
        .ok()
        .flatten()
    };

    let structure_raw = docs
        .values()
        .find(|(_, t)| *t == T_STRUCTURE)
        .map(|(raw, _)| raw.clone())
        .ok_or_else(|| ImportError::NotStarc("não tem a estrutura do projeto".into()))?;
    let structure_xml = content(&structure_raw)
        .ok_or_else(|| ImportError::NotStarc("a estrutura do projeto está vazia".into()))?;
    let items = parse_structure(&structure_xml);

    let mut plan = ImportPlan::default();
    let mut skipped: HashMap<&'static str, usize> = HashMap::new();

    for (idx, it) in items.iter().enumerate() {
        let m = it.mime.as_str();
        let kind = match m {
            "application/x-starc/document/screenplay/text" => Some(ScriptKind::Film),
            "application/x-starc/document/screenplay-series/text" => Some(ScriptKind::Series),
            "application/x-starc/document/comicbook/text" => Some(ScriptKind::Comic),
            "application/x-starc/document/audioplay/text" => Some(ScriptKind::Radio),
            "application/x-starc/document/stageplay/text" => Some(ScriptKind::Stage),
            _ => None,
        };
        if let Some(kind) = kind {
            let Some(xml) = content(&it.uuid) else {
                continue;
            };
            let paras = paragraphs(&xml);
            let name = script_name(&items, idx);
            plan.scripts.push(build_script(name, kind, &paras));
            continue;
        }
        match m {
            "application/x-starc/document/character" => {
                if let Some(xml) = content(&it.uuid) {
                    plan.characters.push(read_entity(&xml, &it.name, &content));
                }
            }
            "application/x-starc/document/location" => {
                if let Some(xml) = content(&it.uuid) {
                    plan.locations.push(read_entity(&xml, &it.name, &content));
                }
            }
            "application/x-starc/document/text" => {
                if let Some(xml) = content(&it.uuid) {
                    let body = note_body(&paragraphs(&xml));
                    plan.notes.push(PlanNote {
                        title: if it.name.trim().is_empty() {
                            "Nota".into()
                        } else {
                            it.name.clone()
                        },
                        body,
                    });
                }
            }
            "application/x-starc/document/novel/text"
            | "application/x-starc/document/novel/outline" => {
                *skipped.entry("romances").or_default() += 1
            }
            "application/x-starc/document/mind-map" => {
                *skipped.entry("mapas mentais").or_default() += 1
            }
            "application/x-starc/document/images-gallery" => {
                *skipped.entry("galerias de imagens").or_default() += 1
            }
            "application/x-starc/document/presentation" => {
                *skipped.entry("apresentações").or_default() += 1
            }
            "application/x-starc/document/world" => *skipped.entry("mundos").or_default() += 1,
            _ => {}
        }
    }
    let mut sk: Vec<_> = skipped.into_iter().collect();
    sk.sort();
    for (what, n) in sk {
        plan.warnings.push(format!(
            "{n} {what} do Starc não foram importados (ainda não são suportados)."
        ));
    }
    if plan.scripts.is_empty()
        && plan.characters.is_empty()
        && plan.locations.is_empty()
        && plan.notes.is_empty()
    {
        return Err(ImportError::NotStarc(
            "o projeto não tem guiões, personagens, locais nem notas".into(),
        ));
    }
    // nomes repetidos de guiões: distinguir
    let mut seen: HashMap<String, usize> = HashMap::new();
    for s in &mut plan.scripts {
        let n = seen.entry(s.name.to_lowercase()).or_default();
        *n += 1;
        if *n > 1 {
            s.name = format!("{} ({})", s.name, n);
        }
    }
    Ok(plan)
}

/// O guião chama-se como o item "raiz" (guião, série, BD...) que o contém; num episódio de série
/// junta-se o nome do episódio.
fn script_name(items: &[Item], idx: usize) -> String {
    const ROOTS: [&str; 5] = [
        "application/x-starc/document/screenplay",
        "application/x-starc/document/screenplay-series",
        "application/x-starc/document/comicbook",
        "application/x-starc/document/audioplay",
        "application/x-starc/document/stageplay",
    ];
    let mut chain: Vec<&str> = Vec::new();
    let mut cur = items[idx].parent;
    while let Some(p) = cur {
        let it = &items[p];
        if !it.name.trim().is_empty() {
            chain.push(it.name.trim());
        }
        if ROOTS.contains(&it.mime.as_str()) {
            break;
        }
        cur = it.parent;
    }
    chain.reverse();
    chain.dedup();
    let own = items[idx].name.trim();
    let name = if chain.is_empty() {
        own.to_string()
    } else {
        chain.join(" – ")
    };
    if name.is_empty() {
        "Guião importado".into()
    } else {
        name
    }
}

fn parse_structure(xml: &[u8]) -> Vec<Item> {
    let mut r = Reader::from_reader(xml);
    let mut items: Vec<Item> = Vec::new();
    let mut stack: Vec<usize> = Vec::new();
    let mut buf = Vec::new();
    let attr = |e: &BytesStart, k: &str| -> String {
        e.attributes()
            .flatten()
            .find(|a| a.key.as_ref() == k.as_bytes())
            .and_then(|a| a.unescape_value().ok().map(|v| v.into_owned()))
            .unwrap_or_default()
    };
    loop {
        match r.read_event_into(&mut buf) {
            Ok(Event::Start(e)) if e.name().as_ref() == b"item" => {
                items.push(Item {
                    uuid: attr(&e, "uuid"),
                    mime: attr(&e, "type"),
                    name: attr(&e, "name"),
                    parent: stack.last().copied(),
                });
                stack.push(items.len() - 1);
            }
            Ok(Event::Empty(e)) if e.name().as_ref() == b"item" => items.push(Item {
                uuid: attr(&e, "uuid"),
                mime: attr(&e, "type"),
                name: attr(&e, "name"),
                parent: stack.last().copied(),
            }),
            Ok(Event::End(e)) if e.name().as_ref() == b"item" => {
                stack.pop();
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    items
}

#[derive(Debug, Clone)]
pub struct Para {
    pub kind: String,
    pub text: String,
}

const PARAGRAPHS: [&str; 33] = [
    "unformatted_text",
    "inline_note",
    "act_heading",
    "act_footer",
    "sequence_heading",
    "sequence_footer",
    "part_heading",
    "part_footer",
    "chapter_heading",
    "chapter_footer",
    "page_splitter",
    "scene_heading",
    "character",
    "dialogue",
    "scene_characters",
    "beat_heading",
    "action",
    "parenthetical",
    "lyrics",
    "transition",
    "shot",
    "sound",
    "music",
    "cue",
    "page_heading",
    "panel_heading",
    "description",
    "heading_1",
    "heading_2",
    "heading_3",
    "heading_4",
    "heading_5",
    "text",
];

/// Starc escapa o texto (`&lt;`, `&amp;`, `&#10;`...) mesmo dentro do CDATA.
fn unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#10;", "\n")
        .replace("&amp;", "&")
}

/// Lê os parágrafos de um documento de texto. Só conta o que é filho direto de `<content>`
/// (ou do `<document>` nos textos simples): dentro de cada cena há também `<description>`
/// de cabeçalho, que não é um parágrafo.
pub fn paragraphs(xml: &[u8]) -> Vec<Para> {
    let mut r = Reader::from_reader(xml);
    let mut stack: Vec<String> = Vec::new();
    let mut out = Vec::new();
    let mut buf = Vec::new();
    let mut cur: Option<(String, String)> = None; // (tipo, texto)
    let mut in_v = false;
    loop {
        match r.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                let parent_ok = matches!(
                    stack.last().map(String::as_str),
                    Some("content") | Some("document")
                );
                if cur.is_none() && parent_ok && PARAGRAPHS.contains(&name.as_str()) {
                    cur = Some((name.clone(), String::new()));
                } else if cur.is_some() && name == "v" {
                    in_v = true;
                }
                stack.push(name);
            }
            Ok(Event::Empty(e)) => {
                // parágrafo vazio sem `<v>`
                let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                let parent_ok = matches!(
                    stack.last().map(String::as_str),
                    Some("content") | Some("document")
                );
                if cur.is_none() && parent_ok && PARAGRAPHS.contains(&name.as_str()) {
                    out.push(Para {
                        kind: name,
                        text: String::new(),
                    });
                }
            }
            Ok(Event::CData(c)) if in_v => {
                if let Some((_, t)) = &mut cur {
                    t.push_str(&unescape(&String::from_utf8_lossy(&c)));
                }
            }
            Ok(Event::Text(t)) if in_v => {
                if let Some((_, buf_t)) = &mut cur {
                    if let Ok(s) = t.unescape() {
                        buf_t.push_str(&s);
                    }
                }
            }
            Ok(Event::End(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                if name == "v" {
                    in_v = false;
                }
                if let Some((k, _)) = &cur {
                    if *k == name && stack.len() >= 2 && stack.last() == Some(&name) {
                        let (kind, text) = cur.take().unwrap();
                        out.push(Para { kind, text });
                    }
                }
                stack.pop();
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    out
}

fn read_entity(
    xml: &[u8],
    fallback_name: &str,
    content: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> PlanEntity {
    let mut r = Reader::from_reader(xml);
    let mut buf = Vec::new();
    let mut path: Vec<String> = Vec::new();
    let (mut name, mut one, mut long) = (String::new(), String::new(), String::new());
    let mut photos: Vec<String> = Vec::new();
    loop {
        match r.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                path.push(String::from_utf8_lossy(e.name().as_ref()).into_owned())
            }
            Ok(Event::End(_)) => {
                path.pop();
            }
            Ok(Event::CData(c)) => {
                let t = unescape(&String::from_utf8_lossy(&c));
                match (
                    path.get(1).map(String::as_str),
                    path.get(2).map(String::as_str),
                ) {
                    (Some("name"), None) => name = t,
                    (Some("one_sentence_description"), None) => one = t,
                    (Some("long_description"), None) => long = t,
                    (Some("photos"), Some("photo")) => photos.push(t),
                    _ => {}
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    let mut images = Vec::new();
    for (i, p) in photos.iter().enumerate() {
        if let Some(bytes) = content(p) {
            if let Some(mime) = sniff_image_mime(&bytes) {
                let n = if name.is_empty() {
                    fallback_name
                } else {
                    &name
                };
                images.push(PlanImage {
                    name: format!("{n} {}", i + 1),
                    mime: mime.into(),
                    bytes,
                });
            }
        }
    }
    let description = [one.trim(), long.trim()]
        .iter()
        .filter(|s| !s.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join("\n\n");
    PlanEntity {
        name: if name.trim().is_empty() {
            fallback_name.to_string()
        } else {
            name.trim().to_string()
        },
        description,
        images,
    }
}

fn note_body(paras: &[Para]) -> String {
    let mut s = String::new();
    for p in paras {
        let t = p.text.trim();
        if t.is_empty() {
            continue;
        }
        if !s.is_empty() {
            s.push_str("\n\n");
        }
        if let Some(n) = p
            .kind
            .strip_prefix("heading_")
            .and_then(|n| n.parse::<usize>().ok())
        {
            s.push_str(&"#".repeat(n.min(6)));
            s.push(' ');
        }
        s.push_str(t);
    }
    s
}

/// Converte os tipos de parágrafo do Starc nos blocos do perfil de cada tipo de guião.
fn map_kind(kind: ScriptKind, para: &str) -> Option<&'static str> {
    match kind {
        ScriptKind::Film | ScriptKind::Series => match para {
            "scene_heading" => Some("heading"),
            "action" | "shot" | "lyrics" | "unformatted_text" => Some("action"),
            "character" => Some("character"),
            "dialogue" => Some("dialogue"),
            "parenthetical" => Some("parenthetical"),
            "transition" => Some("transition"),
            _ => None,
        },
        ScriptKind::Comic => match para {
            "panel_heading" | "description" | "action" => Some("panel"),
            "character" => Some("character"),
            "dialogue" => Some("dialogue"),
            "sound" => Some("sfx"),
            "inline_note" => Some("note"),
            _ => None,
        },
        ScriptKind::Radio => match para {
            "scene_heading" | "cue" => Some("cue"),
            "action" => Some("narration"),
            "character" => Some("character"),
            "parenthetical" => Some("parenthetical"),
            "dialogue" => Some("dialogue"),
            "sound" => Some("sfx"),
            "music" => Some("music"),
            _ => None,
        },
        ScriptKind::Stage => match para {
            "act_heading" | "scene_heading" => Some("act_heading"),
            "action" => Some("stage_direction"),
            "character" => Some("character"),
            "parenthetical" => Some("parenthetical"),
            "dialogue" => Some("dialogue"),
            _ => None,
        },
        _ => None,
    }
}

/// O parágrafo que abre uma nova unidade (cena, página, ato...).
fn opens_unit(kind: ScriptKind, para: &str) -> bool {
    match kind {
        ScriptKind::Comic => para == "page_heading",
        ScriptKind::Stage => para == "act_heading" || para == "scene_heading",
        _ => para == "scene_heading",
    }
}

fn build_script(name: String, kind: ScriptKind, paras: &[Para]) -> PlanScript {
    let mut units: Vec<PlanUnit> = Vec::new();
    let mut loose: Vec<PlanBlock> = Vec::new();
    for p in paras {
        let text = p.text.trim().to_string();
        if opens_unit(kind, &p.kind) {
            let title: String = text.chars().take(80).collect();
            let mut u = PlanUnit {
                title: if title.is_empty() {
                    format!("{} {}", kind.profile().unit_label, units.len() + 1)
                } else {
                    title
                },
                blocks: vec![],
            };
            // Em filmes, séries, rádio e teatro o cabeçalho também é um bloco; nas BDs a página é só o título.
            if kind != ScriptKind::Comic {
                if let Some(k) = map_kind(kind, &p.kind) {
                    u.blocks.push(PlanBlock {
                        kind: k.into(),
                        text,
                    });
                }
            }
            units.push(u);
            continue;
        }
        if text.is_empty() {
            continue;
        }
        let Some(k) = map_kind(kind, &p.kind) else {
            continue;
        };
        let b = PlanBlock {
            kind: k.into(),
            text,
        };
        match units.last_mut() {
            Some(u) => u.blocks.push(b),
            None => loose.push(b),
        }
    }
    if !loose.is_empty() {
        units.insert(
            0,
            PlanUnit {
                title: "Início".into(),
                blocks: loose,
            },
        );
    }
    if units.is_empty() {
        units.push(PlanUnit {
            title: format!("{} 1", kind.profile().unit_label),
            blocks: vec![],
        });
    }
    PlanScript { name, kind, units }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_paragraphs_and_ignores_group_header_description() {
        let xml = r#"<?xml version="1.0"?>
<document mime-type="application/x-starc/document/screenplay/text" version="1.0">
<folder uuid="{a}" type="act"><content>
<scene uuid="{b}" plots="">
<number value="1"/><title><![CDATA[x]]></title><description><![CDATA[cabeçalho, não é parágrafo]]></description>
<content>
<scene_heading><v><![CDATA[INT. CASA - DIA]]></v></scene_heading>
<action><v><![CDATA[Ela diz &lt;olá&gt; &amp; sai.]]></v></action>
<character><params align="center"/><v><![CDATA[MARIA]]></v></character>
<dialogue><v><![CDATA[Linha 1&#10;Linha 2]]></v><fms><fm from="0" length="3" bold="true"/></fms></dialogue>
</content></scene></content></folder></document>"#;
        let p = paragraphs(xml.as_bytes());
        let v: Vec<_> = p
            .iter()
            .map(|p| (p.kind.as_str(), p.text.as_str()))
            .collect();
        assert_eq!(
            v,
            vec![
                ("scene_heading", "INT. CASA - DIA"),
                ("action", "Ela diz <olá> & sai."),
                ("character", "MARIA"),
                ("dialogue", "Linha 1\nLinha 2"),
            ]
        );
    }

    #[test]
    fn comic_pages_become_units() {
        let paras = vec![
            Para {
                kind: "page_heading".into(),
                text: "PÁGINA 1".into(),
            },
            Para {
                kind: "panel_heading".into(),
                text: "VINHETA 1".into(),
            },
            Para {
                kind: "description".into(),
                text: "Plano geral.".into(),
            },
            Para {
                kind: "character".into(),
                text: "ANA".into(),
            },
            Para {
                kind: "dialogue".into(),
                text: "Olá".into(),
            },
        ];
        let s = build_script("BD".into(), ScriptKind::Comic, &paras);
        assert_eq!(s.units.len(), 1);
        assert_eq!(s.units[0].title, "PÁGINA 1");
        let k: Vec<_> = s.units[0].blocks.iter().map(|b| b.kind.as_str()).collect();
        assert_eq!(k, vec!["panel", "panel", "character", "dialogue"]);
    }

    #[test]
    fn rejects_non_sqlite_and_empty() {
        assert!(parse(b"hello").is_err());
        assert!(parse(b"").is_err());
    }
}
