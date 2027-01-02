//! Gestão de projetos: criar, abrir, fechar e lembrar o último. A `Session` trata de UM projeto;
//! o `Host` fica por cima, para a interface nunca ficar presa a uma pasta.

use crate::collab::{Actor, Role};
use crate::settings::Settings;
use crate::Session;
use persist_fs::FolderRepo;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use store::{ProjectRepository, Store};

#[derive(Default, Serialize, Deserialize)]
struct Remembered {
    last: Option<PathBuf>,
    /// Projetos abertos de fora da pasta de projetos, para aparecerem na lista.
    recent: Vec<PathBuf>,
}

pub struct Host {
    /// Onde os projetos novos são criados e listados.
    root: PathBuf,
    state_file: PathBuf,
    settings_file: PathBuf,
    settings: Settings,
    open: Option<(PathBuf, Session<FolderRepo>)>,
    remembered: Remembered,
    /// Onde o servidor de partilha está a escutar (só enquanto o projeto é partilhado).
    net: Option<Value>,
}

fn err(msg: impl Into<String>) -> String {
    json!({ "ok": false, "error": msg.into() }).to_string()
}

fn project_name(dir: &Path) -> Option<String> {
    let text = fs::read_to_string(dir.join("project.json")).ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    v.get("name")?.as_str().map(str::to_string)
}

/// "O Meu Filme!" -> "o-meu-filme": nome de pasta seguro em qualquer sistema.
fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_matches('-').to_string();
    if out.is_empty() {
        "projeto".into()
    } else {
        out
    }
}

impl Host {
    pub fn new(root: impl Into<PathBuf>, state_file: impl Into<PathBuf>) -> Self {
        let state_file = state_file.into();
        let remembered = fs::read_to_string(&state_file)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        // Um settings.json ilegível não impede a app de arrancar: usam-se os valores por omissão
        // (o ficheiro só é substituído quando o utilizador gravar outras definições).
        let settings_file = state_file.with_file_name("settings.json");
        let mut settings: Settings = fs::read_to_string(&settings_file)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        settings.sanitize();
        if settings.validate().is_err() {
            settings = Settings::default();
        }
        Host {
            root: root.into(),
            state_file,
            settings_file,
            settings,
            open: None,
            remembered,
            net: None,
        }
    }

    /// O transporte diz onde está a escutar (`{port, addrs}`); `None` quando a partilha acaba.
    pub fn set_net(&mut self, net: Option<Value>) {
        self.net = net;
    }

    /// Quem é a pessoa que enviou esta chave (`None`: chave desconhecida ou partilha terminada).
    pub fn authenticate(&self, key: &str) -> Option<Actor> {
        self.open.as_ref().and_then(|(_, s)| s.authenticate(key))
    }

    /// Há um projeto aberto e partilhado?
    pub fn sharing(&self) -> bool {
        self.open.as_ref().is_some_and(|(_, s)| s.sharing())
    }

    /// Entra com um convite e recebe a chave secreta.
    pub fn join(&mut self, token: &str, name: &str) -> Result<Value, String> {
        match self.open.as_mut() {
            Some((_, s)) => s.join(token, name),
            None => Err("Esta partilha já terminou.".into()),
        }
    }

    fn remember(&mut self) {
        if let Some(parent) = self.state_file.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string_pretty(&self.remembered) {
            let _ = fs::write(&self.state_file, text);
        }
    }

    /// Reabre o último projeto, se ainda existir. Devolve se abriu.
    pub fn reopen_last(&mut self) -> bool {
        match self.remembered.last.clone() {
            Some(p) => self.open_dir(&p).is_ok(),
            None => false,
        }
    }

    pub fn open_dir(&mut self, dir: &Path) -> Result<(), String> {
        let repo = FolderRepo::new(dir);
        if repo.load().map_err(|e| e.to_string())?.is_none() {
            return Err("Esta pasta não tem um projeto ScriptForge.".into());
        }
        let store = Store::open(repo).map_err(|e| e.to_string())?;
        self.set_open(dir, Session::new(store));
        Ok(())
    }

    pub fn create_in_root(&mut self, name: &str) -> Result<PathBuf, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Dá um nome ao projeto.".into());
        }
        fs::create_dir_all(&self.root).map_err(|e| e.to_string())?;
        let base = slug(name);
        let mut dir = self.root.join(&base);
        let mut n = 2;
        while dir.exists() {
            dir = self.root.join(format!("{base}-{n}"));
            n += 1;
        }
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let store = Store::create(FolderRepo::new(&dir), name).map_err(|e| e.to_string())?;
        self.set_open(&dir, Session::new(store));
        Ok(dir)
    }

    /// Cria um projeto numa pasta já escolhida (usado pelo servidor de desenvolvimento).
    pub fn create_at(&mut self, dir: &Path, name: &str) -> Result<(), String> {
        let store = Store::create(FolderRepo::new(dir), name).map_err(|e| e.to_string())?;
        self.set_open(dir, Session::new(store));
        Ok(())
    }

    fn set_open(&mut self, dir: &Path, mut session: Session<FolderRepo>) {
        session.set_pdf_options(self.settings.pdf.to_options());
        // trocar de projeto termina a partilha do anterior (a sessão antiga deixa de existir)
        self.open = Some((dir.to_path_buf(), session));
        self.remembered.last = Some(dir.to_path_buf());
        if !dir.starts_with(&self.root) {
            self.remembered.recent.retain(|p| p != dir);
            self.remembered.recent.insert(0, dir.to_path_buf());
            self.remembered.recent.truncate(20);
        }
        self.remember();
    }

    pub fn asset(&self, hash: &str) -> Option<(Vec<u8>, String)> {
        self.open.as_ref().and_then(|(_, s)| s.asset(hash))
    }

    fn list(&self) -> Vec<Value> {
        let mut dirs: Vec<PathBuf> = fs::read_dir(&self.root)
            .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).collect())
            .unwrap_or_default();
        for r in &self.remembered.recent {
            if !dirs.contains(r) {
                dirs.push(r.clone());
            }
        }
        let mut out: Vec<(std::time::SystemTime, Value)> = dirs
            .into_iter()
            .filter_map(|d| {
                let name = project_name(&d)?;
                let modified = fs::metadata(d.join("project.json"))
                    .and_then(|m| m.modified())
                    .unwrap_or(std::time::UNIX_EPOCH);
                let is_open = self.open.as_ref().is_some_and(|(p, _)| *p == d);
                Some((
                    modified,
                    json!({ "name": name, "path": d, "open": is_open }),
                ))
            })
            .collect();
        out.sort_by_key(|e| std::cmp::Reverse(e.0));
        out.into_iter().map(|(_, v)| v).collect()
    }

    fn state(&self) -> Value {
        json!({
            "open": self.open.is_some(),
            "path": self.open.as_ref().map(|(p, _)| p),
            "root": self.root,
            "settings": self.settings,
            // as definições por tipo de guião precisam de saber os tipos de bloco, mesmo sem projeto aberto
            "profiles": crate::profiles(),
            "projects": self.list(),
            "net": self.net,
        })
    }

    /// O que um convidado pode saber da app: nunca caminhos, nem a lista de projetos do dono.
    fn guest_state(&self) -> String {
        json!({ "ok": true, "data": {
            "open": self.open.is_some(),
            "guest": true,
            "path": null,
            "root": null,
            "settings": self.settings,
            "profiles": crate::profiles(),
            "projects": [],
            "net": null,
        }})
        .to_string()
    }

    /// Grava as definições por inteiro e de forma atómica (ficheiro temporário + renomear).
    fn save_settings(&self, s: &Settings) -> Result<(), String> {
        if let Some(parent) = self.settings_file.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let tmp = self.settings_file.with_extension("json.tmp");
        let text = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
        fs::write(&tmp, text).map_err(|e| format!("não consegui gravar as definições: {e}"))?;
        fs::rename(&tmp, &self.settings_file)
            .map_err(|e| format!("não consegui gravar as definições: {e}"))
    }

    fn set_settings(&mut self, v: &Value) -> Result<(), String> {
        let mut s: Settings =
            serde_json::from_value(v.clone()).map_err(|e| format!("definições inválidas: {e}"))?;
        s.sanitize();
        s.validate()?;
        self.save_settings(&s)?;
        if let Some((_, session)) = &mut self.open {
            session.set_pdf_options(s.pdf.to_options());
        }
        self.settings = s;
        Ok(())
    }

    fn ok_state(&self) -> String {
        json!({ "ok": true, "data": self.state() }).to_string()
    }

    /// Pedido feito por alguém. O dono tem acesso a tudo; um convidado só às operações do projeto
    /// partilhado (lista fechada: o que não está nela é recusado, mesmo que venha a existir mais tarde).
    pub fn handle_json_as(&mut self, actor: Actor, body: &str) -> String {
        if actor.role == Role::Owner {
            return self.handle_json(body);
        }
        let v: Value = match serde_json::from_str(body) {
            Ok(v) => v,
            Err(e) => return err(format!("pedido inválido: {e}")),
        };
        const GUEST_OPS: &[&str] = &[
            "snapshot",
            "changes_since",
            "presence_set",
            "dispatch",
            "transaction",
            "undo",
            "redo",
            "import_asset",
            "export_fountain",
            "export_pdf",
            "page_count",
            "backlinks",
            "leave",
        ];
        match v.get("op").and_then(Value::as_str) {
            Some("app_state") => self.guest_state(),
            Some(op) if GUEST_OPS.contains(&op) => match self.open.as_mut() {
                Some((_, s)) => s.handle_json_as(actor, body),
                None => err("Esta partilha já terminou."),
            },
            _ => json!({
                "ok": false,
                "code": "forbidden",
                "error": "Só quem tem o projeto aberto na sua app pode fazer isto.",
            })
            .to_string(),
        }
    }

    /// Operações de projeto tratam-se aqui; tudo o resto vai para o projeto aberto.
    pub fn handle_json(&mut self, body: &str) -> String {
        let v: Value = match serde_json::from_str(body) {
            Ok(v) => v,
            Err(e) => return err(format!("pedido inválido: {e}")),
        };
        let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
        match v.get("op").and_then(Value::as_str) {
            Some("app_state") => self.ok_state(),
            Some("project_create") => {
                match self.create_in_root(&text("name").unwrap_or_default()) {
                    Ok(_) => self.ok_state(),
                    Err(e) => err(e),
                }
            }
            Some("project_open") => match text("path") {
                Some(p) => match self.open_dir(Path::new(&p)) {
                    Ok(()) => self.ok_state(),
                    Err(e) => err(e),
                },
                None => err("falta o caminho do projeto"),
            },
            Some("settings_set") => match v.get("settings") {
                Some(s) => match self.set_settings(s) {
                    Ok(()) => self.ok_state(),
                    Err(e) => err(e),
                },
                None => err("faltam as definições"),
            },
            Some("settings_defaults") => {
                json!({ "ok": true, "data": Settings::default() }).to_string()
            }
            Some("project_close") => {
                self.open = None;
                self.remembered.last = None;
                self.remember();
                self.ok_state()
            }
            _ => match self.open.as_mut() {
                Some((_, s)) => s.handle_json(body),
                None => err("Nenhum projeto aberto."),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{engine::general_purpose::STANDARD, Engine};
    use domain::Id;

    fn host(dir: &Path) -> Host {
        Host::new(dir.join("projetos"), dir.join("estado.json"))
    }

    fn call(h: &mut Host, v: Value) -> Value {
        serde_json::from_str(&h.handle_json(&v.to_string())).unwrap()
    }

    #[test]
    fn create_open_close_and_remember_last() {
        let tmp = tempfile::tempdir().unwrap();
        let mut h = host(tmp.path());
        assert_eq!(call(&mut h, json!({"op":"snapshot"}))["ok"], false);

        let r = call(&mut h, json!({"op":"project_create","name":"O Meu Filme!"}));
        assert_eq!(r["ok"], true);
        assert_eq!(r["data"]["open"], true);
        let r2 = call(&mut h, json!({"op":"project_create","name":"O Meu Filme!"}));
        assert_eq!(
            r2["data"]["projects"].as_array().unwrap().len(),
            2,
            "o mesmo nome cria outra pasta"
        );
        assert!(tmp.path().join("projetos/o-meu-filme").exists());
        assert!(tmp.path().join("projetos/o-meu-filme-2").exists());
        assert_eq!(
            call(&mut h, json!({"op":"snapshot"}))["snapshot"]["name"],
            "O Meu Filme!"
        );

        let closed = call(&mut h, json!({"op":"project_close"}));
        assert_eq!(closed["data"]["open"], false);
        assert!(
            !host(tmp.path()).reopen_last(),
            "depois de fechar não reabre sozinho"
        );

        let path = tmp.path().join("projetos/o-meu-filme");
        let opened = call(&mut h, json!({"op":"project_open","path":path}));
        assert_eq!(opened["data"]["open"], true);
        let mut fresh = host(tmp.path());
        assert!(fresh.reopen_last(), "o último projeto reabre ao arrancar");
    }

    #[test]
    fn open_rejects_folders_without_a_project() {
        let tmp = tempfile::tempdir().unwrap();
        let mut h = host(tmp.path());
        let r = call(&mut h, json!({"op":"project_open","path":tmp.path()}));
        assert_eq!(r["ok"], false);
        assert_eq!(
            call(&mut h, json!({"op":"project_create","name":"   "}))["ok"],
            false
        );
    }

    #[test]
    fn slug_is_safe() {
        assert_eq!(slug("  ../../etc/Pássaro Azul  "), "etc-pássaro-azul");
        assert_eq!(slug("???"), "projeto");
    }

    #[test]
    fn settings_load_defaults_save_validate_and_survive_restart() {
        let tmp = tempfile::tempdir().unwrap();
        let mut h = host(tmp.path());
        let r = call(&mut h, json!({"op":"app_state"}));
        assert_eq!(r["data"]["settings"]["ui_language"], "pt-PT");
        assert_eq!(r["data"]["settings"]["kinds"]["dubbing"]["timecode"], true);

        let mut s = r["data"]["settings"].clone();
        s["ui_language"] = json!("en");
        s["kinds"]["comic"]["labels"] = json!({"panel": "Quadro"});
        let ok = call(&mut h, json!({"op":"settings_set","settings":s}));
        assert_eq!(ok["ok"], true, "{ok}");
        assert_eq!(ok["data"]["settings"]["ui_language"], "en");
        assert!(tmp.path().join("settings.json").exists());
        assert!(
            !tmp.path().join("settings.json.tmp").exists(),
            "não fica ficheiro temporário"
        );

        // inválido: recusado e nada muda
        let mut bad = ok["data"]["settings"].clone();
        bad["kinds"]["dubbing"]["max_syllables_per_second"] = json!(99);
        let e = call(&mut h, json!({"op":"settings_set","settings":bad}));
        assert_eq!(e["ok"], false);
        assert!(e["error"].as_str().unwrap().contains("Sílabas por segundo"));
        assert_eq!(
            call(&mut h, json!({"op":"app_state"}))["data"]["settings"]["kinds"]["dubbing"]
                ["max_syllables_per_second"],
            15.0
        );

        // reiniciar a app: as definições voltam
        let mut again = host(tmp.path());
        let st = call(&mut again, json!({"op":"app_state"}));
        assert_eq!(st["data"]["settings"]["ui_language"], "en");
        assert_eq!(
            st["data"]["settings"]["kinds"]["comic"]["labels"]["panel"],
            "Quadro"
        );

        // ficheiro estragado: a app arranca com os valores por omissão
        std::fs::write(tmp.path().join("settings.json"), "{ isto não é json").unwrap();
        let mut broken = host(tmp.path());
        assert_eq!(
            call(&mut broken, json!({"op":"app_state"}))["data"]["settings"]["ui_language"],
            "pt-PT"
        );

        let d = call(&mut broken, json!({"op":"settings_defaults"}));
        assert_eq!(d["data"]["kinds"]["film"]["reading_wpm"], 180);
        assert_eq!(call(&mut broken, json!({"op":"settings_set"}))["ok"], false);
        assert_eq!(
            call(
                &mut broken,
                json!({"op":"settings_set","settings":{"pdf":{"font_size":"grande"}}})
            )["ok"],
            false
        );
    }

    fn call_as(h: &mut Host, a: Actor, v: Value) -> Value {
        serde_json::from_str(&h.handle_json_as(a, &v.to_string())).unwrap()
    }

    fn share(h: &mut Host) -> (String, String) {
        let r = call(h, json!({"op":"share_start","name":"Dona"}));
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

    #[test]
    fn guests_join_through_the_host_and_only_reach_the_shared_project() {
        let tmp = tempfile::tempdir().unwrap();
        let mut h = host(tmp.path());
        // sem projeto: ninguém entra
        assert!(h.join("x", "Rui").is_err());
        assert!(h.authenticate("x").is_none());

        call(&mut h, json!({"op":"project_create","name":"Curta"}));
        assert!(!h.sharing());
        let (editor_tok, viewer_tok) = share(&mut h);
        assert!(h.sharing());
        h.set_net(Some(json!({"port": 7000, "addrs": ["192.168.1.5"]})));
        assert_eq!(
            call(&mut h, json!({"op":"app_state"}))["data"]["net"]["port"],
            7000
        );

        let e = h.join(&editor_tok, "Rui").unwrap();
        let v = h.join(&viewer_tok, "Ana").unwrap();
        let ed = h.authenticate(e["key"].as_str().unwrap()).unwrap();
        let vw = h.authenticate(v["key"].as_str().unwrap()).unwrap();
        assert_eq!((ed.role, vw.role), (Role::Editor, Role::Viewer));
        assert!(h.authenticate("chave-inventada").is_none());
        assert!(h.authenticate("").is_none());

        // o convidado vê o estado da app sem caminhos nem lista de projetos
        let st = call_as(&mut h, ed, json!({"op":"app_state"}));
        assert_eq!(st["data"]["guest"], true);
        assert_eq!(st["data"]["path"], Value::Null);
        assert_eq!(st["data"]["root"], Value::Null);
        assert_eq!(st["data"]["net"], Value::Null);
        assert!(st["data"]["projects"].as_array().unwrap().is_empty());
        assert!(
            !st.to_string().contains(tmp.path().to_str().unwrap()),
            "nenhum caminho do dono"
        );

        // operações do dono: todas recusadas com `forbidden`
        for op in [
            json!({"op":"project_create","name":"Roubado"}),
            json!({"op":"project_open","path":tmp.path()}),
            json!({"op":"project_close"}),
            json!({"op":"settings_set","settings":{}}),
            json!({"op":"settings_defaults"}),
            json!({"op":"share_stop"}),
            json!({"op":"share_regenerate"}),
            json!({"op":"kick","id":1}),
            json!({"op":"inventada"}),
        ] {
            let r = call_as(&mut h, ed, op.clone());
            assert_eq!(r["ok"], false, "{op}");
            assert_eq!(r["code"], "forbidden", "{op}");
        }
        assert!(
            h.sharing(),
            "um convidado não consegue acabar com a partilha"
        );
        assert!(tmp.path().join("projetos/curta").exists());
        assert!(!tmp.path().join("projetos/roubado").exists());

        // o editor escreve; o leitor só lê
        let snap = call_as(&mut h, ed, json!({"op":"snapshot"}));
        assert_eq!(snap["ok"], true);
        let r = call_as(&mut h, vw, json!({"op":"undo"}));
        assert_eq!(r["code"], "forbidden");

        // o dono continua a ver a partilha com as duas pessoas
        let owner = call(&mut h, json!({"op":"changes_since","since":0}));
        let peers = owner["collab"]["peers"].as_array().unwrap();
        assert_eq!(peers.len(), 3, "o dono e as duas pessoas convidadas");
        assert_eq!(peers.iter().filter(|p| p["me"] == true).count(), 1);

        // acabar a partilha invalida as chaves
        call(&mut h, json!({"op":"share_stop"}));
        assert!(h.authenticate(e["key"].as_str().unwrap()).is_none());
        assert!(h.join(&editor_tok, "Tarde").is_err());
    }

    #[test]
    fn switching_or_closing_the_project_ends_sharing() {
        let tmp = tempfile::tempdir().unwrap();
        let mut h = host(tmp.path());
        call(&mut h, json!({"op":"project_create","name":"Um"}));
        let (tok, _) = share(&mut h);
        let key = h.join(&tok, "Rui").unwrap()["key"]
            .as_str()
            .unwrap()
            .to_string();
        h.set_net(Some(json!({"port": 1, "addrs": []})));
        assert!(h.authenticate(&key).is_some());

        call(&mut h, json!({"op":"project_create","name":"Dois"}));
        assert!(
            h.authenticate(&key).is_none(),
            "outro projeto: a chave antiga não vale"
        );
        assert!(!h.sharing());
        // o endereço de rede é do transporte (o `ShareController` limpa-o): o Host não o apaga sozinho
        assert_eq!(
            call(&mut h, json!({"op":"app_state"}))["data"]["net"]["port"],
            1
        );

        let (tok2, _) = share(&mut h);
        let key2 = h.join(&tok2, "Rui").unwrap()["key"]
            .as_str()
            .unwrap()
            .to_string();
        call(&mut h, json!({"op":"project_close"}));
        assert!(h.authenticate(&key2).is_none());
        let guest = Actor {
            id: 5,
            role: Role::Editor,
        };
        assert_eq!(
            call_as(&mut h, guest, json!({"op":"snapshot"}))["ok"],
            false
        );
    }

    #[test]
    fn pdf_settings_reach_the_open_project_and_new_ones() {
        let tmp = tempfile::tempdir().unwrap();
        let mut h = host(tmp.path());
        call(&mut h, json!({"op":"project_create","name":"Curta"}));
        let sc = Id::new();
        call(
            &mut h,
            json!({"op":"dispatch","command":{"cmd":"create_script","id":sc,"name":"Maré","kind":"film"}}),
        );
        let units: Vec<Value> = (0..150)
            .map(|i| {
                json!({"id": Id::new(), "title": format!("Cena {i}"), "blocks": [
                    {"id": Id::new(), "kind": "action", "content": [{"type":"text","text":"Palavra palavra palavra palavra palavra palavra palavra palavra palavra."}]}
                ]})
            })
            .collect();
        let r = call(
            &mut h,
            json!({"op":"dispatch","command":{"cmd":"set_units","script":sc,"units":units}}),
        );
        assert_eq!(r["ok"], true, "{r}");
        let pages = |h: &mut Host| {
            call(h, json!({"op":"page_count","script":sc}))["data"]["pages"]
                .as_u64()
                .unwrap()
        };
        let media = |h: &mut Host| {
            let r = call(h, json!({"op":"export_pdf","script":sc}));
            let bytes = STANDARD
                .decode(r["data"]["data_b64"].as_str().unwrap())
                .unwrap();
            String::from_utf8_lossy(&bytes).into_owned()
        };
        let normal = pages(&mut h);
        assert!(media(&mut h).contains("/MediaBox [0 0 595 842]"));

        let mut s = call(&mut h, json!({"op":"app_state"}))["data"]["settings"].clone();
        s["pdf"]["font_size"] = json!(16);
        s["pdf"]["paper"] = json!("letter");
        assert_eq!(
            call(&mut h, json!({"op":"settings_set","settings":s}))["ok"],
            true
        );
        assert!(pages(&mut h) > normal, "letra maior, mais páginas");
        assert!(media(&mut h).contains("/MediaBox [0 0 612 792]"));

        // outro projeto aberto depois já nasce com as definições
        let path = h.open.as_ref().unwrap().0.clone();
        call(&mut h, json!({"op":"project_close"}));
        call(&mut h, json!({"op":"project_open","path":path}));
        assert!(media(&mut h).contains("/MediaBox [0 0 612 792]"));
    }
}
