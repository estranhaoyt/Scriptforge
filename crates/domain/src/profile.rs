use serde::{Deserialize, Serialize};

/// Tipo de guião. Cada tipo tem um perfil declarativo (dados, não código).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScriptKind {
    Film,
    Series,
    Dubbing,
    Comic,
    Stage,
    Video,
    Radio,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Profile {
    /// Nome da unidade de estrutura ("Cena", "Take", "Página"...).
    pub unit_label: &'static str,
    /// Tipos de bloco permitidos dentro de uma unidade.
    pub block_kinds: &'static [&'static str],
}

impl Profile {
    pub fn allows(&self, kind: &str) -> bool {
        // "audio" foi o tipo de bloco genérico dos vídeos antes de haver fala e voz off; projetos antigos mantêm-se válidos.
        self.block_kinds.contains(&kind) || (self.unit_label == "Segmento" && kind == "audio")
    }
}

impl ScriptKind {
    pub const ALL: [ScriptKind; 7] = [
        ScriptKind::Film,
        ScriptKind::Series,
        ScriptKind::Dubbing,
        ScriptKind::Comic,
        ScriptKind::Stage,
        ScriptKind::Video,
        ScriptKind::Radio,
    ];

    pub fn profile(self) -> Profile {
        match self {
            ScriptKind::Film | ScriptKind::Series => Profile {
                unit_label: "Cena",
                block_kinds: &[
                    "heading",
                    "action",
                    "character",
                    "dialogue",
                    "parenthetical",
                    "transition",
                ],
            },
            ScriptKind::Dubbing => Profile {
                unit_label: "Take",
                block_kinds: &["take_header", "character", "line", "direction"],
            },
            ScriptKind::Comic => Profile {
                unit_label: "Página",
                block_kinds: &[
                    "panel",
                    "character",
                    "dialogue",
                    "thought",
                    "caption",
                    "sfx",
                    "note",
                ],
            },
            ScriptKind::Stage => Profile {
                unit_label: "Ato",
                block_kinds: &[
                    "act_heading",
                    "stage_direction",
                    "character",
                    "parenthetical",
                    "dialogue",
                ],
            },
            ScriptKind::Video => Profile {
                unit_label: "Segmento",
                block_kinds: &[
                    "visual",
                    "character",
                    "dialogue",
                    "narration",
                    "on_screen_text",
                    "music",
                    "sfx",
                    "note",
                ],
            },
            ScriptKind::Radio => Profile {
                unit_label: "Segmento",
                block_kinds: &[
                    "cue",
                    "narration",
                    "character",
                    "parenthetical",
                    "dialogue",
                    "sfx",
                    "music",
                ],
            },
        }
    }
}
