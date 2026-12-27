fn main() {
    let out = std::env::args()
        .nth(1)
        .expect("uso: make_starc_fixture <ficheiro.starc>");
    std::fs::write(&out, importers::fixture::synthetic_starc()).unwrap();
    println!("escrito {out}");
}
