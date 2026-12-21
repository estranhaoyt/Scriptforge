//! Servidor local de desenvolvimento: mesma API que o shell Tauri, por HTTP em 127.0.0.1.
//! Uso: dev-server <pasta-do-projeto> [--port 8787] [--static ui/dist]

use app_core::Session;
use persist_fs::FolderRepo;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use store::{ProjectRepository, Store};
use tiny_http::{Header, Method, Request, Response, Server};

const MAX_BODY: u64 = 80 * 1024 * 1024;

fn main() {
    let mut args = std::env::args().skip(1);
    let project_dir = PathBuf::from(args.next().unwrap_or_else(|| "projeto".into()));
    let (mut port, mut static_dir) = (8787u16, None::<PathBuf>);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--port" => port = args.next().and_then(|p| p.parse().ok()).unwrap_or(port),
            "--static" => static_dir = args.next().map(PathBuf::from),
            other => eprintln!("argumento ignorado: {other}"),
        }
    }

    let repo = FolderRepo::new(&project_dir);
    let store = if repo.load().expect("não consegui ler o projeto").is_some() {
        Store::open(repo)
    } else {
        Store::create(repo, "Novo projeto")
    }
    .expect("não consegui abrir o projeto");
    let mut session = Session::new(store);

    let server = Server::http(("127.0.0.1", port)).expect("porta ocupada");
    eprintln!(
        "dev-server em http://127.0.0.1:{port}  projeto: {}",
        project_dir.display()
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
