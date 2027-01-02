// Atualizações pelo GitHub. O Tauri trata do download, da verificação da assinatura e do instalador;
// aqui só se liga isso à interface (verificar, instalar, progresso) e se aplicam as regras do `app-core`.
//
// O repositório e a chave pública entram na compilação (variáveis SCRIPTFORGE_UPDATE_REPO e
// SCRIPTFORGE_UPDATER_PUBKEY, postas pelo workflow). Sem elas a app corre na mesma e diz
// "atualizações não configuradas" em vez de falhar.
use app_core::updates::{clean_notes, latest_json_url};
use serde_json::{json, Value};
use std::sync::Mutex;
use tauri::{AppHandle, State};
use tauri_plugin_updater::{Error as UpdError, Update, UpdaterExt};

const REPO: Option<&str> = option_env!("SCRIPTFORGE_UPDATE_REPO");
const PUBKEY: Option<&str> = option_env!("SCRIPTFORGE_UPDATER_PUBKEY");

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Idle,
    Downloading,
    Installing,
    Failed,
}

struct Progress {
    phase: Phase,
    downloaded: u64,
    total: Option<u64>,
    error: Option<String>,
}

pub struct UpdateState {
    pending: Mutex<Option<Update>>,
    progress: Mutex<Progress>,
}

impl Default for UpdateState {
    fn default() -> Self {
        UpdateState {
            pending: Mutex::new(None),
            progress: Mutex::new(Progress {
                phase: Phase::Idle,
                downloaded: 0,
                total: None,
                error: None,
            }),
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Chave pública e repositório, se a app foi compilada com ambos.
fn config() -> Option<(&'static str, &'static str)> {
    let key = PUBKEY.map(str::trim).filter(|k| !k.is_empty())?;
    let repo = REPO.map(str::trim).filter(|r| !r.is_empty())?;
    Some((repo, key))
}

fn friendly(e: &UpdError) -> String {
    match e {
        UpdError::ReleaseNotFound => {
            "Ainda não há nenhuma versão publicada neste repositório (falta o ficheiro latest.json)."
                .into()
        }
        UpdError::Reqwest(_) | UpdError::Network(_) => {
            "Não consegui contactar o GitHub. Verifica a ligação à internet e tenta outra vez."
                .into()
        }
        UpdError::Minisign(_) | UpdError::Base64(_) | UpdError::SignatureUtf8(_) => {
            "A assinatura da atualização não confere, por isso não instalei nada.".into()
        }
        UpdError::TargetNotFound(_) | UpdError::TargetsNotFound(_) => {
            "A última versão não inclui um instalador para este sistema.".into()
        }
        other => format!("Não foi possível atualizar: {other}"),
    }
}

#[tauri::command]
pub fn app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

#[tauri::command]
pub async fn update_check(app: AppHandle, state: State<'_, UpdateState>) -> Result<Value, String> {
    let current = app.package_info().version.to_string();
    let Some((repo, key)) = config() else {
        return Ok(json!({ "status": "unconfigured", "current": current }));
    };
    let url = latest_json_url(repo).ok_or("O repositório de atualizações é inválido.")?;
    let url = url
        .parse()
        .map_err(|_| "O endereço das atualizações é inválido.")?;
    let updater = app
        .updater_builder()
        .pubkey(key)
        .endpoints(vec![url])
        .map_err(|e| friendly(&e))?
        .build()
        .map_err(|e| friendly(&e))?;
    match updater.check().await.map_err(|e| friendly(&e))? {
        Some(u) => {
            let out = json!({
                "status": "available",
                "current": current,
                "version": u.version,
                "notes": clean_notes(u.body.as_deref().unwrap_or("")),
                "date": u.date.map(|d| d.date().to_string()),
            });
            *lock(&state.pending) = Some(u);
            Ok(out)
        }
        None => {
            *lock(&state.pending) = None;
            Ok(json!({ "status": "current", "current": current }))
        }
    }
}

/// Descarrega, verifica a assinatura, instala e reinicia. A interface consulta `update_progress`.
#[tauri::command]
pub async fn update_install(app: AppHandle, state: State<'_, UpdateState>) -> Result<(), String> {
    {
        let mut p = lock(&state.progress);
        if matches!(p.phase, Phase::Downloading | Phase::Installing) {
            return Err("Já há uma atualização em curso.".into());
        }
        *p = Progress {
            phase: Phase::Downloading,
            downloaded: 0,
            total: None,
            error: None,
        };
    }
    let Some(update) = lock(&state.pending).take() else {
        lock(&state.progress).phase = Phase::Idle;
        return Err("Procura primeiro as atualizações.".into());
    };
    let result = update
        .download_and_install(
            |chunk, total| {
                let mut p = lock(&state.progress);
                p.downloaded += chunk as u64;
                p.total = total;
            },
            || lock(&state.progress).phase = Phase::Installing,
        )
        .await;
    match result {
        Ok(()) => {
            // No Windows o instalador já fechou a app; nos outros sistemas reinicia-se aqui.
            app.restart()
        }
        Err(e) => {
            let msg = friendly(&e);
            let mut p = lock(&state.progress);
            p.phase = Phase::Failed;
            p.error = Some(msg.clone());
            Err(msg)
        }
    }
}

#[tauri::command]
pub fn update_progress(state: State<'_, UpdateState>) -> Value {
    let p = lock(&state.progress);
    json!({
        "phase": match p.phase {
            Phase::Idle => "idle",
            Phase::Downloading => "downloading",
            Phase::Installing => "installing",
            Phase::Failed => "failed",
        },
        "downloaded": p.downloaded,
        "total": p.total,
        "error": p.error,
    })
}
