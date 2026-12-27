//! Importador de Fountain (https://fountain.io), sem dependências.
//! Cobre o que um guião normal usa: folha de rosto, cabeçalhos de cena (automáticos e
//! forçados com `.`), ação (`!`), personagens (automáticas e `@`), falas, parênteses,
//! transições (`TO:` e `>`), texto centrado, letras de canções, e ignora notas `[[ ]]`,
//! comentários `/* */`, secções `#`, sinopses `=` e quebras de página.

use crate::plan::{PlanBlock, PlanScript, PlanUnit};
use domain::ScriptKind;

pub struct Parsed {
    pub title: Option<String>,
    pub script: PlanScript,
}

pub fn parse(src: &str, kind: ScriptKind, fallback_name: &str) -> Parsed {
    let text = strip_comments(&src.replace("\r\n", "\n").replace('\r', "\n"));
    let text = text.trim_start_matches('\u{feff}');
    let (title, body) = split_title_page(text);
    let mut units: Vec<PlanUnit> = Vec::new();
    let blocks = paragraphs(body);
    let mut pending: Vec<PlanBlock> = Vec::new();

    let push = |units: &mut Vec<PlanUnit>, pending: &mut Vec<PlanBlock>, b: PlanBlock| {
        if b.kind == "heading" {
            units.push(PlanUnit {
                title: unit_title(&b.text),
                blocks: vec![b],
            });
        } else if let Some(u) = units.last_mut() {
            u.blocks.push(b);
        } else {
            pending.push(b);
        }
    };

    for lines in blocks {
        let first = lines[0].trim_end();
        // Sem marcação de bloco: ignorar o que é estrutura e não texto.
        if first.starts_with("===") && first.chars().all(|c| c == '=') {
            continue;
        }
        if first.starts_with('#') || (first.starts_with('=') && !first.starts_with("==")) {
            continue;
        }

        // Cabeçalho de cena
        if let Some(h) = scene_heading(&lines) {
            push(
                &mut units,
                &mut pending,
                PlanBlock {
                    kind: "heading".into(),
                    text: h,
                },
            );
            // linhas seguintes do mesmo bloco (raro): tratar como ação
            if lines.len() > 1 {
                let rest = lines[1..].join(" ");
                let rest = clean_inline(rest.trim());
                if !rest.is_empty() {
                    push(
                        &mut units,
                        &mut pending,
                        PlanBlock {
                            kind: "action".into(),
                            text: rest,
                        },
                    );
                }
            }
            continue;
        }

        // Transição
        if let Some(t) = transition(&lines) {
            push(
                &mut units,
                &mut pending,
                PlanBlock {
                    kind: "transition".into(),
                    text: t,
                },
            );
            continue;
        }

        // Personagem + diálogo
        if let Some((name, rest)) = character_cue(&lines) {
            push(
                &mut units,
                &mut pending,
                PlanBlock {
                    kind: "character".into(),
                    text: name,
                },
            );
            let mut dialogue: Vec<String> = Vec::new();
            let flush =
                |units: &mut Vec<PlanUnit>, pending: &mut Vec<PlanBlock>, d: &mut Vec<String>| {
                    if !d.is_empty() {
                        let t = clean_inline(&d.join(" "));
                        d.clear();
                        if !t.is_empty() {
                            push(
                                units,
                                pending,
                                PlanBlock {
                                    kind: "dialogue".into(),
                                    text: t,
                                },
                            );
                        }
                    }
                };
            for l in rest {
                let l = l.trim();
                if l.starts_with('(') && l.ends_with(')') {
                    flush(&mut units, &mut pending, &mut dialogue);
                    push(
                        &mut units,
                        &mut pending,
                        PlanBlock {
                            kind: "parenthetical".into(),
                            text: l.to_string(),
                        },
                    );
                } else if !l.is_empty() {
                    dialogue.push(l.trim_start_matches('~').trim().to_string());
                }
            }
            flush(&mut units, &mut pending, &mut dialogue);
            continue;
        }

        // Ação (inclui `!` forçado, texto centrado `> x <`)
        let joined = lines
            .iter()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let joined = joined
            .strip_prefix('!')
            .unwrap_or(&joined)
            .trim()
            .to_string();
        let joined = if joined.starts_with('>') && joined.ends_with('<') {
            joined[1..joined.len() - 1].trim().to_string()
        } else {
            joined
        };
        let joined = joined.trim_start_matches('~').trim().to_string();
        let t = clean_inline(&joined);
        if !t.is_empty() {
            push(
                &mut units,
                &mut pending,
                PlanBlock {
                    kind: "action".into(),
                    text: t,
                },
            );
        }
    }

    // Texto antes da primeira cena fica numa unidade própria.
    if !pending.is_empty() {
        units.insert(
            0,
            PlanUnit {
                title: "Início".into(),
                blocks: pending,
            },
        );
    }
    if units.is_empty() {
        units.push(PlanUnit {
            title: "Cena 1".into(),
            blocks: vec![],
        });
    }
    let name = title
        .clone()
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| fallback_name.to_string());
    Parsed {
        title,
        script: PlanScript { name, kind, units },
    }
}

fn unit_title(heading: &str) -> String {
    let t: String = heading.chars().take(80).collect();
    t.trim().to_string()
}

/// Remove `/* ... */` (pode abranger várias linhas) e notas `[[ ... ]]`.
fn strip_comments(s: &str) -> String {
    fn strip(s: &str, open: &str, close: &str) -> String {
        let mut out = String::with_capacity(s.len());
        let mut rest = s;
        while let Some(i) = rest.find(open) {
            out.push_str(&rest[..i]);
            match rest[i + open.len()..].find(close) {
                Some(j) => rest = &rest[i + open.len() + j + close.len()..],
                None => {
                    rest = "";
                    break;
                }
            }
        }
        out.push_str(rest);
        out
    }
    strip(&strip(s, "/*", "*/"), "[[", "]]")
}

/// A folha de rosto são linhas `Chave: valor` no início, terminada por linha em branco.
fn split_title_page(text: &str) -> (Option<String>, &str) {
    let trimmed = text.trim_start_matches('\n');
    let first = trimmed.lines().next().unwrap_or("");
    let is_key = |l: &str| {
        let Some((k, _)) = l.split_once(':') else {
            return false;
        };
        let k = k.trim();
        !k.is_empty()
            && !l.starts_with(' ')
            && k.chars().all(|c| c.is_alphanumeric() || c == ' ')
            && matches!(
                k.to_lowercase().as_str(),
                "title"
                    | "credit"
                    | "author"
                    | "authors"
                    | "source"
                    | "draft date"
                    | "date"
                    | "contact"
                    | "copyright"
                    | "notes"
                    | "revision"
                    | "tl"
                    | "br"
                    | "tr"
                    | "bl"
                    | "header"
                    | "footer"
                    | "font"
            )
    };
    if !is_key(first) {
        return (None, trimmed);
    }
    let mut title = None;
    let mut consumed = 0;
    let mut cur_key = String::new();
    for line in trimmed.split_inclusive('\n') {
        consumed += line.len();
        let l = line.trim_end_matches('\n');
        if l.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = l.split_once(':') {
            if !l.starts_with(' ') && !l.starts_with('\t') && is_key(l) {
                cur_key = k.trim().to_lowercase();
                if cur_key == "title" && !v.trim().is_empty() {
                    title = Some(clean_inline(v.trim()));
                }
                continue;
            }
        }
        // continuação de um valor multilinha
        if cur_key == "title" {
            let more = clean_inline(l.trim());
            if let Some(t) = &mut title {
                t.push(' ');
                t.push_str(&more);
            } else {
                title = Some(more);
            }
        }
    }
    (title, &trimmed[consumed..])
}

fn paragraphs(body: &str) -> Vec<Vec<&str>> {
    let mut out: Vec<Vec<&str>> = Vec::new();
    let mut cur: Vec<&str> = Vec::new();
    for line in body.split('\n') {
        // Duas ou mais "linhas" só com espaços não separam diálogo em Fountain (`  `), mas
        // uma linha vazia a sério separa blocos.
        if line.is_empty() || (line.trim().is_empty() && !line.starts_with("  ")) {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(line);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

const HEADING_PREFIXES: [&str; 8] = [
    "INT", "EXT", "EST", "INT./EXT", "INT/EXT", "I/E", "EXT./INT", "EXT/INT",
];

fn scene_heading(lines: &[&str]) -> Option<String> {
    let first = lines[0].trim();
    // Forçado: começa por `.` mas não por `..`
    if let Some(rest) = first.strip_prefix('.') {
        if !rest.starts_with('.') && !rest.trim().is_empty() {
            return Some(strip_scene_number(rest.trim()));
        }
    }
    let up = first.to_uppercase();
    for p in HEADING_PREFIXES {
        if let Some(rest) = up.strip_prefix(p) {
            if rest.starts_with('.') || rest.starts_with(' ') {
                return Some(strip_scene_number(first));
            }
        }
    }
    None
}

fn strip_scene_number(s: &str) -> String {
    // `INT. CASA - DIA #12A#`
    let s = s.trim();
    if let Some(head) = s.strip_suffix('#') {
        if let Some(i) = head.rfind('#') {
            return head[..i].trim().to_string();
        }
    }
    s.to_string()
}

fn transition(lines: &[&str]) -> Option<String> {
    if lines.len() != 1 {
        return None;
    }
    let l = lines[0].trim();
    if let Some(rest) = l.strip_prefix('>') {
        if !l.ends_with('<') {
            return Some(rest.trim().to_string());
        }
        return None;
    }
    let letters: Vec<char> = l.chars().filter(|c| c.is_alphabetic()).collect();
    if l.ends_with("TO:") && !letters.is_empty() && letters.iter().all(|c| c.is_uppercase()) {
        return Some(l.to_string());
    }
    None
}

fn character_cue<'a>(lines: &[&'a str]) -> Option<(String, Vec<&'a str>)> {
    if lines.len() < 2 {
        // `@nome` sozinho também é personagem, mas sem fala não há o que importar
        return None;
    }
    let first = lines[0].trim();
    let (raw, forced) = match first.strip_prefix('@') {
        Some(r) => (r.trim(), true),
        None => (first, false),
    };
    let raw = raw.trim_end_matches('^').trim();
    if raw.is_empty() {
        return None;
    }
    if !forced {
        // tudo maiúsculas (ignorando a extensão entre parênteses) e pelo menos uma letra
        let name_part = raw.split('(').next().unwrap_or("").trim();
        let letters: Vec<char> = name_part.chars().filter(|c| c.is_alphabetic()).collect();
        if letters.is_empty() || !letters.iter().all(|c| c.is_uppercase()) {
            return None;
        }
        if first.starts_with('!') || first.starts_with('.') || first.starts_with('>') {
            return None;
        }
    }
    Some((clean_inline(raw), lines[1..].to_vec()))
}

/// Tira o realce (`*it*`, `**bold**`, `_sublinhado_`) e as barras de escape.
pub fn clean_inline(s: &str) -> String {
    const ESC_UNDERSCORE: char = '\u{e000}';
    let mut tmp = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '\\' if i + 1 < chars.len() && matches!(chars[i + 1], '*' | '_' | '\\') => {
                tmp.push(if chars[i + 1] == '_' {
                    ESC_UNDERSCORE
                } else {
                    chars[i + 1]
                });
                i += 2;
            }
            '*' => i += 1,
            c => {
                tmp.push(c);
                i += 1;
            }
        }
    }
    strip_underline(&tmp)
        .replace(ESC_UNDERSCORE, "_")
        .trim()
        .to_string()
}

/// `_texto_` só é sublinhado se abre depois de um não-alfanumérico e fecha antes de um não-alfanumérico
/// (assim `snake_case` fica como está).
fn strip_underline(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < c.len() {
        if c[i] == '_'
            && (i == 0 || !c[i - 1].is_alphanumeric())
            && c.get(i + 1)
                .is_some_and(|n| !n.is_whitespace() && *n != '_')
        {
            let close = (i + 2..c.len()).find(|&j| {
                c[j] == '_'
                    && !c[j - 1].is_whitespace()
                    && c.get(j + 1).is_none_or(|n| !n.is_alphanumeric())
            });
            if let Some(j) = close {
                out.extend(&c[i + 1..j]);
                i = j + 1;
                continue;
            }
        }
        out.push(c[i]);
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> Parsed {
        parse(s, ScriptKind::Film, "fallback")
    }

    #[test]
    fn title_page_scenes_and_dialogue() {
        let r = p("Title: _Maré_\nAuthor: Ana\n\nEXT. CAIS - DIA\n\nO vento levanta as velas.\n\nANA\n(baixo)\nChegámos tarde.\nDemais.\n\nRUI (V.O.)\nNunca é tarde.\n\nCUT TO:\n\nINT. TASCA - NOITE\n\nSilêncio.\n");
        assert_eq!(r.script.name, "Maré");
        assert_eq!(r.script.units.len(), 2);
        let k: Vec<_> = r.script.units[0]
            .blocks
            .iter()
            .map(|b| (b.kind.as_str(), b.text.as_str()))
            .collect();
        assert_eq!(
            k,
            vec![
                ("heading", "EXT. CAIS - DIA"),
                ("action", "O vento levanta as velas."),
                ("character", "ANA"),
                ("parenthetical", "(baixo)"),
                ("dialogue", "Chegámos tarde. Demais."),
                ("character", "RUI (V.O.)"),
                ("dialogue", "Nunca é tarde."),
                ("transition", "CUT TO:"),
            ]
        );
        assert_eq!(r.script.units[1].title, "INT. TASCA - NOITE");
    }

    #[test]
    fn forced_elements_notes_and_comments() {
        let r = p(".MONTAGEM\n\n!INT. isto é ação\n\n@mcCoy\nDiga lá. [[nota]]\n\n/* escondido\n\nainda escondido */\n\n> FADE OUT.\n\n> centrado <\n\n===\n\n# Ato 1\n\n= sinopse\n");
        let kinds: Vec<_> = r
            .script
            .units
            .iter()
            .flat_map(|u| u.blocks.iter())
            .map(|b| (b.kind.as_str(), b.text.as_str()))
            .collect();
        assert_eq!(
            kinds,
            vec![
                ("heading", "MONTAGEM"),
                ("action", "INT. isto é ação"),
                ("character", "mcCoy"),
                ("dialogue", "Diga lá."),
                ("transition", "FADE OUT."),
                ("action", "centrado"),
            ]
        );
    }

    #[test]
    fn text_before_first_scene_and_no_title() {
        let r = p("Era uma vez.\n\nEXT. RUA - DIA\n\nChove.\n");
        assert_eq!(r.script.name, "fallback");
        assert_eq!(r.script.units[0].title, "Início");
        assert_eq!(r.script.units.len(), 2);
    }

    #[test]
    fn lowercase_line_is_not_a_character() {
        let r = p("EXT. RUA - DIA\n\nMaria\nolha\n");
        let k: Vec<_> = r.script.units[0]
            .blocks
            .iter()
            .map(|b| b.kind.as_str())
            .collect();
        assert_eq!(k, vec!["heading", "action"]);
    }

    #[test]
    fn inline_markup_is_cleaned() {
        assert_eq!(
            clean_inline("**negrito** e *itálico* e _sublinhado_ e snake_case"),
            "negrito e itálico e sublinhado e snake_case"
        );
        assert_eq!(clean_inline(r"2 \* 3"), "2 * 3");
        assert_eq!(clean_inline(r"snake\_case e _real_."), "snake_case e real.");
        assert_eq!(clean_inline("_aberto sem fecho"), "_aberto sem fecho");
    }

    #[test]
    fn scene_numbers_are_dropped() {
        let r = p("INT. CASA - DIA #12A#\n\nx\n");
        assert_eq!(r.script.units[0].blocks[0].text, "INT. CASA - DIA");
    }
}
