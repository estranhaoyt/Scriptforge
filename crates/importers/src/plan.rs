use domain::ScriptKind;

/// Resultado neutro de qualquer importador. Não tem IDs nem referências: quem aplica
/// (o `app-core`) é que liga nomes a entidades e cria tudo numa só transação.
#[derive(Debug, Default)]
pub struct ImportPlan {
    pub scripts: Vec<PlanScript>,
    pub characters: Vec<PlanEntity>,
    pub locations: Vec<PlanEntity>,
    pub notes: Vec<PlanNote>,
    pub warnings: Vec<String>,
}

#[derive(Debug)]
pub struct PlanScript {
    pub name: String,
    pub kind: ScriptKind,
    pub units: Vec<PlanUnit>,
}

#[derive(Debug)]
pub struct PlanUnit {
    pub title: String,
    pub blocks: Vec<PlanBlock>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanBlock {
    pub kind: String,
    pub text: String,
}

#[derive(Debug, Default)]
pub struct PlanEntity {
    pub name: String,
    pub description: String,
    pub images: Vec<PlanImage>,
}

#[derive(Debug)]
pub struct PlanImage {
    pub name: String,
    pub mime: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug)]
pub struct PlanNote {
    pub title: String,
    pub body: String,
}

impl PlanScript {
    pub fn block_count(&self) -> usize {
        self.units.iter().map(|u| u.blocks.len()).sum()
    }
    pub fn word_count(&self) -> usize {
        self.units
            .iter()
            .flat_map(|u| &u.blocks)
            .map(|b| b.text.split_whitespace().count())
            .sum()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("ficheiro vazio")]
    Empty,
    #[error("não é um projeto Starc válido: {0}")]
    NotStarc(String),
    #[error("não é um ficheiro Final Draft (.fdx) válido: {0}")]
    NotFdx(String),
    #[error("o ficheiro não é texto UTF-8 legível")]
    NotText,
    #[error("erro ao ler o ficheiro: {0}")]
    Io(String),
}

/// Reconhece o tipo de imagem pelos primeiros bytes (os ficheiros do Starc não guardam o tipo).
pub fn sniff_image_mime(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some("image/png")
    } else if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if b.starts_with(b"GIF8") {
        Some("image/gif")
    } else if b.len() > 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some("image/webp")
    } else if b.starts_with(b"BM") {
        Some("image/bmp")
    } else {
        None
    }
}
