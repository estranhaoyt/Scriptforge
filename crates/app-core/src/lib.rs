//! API serializável entre a interface e o store. É a única fronteira que a UI vê:
//! o shell Tauri expõe `Session::handle_json` como comando e o servidor de desenvolvimento
//! expõe-no por HTTP. A lógica fica toda aqui, nunca na interface.

mod host;
mod import;
pub use host::Host;
pub use import::{ImportOptions, ImportSource};

use base64::{engine::general_purpose::STANDARD, Engine};
use domain::{Command, Entity, Id, Place, Resolved, ScriptKind};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use store::{ProjectRepository, Store};

const MAX_ASSET: usize = 50 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Request {
    Snapshot,
    Dispatch {
        command: Command,
    },
    Transaction {
        commands: Vec<Command>,
    },
    Undo,
    Redo,
    ImportAsset {
        name: String,
        mime: String,
        data_b64: String,
    },
    ExportFountain {
        script: Id,
    },
    Backlinks {
        id: Id,
    },
    ExportPdf {
        script: Id,
    },
    ImportPreview {
        source: ImportSource,
    },
    ImportApply {
        source: ImportSource,
        #[serde(default)]
        options: ImportOptions,
    },
}

#[derive(Serialize)]
pub struct EntryDto<'a> {
    pub id: Id,
    pub rev: u64,
    pub deleted: bool,
    pub tags: &'a [String],
    pub entity: &'a Entity,
}

#[derive(Serialize)]
pub struct ProfileDto {
    pub kind: ScriptKind,
    pub unit_label: &'static str,
    pub block_kinds: &'static [&'static str],
}

#[derive(Serialize)]
pub struct ViewDto<'a> {
    /// Cresce a cada pedido. A interface descarta snapshots mais antigos que o que já tem,
    /// porque as respostas podem chegar fora de ordem.
    pub seq: u64,
    /// Perfis vêm do domínio: a interface nunca duplica regras de cada tipo de guião.
    pub profiles: Vec<ProfileDto>,
    pub name: &'a str,
    pub can_undo: bool,
    pub can_redo: bool,
    pub entries: Vec<EntryDto<'a>>,
}

#[derive(Serialize)]
pub struct BacklinkDto {
    pub source: Id,
    pub place: &'static str,
    pub unit: Option<Id>,
    pub block: Option<Id>,
    pub node: Option<Id>,
    pub slide: Option<Id>,
}

pub struct Session<R: ProjectRepository> {
    store: Store<R>,
    seq: u64,
}

impl<R: ProjectRepository> Session<R> {
    pub fn new(store: Store<R>) -> Self {
        Session { store, seq: 0 }
    }

    pub fn store(&self) -> &Store<R> {
        &self.store
    }

    /// Ponto de entrada para qualquer transporte: JSON entra, JSON sai, nunca entra em pânico.
    pub fn handle_json(&mut self, body: &str) -> String {
        let out = match serde_json::from_str::<Request>(body) {
            Ok(req) => self.handle(req),
            Err(e) => json!({ "ok": false, "error": format!("pedido inválido: {e}") }),
        };
        out.to_string()
    }

    pub fn handle(&mut self, req: Request) -> Value {
        self.seq += 1;
        match self.run(req) {
            Ok(data) => {
                let mut v = json!({ "ok": true, "snapshot": self.snapshot() });
                if let Some(d) = data {
                    v["data"] = d;
                }
                v
            }
            Err(e) => json!({ "ok": false, "error": e, "snapshot": self.snapshot() }),
        }
    }

    fn snapshot(&self) -> Value {
        let p = self.store.project();
        let dto = ViewDto {
            seq: self.seq,
            profiles: ScriptKind::ALL
                .iter()
                .map(|k| {
                    let pr = k.profile();
                    ProfileDto {
                        kind: *k,
                        unit_label: pr.unit_label,
                        block_kinds: pr.block_kinds,
                    }
                })
                .collect(),
            name: p.name(),
            can_undo: self.store.can_undo(),
            can_redo: self.store.can_redo(),
            entries: p
                .entries()
                .map(|(id, e)| EntryDto {
                    id: *id,
                    rev: e.rev,
                    deleted: e.deleted,
                    tags: &e.tags,
                    entity: &e.entity,
                })
                .collect(),
        };
        serde_json::to_value(dto).unwrap_or(Value::Null)
    }

    fn run(&mut self, req: Request) -> Result<Option<Value>, String> {
        let s = |e: store::StoreError| e.to_string();
        match req {
            Request::Snapshot => Ok(None),
            Request::Dispatch { command } => self.store.dispatch(command).map(|_| None).map_err(s),
            Request::Transaction { commands } => {
                self.store.transaction(commands).map(|_| None).map_err(s)
            }
            Request::Undo => self.store.undo().map(|_| None).map_err(s),
            Request::Redo => self.store.redo().map(|_| None).map_err(s),
            Request::ImportAsset {
                name,
                mime,
                data_b64,
            } => {
                let bytes = STANDARD
                    .decode(data_b64.trim())
                    .map_err(|e| format!("base64 inválido: {e}"))?;
                if bytes.len() > MAX_ASSET {
                    return Err("ficheiro demasiado grande (máximo 50 MB)".into());
                }
                let hash = self.store.put_asset(&bytes).map_err(s)?;
                if let Some(id) = self.media_by_hash(&hash) {
                    return Ok(Some(json!({ "media": id, "hash": hash, "reused": true })));
                }
                let id = Id::new();
                self.store
                    .dispatch(Command::AddMedia {
                        id,
                        hash: hash.clone(),
                        name,
                        mime,
                    })
                    .map_err(s)?;
                Ok(Some(json!({ "media": id, "hash": hash, "reused": false })))
            }
            Request::ExportPdf { script } => pdf_export::export(self.store.project(), script)
                .map(|bytes| Some(json!({ "data_b64": STANDARD.encode(bytes) })))
                .map_err(|e| e.to_string()),
            Request::ImportPreview { source } => self.import_preview(source),
            Request::ImportApply { source, options } => self.import_apply(source, options),
            Request::ExportFountain { script } => fountain::export(self.store.project(), script)
                .map(|t| Some(json!({ "text": t })))
                .map_err(|e| e.to_string()),
            Request::Backlinks { id } => {
                let links: Vec<BacklinkDto> = self
                    .store
                    .project()
                    .backlinks(id)
                    .into_iter()
                    .map(|b| match b.place {
                        Place::ScriptBlock { unit, block } => BacklinkDto {
                            source: b.source,
                            place: "script",
                            unit: Some(unit),
                            block: Some(block),
                            node: None,
                            slide: None,
                        },
                        Place::MindNode { node } => BacklinkDto {
                            source: b.source,
                            place: "mindmap",
                            unit: None,
                            block: None,
                            node: Some(node),
                            slide: None,
                        },
                        Place::Slide { slide } => BacklinkDto {
                            source: b.source,
                            place: "slide",
                            unit: None,
                            block: None,
                            node: None,
                            slide: Some(slide),
                        },
                        Place::Gallery => BacklinkDto {
                            source: b.source,
                            place: "gallery",
                            unit: None,
                            block: None,
                            node: None,
                            slide: None,
                        },
                    })
                    .collect();
                Ok(Some(
                    serde_json::to_value(links).map_err(|e| e.to_string())?,
                ))
            }
        }
    }

    fn media_by_hash(&self, hash: &str) -> Option<Id> {
        self.store
            .project()
            .entries()
            .find_map(|(id, e)| match (&e.entity, e.deleted) {
                (Entity::Media(m), false) if m.hash == hash => Some(*id),
                _ => None,
            })
    }

    /// Bytes + mime de um media, para a interface mostrar imagens.
    pub fn asset(&self, hash: &str) -> Option<(Vec<u8>, String)> {
        let mime = self
            .store
            .project()
            .entries()
            .find_map(|(_, e)| match &e.entity {
                Entity::Media(m) if m.hash == hash => Some(m.mime.clone()),
                _ => None,
            })?;
        let bytes = self.store.repo().get_asset(hash).ok()?;
        Some((bytes, mime))
    }

    pub fn name_of(&self, id: Id) -> Option<String> {
        match self.store.project().resolve(id) {
            Resolved::Live(e) | Resolved::Trashed(e) => Some(e.name().to_string()),
            Resolved::Unknown => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use persist_fs::FolderRepo;

    fn session() -> (tempfile::TempDir, Session<FolderRepo>) {
        let dir = tempfile::tempdir().unwrap();
        let st = Store::create(FolderRepo::new(dir.path()), "p").unwrap();
        (dir, Session::new(st))
    }

    fn call(s: &mut Session<FolderRepo>, v: Value) -> Value {
        serde_json::from_str(&s.handle_json(&v.to_string())).unwrap()
    }

    #[test]
    fn json_roundtrip_dispatch_undo_and_errors() {
        let (_d, mut s) = session();
        let id = Id::new();
        let r = call(
            &mut s,
            json!({"op":"dispatch","command":{"cmd":"create_character","id":id,"name":"Maria"}}),
        );
        assert_eq!(r["ok"], true);
        assert_eq!(r["snapshot"]["entries"][0]["entity"]["name"], "Maria");
        assert_eq!(r["snapshot"]["can_undo"], true);
        assert_eq!(r["snapshot"]["profiles"][0]["kind"], "film");
        let first = r["snapshot"]["seq"].as_u64().unwrap();
        let r2 = call(&mut s, json!({"op":"snapshot"}));
        assert!(r2["snapshot"]["seq"].as_u64().unwrap() > first);
        assert_eq!(r["snapshot"]["profiles"][0]["block_kinds"][0], "heading");

        let r = call(
            &mut s,
            json!({"op":"dispatch","command":{"cmd":"rename","id":Id::new(),"name":"X"}}),
        );
        assert_eq!(r["ok"], false);
        assert!(r["error"].as_str().unwrap().contains("não existe"));

        let r = call(&mut s, json!({"op":"undo"}));
        assert_eq!(r["snapshot"]["entries"].as_array().unwrap().len(), 0);
        assert_eq!(call(&mut s, json!({"op":"nonsense"}))["ok"], false);
        assert!(s.handle_json("not json").contains("pedido inválido"));
    }

    #[test]
    fn import_asset_dedupes_and_serves_bytes() {
        let (_d, mut s) = session();
        let b64 = STANDARD.encode(b"\x89PNG fake");
        let a = call(
            &mut s,
            json!({"op":"import_asset","name":"a.png","mime":"image/png","data_b64":b64}),
        );
        let b = call(
            &mut s,
            json!({"op":"import_asset","name":"b.png","mime":"image/png","data_b64":b64}),
        );
        assert_eq!(a["data"]["reused"], false);
        assert_eq!(b["data"]["reused"], true);
        assert_eq!(a["data"]["media"], b["data"]["media"]);
        let hash = a["data"]["hash"].as_str().unwrap();
        let (bytes, mime) = s.asset(hash).unwrap();
        assert_eq!(bytes, b"\x89PNG fake");
        assert_eq!(mime, "image/png");
        assert!(s.asset("../x").is_none());
        let bad = call(
            &mut s,
            json!({"op":"import_asset","name":"c","mime":"image/png","data_b64":"@@@"}),
        );
        assert_eq!(bad["ok"], false);
    }

    #[test]
    fn exports_fountain_and_lists_backlinks() {
        let (_d, mut s) = session();
        let (c, sc, u) = (Id::new(), Id::new(), Id::new());
        let blk = Id::new();
        for cmd in [
            json!({"cmd":"create_character","id":c,"name":"Rui"}),
            json!({"cmd":"create_script","id":sc,"name":"F","kind":"film"}),
            json!({"cmd":"add_unit","script":sc,"unit":u,"title":"EXT. RUA"}),
            json!({"cmd":"set_blocks","script":sc,"unit":u,"blocks":[
                {"id":blk,"kind":"character","content":[{"type":"ref","target":c}]}]}),
        ] {
            assert_eq!(
                call(&mut s, json!({"op":"dispatch","command":cmd}))["ok"],
                true
            );
        }
        let r = call(&mut s, json!({"op":"export_fountain","script":sc}));
        assert!(r["data"]["text"].as_str().unwrap().contains("RUI"));
        let r = call(&mut s, json!({"op":"backlinks","id":c}));
        assert_eq!(r["data"][0]["place"], "script");
        assert_eq!(r["data"][0]["block"], json!(blk));
    }
}
