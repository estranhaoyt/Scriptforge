// Shell desktop: não tem lógica de negócio. Só abre o projeto, expõe `Session::handle_json`
// como o comando `api` e serve as imagens (assets) por um esquema próprio.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use app_core::Session;
use persist_fs::FolderRepo;
use std::sync::Mutex;
use store::{ProjectRepository, Store};
use tauri::{http::Response, Manager};

struct AppState(Mutex<Session<FolderRepo>>);

#[tauri::command]
fn api(state: tauri::State<AppState>, body: String) -> String {
    match state.0.lock() {
        Ok(mut s) => s.handle_json(&body),
        Err(_) => r#"{"ok":false,"error":"estado interno bloqueado, reinicia a aplicação"}"#.to_string(),
    }
}

fn open_session(dir: std::path::PathBuf) -> Result<Session<FolderRepo>, String> {
    let repo = FolderRepo::new(&dir);
    let store = if repo.load().map_err(|e| e.to_string())?.is_some() {
        Store::open(repo)
    } else {
        Store::create(repo, "Novo projeto")
    }
    .map_err(|e| e.to_string())?;
    Ok(Session::new(store))
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            // SCRIPTFORGE_PROJECT permite abrir uma pasta concreta (útil em desenvolvimento).
            let dir = match std::env::var_os("SCRIPTFORGE_PROJECT") {
                Some(p) => p.into(),
                None => app.path().app_data_dir()?.join("projects").join("default"),
            };
            let session = open_session(dir).map_err(|e| format!("não consegui abrir o projeto: {e}"))?;
            app.manage(AppState(Mutex::new(session)));
            Ok(())
        })
        // sfasset://localhost/<hash> (Windows: http://sfasset.localhost/<hash>)
        .register_uri_scheme_protocol("sfasset", |ctx, request| {
            let hash = request.uri().path().trim_start_matches('/').to_string();
            let found = ctx
                .app_handle()
                .try_state::<AppState>()
                .and_then(|st| st.0.lock().ok().and_then(|s| s.asset(&hash)));
            match found {
                Some((bytes, mime)) => Response::builder()
                    .header("Content-Type", mime)
                    .header("X-Content-Type-Options", "nosniff")
                    .header("Cache-Control", "max-age=31536000, immutable")
                    .body(bytes)
                    .unwrap(),
                None => Response::builder().status(404).body(Vec::new()).unwrap(),
            }
        })
        .invoke_handler(tauri::generate_handler![api])
        .run(tauri::generate_context!())
        .expect("erro ao executar o ScriptForge");
}
