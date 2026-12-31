//! Exportação para Fountain (https://fountain.io). A importação está em `importers`.

use domain::{Entity, Id, Inline, Project, Resolved, ScriptKind};
use thiserror::Error;

#[derive(Debug, Error, PartialEq)]
pub enum ExportError {
    #[error("a entidade não é um guião")]
    NotAScript,
    #[error("o Fountain só descreve guiões de filme e série")]
    Unsupported(ScriptKind),
}

pub fn export(project: &Project, script: Id) -> Result<String, ExportError> {
    let s = match project.resolve(script) {
        Resolved::Live(Entity::Script(s)) | Resolved::Trashed(Entity::Script(s)) => s,
        _ => return Err(ExportError::NotAScript),
    };
    if !matches!(s.kind, ScriptKind::Film | ScriptKind::Series) {
        return Err(ExportError::Unsupported(s.kind));
    }

    let mut out = format!("Title: {}\n\n", s.name);
    for unit in &s.units {
        // Se a cena já abre com um bloco de cabeçalho, o título da unidade não se repete.
        if unit.blocks.first().map(|b| b.kind.as_str()) != Some("heading") {
            out.push_str(&heading(&unit.title));
            out.push_str("\n\n");
        }
        let mut prev: Option<&str> = None;
        for b in &unit.blocks {
            let text = flatten(project, &b.content);
            let glued = matches!(b.kind.as_str(), "dialogue" | "parenthetical")
                && matches!(prev, Some("character" | "dialogue" | "parenthetical"));
            if prev.is_some() && !glued {
                out.push('\n');
            }
            let line = match b.kind.as_str() {
                "heading" => heading(&text),
                "character" => text.to_uppercase(),
                "parenthetical" => {
                    if text.starts_with('(') {
                        text
                    } else {
                        format!("({text})")
                    }
                }
                "transition" => {
                    let up = text.to_uppercase();
                    if up.ends_with("TO:") {
                        up
                    } else {
                        format!("> {up}")
                    }
                }
                _ => text,
            };
            out.push_str(&line);
            out.push('\n');
            prev = Some(&b.kind);
        }
        out.push('\n');
    }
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

fn heading(t: &str) -> String {
    let up = t.trim().to_uppercase();
    let starts = ["INT.", "EXT.", "EST.", "INT/EXT", "I/E", "INT ", "EXT "];
    if starts.iter().any(|p| up.starts_with(p)) {
        up
    } else {
        format!(".{up}") // cena forçada
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::{Block, Command};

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

    fn sample() -> Project {
        let mut p = Project::new("p");
        for c in [
            Command::CreateCharacter {
                id: id(1),
                name: "Maria".into(),
            },
            Command::CreateScript {
                id: id(2),
                name: "O Regresso".into(),
                kind: ScriptKind::Film,
            },
            Command::AddUnit {
                script: id(2),
                unit: id(3),
                title: "int. casa - dia".into(),
            },
            Command::SetBlocks {
                script: id(2),
                unit: id(3),
                blocks: vec![
                    block(10, "action", t("Maria entra, cansada.")),
                    block(11, "character", vec![Inline::Ref { target: id(1) }]),
                    block(12, "parenthetical", t("baixinho")),
                    block(13, "dialogue", t("Cheguei.")),
                    block(14, "transition", t("corte para")),
                ],
            },
            Command::AddUnit {
                script: id(2),
                unit: id(4),
                title: "A rua".into(),
            },
        ] {
            p.apply(&c).unwrap();
        }
        p
    }

    #[test]
    fn exports_screenplay() {
        let got = export(&sample(), id(2)).unwrap();
        let want = "Title: O Regresso\n\nINT. CASA - DIA\n\nMaria entra, cansada.\n\nMARIA\n(baixinho)\nCheguei.\n\n> CORTE PARA\n\n.A RUA\n\n\n";
        assert_eq!(got, want);
    }

    #[test]
    fn unit_title_is_skipped_when_a_heading_block_opens_the_scene() {
        let mut p = sample();
        p.apply(&Command::SetBlocks {
            script: id(2),
            unit: id(4),
            blocks: vec![
                block(40, "heading", t("ext. rua - noite")),
                block(41, "action", t("Chove.")),
            ],
        })
        .unwrap();
        let got = export(&p, id(2)).unwrap();
        assert!(got.ends_with("EXT. RUA - NOITE\n\nChove.\n\n"), "{got}");
        assert!(!got.contains(".A RUA"));
    }

    #[test]
    fn renamed_character_changes_the_export() {
        let mut p = sample();
        p.apply(&Command::Rename {
            id: id(1),
            name: "Maria José".into(),
        })
        .unwrap();
        assert!(export(&p, id(2)).unwrap().contains("\nMARIA JOSÉ\n"));
    }

    #[test]
    fn rejects_other_kinds_and_non_scripts() {
        let mut p = sample();
        p.apply(&Command::CreateScript {
            id: id(20),
            name: "BD".into(),
            kind: ScriptKind::Comic,
        })
        .unwrap();
        assert_eq!(
            export(&p, id(20)),
            Err(ExportError::Unsupported(ScriptKind::Comic))
        );
        assert_eq!(export(&p, id(1)), Err(ExportError::NotAScript));
    }
}
