//! Definições da aplicação (valem para todos os projetos): línguas, opções de cada tipo de guião
//! e do PDF. Ficam num `settings.json` ao lado do estado da aplicação.
//!
//! Ler é tolerante (campos em falta usam o valor por omissão, tipos de guião em falta são
//! repostos, rótulos de blocos que já não existem são descartados). Gravar é estrito: valores fora
//! do intervalo são recusados com uma mensagem que diz qual.

use domain::ScriptKind;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum UiLang {
    #[serde(rename = "pt-PT")]
    PtPt,
    #[serde(rename = "en")]
    En,
}

/// Língua em que o guião é escrito: decide a contagem de sílabas e as palavras-chave dos cabeçalhos.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScriptLang {
    Pt,
    En,
    Es,
    Fr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Paper {
    A4,
    Letter,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PdfSettings {
    pub paper: Paper,
    /// Corpo da letra em pontos (Courier).
    pub font_size: u32,
    pub title_page: bool,
    pub page_numbers: bool,
}

impl PdfSettings {
    /// As opções que o motor de PDF entende.
    pub fn to_options(&self) -> pdf_export::PdfOptions {
        pdf_export::PdfOptions {
            paper: match self.paper {
                Paper::A4 => pdf_export::Paper::A4,
                Paper::Letter => pdf_export::Paper::Letter,
            },
            font_size: f64::from(self.font_size),
            title_page: self.title_page,
            page_numbers: self.page_numbers,
        }
    }
}

impl Default for PdfSettings {
    fn default() -> Self {
        PdfSettings {
            paper: Paper::A4,
            font_size: 12,
            title_page: true,
            page_numbers: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KindSettings {
    /// Língua deste tipo de guião; vazio = a língua do guião geral.
    pub language: Option<ScriptLang>,
    /// Palavras por minuto, para estimar a duração.
    pub reading_wpm: u32,
    /// Mostra e permite editar o timecode dos blocos.
    pub timecode: bool,
    pub fps: u32,
    /// Limite de sílabas por segundo (dobragem): acima disto a fala é assinalada.
    pub max_syllables_per_second: f32,
    /// Vinhetas por página (BD): acima disto a página é assinalada.
    pub panels_per_page: u32,
    /// Nomes próprios para os tipos de bloco (por exemplo "Vinheta" -> "Quadro").
    pub labels: BTreeMap<String, String>,
    /// Tipos de bloco que não entram no Tab (continuam válidos nos guiões que já os usam).
    pub hidden_blocks: Vec<String>,
}

impl KindSettings {
    pub fn defaults(kind: ScriptKind) -> Self {
        let base = KindSettings {
            language: None,
            reading_wpm: 150,
            timecode: false,
            fps: 25,
            max_syllables_per_second: 15.0,
            panels_per_page: 6,
            labels: BTreeMap::new(),
            hidden_blocks: Vec::new(),
        };
        match kind {
            ScriptKind::Film | ScriptKind::Series => KindSettings {
                reading_wpm: 180,
                fps: 24,
                ..base
            },
            ScriptKind::Stage => KindSettings {
                reading_wpm: 130,
                ..base
            },
            ScriptKind::Dubbing | ScriptKind::Video => KindSettings {
                timecode: true,
                ..base
            },
            _ => base,
        }
    }
}

impl Default for KindSettings {
    fn default() -> Self {
        KindSettings::defaults(ScriptKind::Film)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub ui_language: UiLang,
    /// Língua em que se escreve, por omissão.
    pub script_language: ScriptLang,
    /// Tipo de guião sugerido ao criar um novo.
    pub default_kind: ScriptKind,
    /// Procura atualizações sozinha ao abrir a app (só no desktop). Instalar pede sempre confirmação.
    pub auto_check_updates: bool,
    pub pdf: PdfSettings,
    pub kinds: BTreeMap<ScriptKind, KindSettings>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            ui_language: UiLang::PtPt,
            script_language: ScriptLang::Pt,
            default_kind: ScriptKind::Film,
            auto_check_updates: true,
            pdf: PdfSettings::default(),
            kinds: ScriptKind::ALL
                .iter()
                .map(|k| (*k, KindSettings::defaults(*k)))
                .collect(),
        }
    }
}

impl Settings {
    /// Repõe o que falta e descarta o que já não existe, sem recusar nada: serve para ler do disco.
    pub fn sanitize(&mut self) {
        for k in ScriptKind::ALL {
            let allowed = k.profile().block_kinds;
            let e = self
                .kinds
                .entry(k)
                .or_insert_with(|| KindSettings::defaults(k));
            e.labels
                .retain(|b, l| allowed.contains(&b.as_str()) && !l.trim().is_empty());
            e.hidden_blocks.retain(|b| allowed.contains(&b.as_str()));
            e.hidden_blocks.sort();
            e.hidden_blocks.dedup();
            if e.hidden_blocks.len() >= allowed.len() {
                e.hidden_blocks.clear();
            }
        }
    }

    /// Validação estrita: devolve a primeira coisa errada, em português claro.
    pub fn validate(&self) -> Result<(), String> {
        let range = |name: &str, v: u32, lo: u32, hi: u32| {
            if (lo..=hi).contains(&v) {
                Ok(())
            } else {
                Err(format!("{name}: tem de estar entre {lo} e {hi}."))
            }
        };
        range("Tamanho da letra do PDF", self.pdf.font_size, 8, 16)?;
        for k in ScriptKind::ALL {
            let Some(e) = self.kinds.get(&k) else {
                return Err("Falta a configuração de um tipo de guião.".into());
            };
            let allowed = k.profile().block_kinds;
            range("Palavras por minuto", e.reading_wpm, 40, 400)?;
            range("Fotogramas por segundo", e.fps, 1, 120)?;
            range("Vinhetas por página", e.panels_per_page, 1, 30)?;
            if !(2.0..=40.0).contains(&e.max_syllables_per_second) {
                return Err("Sílabas por segundo: tem de estar entre 2 e 40.".into());
            }
            for (b, l) in &e.labels {
                if !allowed.contains(&b.as_str()) {
                    return Err(format!("«{b}» não é um tipo de bloco deste tipo de guião."));
                }
                let n = l.trim().chars().count();
                if n == 0 || n > 30 {
                    return Err("Os nomes dos blocos têm de ter entre 1 e 30 caracteres.".into());
                }
            }
            for b in &e.hidden_blocks {
                if !allowed.contains(&b.as_str()) {
                    return Err(format!("«{b}» não é um tipo de bloco deste tipo de guião."));
                }
            }
            if e.hidden_blocks.len() >= allowed.len() {
                return Err("Não podes esconder todos os tipos de bloco.".into());
            }
        }
        Ok(())
    }

    pub fn for_kind(&self, kind: ScriptKind) -> KindSettings {
        self.kinds
            .get(&kind)
            .cloned()
            .unwrap_or_else(|| KindSettings::defaults(kind))
    }

    /// Língua efetiva de um tipo de guião.
    pub fn language_of(&self, kind: ScriptKind) -> ScriptLang {
        self.kinds
            .get(&kind)
            .and_then(|k| k.language)
            .unwrap_or(self.script_language)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid_and_cover_every_kind() {
        let s = Settings::default();
        s.validate().unwrap();
        assert_eq!(s.kinds.len(), 7);
        assert!(s.for_kind(ScriptKind::Dubbing).timecode);
        assert!(!s.for_kind(ScriptKind::Film).timecode);
        assert_eq!(s.for_kind(ScriptKind::Film).fps, 24);
    }

    #[test]
    fn json_roundtrip_and_stable_wire_format() {
        let mut s = Settings {
            ui_language: UiLang::En,
            script_language: ScriptLang::Es,
            ..Default::default()
        };
        s.kinds
            .get_mut(&ScriptKind::Comic)
            .unwrap()
            .labels
            .insert("panel".into(), "Quadro".into());
        let text = serde_json::to_string(&s).unwrap();
        assert!(
            text.contains(r#""ui_language":"en""#) && text.contains(r#""script_language":"es""#)
        );
        assert!(text.contains(r#""comic":{"#));
        let back: Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(back, s);
        assert_eq!(serde_json::to_string(&UiLang::PtPt).unwrap(), "\"pt-PT\"");
    }

    #[test]
    fn partial_and_stale_files_load_without_failing() {
        // ficheiro antigo: só alguns campos, um tipo de guião e um bloco que já não existem
        let mut s: Settings = serde_json::from_str(
            r#"{"ui_language":"en","kinds":{"comic":{"labels":{"panel":"Quadro","ghost":"x","sfx":"  "},"hidden_blocks":["note","ghost","note"]}}}"#,
        )
        .unwrap();
        s.sanitize();
        s.validate().unwrap();
        assert_eq!(s.ui_language, UiLang::En);
        assert_eq!(
            s.script_language,
            ScriptLang::Pt,
            "o que falta usa o valor por omissão"
        );
        let c = s.for_kind(ScriptKind::Comic);
        assert_eq!(c.labels.len(), 1);
        assert_eq!(c.labels["panel"], "Quadro");
        assert_eq!(c.hidden_blocks, vec!["note"]);
        assert_eq!(s.kinds.len(), 7, "tipos de guião em falta são repostos");
        assert!(serde_json::from_str::<Settings>("{").is_err());
    }

    #[test]
    fn validation_rejects_nonsense_with_a_clear_message() {
        let mut s = Settings::default();
        s.kinds
            .get_mut(&ScriptKind::Dubbing)
            .unwrap()
            .max_syllables_per_second = 90.0;
        assert!(s.validate().unwrap_err().contains("Sílabas por segundo"));
        let mut s = Settings::default();
        s.kinds.get_mut(&ScriptKind::Film).unwrap().reading_wpm = 5;
        assert!(s.validate().unwrap_err().contains("Palavras por minuto"));
        let mut s = Settings::default();
        s.pdf.font_size = 30;
        assert!(s.validate().unwrap_err().contains("PDF"));
        let mut s = Settings::default();
        s.kinds
            .get_mut(&ScriptKind::Film)
            .unwrap()
            .labels
            .insert("panel".into(), "x".into());
        assert!(s.validate().unwrap_err().contains("panel"));
        let mut s = Settings::default();
        let all: Vec<String> = ScriptKind::Film
            .profile()
            .block_kinds
            .iter()
            .map(|b| b.to_string())
            .collect();
        s.kinds.get_mut(&ScriptKind::Film).unwrap().hidden_blocks = all;
        assert!(s.validate().unwrap_err().contains("esconder todos"));
        let mut s = Settings::default();
        s.kinds
            .get_mut(&ScriptKind::Film)
            .unwrap()
            .labels
            .insert("action".into(), "a".repeat(31));
        assert!(s.validate().is_err());
    }

    #[test]
    fn language_falls_back_to_the_general_one() {
        let mut s = Settings {
            script_language: ScriptLang::Pt,
            ..Default::default()
        };
        assert_eq!(s.language_of(ScriptKind::Dubbing), ScriptLang::Pt);
        s.kinds.get_mut(&ScriptKind::Dubbing).unwrap().language = Some(ScriptLang::En);
        assert_eq!(s.language_of(ScriptKind::Dubbing), ScriptLang::En);
        assert_eq!(s.language_of(ScriptKind::Film), ScriptLang::Pt);
    }

    #[test]
    fn update_check_is_on_by_default_and_survives_old_files() {
        assert!(Settings::default().auto_check_updates);
        // um settings.json de uma versão anterior não tem o campo: fica ligado
        let old: Settings = serde_json::from_str(r#"{"ui_language":"en"}"#).unwrap();
        assert!(old.auto_check_updates);
        let off: Settings = serde_json::from_str(r#"{"auto_check_updates":false}"#).unwrap();
        assert!(!off.auto_check_updates);
        let back: Settings = serde_json::from_str(&serde_json::to_string(&off).unwrap()).unwrap();
        assert!(!back.auto_check_updates);
    }
}
