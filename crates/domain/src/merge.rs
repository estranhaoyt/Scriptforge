//! Fusão a três vias do texto de um bloco, para quando duas pessoas escrevem no mesmo bloco ao mesmo tempo.
//!
//! O conteúdo de um bloco é uma sequência de caracteres e menções (cada menção é um átomo). Compara-se
//! cada versão com a base e descobre-se o trecho que mudou (prefixo e sufixo comuns). Se os trechos não se
//! tocam, aplicam-se os dois. Se se sobrepõem (as duas mexeram exatamente no mesmo sítio), mantém-se tudo o
//! que as duas escreveram, uma a seguir à outra: nunca se perde texto novo, mas num mesmo trecho as letras
//! novas podem ficar intercaladas. Só se descartam apagamentos da segunda pessoa que ficam fora do trecho
//! da primeira.

use crate::{Id, Inline};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tok {
    Ch(char),
    Ref(Id),
}

fn tokens(content: &[Inline]) -> Vec<Tok> {
    let mut out = Vec::new();
    for i in content {
        match i {
            Inline::Text { text } => out.extend(text.chars().map(Tok::Ch)),
            Inline::Ref { target } => out.push(Tok::Ref(*target)),
        }
    }
    out
}

fn inlines(toks: &[Tok]) -> Vec<Inline> {
    let mut out: Vec<Inline> = Vec::new();
    let mut text = String::new();
    for t in toks {
        match t {
            Tok::Ch(c) => text.push(*c),
            Tok::Ref(id) => {
                if !text.is_empty() {
                    out.push(Inline::Text {
                        text: std::mem::take(&mut text),
                    });
                }
                out.push(Inline::Ref { target: *id });
            }
        }
    }
    if !text.is_empty() {
        out.push(Inline::Text { text });
    }
    out
}

/// Junta textos vizinhos e tira vazios: duas formas de escrever o mesmo conteúdo ficam iguais.
pub fn normalize(content: &[Inline]) -> Vec<Inline> {
    inlines(&tokens(content))
}

/// O único trecho que mudou: posição inicial e final na base, e o que ficou no lugar.
fn hunk(base: &[Tok], new: &[Tok]) -> (usize, usize, Vec<Tok>) {
    let max = base.len().min(new.len());
    let mut p = 0;
    while p < max && base[p] == new[p] {
        p += 1;
    }
    let mut s = 0;
    while s < max - p && base[base.len() - 1 - s] == new[new.len() - 1 - s] {
        s += 1;
    }
    (p, base.len() - s, new[p..new.len() - s].to_vec())
}

/// `base`: o que as duas pessoas viam. `ours`: o que já está gravado (a escrita que chegou primeiro).
/// `theirs`: a escrita que acabou de chegar, feita sobre `base`.
pub fn merge3(base: &[Inline], ours: &[Inline], theirs: &[Inline]) -> Vec<Inline> {
    let (b, o, t) = (tokens(base), tokens(ours), tokens(theirs));
    if o == b || o == t {
        return inlines(&t);
    }
    if t == b {
        return inlines(&o);
    }
    let (a1, a2, x) = hunk(&b, &o);
    let (b1, b2, y) = hunk(&b, &t);
    let mut out: Vec<Tok> = Vec::new();
    if a2 <= b1 {
        // a nossa mudança vem antes e não toca na outra
        out.extend_from_slice(&b[..a1]);
        out.extend(x);
        out.extend_from_slice(&b[a2..b1]);
        out.extend(y);
        out.extend_from_slice(&b[b2..]);
    } else if b2 <= a1 {
        out.extend_from_slice(&b[..b1]);
        out.extend(y);
        out.extend_from_slice(&b[b2..a1]);
        out.extend(x);
        out.extend_from_slice(&b[a2..]);
    } else {
        // sobrepõem-se: ficam as duas escritas, uma a seguir à outra
        out.extend_from_slice(&b[..a1]);
        out.extend(x.clone());
        if y != x {
            out.extend(y);
        }
        out.extend_from_slice(&b[a2..]);
    }
    inlines(&out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: &str) -> Vec<Inline> {
        vec![Inline::Text { text: s.into() }]
    }
    fn text(c: &[Inline]) -> String {
        c.iter()
            .map(|i| match i {
                Inline::Text { text } => text.clone(),
                Inline::Ref { .. } => "@".into(),
            })
            .collect()
    }
    fn m(base: &str, ours: &str, theirs: &str) -> String {
        text(&merge3(&t(base), &t(ours), &t(theirs)))
    }

    #[test]
    fn identical_or_one_sided_changes() {
        assert_eq!(m("olá", "olá", "olá"), "olá");
        assert_eq!(m("olá", "olá mundo", "olá"), "olá mundo");
        assert_eq!(m("olá", "olá", "olá mundo"), "olá mundo");
        assert_eq!(m("olá", "olá!", "olá!"), "olá!");
    }

    #[test]
    fn disjoint_edits_both_apply() {
        // uma pessoa escreve no início, a outra no fim
        assert_eq!(m("meio", "ANTES meio", "meio DEPOIS"), "ANTES meio DEPOIS");
        assert_eq!(m("meio", "meio DEPOIS", "ANTES meio"), "ANTES meio DEPOIS");
        // uma apaga uma palavra, a outra corrige outra
        assert_eq!(
            m(
                "um dois três quatro",
                "um três quatro",
                "um dois três QUATRO"
            ),
            "um três QUATRO"
        );
    }

    #[test]
    fn inserts_at_the_same_spot_keep_both_in_arrival_order() {
        assert_eq!(m("ab", "aXb", "aYb"), "aXYb");
        assert_eq!(m("ab", "aYb", "aXb"), "aYXb");
    }

    #[test]
    fn overlapping_replacements_never_lose_new_text() {
        // as duas pessoas trocam a mesma palavra: as letras novas de ambas ficam (podem ficar intercaladas)
        let r = m("o gato preto", "o cão preto", "o rato preto");
        assert!(
            r.contains("cã") && r.contains('r') && !r.contains("gato"),
            "{r}"
        );
        // trocas em palavras diferentes nunca se misturam
        assert_eq!(
            m("o gato preto", "o cão preto", "o gato branco"),
            "o cão branco"
        );
        // um apaga tudo, o outro escreve no meio: o texto novo sobrevive
        let r = m("abcdef", "", "abcXdef");
        assert!(r.contains('X'), "{r}");
    }

    #[test]
    fn adjacent_edits_apply_both() {
        assert_eq!(m("abcdef", "ABcdef", "abcdEF"), "ABcdEF");
        // a termina onde b começa
        assert_eq!(m("abcd", "abXd", "abcY"), "abXY");
    }

    #[test]
    fn mentions_are_atoms_and_survive() {
        let id = Id::new();
        let with_ref = |a: &str, b: &str| {
            vec![
                Inline::Text { text: a.into() },
                Inline::Ref { target: id },
                Inline::Text { text: b.into() },
            ]
        };
        let base = with_ref("fala com ", " agora");
        let ours = with_ref("fala com ", " agora mesmo");
        let theirs = with_ref("Ela fala com ", " agora");
        let r = merge3(&base, &ours, &theirs);
        assert_eq!(r, with_ref("Ela fala com ", " agora mesmo"));
    }

    #[test]
    fn normalize_makes_equivalent_forms_equal() {
        let a = vec![
            Inline::Text { text: "ab".into() },
            Inline::Text { text: "cd".into() },
            Inline::Text { text: "".into() },
        ];
        assert_eq!(normalize(&a), t("abcd"));
    }

    #[test]
    fn merge_is_total_on_random_edits() {
        // propriedade: nunca entra em pânico e o resultado contém sempre todo o texto inserido por ambos
        let words = ["", "a", "bc", "def", "ghij", "olá mundo"];
        for w1 in words {
            for w2 in words {
                for pos1 in 0..=4usize {
                    for pos2 in 0..=4usize {
                        let base = "0123";
                        let ins = |pos: usize, w: &str| {
                            let (l, r) = base.split_at(pos);
                            format!("{l}{w}{r}")
                        };
                        let r = m(base, &ins(pos1, w1), &ins(pos2, w2));
                        assert!(
                            r.contains(w1) && r.contains(w2),
                            "{base} {pos1}:{w1} {pos2}:{w2} -> {r}"
                        );
                        // só inserções: os caracteres da base mantêm-se pela mesma ordem
                        let kept: String = r
                            .chars()
                            .filter(|c| base.contains(*c) && c.is_ascii_digit())
                            .collect();
                        assert_eq!(kept, base, "{r}");
                    }
                }
            }
        }
    }
}
