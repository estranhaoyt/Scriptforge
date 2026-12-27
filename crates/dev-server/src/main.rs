//! Servidor local de desenvolvimento: mesma API que o shell Tauri, por HTTP em 127.0.0.1.
//! Uso: dev-server [<pasta-do-projeto>] [--root <pasta-dos-projetos>] [--port 8787] [--static ui/dist]

use app_core::Host;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use tiny_http::{Header, Method, Request, Response, Server};

const MAX_BODY: u64 = 720 * 1024 * 1024;

fn main() {
    let mut args = std::env::args().skip(1);
    let (mut port, mut static_dir, mut root, mut project) = (
        8787u16,
        None::<PathBuf>,
        PathBuf::from("projetos"),
        None::<PathBuf>,
    );
    while let Some(a) = args.next() {
        match a.as_str() {
            "--port" => port = args.next().and_then(|p| p.parse().ok()).unwrap_or(port),
            "--static" => static_dir = args.next().map(PathBuf::from),
            "--root" => root = args.next().map(PathBuf::from).unwrap_or(root),
            other if !other.starts_with("--") => project = Some(PathBuf::from(other)),
            other => eprintln!("argumento ignorado: {other}"),
        }
    }

    // Em desenvolvimento o estado fica ao lado da pasta de projetos, sem tocar no resto do sistema.
    let mut session = Host::new(&root, root.join(".estado.json"));
    match project {
        // Pasta dada à mão: abre-a, ou cria-a se for nova (como antes).
        Some(dir) => {
            if session.open_dir(&dir).is_err() {
                std::fs::create_dir_all(&dir).expect("não consegui criar a pasta");
                let name = dir
                    .file_name()
                    .map_or("Novo projeto".into(), |n| n.to_string_lossy().to_string());
                session
                    .create_at(&dir, &name)
                    .expect("não consegui criar o projeto");
            }
        }
        None => {
            session.reopen_last();
        }
    }

    let server = Server::http(("127.0.0.1", port)).expect("porta ocupada");
    eprintln!(
        "dev-server em http://127.0.0.1:{port}  projetos: {}",
        root.display()
    );

    for mut req in server.incoming_requests() {
        let url = req.url().split('?').next().unwrap_or("/").to_string();
        let result = match (req.method(), url.as_str()) {
            (Method::Post, "/api") => {
                let mut body = String::new();
                match req.as_reader().take(MAX_BODY).read_to_string(&mut body) {
                    Ok(_) => {
                        let out = session.handle_json(&body);
                        req.respond(
                            Response::from_string(out)
                                .with_header(header("Content-Type", "application/json")),
                        )
                    }
                    Err(_) => {
                        req.respond(Response::from_string("corpo inválido").with_status_code(400))
                    }
                }
            }
            (Method::Get, u) if u.starts_with("/asset/") => match session
                .asset(&u["/asset/".len()..])
            {
                Some((bytes, mime)) => req.respond(
                    Response::from_data(bytes)
                        .with_header(header("Content-Type", &mime))
                        .with_header(header("X-Content-Type-Options", "nosniff"))
                        .with_header(header("Cache-Control", "max-age=31536000, immutable")),
                ),
                None => req.respond(Response::from_string("não encontrado").with_status_code(404)),
            },
            (Method::Get, u) => match &static_dir {
                Some(dir) => serve_static(req, dir, u),
                None => req.respond(Response::from_string("sem --static").with_status_code(404)),
            },
            _ => req.respond(Response::from_string("método não permitido").with_status_code(405)),
        };
        if let Err(e) = result {
            eprintln!("erro a responder: {e}");
        }
    }
}

fn header(k: &str, v: &str) -> Header {
    Header::from_bytes(k.as_bytes(), v.as_bytes()).expect("cabeçalho válido")
}

fn serve_static(req: Request, dir: &Path, url: &str) -> std::io::Result<()> {
    let rel = Path::new(url.trim_start_matches('/'));
    let safe = rel.components().all(|c| matches!(c, Component::Normal(_)));
    let mut path = if safe {
        dir.join(rel)
    } else {
        return req.respond(Response::from_string("proibido").with_status_code(403));
    };
    if path.is_dir() || url == "/" {
        path = dir.join("index.html");
    }
    match std::fs::read(&path) {
        Ok(bytes) => {
            let ctype = match path.extension().and_then(|e| e.to_str()) {
                Some("html") => "text/html; charset=utf-8",
                Some("js") => "text/javascript",
                Some("css") => "text/css",
                Some("svg") => "image/svg+xml",
                Some("json") => "application/json",
                Some("woff2") => "font/woff2",
                _ => "application/octet-stream",
            };
            req.respond(Response::from_data(bytes).with_header(header("Content-Type", ctype)))
        }
        Err(_) => req.respond(Response::from_string("não encontrado").with_status_code(404)),
    }
}
