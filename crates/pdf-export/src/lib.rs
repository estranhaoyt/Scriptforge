//! Exportação para PDF, sem dependências: A4, Courier (uma das 14 fontes padrão do PDF, por isso
//! nada é embebido), texto em WinAnsi (acentos do português incluídos). O formato do bloco decide
//! a margem e a largura, como num guião normal.

use domain::{Entity, Id, Inline, Project, Resolved};
use thiserror::Error;

#[derive(Debug, Error, PartialEq)]
pub enum PdfError {
    #[error("a entidade não é um guião")]
    NotAScript,
}

const MARGIN_L: f64 = 108.0; // 1,5"
const MARGIN_R: f64 = 72.0;
const MARGIN_T: f64 = 72.0;
const MARGIN_B: f64 = 72.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paper {
    A4,
    Letter,
}

/// Opções da exportação. Os valores por omissão são os de sempre: A4, corpo 12, folha de rosto e números.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PdfOptions {
    pub paper: Paper,
    /// Corpo da letra em pontos (Courier); limitado a 8–16.
    pub font_size: f64,
    pub title_page: bool,
    pub page_numbers: bool,
}

impl Default for PdfOptions {
    fn default() -> Self {
        PdfOptions {
            paper: Paper::A4,
            font_size: 12.0,
            title_page: true,
            page_numbers: true,
        }
    }
}

/// Medidas derivadas das opções. As larguras dos blocos contam-se em colunas de Courier (0,6 × corpo),
/// por isso o desenho mantém as proporções com qualquer tamanho de letra.
#[derive(Clone, Copy)]
struct Geo {
    page_w: f64,
    page_h: f64,
    size: f64,
    lead: f64,
    char_w: f64,
    title_page: bool,
    page_numbers: bool,
}

impl Geo {
    fn new(o: &PdfOptions) -> Geo {
        let size = o.font_size.clamp(8.0, 16.0);
        let (page_w, page_h) = match o.paper {
            Paper::A4 => (595.0, 842.0),
            Paper::Letter => (612.0, 792.0),
        };
        Geo {
            page_w,
            page_h,
            size,
            lead: size,
            char_w: size * 0.6,
            title_page: o.title_page,
            page_numbers: o.page_numbers,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Font {
    Regular,
    Bold,
    Oblique,
}

impl Font {
    fn name(self) -> &'static str {
        match self {
            Font::Regular => "F1",
            Font::Bold => "F2",
            Font::Oblique => "F3",
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Align {
    Left,
    Right,
}

struct Style {
    indent: f64,
    width: f64,
    font: Font,
    upper: bool,
    align: Align,
    /// Linhas em branco antes do bloco (se não estiver colado ao anterior).
    before: usize,
}

fn style_for(kind: &str, g: &Geo) -> Style {
    let full = g.page_w - MARGIN_L - MARGIN_R;
    let c = g.char_w;
    let s = |indent: f64, width: f64, font, upper, align, before| Style {
        indent,
        width,
        font,
        upper,
        align,
        before,
    };
    match kind {
        "heading" | "act_heading" | "take_header" | "cue" => {
            s(0.0, full, Font::Bold, true, Align::Left, 2)
        }
        "panel" | "visual" => s(0.0, full, Font::Bold, false, Align::Left, 1),
        "character" => s(
            22.0 * c,
            full - 22.0 * c,
            Font::Regular,
            true,
            Align::Left,
            1,
        ),
        "dialogue" | "line" | "thought" | "narration" => {
            s(10.0 * c, 35.0 * c, Font::Regular, false, Align::Left, 0)
        }
        "parenthetical" | "direction" => {
            s(16.0 * c, 20.0 * c, Font::Oblique, false, Align::Left, 0)
        }
        "transition" => s(0.0, full, Font::Regular, true, Align::Right, 1),
        "sfx" | "music" | "caption" | "on_screen_text" => {
            s(0.0, full, Font::Oblique, false, Align::Left, 1)
        }
        _ => s(0.0, full, Font::Regular, false, Align::Left, 1),
    }
}

struct Page {
    ops: String,
}

struct Writer {
    pages: Vec<Page>,
    y: f64,
    g: Geo,
}

impl Writer {
    fn new(g: Geo) -> Self {
        Writer {
            pages: vec![Page { ops: String::new() }],
            y: g.page_h - MARGIN_T,
            g,
        }
    }

    fn new_page(&mut self) {
        self.pages.push(Page { ops: String::new() });
        self.y = self.g.page_h - MARGIN_T;
    }

    fn room(&self, lines: usize) -> bool {
        self.y - (lines as f64) * self.g.lead >= MARGIN_B - 0.01
    }

    fn line(&mut self, text: &str, x: f64, font: Font) {
        let page = self.pages.last_mut().unwrap();
        page.ops.push_str(&format!(
            "BT /{} {} Tf {:.2} {:.2} Td ({}) Tj ET\n",
            font.name(),
            self.g.size,
            x,
            self.y - self.g.size,
            escape(text)
        ));
        self.y -= self.g.lead;
    }
}

fn win_ansi(c: char) -> u8 {
    match c {
        ' '..='~' => c as u8,
        '\u{a0}'..='\u{ff}' => c as u32 as u8,
        '€' => 0x80,
        '…' => 0x85,
        '‘' => 0x91,
        '’' => 0x92,
        '“' => 0x93,
        '”' => 0x94,
        '•' => 0x95,
        '–' => 0x96,
        '—' => 0x97,
        _ => b'?',
    }
}

/// Texto em WinAnsi, com `\`, `(` e `)` escapados, em octal para o que não é ASCII visível.
fn escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match win_ansi(c) {
            b'\\' => out.push_str("\\\\"),
            b'(' => out.push_str("\\("),
            b')' => out.push_str("\\)"),
            b if (0x20..0x7f).contains(&b) => out.push(b as char),
            b => out.push_str(&format!("\\{:03o}", b)),
        }
    }
    out
}

/// Parte o texto em linhas de no máximo `cols` caracteres, sem cortar palavras (palavras maiores que a linha são cortadas).
fn wrap(text: &str, cols: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for para in text.split('\n') {
        let mut cur = String::new();
        for word in para.split_whitespace() {
            let mut word = word.to_string();
            while word.chars().count() > cols {
                if !cur.is_empty() {
                    lines.push(std::mem::take(&mut cur));
                }
                let head: String = word.chars().take(cols).collect();
                word = word.chars().skip(cols).collect();
                lines.push(head);
            }
            let need = if cur.is_empty() {
                0
            } else {
                cur.chars().count() + 1
            } + word.chars().count();
            if need > cols && !cur.is_empty() {
                lines.push(std::mem::take(&mut cur));
            }
            if !cur.is_empty() {
                cur.push(' ');
            }
            cur.push_str(&word);
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
    }
    lines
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

/// Número de páginas de texto (sem a folha de rosto) que o PDF exportado terá.
/// Usa o mesmo motor de paginação da exportação, por isso as duas contagens coincidem sempre.
pub fn count_pages(project: &Project, script: Id) -> Result<usize, PdfError> {
    count_pages_with(project, script, &PdfOptions::default())
}

pub fn count_pages_with(
    project: &Project,
    script: Id,
    opts: &PdfOptions,
) -> Result<usize, PdfError> {
    let (_, w) = layout(project, script, opts)?;
    // com folha de rosto a primeira página não conta; uma última página sem nenhuma linha também não
    let body = w.pages.len().saturating_sub(usize::from(w.g.title_page));
    let last_empty = w.pages.last().is_some_and(|p| p.ops.is_empty());
    Ok(if last_empty && body > 0 {
        body - 1
    } else {
        body
    })
}

pub fn export(project: &Project, script: Id) -> Result<Vec<u8>, PdfError> {
    export_with(project, script, &PdfOptions::default())
}

pub fn export_with(project: &Project, script: Id, opts: &PdfOptions) -> Result<Vec<u8>, PdfError> {
    let (name, w) = layout(project, script, opts)?;
    Ok(build_pdf(&name, w.pages, &w.g))
}

fn layout(project: &Project, script: Id, opts: &PdfOptions) -> Result<(String, Writer), PdfError> {
    let s = match project.resolve(script) {
        Resolved::Live(Entity::Script(s)) | Resolved::Trashed(Entity::Script(s)) => s,
        _ => return Err(PdfError::NotAScript),
    };
    let g = Geo::new(opts);
    let mut w = Writer::new(g);

    // Folha de rosto (opcional)
    if g.title_page {
        w.y = g.page_h * 0.58;
        let cols = ((g.page_w - MARGIN_L - MARGIN_R) / g.char_w).floor() as usize;
        for l in wrap(&s.name.to_uppercase(), cols.clamp(8, 40)) {
            let x = (g.page_w - l.chars().count() as f64 * g.char_w) / 2.0;
            w.line(&l, x, Font::Bold);
        }
        w.new_page();
    }

    for unit in &s.units {
        // Se a unidade não abre com cabeçalho, o título aparece como cabeçalho.
        let opens_with_heading = unit
            .blocks
            .first()
            .map(|b| {
                matches!(
                    b.kind.as_str(),
                    "heading" | "act_heading" | "take_header" | "cue"
                )
            })
            .unwrap_or(false);
        let mut items: Vec<(String, String)> = Vec::new();
        if !opens_with_heading && !unit.title.trim().is_empty() {
            items.push(("heading".into(), unit.title.clone()));
        }
        for b in &unit.blocks {
            let t = flatten(project, &b.content);
            if !t.is_empty() {
                items.push((b.kind.clone(), t));
            }
        }
        let mut prev: Option<String> = None;
        for (i, (kind, text)) in items.iter().enumerate() {
            let st = style_for(kind, &g);
            let text = if st.upper {
                text.to_uppercase()
            } else {
                text.clone()
            };
            let text = if kind == "parenthetical" && !text.starts_with('(') {
                format!("({text})")
            } else {
                text
            };
            let cols = ((st.width / g.char_w).floor() as usize).max(8);
            let lines = wrap(&text, cols);
            if lines.is_empty() {
                continue;
            }
            // fala colada à personagem/parênteses que a antecede
            let glued = matches!(
                kind.as_str(),
                "dialogue" | "line" | "thought" | "parenthetical"
            ) && matches!(
                prev.as_deref(),
                Some("character" | "parenthetical" | "dialogue")
            );
            let blanks = if prev.is_none() || glued {
                0
            } else {
                st.before
            };
            // cabeçalhos e personagens não ficam sozinhos no fim da página
            let keep_with_next = matches!(
                kind.as_str(),
                "heading" | "act_heading" | "character" | "take_header" | "cue"
            );
            let next_lines = if keep_with_next {
                items.get(i + 1).map(|_| 2).unwrap_or(0)
            } else {
                0
            };
            let need = blanks
                + lines
                    .len()
                    .min(if keep_with_next { lines.len() } else { 2 })
                    .max(1)
                + next_lines;
            if !w.room(need) {
                w.new_page();
            } else {
                w.y -= blanks as f64 * g.lead;
            }
            for l in &lines {
                if !w.room(1) {
                    w.new_page();
                }
                let x = match st.align {
                    Align::Left => MARGIN_L + st.indent,
                    Align::Right => g.page_w - MARGIN_R - l.chars().count() as f64 * g.char_w,
                };
                w.line(l, x, st.font);
            }
            prev = Some(kind.clone());
        }
        // pequena folga entre unidades
        w.y -= g.lead;
    }

    Ok((s.name.clone(), w))
}

fn build_pdf(title: &str, mut pages: Vec<Page>, g: &Geo) -> Vec<u8> {
    // Numeração: "1." na primeira página de texto. Com folha de rosto, a 1.ª página não tem número.
    let skip = usize::from(g.title_page);
    if g.page_numbers {
        for (i, p) in pages.iter_mut().enumerate().skip(skip) {
            let label = format!("{}.", i + 1 - skip);
            let x = g.page_w - MARGIN_R - label.len() as f64 * g.char_w;
            p.ops.push_str(&format!(
                "BT /F1 {} Tf {:.2} {:.2} Td ({}) Tj ET\n",
                g.size,
                x,
                g.page_h - 40.0,
                label
            ));
        }
    }
    // objetos: 1 catálogo, 2 páginas, 3-5 fontes, 6 info, depois (página, conteúdo) por página
    let n = pages.len();
    let first_page_obj = 7;
    let kids: String = (0..n)
        .map(|i| format!("{} 0 R", first_page_obj + 2 * i))
        .collect::<Vec<_>>()
        .join(" ");
    let mut objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!("<< /Type /Pages /Kids [{kids}] /Count {n} >>").into_bytes(),
    ];
    for f in ["Courier", "Courier-Bold", "Courier-Oblique"] {
        objs.push(
            format!("<< /Type /Font /Subtype /Type1 /BaseFont /{f} /Encoding /WinAnsiEncoding >>")
                .into_bytes(),
        );
    }
    objs.push(format!("<< /Title ({}) /Producer (ScriptForge) >>", escape(title)).into_bytes());
    for (i, p) in pages.iter().enumerate() {
        let content_obj = first_page_obj + 2 * i + 1;
        objs.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << /Font << /F1 3 0 R /F2 4 0 R /F3 5 0 R >> >> /Contents {content_obj} 0 R >>",
                g.page_w, g.page_h
            )
            .into_bytes(),
        );
        let mut c = format!("<< /Length {} >>\nstream\n", p.ops.len()).into_bytes();
        c.extend_from_slice(p.ops.as_bytes());
        c.extend_from_slice(b"endstream");
        objs.push(c);
    }

    let mut out = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut offsets = Vec::with_capacity(objs.len());
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offsets {
        out.extend_from_slice(format!("{:010} 00000 n \n", o).as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R /Info 6 0 R >>\nstartxref\n{}\n%%EOF\n",
            objs.len() + 1,
            xref
        )
        .as_bytes(),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::{Block, Command, ScriptKind, Unit};

    fn project_with_script() -> (Project, Id) {
        let mut p = Project::new("t");
        let ana = Id::new();
        let sc = Id::new();
        p.apply(&Command::CreateCharacter {
            id: ana,
            name: "Ana Maria".into(),
        })
        .unwrap();
        p.apply(&Command::CreateScript {
            id: sc,
            name: "Maré (versão 2)".into(),
            kind: ScriptKind::Film,
        })
        .unwrap();
        let blk = |kind: &str, content: Vec<Inline>| Block {
            id: Id::new(),
            kind: kind.into(),
            content,
            tc: None,
        };
        let t = |s: &str| Inline::Text { text: s.into() };
        let mut blocks = vec![
            blk("heading", vec![t("EXT. CAIS - DIA")]),
            blk(
                "action",
                vec![t(
                    "Ação com acentos: ção, ñ, “aspas” e \\ barra (parêntesis).",
                )],
            ),
        ];
        for i in 0..80 {
            blocks.push(blk("character", vec![Inline::Ref { target: ana }]));
            blocks.push(blk("dialogue", vec![t(&format!("Fala número {i} que é suficientemente longa para ocupar mais do que uma linha na página."))]));
        }
        p.apply(&Command::SetUnits {
            script: sc,
            units: vec![Unit {
                id: Id::new(),
                title: "Cena".into(),
                blocks,
            }],
        })
        .unwrap();
        (p, sc)
    }

    #[test]
    fn produces_a_structurally_valid_pdf_with_many_pages() {
        let (p, sc) = project_with_script();
        let pdf = export(&p, sc).unwrap();
        assert!(pdf.starts_with(b"%PDF-1.4"));
        assert!(pdf.ends_with(b"%%EOF\n"));
        let text = String::from_utf8_lossy(&pdf);
        let pages = text.matches("/Type /Page ").count();
        assert!(
            pages > 3,
            "80 falas devem ocupar várias páginas, há {pages}"
        );
        assert!(text.contains(&format!("/Count {pages}")));
        assert!(
            text.contains("ANA MARIA"),
            "a personagem aparece com o nome da ficha, em maiúsculas"
        );
        assert!(
            text.contains("\\\\ barra \\(parêntesis\\)") || text.contains("\\\\ barra \\(par"),
            "escapes de \\ e ( )"
        );
        // o xref aponta para o sítio certo
        let xref_pos: usize = text
            .rsplit("startxref\n")
            .next()
            .unwrap()
            .lines()
            .next()
            .unwrap()
            .parse()
            .unwrap();
        assert!(pdf[xref_pos..].starts_with(b"xref"));
    }

    #[test]
    fn wraps_and_rejects_non_scripts() {
        assert_eq!(
            wrap("um dois três quatro", 9),
            vec!["um dois", "três", "quatro"]
        );
        assert_eq!(
            wrap("supercalifragilistico", 8),
            vec!["supercal", "ifragili", "stico"]
        );
        let (p, _) = project_with_script();
        assert_eq!(export(&p, Id::new()).unwrap_err(), PdfError::NotAScript);
    }

    #[test]
    fn winansi_maps_portuguese_and_typographic_chars() {
        assert_eq!(win_ansi('ã'), 0xe3);
        assert_eq!(win_ansi('Ç'), 0xc7);
        assert_eq!(win_ansi('—'), 0x97);
        assert_eq!(win_ansi('猫'), b'?');
    }

    #[test]
    fn count_pages_matches_the_exported_pdf() {
        let t = |s: &str| Inline::Text { text: s.into() };
        let (mut p, sc) = project_with_script();
        // um guião vazio: só a folha de rosto, zero páginas de texto
        let empty = Id::new();
        p.apply(&Command::CreateScript {
            id: empty,
            name: "Vazio".into(),
            kind: ScriptKind::Film,
        })
        .unwrap();
        assert_eq!(count_pages(&p, empty).unwrap(), 0);
        for n in [1usize, 30, 120, 400] {
            let units = vec![Unit {
                id: Id::new(),
                title: "Cena".into(),
                blocks: (0..n)
                    .map(|i| Block {
                        id: Id::new(),
                        kind: if i % 3 == 0 { "action" } else { "dialogue" }.into(),
                        content: vec![t(
                            "Palavra palavra palavra palavra palavra palavra palavra palavra.",
                        )],
                        tc: None,
                    })
                    .collect(),
            }];
            p.apply(&Command::SetUnits { script: sc, units }).unwrap();
            let pdf = String::from_utf8_lossy(&export(&p, sc).unwrap()).into_owned();
            let in_pdf = pdf.matches("/Type /Page ").count();
            assert_eq!(count_pages(&p, sc).unwrap() + 1, in_pdf, "n = {n}");
        }
        assert_eq!(
            count_pages(&p, Id::new()).unwrap_err(),
            PdfError::NotAScript
        );
    }

    fn long_script(p: &mut Project, sc: Id, n: usize) {
        let t = |s: &str| Inline::Text { text: s.into() };
        let units = vec![Unit {
            id: Id::new(),
            title: "Cena".into(),
            blocks: (0..n)
                .map(|i| Block {
                    id: Id::new(),
                    kind: if i % 3 == 0 { "action" } else { "dialogue" }.into(),
                    content: vec![t(
                        "Palavra palavra palavra palavra palavra palavra palavra palavra.",
                    )],
                    tc: None,
                })
                .collect(),
        }];
        p.apply(&Command::SetUnits { script: sc, units }).unwrap();
    }

    fn pdf_text(p: &Project, sc: Id, o: &PdfOptions) -> String {
        String::from_utf8_lossy(&export_with(p, sc, o).unwrap()).into_owned()
    }

    #[test]
    fn defaults_keep_the_original_output() {
        let (mut p, sc) = project_with_script();
        long_script(&mut p, sc, 40);
        assert_eq!(
            export(&p, sc).unwrap(),
            export_with(&p, sc, &PdfOptions::default()).unwrap()
        );
        let d = pdf_text(&p, sc, &PdfOptions::default());
        assert!(d.contains("/MediaBox [0 0 595 842]"));
        assert!(d.contains("(1.) Tj"));
    }

    #[test]
    fn paper_size_changes_the_media_box() {
        let (mut p, sc) = project_with_script();
        long_script(&mut p, sc, 10);
        let o = PdfOptions {
            paper: Paper::Letter,
            ..PdfOptions::default()
        };
        let l = pdf_text(&p, sc, &o);
        assert!(l.contains("/MediaBox [0 0 612 792]"));
        assert!(!l.contains("/MediaBox [0 0 595 842]"));
    }

    #[test]
    fn font_size_changes_the_page_count_and_the_two_counts_agree() {
        let (mut p, sc) = project_with_script();
        long_script(&mut p, sc, 120);
        let at = |size: f64| PdfOptions {
            font_size: size,
            ..PdfOptions::default()
        };
        let small = count_pages_with(&p, sc, &at(8.0)).unwrap();
        let normal = count_pages_with(&p, sc, &at(12.0)).unwrap();
        let big = count_pages_with(&p, sc, &at(16.0)).unwrap();
        assert!(small < normal && normal < big, "{small} {normal} {big}");
        for size in [8.0, 10.0, 12.0, 14.0, 16.0] {
            let o = at(size);
            let pages = pdf_text(&p, sc, &o).matches("/Type /Page ").count();
            assert_eq!(count_pages_with(&p, sc, &o).unwrap() + 1, pages, "{size}");
        }
        // fora dos limites fica nos limites (8–16)
        assert_eq!(
            count_pages_with(&p, sc, &at(2.0)).unwrap(),
            count_pages_with(&p, sc, &at(8.0)).unwrap()
        );
        assert_eq!(
            count_pages_with(&p, sc, &at(99.0)).unwrap(),
            count_pages_with(&p, sc, &at(16.0)).unwrap()
        );
    }

    #[test]
    fn no_title_page_and_no_numbers() {
        let (mut p, sc) = project_with_script();
        long_script(&mut p, sc, 60);
        let with = PdfOptions::default();
        let without = PdfOptions {
            title_page: false,
            ..with
        };
        let n_with = pdf_text(&p, sc, &with).matches("/Type /Page ").count();
        let n_without = pdf_text(&p, sc, &without).matches("/Type /Page ").count();
        assert_eq!(
            n_with,
            n_without + 1,
            "uma página a menos sem folha de rosto"
        );
        // as páginas de texto são as mesmas nos dois casos
        assert_eq!(
            count_pages_with(&p, sc, &with).unwrap(),
            count_pages_with(&p, sc, &without).unwrap()
        );
        // o nome do guião (em maiúsculas) só aparece, como texto da página, na folha de rosto
        assert!(pdf_text(&p, sc, &with).contains("(MAR"));
        assert!(!pdf_text(&p, sc, &without).contains("(MAR"));
        let nn = PdfOptions {
            page_numbers: false,
            ..with
        };
        let txt = pdf_text(&p, sc, &nn);
        assert!(!txt.contains("(1.) Tj") && !txt.contains("(2.) Tj"));
        assert!(
            pdf_text(&p, sc, &without).contains("(1.) Tj"),
            "a 1.ª página de texto leva o nº 1"
        );
    }
}
