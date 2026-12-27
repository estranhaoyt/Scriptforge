//! Texto simples (.txt). Se parecer Fountain, usa o parser de Fountain; senão, cada parágrafo
//! (separado por linha em branco) vira um bloco de ação.

use crate::fountain_in;
use crate::plan::{ImportError, PlanBlock, PlanScript, PlanUnit};
use domain::ScriptKind;

pub fn decode(bytes: &[u8]) -> Result<String, ImportError> {
    if bytes.is_empty() {
        return Err(ImportError::Empty);
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => Ok(s.to_string()),
        Err(_) => {
            // Windows-1252 é a codificação antiga mais comum em .txt de guiões portugueses.
            let s: String = bytes.iter().map(|&b| cp1252(b)).collect();
            if s.chars()
                .filter(|c| *c == '\u{fffd}' || (*c as u32) < 9)
                .count()
                > bytes.len() / 50
            {
                Err(ImportError::NotText)
            } else {
                Ok(s)
            }
        }
    }
}

fn cp1252(b: u8) -> char {
    match b {
        0x80 => '€',
        0x82 => '‚',
        0x84 => '„',
        0x85 => '…',
        0x91 => '‘',
        0x92 => '’',
        0x93 => '“',
        0x94 => '”',
        0x96 => '–',
        0x97 => '—',
        0x81 | 0x8d | 0x8f | 0x90 | 0x9d => '\u{fffd}',
        _ => b as char,
    }
}

/// Procura cabeçalhos de cena no texto para decidir se vale a pena tratá-lo como Fountain.
fn looks_like_screenplay(s: &str) -> bool {
    s.lines().any(|l| {
        let u = l.trim().to_uppercase();
        ["INT.", "EXT.", "INT ", "EXT ", "INT/EXT", "I/E"]
            .iter()
            .any(|p| u.starts_with(p))
    })
}

pub fn parse(
    bytes: &[u8],
    kind: ScriptKind,
    fallback_name: &str,
) -> Result<PlanScript, ImportError> {
    let s = decode(bytes)?;
    if s.trim().is_empty() {
        return Err(ImportError::Empty);
    }
    if looks_like_screenplay(&s) {
        // Os cabeçalhos de cena só existem em filme e série.
        let kind = if matches!(kind, ScriptKind::Film | ScriptKind::Series) {
            kind
        } else {
            ScriptKind::Film
        };
        return Ok(fountain_in::parse(&s, kind, fallback_name).script);
    }
    let first_kind = if kind == ScriptKind::Comic {
        "panel"
    } else if kind == ScriptKind::Stage {
        "stage_direction"
    } else if kind == ScriptKind::Video {
        "visual"
    } else if kind == ScriptKind::Radio {
        "narration"
    } else if kind == ScriptKind::Dubbing {
        "direction"
    } else {
        "action"
    };
    let blocks: Vec<PlanBlock> = s
        .replace("\r\n", "\n")
        .split("\n\n")
        .map(|p| {
            p.split('\n')
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .filter(|p| !p.is_empty())
        .map(|text| PlanBlock {
            kind: first_kind.into(),
            text,
        })
        .collect();
    Ok(PlanScript {
        name: fallback_name.to_string(),
        kind,
        units: vec![PlanUnit {
            title: "Texto importado".into(),
            blocks,
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_paragraphs_become_actions() {
        let s = parse(
            "Primeiro parágrafo\nsegue aqui.\n\nSegundo.\n".as_bytes(),
            ScriptKind::Film,
            "Nota",
        )
        .unwrap();
        assert_eq!(s.name, "Nota");
        assert_eq!(s.units[0].blocks.len(), 2);
        assert_eq!(s.units[0].blocks[0].text, "Primeiro parágrafo segue aqui.");
    }

    #[test]
    fn screenplay_like_text_uses_fountain() {
        let s = parse(
            "EXT. RUA - DIA\n\nMARIA\nOlá.\n".as_bytes(),
            ScriptKind::Film,
            "x",
        )
        .unwrap();
        assert_eq!(s.units[0].blocks[0].kind, "heading");
        assert_eq!(s.units[0].blocks[1].kind, "character");
    }

    #[test]
    fn latin1_bytes_are_decoded() {
        let s = parse(&[b'A', b'n', 0xe7, b'o', b'.'], ScriptKind::Film, "x").unwrap();
        assert_eq!(s.units[0].blocks[0].text, "Anço.");
        assert!(parse(b"", ScriptKind::Film, "x").is_err());
    }
}
