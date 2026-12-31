//! Servidor local de desenvolvimento: a mesma API que o shell Tauri, por HTTP.
//! Uso: dev-server [<pasta-do-projeto>] [--root <pasta-dos-projetos>] [--port 8787] [--static ui/dist] [--share]
//!
//! Sem `--share` só escuta no próprio computador. Com `--share` escuta na rede local para outras
//! pessoas entrarem com um convite (o dono continua a usar `http://127.0.0.1:<porta>`).

use app_core::Host;
use collab_server::{lock, serve, static_dir, Config};
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

fn main() {
    let mut args = std::env::args().skip(1);
    let (mut port, mut static_path, mut root, mut project, mut share) = (
        8787u16,
        None::<PathBuf>,
        PathBuf::from("projetos"),
        None::<PathBuf>,
        false,
    );
    while let Some(a) = args.next() {
        match a.as_str() {
            "--port" => port = args.next().and_then(|p| p.parse().ok()).unwrap_or(port),
            "--static" => static_path = args.next().map(PathBuf::from),
            "--root" => root = args.next().map(PathBuf::from).unwrap_or(root),
            "--share" => share = true,
            other if !other.starts_with("--") => project = Some(PathBuf::from(other)),
            other => eprintln!("argumento ignorado: {other}"),
        }
    }

    // Em desenvolvimento o estado fica ao lado da pasta de projetos, sem tocar no resto do sistema.
    let mut host = Host::new(&root, root.join(".estado.json"));
    match project {
        // Pasta dada à mão: abre-a, ou cria-a se for nova (como antes).
        Some(dir) => {
            if host.open_dir(&dir).is_err() {
                std::fs::create_dir_all(&dir).expect("não consegui criar a pasta");
                let name = dir
                    .file_name()
                    .map_or("Novo projeto".into(), |n| n.to_string_lossy().to_string());
                host.create_at(&dir, &name)
                    .expect("não consegui criar o projeto");
            }
        }
        None => {
            host.reopen_last();
        }
    }

    let host = Arc::new(Mutex::new(host));
    let bind: IpAddr = if share {
        [0, 0, 0, 0].into()
    } else {
        [127, 0, 0, 1].into()
    };
    let cfg = Config {
        // o dono usa este servidor a partir do próprio computador
        trust_loopback: true,
        static_files: static_path.map(static_dir),
    };
    let server = serve(host.clone(), bind, port, cfg).expect("porta ocupada");
    lock(&host).set_net(Some(server.net()));
    eprintln!(
        "dev-server em http://127.0.0.1:{}  projetos: {}{}",
        server.port,
        root.display(),
        if share {
            format!("  (rede: {})", server.addrs.join(", "))
        } else {
            String::new()
        }
    );
    loop {
        std::thread::park();
    }
}
