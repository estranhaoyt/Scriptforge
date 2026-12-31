use app_core::Host;
use collab_server::{serve, static_dir, Config, ShareController, ShareServer};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{IpAddr, TcpStream};
use std::sync::{Arc, Mutex};

struct Resp {
    status: u16,
    headers: String,
    body: Vec<u8>,
}

impl Resp {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.body)
            .unwrap_or_else(|_| panic!("não é JSON: {}", String::from_utf8_lossy(&self.body)))
    }
}

/// Cliente HTTP mínimo (uma ligação por pedido).
fn http(port: u16, method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> Resp {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let mut req = format!(
        "{method} {path} HTTP/1.1\r\nConnection: close\r\nContent-Length: {}\r\n",
        body.len()
    );
    if !headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("host")) {
        req += &format!("Host: 127.0.0.1:{port}\r\n");
    }
    for (k, v) in headers {
        req += &format!("{k}: {v}\r\n");
    }
    req += "\r\n";
    s.write_all(req.as_bytes()).unwrap();
    s.write_all(body.as_bytes()).unwrap();
    let mut raw = Vec::new();
    s.read_to_end(&mut raw).unwrap();
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("resposta HTTP");
    let head = String::from_utf8_lossy(&raw[..split]).to_string();
    let status = head.split_whitespace().nth(1).unwrap().parse().unwrap();
    Resp {
        status,
        headers: head,
        body: raw[split + 4..].to_vec(),
    }
}

/// A porta fecha logo a seguir a `stop()`, mas a biblioteca HTTP larga o socket numa thread própria.
fn port_closes(port: u16) -> bool {
    for _ in 0..60 {
        if TcpStream::connect(("127.0.0.1", port)).is_err() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    false
}

const JSON: (&str, &str) = ("Content-Type", "application/json");

fn api(port: u16, extra: &[(&str, &str)], v: Value) -> Resp {
    let mut h = vec![JSON];
    h.extend_from_slice(extra);
    http(port, "POST", "/api", &h, &v.to_string())
}

struct Fixture {
    _tmp: tempfile::TempDir,
    host: Arc<Mutex<Host>>,
    server: ShareServer,
    port: u16,
}

fn fixture(trust_loopback: bool) -> Fixture {
    let tmp = tempfile::tempdir().unwrap();
    let ui = tmp.path().join("ui");
    std::fs::create_dir_all(&ui).unwrap();
    std::fs::write(ui.join("index.html"), "<h1>ScriptForge</h1>").unwrap();
    let mut h = Host::new(tmp.path().join("projetos"), tmp.path().join("estado.json"));
    let r: Value =
        serde_json::from_str(&h.handle_json(r#"{"op":"project_create","name":"Curta"}"#)).unwrap();
    assert_eq!(r["ok"], true);
    let host = Arc::new(Mutex::new(h));
    let server = serve(
        host.clone(),
        IpAddr::from([127, 0, 0, 1]),
        0,
        Config {
            trust_loopback,
            static_files: Some(static_dir(ui)),
        },
    )
    .unwrap();
    let port = server.port;
    Fixture {
        _tmp: tmp,
        host,
        server,
        port,
    }
}

/// Dono (loopback) inicia a partilha; devolve (token editor, token leitor).
fn start_sharing(f: &Fixture) -> (String, String) {
    let r = api(f.port, &[], json!({"op":"share_start","name":"Dona"})).json();
    assert_eq!(r["ok"], true, "{r}");
    let inv = r["collab"]["invites"].as_array().unwrap().clone();
    let tok = |role: &str| {
        inv.iter().find(|i| i["role"] == role).unwrap()["token"]
            .as_str()
            .unwrap()
            .to_string()
    };
    (tok("editor"), tok("viewer"))
}

fn join(port: u16, token: &str, name: &str) -> (Resp, String) {
    let r = http(
        port,
        "POST",
        "/join",
        &[JSON],
        &json!({"token": token, "name": name}).to_string(),
    );
    let key = r.json()["data"]["key"].as_str().unwrap_or("").to_string();
    (r, key)
}

fn new_character(n: u8, name: &str) -> Value {
    json!({"op":"dispatch","command":{"cmd":"create_character","id":format!("00000000-0000-0000-0000-0000000000{n:02}"),"name":name}})
}

#[test]
fn owner_over_loopback_and_everybody_else_needs_a_key() {
    let f = fixture(true);
    assert_eq!(
        api(f.port, &[], json!({"op":"snapshot"})).json()["ok"],
        true
    );

    // sem confiança no loopback (como a app desktop): ninguém sem chave entra
    let strict = fixture(false);
    let r = api(strict.port, &[], json!({"op":"snapshot"}));
    assert_eq!(r.status, 401);
    assert_eq!(r.json()["code"], "unauthorized");
    // uma chave inventada também não
    let r = api(
        strict.port,
        &[("X-Actor-Key", "abc")],
        json!({"op":"snapshot"}),
    );
    assert_eq!(r.status, 401);
}

#[test]
fn editors_write_viewers_read_and_owner_only_ops_stay_forbidden() {
    let f = fixture(true);
    let (editor, viewer) = start_sharing(&f);
    let (r, ek) = join(f.port, &editor, "Rui");
    assert_eq!(r.status, 200);
    assert!(
        r.headers.to_lowercase().contains("set-cookie: sfk"),
        "{}",
        r.headers
    );
    assert!(r.headers.to_lowercase().contains("httponly"));
    let (_, vk) = join(f.port, &viewer, "Ana");

    // o editor cria uma personagem e o dono vê-a
    let w = api(f.port, &[("X-Actor-Key", &ek)], new_character(1, "Maria")).json();
    assert_eq!(w["ok"], true, "{w}");
    let owner = api(f.port, &[], json!({"op":"snapshot"})).json();
    assert!(owner["snapshot"]["entries"].to_string().contains("Maria"));

    // o leitor lê mas não escreve
    let read = api(f.port, &[("X-Actor-Key", &vk)], json!({"op":"snapshot"})).json();
    assert_eq!(read["ok"], true);
    let denied = api(
        f.port,
        &[("X-Actor-Key", &vk)],
        new_character(2, "Clandestina"),
    )
    .json();
    assert_eq!(
        (denied["ok"].clone(), denied["code"].clone()),
        (json!(false), json!("forbidden"))
    );
    assert!(!api(f.port, &[], json!({"op":"snapshot"}))
        .json()
        .to_string()
        .contains("Clandestina"));

    // operações do dono recusadas a quem tem chave, mesmo a editores
    for op in [
        json!({"op":"share_stop"}),
        json!({"op":"kick","id":1}),
        json!({"op":"project_create","name":"X"}),
        json!({"op":"settings_set","settings":{}}),
    ] {
        let r = api(f.port, &[("X-Actor-Key", &ek)], op.clone()).json();
        assert_eq!(r["code"], "forbidden", "{op}");
    }
    assert!(f.host.lock().unwrap().sharing());

    // o dono expulsa o editor: a chave deixa de valer (401), e o leitor continua
    let peers = api(f.port, &[], json!({"op":"changes_since","since":0})).json();
    let rui = peers["collab"]["peers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "Rui")
        .unwrap()["id"]
        .clone();
    assert_eq!(
        api(f.port, &[], json!({"op":"kick","id":rui})).json()["ok"],
        true
    );
    assert_eq!(
        api(f.port, &[("X-Actor-Key", &ek)], json!({"op":"snapshot"})).status,
        401
    );
    assert_eq!(
        api(f.port, &[("X-Actor-Key", &vk)], json!({"op":"snapshot"})).status,
        200
    );

    // fim da partilha: ninguém entra, nem com convite antigo
    api(f.port, &[], json!({"op":"share_stop"}));
    assert_eq!(
        api(f.port, &[("X-Actor-Key", &vk)], json!({"op":"snapshot"})).status,
        401
    );
    let (late, _) = join(f.port, &editor, "Tarde");
    assert_eq!(late.status, 403);
}

#[test]
fn requests_from_other_websites_are_refused() {
    let f = fixture(true);
    let snap = json!({"op":"snapshot"}).to_string();
    // form/fetch "simples" de outro site: sem application/json
    let r = http(
        f.port,
        "POST",
        "/api",
        &[("Content-Type", "text/plain")],
        &snap,
    );
    assert_eq!(r.status, 415);
    // origem diferente do anfitrião
    let r = http(
        f.port,
        "POST",
        "/api",
        &[JSON, ("Origin", "https://evil.example")],
        &snap,
    );
    assert_eq!(r.status, 403);
    // a própria interface (mesma origem) continua a funcionar
    let same = format!("http://127.0.0.1:{}", f.port);
    let r = http(f.port, "POST", "/api", &[JSON, ("Origin", &same)], &snap);
    assert_eq!(r.status, 200);
    // DNS rebinding: o nome aponta para 127.0.0.1 mas o cabeçalho Host não é local
    let r = http(
        f.port,
        "POST",
        "/api",
        &[JSON, ("Host", "evil.example:80")],
        &snap,
    );
    assert_eq!(r.status, 401);
    let r = http(
        f.port,
        "POST",
        "/api",
        &[JSON, ("Host", "localhost:80")],
        &snap,
    );
    assert_eq!(r.status, 200);
}

#[test]
fn assets_need_a_session_but_the_interface_is_public() {
    let f = fixture(true);
    let (editor, _) = start_sharing(&f);
    let (_, key) = join(f.port, &editor, "Rui");

    // enviar uma imagem (1x1 png) como convidado
    let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
    let up = api(
        f.port,
        &[("X-Actor-Key", &key)],
        json!({"op":"import_asset","name":"a.png","mime":"image/png","data_b64":png}),
    )
    .json();
    assert_eq!(up["ok"], true, "{up}");
    let hash = up["data"]["hash"]
        .as_str()
        .expect("hash do ficheiro")
        .to_string();

    let path = format!("/asset/{hash}");
    assert_eq!(
        http(f.port, "GET", &path, &[], "").status,
        200,
        "o dono (loopback) lê"
    );
    let strict = fixture(false);
    assert_eq!(
        http(strict.port, "GET", &path, &[], "").status,
        401,
        "sem sessão não há imagens"
    );

    let cookie = format!("sfk{}={}", f.port, key);
    let r = http(f.port, "GET", &path, &[("Cookie", &cookie)], "");
    assert_eq!(r.status, 200);
    assert!(r.headers.to_lowercase().contains("image/png"));
    assert!(r.headers.to_lowercase().contains("private"));
    let bad = http(
        f.port,
        "GET",
        &path,
        &[("Cookie", &format!("sfk{}=errada", f.port))],
        "",
    );
    assert_eq!(bad.status, 401);

    // a interface carrega sem credenciais e não deixa o convite escapar por Referer
    let page = http(strict.port, "GET", "/", &[], "");
    assert_eq!(page.status, 200);
    assert_eq!(String::from_utf8_lossy(&page.body), "<h1>ScriptForge</h1>");
    assert!(page
        .headers
        .to_lowercase()
        .contains("referrer-policy: no-referrer"));
    assert_eq!(
        http(strict.port, "GET", "/../../etc/passwd", &[], "").status,
        404
    );
    assert_eq!(http(strict.port, "GET", "/%2e%2e/x", &[], "").status, 404);
}

#[test]
fn stopping_the_server_closes_the_port() {
    let f = fixture(true);
    let port = f.port;
    assert_eq!(api(port, &[], json!({"op":"snapshot"})).status, 200);
    f.server.stop();
    assert!(port_closes(port), "a porta {port} continua aberta");
}

#[test]
fn controller_opens_the_port_only_while_sharing() {
    let tmp = tempfile::tempdir().unwrap();
    let mut h = Host::new(tmp.path().join("p"), tmp.path().join("e.json"));
    h.handle_json(r#"{"op":"project_create","name":"Curta"}"#);
    let ctl = ShareController::new(Arc::new(Mutex::new(h)), Config::default(), 0);

    let started: Value =
        serde_json::from_str(&ctl.api(r#"{"op":"share_start","name":"Dona"}"#)).unwrap();
    assert_eq!(started["ok"], true, "{started}");
    let port = started["net"]["port"].as_u64().unwrap() as u16;
    assert!(port > 0);
    assert_eq!(
        serde_json::from_str::<Value>(&ctl.api(r#"{"op":"app_state"}"#)).unwrap()["data"]["net"]
            ["port"],
        port
    );
    // alguém na rede entra com o convite
    let invites = started["collab"]["invites"].as_array().unwrap();
    let tok = invites.iter().find(|i| i["role"] == "viewer").unwrap()["token"]
        .as_str()
        .unwrap();
    let (r, key) = join(port, tok, "Ana");
    assert_eq!(r.status, 200);
    assert_eq!(
        api(port, &[("X-Actor-Key", &key)], json!({"op":"snapshot"})).status,
        200
    );
    // sem chave e sem confiança no loopback: 401
    assert_eq!(api(port, &[], json!({"op":"snapshot"})).status, 401);

    // o dono para: a porta fecha e a interface deixa de ter `net`
    ctl.api(r#"{"op":"share_stop"}"#);
    assert!(port_closes(port), "a porta {port} continua aberta");
    assert_eq!(
        serde_json::from_str::<Value>(&ctl.api(r#"{"op":"app_state"}"#)).unwrap()["data"]["net"],
        Value::Null
    );

    // partilhar outra vez abre uma porta, e fechar o projeto fecha-a
    let again: Value =
        serde_json::from_str(&ctl.api(r#"{"op":"share_start","name":"Dona"}"#)).unwrap();
    let port2 = again["net"]["port"].as_u64().unwrap() as u16;
    ctl.api(r#"{"op":"project_close"}"#);
    assert!(port_closes(port2), "a porta {port2} continua aberta");
    ctl.shutdown();
}
