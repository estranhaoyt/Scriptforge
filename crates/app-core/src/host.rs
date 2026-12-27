//! Gestão de projetos: criar, abrir, fechar e lembrar o último. A `Session` trata de UM projeto;
//! o `Host` fica por cima, para a interface nunca ficar presa a uma pasta.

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
    open: Option<(PathBuf, Session<FolderRepo>)>,
    remembered: Remembered,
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
        Host {
            root: root.into(),
            state_file,
            open: None,
            remembered,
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

    fn set_open(&mut self, dir: &Path, session: Session<FolderRepo>) {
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
            "projects": self.list(),
        })
    }

    fn ok_state(&self) -> String {
        json!({ "ok": true, "data": self.state() }).to_string()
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
}
