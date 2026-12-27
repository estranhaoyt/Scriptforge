use domain::ScriptKind;
use rusqlite::Connection;

#[test]
fn imports_a_synthetic_starc_project() {
    let plan = importers::starc::parse(&importers::fixture::synthetic_starc()).unwrap();

    assert_eq!(plan.scripts.len(), 2);
    let film = &plan.scripts[0];
    assert_eq!(
        film.name, "Mar&é",
        "o nome vem da árvore, com entidades XML resolvidas"
    );
    assert_eq!(film.kind, ScriptKind::Film);
    assert_eq!(film.units.len(), 2);
    assert_eq!(film.units[0].title, "EXT. CAIS - DIA");
    let kinds: Vec<_> = film.units[0]
        .blocks
        .iter()
        .map(|b| (b.kind.as_str(), b.text.as_str()))
        .collect();
    assert_eq!(
        kinds,
        vec![
            ("heading", "EXT. CAIS - DIA"),
            ("action", "O vento levanta as velas."),
            ("character", "MARIA"),
            ("dialogue", "Chegámos tarde & cansados."),
            ("character", "ZÉ (V.O.)"),
            ("dialogue", "Nunca é tarde."),
        ]
    );

    let comic = &plan.scripts[1];
    assert_eq!(comic.name, "Tiras");
    assert_eq!(comic.kind, ScriptKind::Comic);
    assert_eq!(comic.units[0].title, "PÁGINA 1");
    assert_eq!(comic.units[0].blocks.len(), 4);

    assert_eq!(plan.characters.len(), 1);
    let maria = &plan.characters[0];
    assert_eq!(maria.name, "Maria");
    assert_eq!(
        maria.description,
        "Capitã do cais.\n\nVolta & meia desaparece."
    );
    assert_eq!(
        maria.images.len(),
        1,
        "só a imagem válida entra; o resto é ignorado"
    );
    assert_eq!(maria.images[0].mime, "image/png");

    assert_eq!(plan.locations[0].name, "Cais");
    assert_eq!(plan.locations[0].description, "Porto velho");

    assert_eq!(plan.notes.len(), 1);
    assert_eq!(plan.notes[0].title, "Ideias");
    assert_eq!(
        plan.notes[0].body,
        "# Ideias\n\nUma tempestade.\n\nUm farol."
    );

    assert!(plan.warnings.iter().any(|w| w.contains("mapas mentais")));
}

#[test]
fn a_sqlite_file_that_is_not_starc_is_rejected() {
    let c = Connection::open_in_memory().unwrap();
    c.execute_batch("CREATE TABLE x (a); INSERT INTO x VALUES (1);")
        .unwrap();
    let bytes = c.serialize(rusqlite::DatabaseName::Main).unwrap().to_vec();
    let e = importers::starc::parse(&bytes).unwrap_err();
    assert!(
        e.to_string().contains("Starc") || e.to_string().contains("starc"),
        "{e}"
    );
}
