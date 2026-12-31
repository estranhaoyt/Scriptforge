use domain::{Block, Command, Id, Inline, Project, ScriptKind, Unit};

fn main() {
    let out = std::env::args().nth(1).expect("uso: demo <ficheiro.pdf>");
    let mut p = Project::new("demo");
    let (ana, rui, cais, sc) = (Id::new(), Id::new(), Id::new(), Id::new());
    for c in [
        Command::CreateCharacter {
            id: ana,
            name: "Ana".into(),
        },
        Command::CreateCharacter {
            id: rui,
            name: "Rui".into(),
        },
        Command::CreateLocation {
            id: cais,
            name: "Cais".into(),
        },
        Command::CreateScript {
            id: sc,
            name: "Maré".into(),
            kind: ScriptKind::Film,
        },
    ] {
        p.apply(&c).unwrap();
    }
    let t = |s: &str| Inline::Text { text: s.into() };
    let r = |id| Inline::Ref { target: id };
    let b = |k: &str, c: Vec<Inline>| Block {
        id: Id::new(),
        kind: k.into(),
        content: c,
        tc: None,
    };
    let unit = |title: &str, blocks| Unit {
        id: Id::new(),
        title: title.into(),
        blocks,
    };
    let units = vec![
        unit("Chegada", vec![
            b("heading", vec![t("EXT. "), r(cais), t(" - DIA")]),
            b("action", vec![t("O vento levanta as velas. Duas figuras avançam pelo cais deserto, com as malas pesadas e o cansaço de quem viajou toda a noite.")]),
            b("character", vec![r(ana)]),
            b("parenthetical", vec![t("baixo")]),
            b("dialogue", vec![t("Chegámos tarde demais para isto tudo, não achas? Já ninguém nos espera.")]),
            b("character", vec![r(rui), t(" (V.O.)")]),
            b("dialogue", vec![t("Nunca é tarde.")]),
            b("transition", vec![t("CORTA PARA:")]),
        ]),
        unit("Tasca", vec![
            b("heading", vec![t("INT. TASCA - NOITE")]),
            b("action", vec![t("Silêncio. Um copo cai.")]),
        ]),
    ];
    p.apply(&Command::SetUnits { script: sc, units }).unwrap();
    std::fs::write(&out, pdf_export::export(&p, sc).unwrap()).unwrap();
}
