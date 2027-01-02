//! Importador de Final Draft (.fdx). É XML: cada `<Paragraph Type="...">` é um bloco do guião.
//! Lê o que um guião normal usa (cabeçalhos, ação, personagens, falas, parênteses, transições) e
//! ignora notas (`ScriptNote`), revisões e o que não é texto do guião.
//! Os cabeçalhos de cena abrem cada unidade; texto antes do primeiro cabeçalho fica numa unidade «Início».

use crate::fountain_in::{clean_inline, Parsed};
use crate::plan::{ImportError, PlanBlock, PlanScript, PlanUnit};
use domain::ScriptKind;
use quick_xml::events::Event;
use quick_xml::Reader;

/// Elementos cujo conteúdo não é texto do guião (e podem conter `<Paragraph>` lá dentro).
const SKIP: [&[u8]; 6] = [
    b"TitlePage",
    b"ScriptNote",
    b"Boneyard",
    b"Revisions",
    b"SceneProperties",
    b"HeaderAndFooter",
];

struct Raw {
    kind: String,
    text: String,
}

fn map_type(fdx_type: &str, stage: bool) -> Option<&'static str> {
    Some(match fdx_type.trim() {
        "Scene Heading" => {
            if stage {
                "act_heading"
            } else {
                "heading"
            }
        }
        "Action" | "General" | "Shot" => {
            if stage {
                "stage_direction"
            } else {
                "action"
            }
        }
        "Character" => "character",
        "Parenthetical" => "parenthetical",
        "Dialogue" => "dialogue",
        "Transition" => "transition",
        _ => return None,
    })
}

pub fn parse(bytes: &[u8], kind: ScriptKind, fallback_name: &str) -> Result<Parsed, ImportError> {
    if bytes.is_empty() {
        return Err(ImportError::Empty);
    }
    let stage = kind == ScriptKind::Stage;
    let mut r = Reader::from_reader(bytes);
    let cfg = r.config_mut();
    cfg.trim_text(false);
    cfg.check_end_names = true;

    let mut raw: Vec<Raw> = Vec::new();
    let mut title: Option<String> = None;
    let mut saw_root = false;
    let mut skip_depth = 0usize; // dentro de TitlePage, ScriptNote...
    let mut in_title_page = 0usize;
    let mut cur: Option<(String, String)> = None; // (tipo, texto) do parágrafo aberto
    let mut title_text = String::new();
    let mut in_text = false;
    let mut buf = Vec::new();

    loop {
        let ev = r.read_event_into(&mut buf).map_err(|e| {
            ImportError::NotFdx(format!(
                "XML inválido (posição {}): {e}",
                r.error_position()
            ))
        })?;
        match ev {
            // Um elemento vazio (`<SceneProperties ... />`) não tem fim nem conteúdo: não abre nada.
            Event::Empty(e) => {
                if !saw_root && e.local_name().as_ref() != b"FinalDraft" {
                    return Err(ImportError::NotFdx(
                        "falta o elemento raiz <FinalDraft>".into(),
                    ));
                }
                saw_root = true;
            }
            Event::Start(e) => {
                let name = e.local_name().as_ref().to_vec();
                if !saw_root {
                    if name != b"FinalDraft" {
                        return Err(ImportError::NotFdx(
                            "falta o elemento raiz <FinalDraft>".into(),
                        ));
                    }
                    saw_root = true;
                }
                if skip_depth > 0 {
                    skip_depth += 1;
                } else if SKIP.contains(&name.as_slice()) {
                    skip_depth = 1;
                    if name == b"TitlePage" {
                        in_title_page = 1;
                    }
                } else if name == b"Paragraph" {
                    let ty = e
                        .attributes()
                        .flatten()
                        .find(|a| a.key.local_name().as_ref() == b"Type")
                        .and_then(|a| a.unescape_value().ok().map(|v| v.into_owned()))
                        .unwrap_or_else(|| "Action".into());
                    cur = Some((ty, String::new()));
                } else if name == b"Text" && cur.is_some() {
                    in_text = true;
                }
            }
            Event::Text(t) => {
                if in_text {
                    if let Some((_, text)) = cur.as_mut() {
                        let s = t
                            .unescape()
                            .map_err(|e| ImportError::NotFdx(format!("texto inválido: {e}")))?;
                        text.push_str(&s);
                    }
                } else if in_title_page > 0 && skip_depth > 0 {
                    // o texto da folha de rosto só interessa para o título
                    let s = t.unescape().unwrap_or_default();
                    title_text.push_str(&s);
                }
            }
            Event::CData(t) => {
                if in_text {
                    if let Some((_, text)) = cur.as_mut() {
                        text.push_str(&String::from_utf8_lossy(&t));
                    }
                }
            }
            Event::End(e) => {
                let name = e.local_name().as_ref().to_vec();
                if skip_depth > 0 {
                    skip_depth -= 1;
                    if skip_depth == 0 && name == b"TitlePage" {
                        in_title_page = 0;
                        let t = clean_inline(title_text.trim());
                        if !t.is_empty() {
                            title = Some(t);
                        }
                    }
                } else if name == b"Text" {
                    in_text = false;
                } else if name == b"Paragraph" {
                    if let Some((ty, text)) = cur.take() {
                        if let Some(kind) = map_type(&ty, stage) {
                            let text = clean_inline(text.trim());
                            if !text.is_empty() {
                                raw.push(Raw {
                                    kind: kind.into(),
                                    text,
                                });
                            }
                        }
                    }
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    if !saw_root {
        return Err(ImportError::NotFdx(
            "o ficheiro não tem conteúdo XML".into(),
        ));
    }
    if raw.is_empty() {
        return Err(ImportError::NotFdx(
            "não tem nenhum parágrafo de guião".into(),
        ));
    }

    let heading_kind = if stage { "act_heading" } else { "heading" };
    let mut units: Vec<PlanUnit> = Vec::new();
    for b in raw {
        let block = PlanBlock {
            kind: b.kind,
            text: b.text,
        };
        if block.kind == heading_kind {
            units.push(PlanUnit {
                title: block.text.clone(),
                blocks: vec![block],
            });
        } else if let Some(u) = units.last_mut() {
            u.blocks.push(block);
        } else {
            units.push(PlanUnit {
                title: "Início".into(),
                blocks: vec![block],
            });
        }
    }
    let name = title
        .clone()
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| fallback_name.to_string());
    Ok(Parsed {
        title,
        script: PlanScript { name, kind, units },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="no" ?>
<FinalDraft DocumentType="Script" Template="No" Version="5">
  <Content>
    <Paragraph Type="Scene Heading"><SceneProperties Length="1/8" Page="1" Title="x"/><Text>INT. CASA - DIA</Text></Paragraph>
    <Paragraph Type="Action"><Text>Chove </Text><Text Style="Italic">muito</Text><Text> &amp; ninguém sai.</Text>
      <ScriptNote><Paragraph Type="Action"><Text>NOTA INTERNA</Text></Paragraph></ScriptNote></Paragraph>
    <Paragraph Type="Character"><Text>MARIA</Text></Paragraph>
    <Paragraph Type="Parenthetical"><Text>(baixo)</Text></Paragraph>
    <Paragraph Type="Dialogue"><Text>Tu &quot;sabes&quot;.</Text></Paragraph>
    <DualDialogue>
      <Paragraph Type="Character"><Text>RUI</Text></Paragraph>
      <Paragraph Type="Dialogue"><Text>Eu também.</Text></Paragraph>
    </DualDialogue>
    <Paragraph Type="Transition"><Text>CORTE PARA:</Text></Paragraph>
    <Paragraph Type="Action"><Text>   </Text></Paragraph>
    <Paragraph Type="Cast List"><Text>ignorado</Text></Paragraph>
    <Paragraph Type="Scene Heading"><Text>EXT. PRAIA - NOITE</Text></Paragraph>
    <Paragraph Type="Shot"><Text>Plano geral.</Text></Paragraph>
  </Content>
  <TitlePage><Content><Paragraph Alignment="Center"><Text>MARÉ</Text></Paragraph></Content></TitlePage>
</FinalDraft>"#;

    fn texts(u: &PlanUnit) -> Vec<(String, String)> {
        u.blocks
            .iter()
            .map(|b| (b.kind.clone(), b.text.clone()))
            .collect()
    }

    #[test]
    fn reads_blocks_units_and_title() {
        let p = parse(DOC.as_bytes(), ScriptKind::Film, "ficheiro").unwrap();
        assert_eq!(p.title.as_deref(), Some("MARÉ"));
        assert_eq!(p.script.name, "MARÉ");
        assert_eq!(p.script.units.len(), 2);
        let u = &p.script.units[0];
        assert_eq!(u.title, "INT. CASA - DIA");
        let want = [
            ("heading", "INT. CASA - DIA"),
            ("action", "Chove muito & ninguém sai."),
            ("character", "MARIA"),
            ("parenthetical", "(baixo)"),
            ("dialogue", "Tu \"sabes\"."),
            ("character", "RUI"),
            ("dialogue", "Eu também."),
            ("transition", "CORTE PARA:"),
        ];
        let got = texts(u);
        assert_eq!(got.len(), want.len(), "{got:?}");
        for ((gk, gt), (wk, wt)) in got.iter().zip(want) {
            assert_eq!((gk.as_str(), gt.as_str()), (wk, wt));
        }
        assert!(
            !format!("{:?}", p.script).contains("NOTA INTERNA"),
            "notas ficam de fora"
        );
        assert!(!format!("{:?}", p.script).contains("ignorado"));
        assert_eq!(
            texts(&p.script.units[1])[1],
            ("action".into(), "Plano geral.".into())
        );
    }

    #[test]
    fn stage_uses_stage_kinds_and_text_before_a_heading_gets_a_unit() {
        let doc = r#"<FinalDraft><Content>
            <Paragraph Type="Action"><Text>Antes de tudo.</Text></Paragraph>
            <Paragraph Type="Scene Heading"><Text>ATO I</Text></Paragraph>
            <Paragraph Type="Action"><Text>Entra Maria.</Text></Paragraph>
            </Content></FinalDraft>"#;
        let p = parse(doc.as_bytes(), ScriptKind::Stage, "peça").unwrap();
        assert_eq!(
            p.script.name, "peça",
            "sem folha de rosto usa o nome do ficheiro"
        );
        assert_eq!(p.script.units[0].title, "Início");
        assert_eq!(p.script.units[0].blocks[0].kind, "stage_direction");
        assert_eq!(p.script.units[1].blocks[0].kind, "act_heading");
        assert_eq!(p.script.units[1].blocks[1].kind, "stage_direction");
    }

    #[test]
    fn rejects_what_is_not_fdx() {
        for (bytes, why) in [
            (&b""[..], "vazio"),
            (b"INT. CASA - DIA\n\nMaria entra.", "texto simples"),
            (b"<html><body><p>x</p></body></html>", "outro XML"),
            (b"<FinalDraft><Content><Paragraph Type=\"Action\"><Text>x</Paragraph></Content></FinalDraft>", "XML mal formado"),
            (b"<FinalDraft><Content></Content></FinalDraft>", "sem parágrafos"),
        ] {
            assert!(parse(bytes, ScriptKind::Film, "x").is_err(), "{why}");
        }
    }

    #[test]
    fn external_entities_are_not_expanded() {
        let doc = r#"<?xml version="1.0"?><!DOCTYPE d [<!ENTITY x SYSTEM "file:///etc/passwd">]>
            <FinalDraft><Content><Paragraph Type="Action"><Text>a &x; b</Text></Paragraph></Content></FinalDraft>"#;
        // recusar também é seguro; o que não pode acontecer é ler o ficheiro
        if let Ok(p) = parse(doc.as_bytes(), ScriptKind::Film, "x") {
            assert!(
                !format!("{:?}", p.script).contains("root:"),
                "nunca lê ficheiros"
            );
        }
    }
}
