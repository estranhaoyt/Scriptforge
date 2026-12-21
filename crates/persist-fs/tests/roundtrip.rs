use domain::*;
use persist_fs::FolderRepo;
use store::{ProjectRepository, Store};

fn id(n: u128) -> Id {
    Id::from_u128(n)
}

/// Critério de aceitação da Fase 0: criar, renomear, desfazer, gravar e reabrir dá o mesmo estado.
#[test]
fn save_reopen_gives_same_state_including_undo_effects() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::create(FolderRepo::new(dir.path()), "Meu filme").unwrap();

    let bytes = b"fake png bytes";
    let hash = s.put_asset(bytes).unwrap();

    s.transaction(vec![
        Command::CreateCharacter {
            id: id(1),
            name: "Maria".into(),
        },
        Command::AddMedia {
            id: id(2),
            hash: hash.clone(),
            name: "ref.png".into(),
            mime: "image/png".into(),
        },
        Command::AddToGallery {
            character: id(1),
            media: id(2),
            section: GallerySection::Expressions,
        },
        Command::CreateScript {
            id: id(3),
            name: "Guião".into(),
            kind: ScriptKind::Film,
        },
        Command::AddUnit {
            script: id(3),
            unit: id(4),
            title: "INT. CASA".into(),
        },
        Command::AddBlock {
            script: id(3),
            unit: id(4),
            block: id(5),
            kind: "dialogue".into(),
            content: vec![
                Inline::Ref { target: id(1) },
                Inline::Text {
                    text: ": Olá".into(),
                },
            ],
        },
    ])
    .unwrap();
    s.dispatch(Command::Rename {
        id: id(1),
        name: "Maria José".into(),
    })
    .unwrap();
    s.dispatch(Command::Rename {
        id: id(1),
        name: "Engano".into(),
    })
    .unwrap();
    s.undo().unwrap(); // volta a "Maria José"
    let expected = s.project().clone();
    drop(s);

    let reopened = Store::open(FolderRepo::new(dir.path())).unwrap();
    assert_eq!(reopened.project(), &expected);
    match reopened.project().resolve(id(1)) {
        Resolved::Live(e) => assert_eq!(e.name(), "Maria José"),
        other => panic!("{other:?}"),
    }
    assert_eq!(reopened.project().backlinks(id(1)).len(), 1);
    assert_eq!(reopened.repo().get_asset(&hash).unwrap(), bytes);
}

#[test]
fn undoing_a_creation_removes_the_file_and_assets_dedupe() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::create(FolderRepo::new(dir.path()), "p").unwrap();
    s.dispatch(Command::CreateLocation {
        id: id(1),
        name: "Casa".into(),
    })
    .unwrap();
    let file = dir.path().join("locations").join(format!("{}.json", id(1)));
    assert!(file.exists());
    s.undo().unwrap();
    assert!(!file.exists());

    let h1 = s.put_asset(b"same").unwrap();
    let h2 = s.put_asset(b"same").unwrap();
    assert_eq!(h1, h2);
    let count = std::fs::read_dir(dir.path().join("assets"))
        .unwrap()
        .count();
    assert_eq!(count, 1);
}

#[test]
fn rejects_path_traversal_and_interrupted_writes_are_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::create(FolderRepo::new(dir.path()), "p").unwrap();
    assert!(s.repo().get_asset("../../etc/passwd").is_err());
    s.dispatch(Command::CreateNote {
        id: id(1),
        title: "N".into(),
    })
    .unwrap();
    // Simula um crash a meio de uma escrita: sobra um .tmp que não pode estragar o load.
    std::fs::write(dir.path().join("notes").join("lixo.tmp"), b"{").unwrap();
    assert!(Store::open(FolderRepo::new(dir.path())).is_ok());
}

#[test]
fn corrupt_entity_file_is_reported_not_swallowed() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::create(FolderRepo::new(dir.path()), "p").unwrap();
    s.dispatch(Command::CreateNote {
        id: id(1),
        title: "N".into(),
    })
    .unwrap();
    std::fs::write(
        dir.path().join("notes").join(format!("{}.json", id(1))),
        b"{ nope",
    )
    .unwrap();
    assert!(Store::open(FolderRepo::new(dir.path())).is_err());
}
