// Shell desktop: não tem lógica de negócio. Só entrega o pedido ao `Host` (projetos + sessão),
// expõe-o como o comando `api` e serve as imagens (assets) por um esquema próprio.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use app_core::Host;
use std::sync::Mutex;
use tauri::{http::Response, Manager};

struct AppState(Mutex<Host>);

#[tauri::command]
fn api(state: tauri::State<AppState>, body: String) -> String {
    match state.0.lock() {
        Ok(mut h) => h.handle_json(&body),
        Err(_) => r#"{"ok":false,"error":"estado interno bloqueado, reinicia a aplicação"}"#.to_string(),
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // Os projetos novos ficam em Documentos/ScriptForge; o último aberto reabre sozinho.
            // SCRIPTFORGE_ROOT muda essa pasta (útil em desenvolvimento e testes).
            let root = match std::env::var_os("SCRIPTFORGE_ROOT") {
                Some(p) => p.into(),
                None => app
                    .path()
                    .document_dir()
                    .unwrap_or_else(|_| std::env::temp_dir())
                    .join("ScriptForge"),
            };
            let state_file = app.path().app_data_dir()?.join("estado.json");
            let mut host = Host::new(root, state_file);
            if let Some(p) = std::env::var_os("SCRIPTFORGE_PROJECT") {
                let _ = host.open_dir(std::path::Path::new(&p));
            } else {
                host.reopen_last();
            }
            app.manage(AppState(Mutex::new(host)));
            Ok(())
        })
        // sfasset://localhost/<hash> (Windows: http://sfasset.localhost/<hash>)
        .register_uri_scheme_protocol("sfasset", |ctx, request| {
            let hash = request.uri().path().trim_start_matches('/').to_string();
            let found = ctx
                .app_handle()
                .try_state::<AppState>()
                .and_then(|st| st.0.lock().ok().and_then(|h| h.asset(&hash)));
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
