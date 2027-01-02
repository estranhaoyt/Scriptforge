//! Exportação para Final Draft (.fdx, XML). A importação está em `importers::fdx_in`.
//!
//! O FDX descreve guiões de cinema, televisão e teatro: cada bloco vira um `<Paragraph Type="...">`.
//! BD, dobragem, vídeo e rádio não têm equivalente no Final Draft e recusam-se em vez de sair mal.

use domain::{Entity, Id, Inline, Project, Resolved, ScriptKind};
use thiserror::Error;

#[derive(Debug, Error, PartialEq)]
pub enum ExportError {
    #[error("a entidade não é um guião")]
    NotAScript,
    #[error("o Final Draft só descreve guiões de filme, série e teatro")]
    Unsupported(ScriptKind),
}

pub fn export(project: &Project, script: Id) -> Result<String, ExportError> {
    let s = match project.resolve(script) {
        Resolved::Live(Entity::Script(s)) | Resolved::Trashed(Entity::Script(s)) => s,
        _ => return Err(ExportError::NotAScript),
    };
    if !matches!(
        s.kind,
        ScriptKind::Film | ScriptKind::Series | ScriptKind::Stage
    ) {
        return Err(ExportError::Unsupported(s.kind));
    }

    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\" ?>\n\
         <FinalDraft DocumentType=\"Script\" Template=\"No\" Version=\"5\">\n  <Content>\n",
    );
    let para = |out: &mut String, kind: &str, text: &str| {
        out.push_str(&format!(
            "    <Paragraph Type=\"{kind}\">\n      <Text>{}</Text>\n    </Paragraph>\n",
            xml_escape(text)
        ));
    };
    for unit in &s.units {
        let opens_with_heading = matches!(
            unit.blocks.first().map(|b| b.kind.as_str()),
            Some("heading" | "act_heading")
        );
        if !opens_with_heading && !unit.title.trim().is_empty() {
            para(&mut out, "Scene Heading", &unit.title.trim().to_uppercase());
        }
        for b in &unit.blocks {
            let text = flatten(project, &b.content);
            if text.is_empty() {
                continue;
            }
            match b.kind.as_str() {
                "heading" | "act_heading" => para(&mut out, "Scene Heading", &text.to_uppercase()),
                "character" => para(&mut out, "Character", &text.to_uppercase()),
                "parenthetical" => {
                    let t = if text.starts_with('(') {
                        text
                    } else {
                        format!("({text})")
                    };
                    para(&mut out, "Parenthetical", &t)
                }
                "dialogue" => para(&mut out, "Dialogue", &text),
                "transition" => para(&mut out, "Transition", &text.to_uppercase()),
                "action" | "stage_direction" => para(&mut out, "Action", &text),
                _ => para(&mut out, "General", &text),
            }
        }
    }
    out.push_str("  </Content>\n  <TitlePage>\n    <Content>\n");
    out.push_str(&format!(
        "      <Paragraph Alignment=\"Center\">\n        <Text>{}</Text>\n      </Paragraph>\n",
        xml_escape(&s.name.to_uppercase())
    ));
    out.push_str("    </Content>\n  </TitlePage>\n</FinalDraft>\n");
    Ok(out)
}

fn flatten(project: &Project, content: &[Inline]) -> String {
    content
        .iter()
        .map(|i| match i {
            Inline::Text { text } => text.clone(),
            Inline::Ref { target } => match project.resolve(*target) {
                Resolved::Live(e) | Resolved::Trashed(e) => e.name().to_string(),
                Resolved::Unknown => "[?]".to_string(),
            },
        })
        .collect::<String>()
        .trim()
        .to_string()
}

/// Escapa o texto para XML e tira os caracteres de controlo que o XML 1.0 não admite.
fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\n' | '\t' => out.push(' '),
            c if (c as u32) < 0x20 || c == '\u{fffe}' || c == '\u{ffff}' => {}
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::{Block, Command, Unit};

    fn id(n: u128) -> Id {
        Id::from_u128(n)
    }
    fn t(s: &str) -> Vec<Inline> {
        vec![Inline::Text { text: s.into() }]
    }
    fn block(n: u128, kind: &str, content: Vec<Inline>) -> Block {
        Block {
            id: id(n),
            kind: kind.into(),
            content,
            tc: None,
        }
    }
    fn project(kind: ScriptKind, blocks: Vec<Block>, title: &str) -> Project {
        let mut p = Project::new("p");
        p.apply(&Command::CreateCharacter {
            id: id(1),
            name: "Maria".into(),
        })
        .unwrap();
        p.apply(&Command::CreateScript {
            id: id(2),
            name: "Maré & \"Sol\"".into(),
            kind,
        })
        .unwrap();
        p.apply(&Command::SetUnits {
            script: id(2),
            units: vec![Unit {
                id: id(3),
                title: title.into(),
                blocks,
            }],
        })
        .unwrap();
        p
    }

    #[test]
    fn exports_paragraph_types_and_escapes_text() {
        let p = project(
            ScriptKind::Film,
            vec![
                block(10, "heading", t("int. casa - dia")),
                block(11, "action", t("Chove <muito> & ninguém sai.")),
                block(12, "character", vec![Inline::Ref { target: id(1) }]),
                block(13, "parenthetical", t("baixo")),
                block(14, "dialogue", t("Tu \"sabes\"\ntudo.\u{7}")),
                block(15, "transition", t("corte para:")),
            ],
            "Cena 1",
        );
        let x = export(&p, id(2)).unwrap();
        assert!(x.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\""));
        assert!(x.contains("<FinalDraft DocumentType=\"Script\""));
        for needle in [
            "<Paragraph Type=\"Scene Heading\">\n      <Text>INT. CASA - DIA</Text>",
            "<Text>Chove &lt;muito&gt; &amp; ninguém sai.</Text>",
            "<Paragraph Type=\"Character\">\n      <Text>MARIA</Text>",
            "<Paragraph Type=\"Parenthetical\">\n      <Text>(baixo)</Text>",
            "<Text>Tu &quot;sabes&quot; tudo.</Text>",
            "<Paragraph Type=\"Transition\">\n      <Text>CORTE PARA:</Text>",
            "<TitlePage>",
            "MARÉ &amp; &quot;SOL&quot;",
        ] {
            assert!(x.contains(needle), "falta {needle:?}\n{x}");
        }
        assert!(!x.contains('\u{7}'), "sem caracteres de controlo");
        // uma cena que já abre com cabeçalho não repete o título
        assert_eq!(x.matches("Scene Heading").count(), 1);
    }

    #[test]
    fn a_unit_without_heading_uses_its_title() {
        let p = project(
            ScriptKind::Film,
            vec![block(10, "action", t("Silêncio."))],
            "ext. praia - noite",
        );
        let x = export(&p, id(2)).unwrap();
        assert!(
            x.contains("<Paragraph Type=\"Scene Heading\">\n      <Text>EXT. PRAIA - NOITE</Text>")
        );
    }

    #[test]
    fn stage_maps_and_other_kinds_are_refused() {
        let p = project(
            ScriptKind::Stage,
            vec![
                block(10, "act_heading", t("ato i")),
                block(11, "stage_direction", t("Entra Maria.")),
            ],
            "Ato I",
        );
        let x = export(&p, id(2)).unwrap();
        assert!(x.contains("<Text>ATO I</Text>") && x.contains("<Paragraph Type=\"Action\">"));
        for k in [
            ScriptKind::Comic,
            ScriptKind::Dubbing,
            ScriptKind::Video,
            ScriptKind::Radio,
        ] {
            let p = project(k, vec![], "x");
            assert_eq!(export(&p, id(2)).unwrap_err(), ExportError::Unsupported(k));
        }
        assert_eq!(export(&p, id(99)).unwrap_err(), ExportError::NotAScript);
    }
}
