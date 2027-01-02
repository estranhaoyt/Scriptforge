// Shell desktop: não tem lógica de negócio. Só entrega o pedido ao `Host` (projetos + sessão),
// expõe-o como o comando `api` e serve as imagens (assets) por um esquema próprio.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod updates;

use app_core::Host;
use collab_server::{lock, Config, ShareController};
use std::sync::{Arc, Mutex};
use tauri::{http::Response, Manager};

/// Porta preferida para partilhar na rede local (se estiver ocupada, usa outra livre).
const SHARE_PORT: u16 = 7878;

struct AppState(Arc<ShareController>);

#[tauri::command]
fn api(state: tauri::State<AppState>, body: String) -> String {
    // O servidor de rede só existe enquanto o projeto está partilhado: o controlador abre e fecha-o.
    state.0.api(&body)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(updates::UpdateState::default())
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
            // Os convidados abrem a mesma interface num navegador, servida a partir dos ficheiros embutidos.
            let handle = app.handle().clone();
            let static_files: collab_server::StaticFn = Arc::new(move |url: &str| {
                let path = match url.trim_start_matches('/') {
                    "" => "index.html",
                    p => p,
                };
                handle
                    .asset_resolver()
                    .get(path.to_string())
                    .map(|a| (a.bytes, a.mime_type))
            });
            let cfg = Config {
                // o dono fala com a app por `invoke`, nunca por HTTP: nenhum pedido de rede é dono
                trust_loopback: false,
                static_files: Some(static_files),
            };
            let ctl = ShareController::new(Arc::new(Mutex::new(host)), cfg, SHARE_PORT);
            app.manage(AppState(Arc::new(ctl)));
            Ok(())
        })
        // sfasset://localhost/<hash> (Windows: http://sfasset.localhost/<hash>)
        .register_uri_scheme_protocol("sfasset", |ctx, request| {
            let hash = request.uri().path().trim_start_matches('/').to_string();
            let found = ctx
                .app_handle()
                .try_state::<AppState>()
                .and_then(|st| lock(st.0.host()).asset(&hash));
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
        .invoke_handler(tauri::generate_handler![
            api,
            updates::app_version,
            updates::update_check,
            updates::update_install,
            updates::update_progress
        ])
        .run(tauri::generate_context!())
        .expect("erro ao executar o ScriptForge");
}
