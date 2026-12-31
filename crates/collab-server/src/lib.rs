//! Servidor HTTP do ScriptForge: serve a interface e a API a quem recebeu um convite.
//!
//! O dono do projeto é identificado pelo transporte (a app desktop não usa HTTP; o servidor de
//! desenvolvimento aceita o loopback). Toda a outra pessoa tem de enviar a chave secreta que
//! recebeu ao entrar com um convite, no cabeçalho `X-Actor-Key` (ou no cookie, só para imagens).
//!
//! HTTP simples, sem cifra: pensado para a rede local ou uma VPN. Para a internet, usa uma VPN.

use app_core::{Actor, Host};
use serde_json::{json, Value};
use std::io::Read;
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::Duration;
use tiny_http::{Header, Method, Request, Response, Server};

/// Pedido do dono: pode trazer o projeto inteiro (importações).
const MAX_BODY_OWNER: u64 = 720 * 1024 * 1024;
/// Pedido de um convidado: chega para uma imagem de 50 MB em base64.
const MAX_BODY_GUEST: u64 = 80 * 1024 * 1024;
const WORKERS: usize = 12;

/// Ficheiros da interface: caminho (`/index.html`) -> (bytes, tipo MIME).
pub type StaticFn = Arc<dyn Fn(&str) -> Option<(Vec<u8>, String)> + Send + Sync>;

#[derive(Clone, Default)]
pub struct Config {
    /// Aceitar como dono os pedidos que vêm do próprio computador (sem chave).
    /// Só o servidor de desenvolvimento o usa; a app desktop fala com o `Host` sem HTTP.
    pub trust_loopback: bool,
    pub static_files: Option<StaticFn>,
}

/// Serve ficheiros de uma pasta (a interface compilada).
pub fn static_dir(dir: PathBuf) -> StaticFn {
    Arc::new(move |url: &str| {
        let rel = Path::new(url.trim_start_matches('/'));
        if !rel.components().all(|c| matches!(c, Component::Normal(_))) {
            return None;
        }
        let mut path = dir.join(rel);
        if url == "/" || path.is_dir() {
            path = dir.join("index.html");
        }
        let bytes = std::fs::read(&path).ok()?;
        Some((bytes, mime_of(&path).to_string()))
    })
}

pub fn mime_of(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") | Some("mjs") => "text/javascript",
        Some("css") => "text/css",
        Some("svg") => "image/svg+xml",
        Some("json") => "application/json",
        Some("woff2") => "font/woff2",
        Some("png") => "image/png",
        Some("ico") => "image/x-icon",
        _ => "application/octet-stream",
    }
}

pub fn lock(host: &Mutex<Host>) -> MutexGuard<'_, Host> {
    // Um pânico noutro pedido não pode deixar o projeto inacessível.
    host.lock().unwrap_or_else(|e| e.into_inner())
}

pub struct ShareServer {
    pub port: u16,
    /// Endereços da máquina na rede local (os convidados usam um destes).
    pub addrs: Vec<String>,
    stop: Arc<AtomicBool>,
    workers: Vec<JoinHandle<()>>,
}

impl ShareServer {
    /// `{port, addrs}`, como o `Host` o guarda para a interface.
    pub fn net(&self) -> Value {
        json!({ "port": self.port, "addrs": self.addrs })
    }

    /// Para o servidor e espera que os pedidos em curso acabem.
    pub fn stop(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        for w in self.workers.drain(..) {
            let _ = w.join();
        }
    }
}

impl Drop for ShareServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

/// Endereço desta máquina na rede local. Não envia nada: só pergunta ao sistema que interface usaria.
pub fn lan_addrs() -> Vec<String> {
    let probe = || -> Option<IpAddr> {
        let s = UdpSocket::bind("0.0.0.0:0").ok()?;
        s.connect("192.0.2.1:9").ok()?;
        let ip = s.local_addr().ok()?.ip();
        (!ip.is_loopback() && !ip.is_unspecified()).then_some(ip)
    };
    probe().map(|ip| vec![ip.to_string()]).unwrap_or_default()
}

/// Abre o servidor. `bind` é o IP onde escuta (`127.0.0.1` só no próprio computador, `0.0.0.0` na rede).
pub fn serve(
    host: Arc<Mutex<Host>>,
    bind: IpAddr,
    port: u16,
    cfg: Config,
) -> std::io::Result<ShareServer> {
    let server = Server::http(SocketAddr::new(bind, port))
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::AddrInUse, e.to_string()))?;
    let port = server
        .server_addr()
        .to_ip()
        .map(|a| a.port())
        .unwrap_or(port);
    let server = Arc::new(server);
    let stop = Arc::new(AtomicBool::new(false));
    let addrs = if bind.is_unspecified() {
        lan_addrs()
    } else {
        vec![bind.to_string()]
    };
    let workers = (0..WORKERS)
        .map(|_| {
            let (server, host, cfg, stop) =
                (server.clone(), host.clone(), cfg.clone(), stop.clone());
            std::thread::spawn(move || {
                while !stop.load(Ordering::SeqCst) {
                    match server.recv_timeout(Duration::from_millis(200)) {
                        Ok(Some(req)) => {
                            let _ = handle(req, &host, &cfg, port);
                        }
                        Ok(None) => {}
                        Err(_) => break,
                    }
                }
            })
        })
        .collect();
    Ok(ShareServer {
        port,
        addrs,
        stop,
        workers,
    })
}

fn header(k: &str, v: &str) -> Header {
    Header::from_bytes(k.as_bytes(), v.as_bytes()).expect("cabeçalho válido")
}

fn get_header(req: &Request, name: &str) -> Option<String> {
    req.headers()
        .iter()
        .find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name))
        .map(|h| h.value.as_str().to_string())
}

/// Nome do anfitrião no cabeçalho `Host` (sem porta).
fn host_name(h: &str) -> &str {
    if let Some(rest) = h.strip_prefix('[') {
        return rest.split(']').next().unwrap_or("");
    }
    h.split(':').next().unwrap_or("")
}

fn is_loopback_name(name: &str) -> bool {
    name.eq_ignore_ascii_case("localhost")
        || name
            .parse::<IpAddr>()
            .map(|ip| ip.is_loopback())
            .unwrap_or(false)
}

/// Cookie `sfk<porta>` -> chave (as imagens não conseguem enviar cabeçalhos).
fn cookie_key(req: &Request, port: u16) -> Option<String> {
    let name = format!("sfk{port}=");
    get_header(req, "cookie")?
        .split(';')
        .map(str::trim)
        .find_map(|c| c.strip_prefix(&name).map(str::to_string))
}

fn json_response(status: u16, v: Value) -> Response<std::io::Cursor<Vec<u8>>> {
    Response::from_string(v.to_string())
        .with_status_code(status)
        .with_header(header("Content-Type", "application/json"))
        .with_header(header("Cache-Control", "no-store"))
}

fn unauthorized(msg: &str) -> Response<std::io::Cursor<Vec<u8>>> {
    json_response(
        401,
        json!({ "ok": false, "code": "unauthorized", "error": msg }),
    )
}

enum Who {
    Actor(Actor),
    /// Chave enviada mas desconhecida (removido, ou a partilha acabou).
    BadKey,
    /// Sem credenciais.
    Anonymous,
}

fn identify(req: &Request, host: &Mutex<Host>, cfg: &Config, port: u16, use_cookie: bool) -> Who {
    let key = get_header(req, "x-actor-key").or_else(|| {
        if use_cookie {
            cookie_key(req, port)
        } else {
            None
        }
    });
    if let Some(k) = key {
        return match lock(host).authenticate(&k) {
            Some(a) => Who::Actor(a),
            None => Who::BadKey,
        };
    }
    let loopback = req.remote_addr().is_some_and(|a| a.ip().is_loopback());
    // O cabeçalho Host tem de ser do próprio computador: trava ataques de "DNS rebinding", em que
    // uma página de outro site aponta o seu nome para 127.0.0.1 para falar com esta API.
    let host_ok = get_header(req, "host").is_some_and(|h| is_loopback_name(host_name(&h)));
    if cfg.trust_loopback && loopback && host_ok {
        Who::Actor(Actor::OWNER)
    } else {
        Who::Anonymous
    }
}

fn read_body(req: &mut Request, limit: u64) -> Result<String, ()> {
    let mut body = String::new();
    req.as_reader()
        .take(limit + 1)
        .read_to_string(&mut body)
        .map_err(|_| ())?;
    if body.len() as u64 > limit {
        return Err(());
    }
    Ok(body)
}

fn handle(mut req: Request, host: &Mutex<Host>, cfg: &Config, port: u16) -> std::io::Result<()> {
    let url = req.url().split('?').next().unwrap_or("/").to_string();
    match (req.method().clone(), url.as_str()) {
        (Method::Post, "/api") | (Method::Post, "/join") => {
            // Um site de fora não consegue enviar JSON sem pré-verificação (que não respondemos)
            // e o `Origin` denuncia pedidos de outras páginas.
            let json_ct = get_header(&req, "content-type")
                .is_some_and(|c| c.to_ascii_lowercase().starts_with("application/json"));
            if !json_ct {
                return req.respond(json_response(
                    415,
                    json!({ "ok": false, "error": "Content-Type tem de ser application/json." }),
                ));
            }
            if let Some(origin) = get_header(&req, "origin") {
                let same =
                    get_header(&req, "host").is_some_and(|h| origin.ends_with(&format!("//{h}")));
                if !same {
                    return req.respond(json_response(
                        403,
                        json!({ "ok": false, "code": "forbidden", "error": "Origem não permitida." }),
                    ));
                }
            }
            if url == "/join" {
                let body = match read_body(&mut req, 4096) {
                    Ok(b) => b,
                    Err(()) => {
                        return req.respond(json_response(
                            400,
                            json!({ "ok": false, "error": "pedido inválido" }),
                        ))
                    }
                };
                let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
                let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
                return match lock(host).join(&text("token"), &text("name")) {
                    Ok(data) => {
                        let key = data["key"].as_str().unwrap_or("").to_string();
                        req.respond(
                            json_response(200, json!({ "ok": true, "data": data })).with_header(
                                header(
                                    "Set-Cookie",
                                    &format!("sfk{port}={key}; Path=/; HttpOnly; SameSite=Strict"),
                                ),
                            ),
                        )
                    }
                    Err(e) => req.respond(json_response(
                        403,
                        json!({ "ok": false, "code": "forbidden", "error": e }),
                    )),
                };
            }
            let actor = match identify(&req, host, cfg, port, false) {
                Who::Actor(a) => a,
                Who::BadKey => {
                    return req.respond(unauthorized(
                        "A tua sessão terminou: foste removido ou a partilha acabou.",
                    ))
                }
                Who::Anonymous => {
                    return req.respond(unauthorized(
                        "Precisas de uma ligação de convite para entrar neste projeto.",
                    ))
                }
            };
            let limit = if actor == Actor::OWNER {
                MAX_BODY_OWNER
            } else {
                MAX_BODY_GUEST
            };
            match read_body(&mut req, limit) {
                Ok(body) => {
                    let out = lock(host).handle_json_as(actor, &body);
                    req.respond(
                        Response::from_string(out)
                            .with_header(header("Content-Type", "application/json"))
                            .with_header(header("Cache-Control", "no-store")),
                    )
                }
                Err(()) => req.respond(json_response(
                    413,
                    json!({ "ok": false, "error": "Pedido demasiado grande." }),
                )),
            }
        }
        (Method::Get, u) if u.starts_with("/asset/") => {
            match identify(&req, host, cfg, port, true) {
                Who::Actor(_) => {}
                Who::BadKey => return req.respond(unauthorized("Sessão terminada.")),
                Who::Anonymous => return req.respond(unauthorized("Sem convite.")),
            }
            let found = lock(host).asset(&u["/asset/".len()..]);
            match found {
                Some((bytes, mime)) => req.respond(
                    Response::from_data(bytes)
                        .with_header(header("Content-Type", &mime))
                        .with_header(header("X-Content-Type-Options", "nosniff"))
                        // `private`: as imagens do projeto não ficam em caches partilhadas
                        .with_header(header(
                            "Cache-Control",
                            "private, max-age=31536000, immutable",
                        )),
                ),
                None => req.respond(Response::from_string("não encontrado").with_status_code(404)),
            }
        }
        (Method::Get, u) => {
            let found = cfg.static_files.as_ref().and_then(|f| f(u));
            match found {
                Some((bytes, mime)) => req.respond(
                    Response::from_data(bytes)
                        .with_header(header("Content-Type", &mime))
                        .with_header(header("X-Content-Type-Options", "nosniff"))
                        // o convite viaja no endereço: nunca vai para outros sites
                        .with_header(header("Referrer-Policy", "no-referrer")),
                ),
                None => req.respond(Response::from_string("não encontrado").with_status_code(404)),
            }
        }
        _ => req.respond(Response::from_string("método não permitido").with_status_code(405)),
    }
}

/// Liga o `Host` ao servidor: abre a porta de rede quando o projeto passa a ser partilhado e fecha-a
/// quando a partilha acaba (ou o projeto muda). A app desktop fala com o `Host` por aqui, sem HTTP.
pub struct ShareController {
    host: Arc<Mutex<Host>>,
    server: Mutex<Option<ShareServer>>,
    cfg: Config,
    preferred_port: u16,
}

impl ShareController {
    pub fn new(host: Arc<Mutex<Host>>, cfg: Config, preferred_port: u16) -> Self {
        ShareController {
            host,
            server: Mutex::new(None),
            cfg,
            preferred_port,
        }
    }

    pub fn host(&self) -> &Arc<Mutex<Host>> {
        &self.host
    }

    /// Pedido do dono (a interface local).
    pub fn api(&self, body: &str) -> String {
        let out = lock(&self.host).handle_json(body);
        self.sync(body, out)
    }

    fn sync(&self, body: &str, out: String) -> String {
        let sharing = lock(&self.host).sharing();
        let mut slot = self.server.lock().unwrap_or_else(|e| e.into_inner());
        match (sharing, slot.is_some()) {
            (true, false) => {
                let started = serve(
                    self.host.clone(),
                    IpAddr::from([0, 0, 0, 0]),
                    self.preferred_port,
                    self.cfg.clone(),
                )
                // porta ocupada: qualquer porta livre serve
                .or_else(|_| {
                    serve(
                        self.host.clone(),
                        IpAddr::from([0, 0, 0, 0]),
                        0,
                        self.cfg.clone(),
                    )
                });
                match started {
                    Ok(srv) => {
                        lock(&self.host).set_net(Some(srv.net()));
                        let net = srv.net();
                        *slot = Some(srv);
                        // quem pediu a partilha precisa da porta para montar as ligações
                        match serde_json::from_str::<Value>(&out) {
                            Ok(mut v) if body.contains("share_start") => {
                                v["net"] = net;
                                v.to_string()
                            }
                            _ => out,
                        }
                    }
                    Err(e) => {
                        let mut h = lock(&self.host);
                        h.handle_json(r#"{"op":"share_stop"}"#);
                        h.set_net(None);
                        json!({ "ok": false, "error": format!("Não consegui abrir a porta de rede: {e}") })
                            .to_string()
                    }
                }
            }
            (false, true) => {
                let srv = slot.take();
                drop(slot);
                lock(&self.host).set_net(None);
                if let Some(srv) = srv {
                    srv.stop();
                }
                out
            }
            _ => out,
        }
    }

    /// Fecha o servidor (ao sair da app).
    pub fn shutdown(&self) {
        let srv = self.server.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(srv) = srv {
            srv.stop();
        }
    }
}
