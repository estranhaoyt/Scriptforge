//! API serializável entre a interface e o store. É a única fronteira que a UI vê:
//! o shell Tauri expõe `Session::handle_json` como comando e o servidor de desenvolvimento
//! expõe-no por HTTP. A lógica fica toda aqui, nunca na interface.

pub mod collab;
mod host;
mod import;
pub mod settings;
pub mod updates;
pub use collab::{Actor, Presence, Role};
pub use host::Host;
pub use import::{ImportOptions, ImportSource};

use base64::{engine::general_purpose::STANDARD, Engine};
use collab::{Delta, Peer};
use domain::{Command, Entity, Id, Place, Resolved, ScriptKind};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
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
    /// Final Draft (.fdx): devolve o XML como texto.
    ExportFdx {
        script: Id,
    },
    /// Páginas de texto que o PDF terá (mesmo motor de paginação da exportação).
    PageCount {
        script: Id,
    },
    /// Tudo o que mudou desde o evento `since` (a interface pergunta várias vezes por segundo).
    ChangesSince {
        since: u64,
    },
    /// Diz onde estou a trabalhar e devolve o que mudou, como `ChangesSince`.
    PresenceSet {
        presence: Presence,
        since: u64,
    },
    ShareStart {
        #[serde(default)]
        name: String,
    },
    ShareStop,
    ShareRegenerate,
    Kick {
        id: u32,
    },
    SetRole {
        id: u32,
        role: Role,
    },
    Leave,
    ImportPreview {
        source: ImportSource,
    },
    ImportApply {
        source: ImportSource,
        #[serde(default)]
        options: ImportOptions,
    },
}

impl Request {
    /// Pedidos que mudam o projeto: só quem pode escrever.
    fn writes(&self) -> bool {
        matches!(
            self,
            Request::Dispatch { .. }
                | Request::Transaction { .. }
                | Request::Undo
                | Request::Redo
                | Request::ImportAsset { .. }
        )
    }

    /// Pedidos que só o dono do projeto pode fazer.
    fn owner_only(&self) -> bool {
        matches!(
            self,
            Request::ShareStart { .. }
                | Request::ShareStop
                | Request::ShareRegenerate
                | Request::Kick { .. }
                | Request::SetRole { .. }
                | Request::ImportPreview { .. }
                | Request::ImportApply { .. }
        )
    }

    /// Pedidos que respondem só com o que mudou, sem o projeto inteiro.
    fn light(&self) -> bool {
        matches!(
            self,
            Request::ChangesSince { .. }
                | Request::PresenceSet { .. }
                | Request::ShareStart { .. }
                | Request::ShareStop
                | Request::ShareRegenerate
                | Request::Kick { .. }
                | Request::SetRole { .. }
                | Request::Leave
        )
    }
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

/// Os perfis de todos os tipos de guião (nomes da unidade e tipos de bloco).
pub fn profiles() -> Vec<ProfileDto> {
    ScriptKind::ALL
        .iter()
        .map(|k| {
            let pr = k.profile();
            ProfileDto {
                kind: *k,
                unit_label: pr.unit_label,
                block_kinds: pr.block_kinds,
            }
        })
        .collect()
}

#[derive(Serialize)]
pub struct ViewDto<'a> {
    /// Cresce a cada pedido. A interface descarta snapshots mais antigos que o que já tem,
    /// porque as respostas podem chegar fora de ordem.
    pub seq: u64,
    /// Perfis vêm do domínio: a interface nunca duplica regras de cada tipo de guião.
    pub profiles: Vec<ProfileDto>,
    /// Número do último evento do projeto; a partir dele pergunta-se o que mudou.
    pub ev: u64,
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
    collab: collab::Collab,
    /// Eventos do `Store` ainda por registar. O `Store` empurra-os; a `Session` esvazia a fila depois de cada pedido.
    pending: Arc<Mutex<Vec<store::Event>>>,
    /// Opções de exportação para PDF (vêm das definições; a `Host` atualiza-as).
    pdf: pdf_export::PdfOptions,
}

/// Erro de permissão: a interface distingue-o de um erro normal.
const READ_ONLY: &str = "Tens acesso só de leitura neste projeto.";
const OWNER_ONLY: &str = "Só quem tem o projeto aberto pode fazer isto.";

impl<R: ProjectRepository> Session<R> {
    pub fn set_pdf_options(&mut self, options: pdf_export::PdfOptions) {
        self.pdf = options;
    }

    pub fn new(mut store: Store<R>) -> Self {
        let pending = Arc::new(Mutex::new(Vec::new()));
        let sink = pending.clone();
        store.subscribe(move |e| {
            if let Ok(mut q) = sink.lock() {
                q.push(e.clone());
            }
        });
        Session {
            store,
            seq: 0,
            collab: collab::Collab::default(),
            pending,
            pdf: pdf_export::PdfOptions::default(),
        }
    }

    /// Quem está a falar a partir da chave que enviou (nenhuma chave: ninguém; o dono é identificado pelo transporte).
    pub fn authenticate(&self, key: &str) -> Option<Actor> {
        self.collab.authenticate(key)
    }

    pub fn sharing(&self) -> bool {
        self.collab.sharing()
    }

    /// Entra com um convite (ainda sem chave): devolve a chave secreta desta pessoa.
    pub fn join(&mut self, token: &str, name: &str) -> Result<Value, String> {
        let (actor, key, name, color) = self.collab.join(token, name)?;
        Ok(json!({ "key": key, "id": actor.id, "role": actor.role, "name": name, "color": color }))
    }

    pub fn store(&self) -> &Store<R> {
        &self.store
    }

    /// Ponto de entrada para qualquer transporte: JSON entra, JSON sai, nunca entra em pânico.
    pub fn handle_json(&mut self, body: &str) -> String {
        self.handle_json_as(Actor::OWNER, body)
    }

    pub fn handle_json_as(&mut self, actor: Actor, body: &str) -> String {
        let out = match serde_json::from_str::<Request>(body) {
            Ok(req) => self.handle_as(actor, req),
            Err(e) => json!({ "ok": false, "error": format!("pedido inválido: {e}") }),
        };
        out.to_string()
    }

    pub fn handle(&mut self, req: Request) -> Value {
        self.handle_as(Actor::OWNER, req)
    }

    pub fn handle_as(&mut self, actor: Actor, req: Request) -> Value {
        self.seq += 1;
        if req.owner_only() && actor.role != Role::Owner {
            return json!({ "ok": false, "error": OWNER_ONLY, "code": "forbidden", "seq": self.seq });
        }
        if req.writes() && !actor.role.can_write() {
            return json!({ "ok": false, "error": READ_ONLY, "code": "forbidden", "seq": self.seq });
        }
        // qualquer pedido é sinal de vida
        let presence = match &req {
            Request::PresenceSet { presence, .. } => Some(presence.clone()),
            _ => None,
        };
        self.collab.touch(actor.id, presence);
        let (light, since) = (
            req.light(),
            match &req {
                Request::ChangesSince { since } | Request::PresenceSet { since, .. } => {
                    Some(*since)
                }
                _ => None,
            },
        );
        let left = matches!(req, Request::Leave);
        let result = self.run(actor, req);
        self.drain_events();
        let mut v = if light {
            let mut v = json!({ "ok": result.is_ok(), "seq": self.seq });
            if let Err(e) = &result {
                v["error"] = json!(e);
            }
            if let Some(since) = since {
                self.attach_delta(&mut v, since, actor);
            }
            v
        } else {
            match &result {
                Ok(data) => {
                    let mut v = json!({ "ok": true, "snapshot": self.snapshot(actor) });
                    if let Some(d) = data {
                        v["data"] = d.clone();
                    }
                    v
                }
                Err(e) => json!({ "ok": false, "error": e, "snapshot": self.snapshot(actor) }),
            }
        };
        // quem acabou de sair já não vê o resto
        v["collab"] = if left {
            json!({ "sharing": false, "ev": self.collab.ev(), "peers": [] })
        } else {
            self.collab_view(actor)
        };
        v
    }

    /// Passa os eventos do `Store` para o registo de alterações.
    fn drain_events(&mut self) {
        let events: Vec<store::Event> = match self.pending.lock() {
            Ok(mut q) => std::mem::take(&mut *q),
            Err(_) => return,
        };
        for e in events {
            self.collab.record(e.changed);
        }
    }

    fn collab_view(&self, actor: Actor) -> Value {
        let peers: Vec<Peer> = self.collab.peers(actor.id);
        let mut v = json!({
            "sharing": self.collab.sharing(),
            "ev": self.collab.ev(),
            "me": { "id": actor.id, "role": actor.role, "color": collab::color_of(actor.id) },
            "peers": peers,
        });
        if actor.role == Role::Owner && self.collab.sharing() {
            v["invites"] = json!(self.collab.invites());
        }
        v
    }

    /// O que mudou desde `since`, em entradas atuais e IDs que já não existem; ou o projeto inteiro, se o registo não chega.
    fn attach_delta(&self, v: &mut Value, since: u64, actor: Actor) {
        let p = self.store.project();
        match self.collab.delta(since) {
            Delta::Changes { changed } => {
                let mut entries = Vec::new();
                let mut removed = Vec::new();
                for id in changed {
                    match p.get(id) {
                        Some(e) => entries.push(EntryDto {
                            id,
                            rev: e.rev,
                            deleted: e.deleted,
                            tags: &e.tags,
                            entity: &e.entity,
                        }),
                        None => removed.push(id),
                    }
                }
                v["delta"] = json!({ "seq": self.seq, "ev": self.collab.ev(), "entries": entries, "removed": removed });
            }
            Delta::Reset => {
                v["reset"] = json!(true);
                v["snapshot"] = self.snapshot(actor);
            }
        }
    }

    fn snapshot(&self, actor: Actor) -> Value {
        let p = self.store.project();
        let dto = ViewDto {
            seq: self.seq,
            profiles: profiles(),
            ev: self.collab.ev(),
            name: p.name(),
            can_undo: self.store.can_undo_by(actor.id),
            can_redo: self.store.can_redo_by(actor.id),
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

    fn run(&mut self, actor: Actor, req: Request) -> Result<Option<Value>, String> {
        let s = |e: store::StoreError| e.to_string();
        match req {
            Request::Snapshot | Request::ChangesSince { .. } => Ok(None),
            Request::PresenceSet { .. } => Ok(None),
            Request::ShareStart { name } => {
                self.collab.start(&name);
                Ok(None)
            }
            Request::ShareStop => {
                self.collab.stop();
                Ok(None)
            }
            Request::ShareRegenerate => {
                self.collab.regenerate_invites();
                Ok(None)
            }
            Request::Kick { id } => {
                if self.collab.kick(id) {
                    Ok(None)
                } else {
                    Err("Essa pessoa não está no projeto.".into())
                }
            }
            Request::SetRole { id, role } => {
                if self.collab.set_role(id, role) {
                    Ok(None)
                } else {
                    Err("Não foi possível mudar a função dessa pessoa.".into())
                }
            }
            Request::Leave => {
                self.collab.leave(actor.id);
                Ok(None)
            }
            Request::Dispatch { command } => self
                .store
                .dispatch_as(actor.id, command)
                .map(|_| None)
                .map_err(s),
            Request::Transaction { commands } => self
                .store
                .transaction_as(actor.id, commands)
                .map(|_| None)
                .map_err(s),
            Request::Undo => self.store.undo_by(actor.id).map(|_| None).map_err(s),
            Request::Redo => self.store.redo_by(actor.id).map(|_| None).map_err(s),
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
                    .dispatch_as(
                        actor.id,
                        Command::AddMedia {
                            id,
                            hash: hash.clone(),
                            name,
                            mime,
                        },
                    )
                    .map_err(s)?;
                Ok(Some(json!({ "media": id, "hash": hash, "reused": false })))
            }
            Request::ExportPdf { script } => {
                pdf_export::export_with(self.store.project(), script, &self.pdf)
                    .map(|bytes| Some(json!({ "data_b64": STANDARD.encode(bytes) })))
                    .map_err(|e| e.to_string())
            }
            Request::PageCount { script } => {
                pdf_export::count_pages_with(self.store.project(), script, &self.pdf)
                    .map(|pages| Some(json!({ "pages": pages })))
                    .map_err(|e| e.to_string())
            }
            Request::ImportPreview { source } => self.import_preview(source),
            Request::ImportApply { source, options } => self.import_apply(source, options),
            Request::ExportFdx { script } => fdx::export(self.store.project(), script)
                .map(|t| Some(json!({ "text": t })))
                .map_err(|e| e.to_string()),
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

    // ---- colaboração ----

    fn callas(s: &mut Session<FolderRepo>, who: Actor, v: Value) -> Value {
        serde_json::from_str(&s.handle_json_as(who, &v.to_string())).unwrap()
    }

    fn id_str(i: u128) -> String {
        Id::from_u128(i).to_string()
    }

    /// Projeto partilhado com um guião de duas cenas; devolve (sessão, editora Ana, leitor Rui).
    fn shared() -> (
        tempfile::TempDir,
        Session<FolderRepo>,
        Actor,
        Actor,
        String,
        String,
    ) {
        let (dir, mut s) = session();
        let o = Actor::OWNER;
        let r = callas(&mut s, o, json!({"op":"share_start","name":"Dono"}));
        assert_eq!(r["ok"], true, "{r}");
        let invites = r["collab"]["invites"].as_array().unwrap().clone();
        let token = |role: &str| {
            invites.iter().find(|i| i["role"] == role).unwrap()["token"]
                .as_str()
                .unwrap()
                .to_string()
        };
        let ana_join = s.join(&token("editor"), "Ana").unwrap();
        let rui_join = s.join(&token("viewer"), "Rui").unwrap();
        let ana = s.authenticate(ana_join["key"].as_str().unwrap()).unwrap();
        let rui = s.authenticate(rui_join["key"].as_str().unwrap()).unwrap();
        let tx = callas(
            &mut s,
            o,
            json!({"op":"transaction","commands":[
                {"cmd":"create_script","id":id_str(5),"name":"F","kind":"film"},
                {"cmd":"insert_unit","script":id_str(5),"unit":{"id":id_str(10),"title":"Um","blocks":[]},"after":null},
                {"cmd":"insert_unit","script":id_str(5),"unit":{"id":id_str(20),"title":"Dois","blocks":[]},"after":id_str(10)},
            ]}),
        );
        assert_eq!(tx["ok"], true, "{tx}");
        (
            dir,
            s,
            ana,
            rui,
            ana_join["key"].as_str().unwrap().into(),
            rui_join["key"].as_str().unwrap().into(),
        )
    }

    fn block_cmd(b: u128, unit: u128, text: &str) -> Value {
        json!({"op":"dispatch","command":{"cmd":"insert_block","script":id_str(5),"unit":id_str(unit),
            "block":{"id":id_str(b),"kind":"action","content":[{"type":"text","text":text}]},"after":null}})
    }

    #[test]
    fn viewers_cannot_write_and_guests_cannot_do_owner_things() {
        let (_d, mut s, ana, rui, ..) = shared();
        let r = callas(&mut s, rui, block_cmd(100, 10, "x"));
        assert_eq!(
            (r["ok"].clone(), r["code"].clone()),
            (json!(false), json!("forbidden")),
            "{r}"
        );
        for op in [
            json!({"op":"undo"}),
            json!({"op":"transaction","commands":[]}),
            json!({"op":"import_asset","name":"a","mime":"image/png","data_b64":""}),
        ] {
            assert_eq!(callas(&mut s, rui, op)["code"], "forbidden");
        }
        // a Ana escreve; mas não partilha, não expulsa nem importa
        assert_eq!(callas(&mut s, ana, block_cmd(101, 10, "ok"))["ok"], true);
        for op in [
            json!({"op":"share_stop"}),
            json!({"op":"kick","id":2}),
            json!({"op":"set_role","id":2,"role":"editor"}),
            json!({"op":"share_regenerate"}),
            json!({"op":"share_start","name":"x"}),
            json!({"op":"import_preview","source":{"name":"a.txt","data_b64":""}}),
        ] {
            let r = callas(&mut s, ana, op.clone());
            assert_eq!(r["code"], "forbidden", "{op}");
        }
        // o leitor lê à vontade
        let r = callas(&mut s, rui, json!({"op":"snapshot"}));
        assert_eq!(r["ok"], true);
        assert!(r["snapshot"]["entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["entity"]["name"] == "F"));
        // só o dono vê os convites
        assert!(r["collab"]["invites"].is_null());
    }

    #[test]
    fn two_editors_converge_and_each_one_undoes_only_their_own() {
        let (_d, mut s, ana, rui, ..) = shared();
        // o Rui passa a editor
        let rui_id = rui.id;
        assert_eq!(
            callas(
                &mut s,
                Actor::OWNER,
                json!({"op":"set_role","id":rui_id,"role":"editor"})
            )["ok"],
            true
        );
        let rui = Actor {
            id: rui_id,
            role: Role::Editor,
        };
        assert_eq!(
            callas(&mut s, ana, block_cmd(101, 10, "da Ana"))["ok"],
            true
        );
        assert_eq!(
            callas(&mut s, rui, block_cmd(201, 20, "do Rui"))["ok"],
            true
        );
        // a Ana desfaz: só o dela desaparece
        let u = callas(&mut s, ana, json!({"op":"undo"}));
        assert_eq!(u["ok"], true, "{u}");
        let texts = |s: &mut Session<FolderRepo>, who: Actor| -> Vec<String> {
            let r = callas(s, who, json!({"op":"snapshot"}));
            let sc = r["snapshot"]["entries"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["id"] == id_str(5))
                .unwrap()
                .clone();
            sc["entity"]["units"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|u| u["blocks"].as_array().unwrap().clone())
                .map(|b| b["content"][0]["text"].as_str().unwrap().to_string())
                .collect()
        };
        assert_eq!(texts(&mut s, rui), ["do Rui"]);
        // can_undo é por pessoa
        let a = callas(&mut s, ana, json!({"op":"snapshot"}));
        let r = callas(&mut s, rui, json!({"op":"snapshot"}));
        assert_eq!(
            (
                a["snapshot"]["can_undo"].clone(),
                a["snapshot"]["can_redo"].clone()
            ),
            (json!(false), json!(true))
        );
        assert_eq!(
            (
                r["snapshot"]["can_undo"].clone(),
                r["snapshot"]["can_redo"].clone()
            ),
            (json!(true), json!(false))
        );
        assert_eq!(callas(&mut s, ana, json!({"op":"redo"}))["ok"], true);
        assert_eq!(texts(&mut s, ana), ["da Ana", "do Rui"]);
    }

    #[test]
    fn a_reset_carries_the_requesters_own_undo_state() {
        let (_d, mut s, ana, rui, ..) = shared();
        callas(
            &mut s,
            ana,
            json!({"op":"dispatch","command":{"cmd":"create_character","id":id_str(8),"name":"Só da Ana"}}),
        );
        // `since` no futuro obriga a um reset com o projeto inteiro
        let r = callas(&mut s, ana, json!({"op":"changes_since","since":999_999}));
        assert_eq!(r["reset"], true);
        assert_eq!(
            r["snapshot"]["can_undo"], true,
            "a Ana pode desfazer o que fez"
        );
        let r = callas(&mut s, rui, json!({"op":"changes_since","since":999_999}));
        assert_eq!(r["reset"], true);
        assert_eq!(
            r["snapshot"]["can_undo"], false,
            "o Rui não herda o histórico da Ana"
        );
    }

    #[test]
    fn changes_since_returns_only_what_changed_and_resets_when_too_old() {
        let (_d, mut s, ana, rui, ..) = shared();
        let first = callas(&mut s, rui, json!({"op":"changes_since","since":0}));
        let ev0 = first["delta"]["ev"].as_u64().unwrap();
        assert!(ev0 >= 1, "o projeto já teve alterações");
        // nada de novo: resposta vazia e sem snapshot
        let idle = callas(&mut s, rui, json!({"op":"changes_since","since":ev0}));
        assert_eq!(idle["ok"], true);
        assert!(idle["delta"]["entries"].as_array().unwrap().is_empty());
        assert!(
            idle["snapshot"].is_null(),
            "resposta leve não leva o projeto inteiro"
        );
        // a Ana cria uma personagem e escreve no guião
        callas(
            &mut s,
            ana,
            json!({"op":"dispatch","command":{"cmd":"create_character","id":id_str(7),"name":"Maria"}}),
        );
        callas(&mut s, ana, block_cmd(101, 10, "olá"));
        let d = callas(&mut s, rui, json!({"op":"changes_since","since":ev0}));
        let ids: Vec<&str> = d["delta"]["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["id"].as_str().unwrap())
            .collect();
        assert!(
            ids.contains(&id_str(7).as_str()) && ids.contains(&id_str(5).as_str()),
            "{ids:?}"
        );
        assert!(d["delta"]["ev"].as_u64().unwrap() > ev0);
        // a Ana desfaz a criação da personagem (a entrada deixa de existir): aparece em "removed"
        let ev1 = d["delta"]["ev"].as_u64().unwrap();
        // desfaz o bloco primeiro e depois a personagem
        callas(&mut s, ana, json!({"op":"undo"}));
        callas(&mut s, ana, json!({"op":"undo"}));
        let d2 = callas(&mut s, rui, json!({"op":"changes_since","since":ev1}));
        let removed: Vec<&str> = d2["delta"]["removed"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_str().unwrap())
            .collect();
        assert!(removed.contains(&id_str(7).as_str()), "{d2}");
        // um cliente à frente do servidor (servidor reiniciou) recebe o projeto inteiro
        let r = callas(&mut s, rui, json!({"op":"changes_since","since":999999}));
        assert_eq!(r["reset"], true);
        let all = r["snapshot"]["entries"].as_array().unwrap();
        assert!(
            all.iter().any(|e| e["id"] == id_str(5)),
            "o reset traz o projeto inteiro"
        );
        assert!(
            !all.iter().any(|e| e["id"] == id_str(7)),
            "a personagem desfeita já não existe"
        );
    }

    #[test]
    fn presence_is_shared_and_never_saved() {
        let (dir, mut s, ana, rui, ..) = shared();
        let r = callas(
            &mut s,
            ana,
            json!({"op":"presence_set","since":0,"presence":{"tab":"script","unit":id_str(10),"block":id_str(101)}}),
        );
        assert_eq!(r["ok"], true);
        let peers =
            callas(&mut s, rui, json!({"op":"changes_since","since":0}))["collab"]["peers"].clone();
        let ana_peer = peers
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == ana.id)
            .unwrap();
        assert_eq!(ana_peer["name"], "Ana");
        assert_eq!(ana_peer["presence"]["block"], id_str(101));
        assert_eq!(ana_peer["online"], true);
        assert!(peers
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["me"] == true && p["id"] == rui.id));
        // a presença não cria eventos nem toca em ficheiros do projeto
        let ev = |s: &mut Session<FolderRepo>| {
            callas(s, rui, json!({"op":"changes_since","since":0}))["delta"]["ev"].clone()
        };
        let before = ev(&mut s);
        callas(
            &mut s,
            ana,
            json!({"op":"presence_set","since":0,"presence":{"tab":"notes"}}),
        );
        assert_eq!(ev(&mut s), before);
        let all = std::fs::read_to_string(dir.path().join("project.json")).unwrap();
        assert!(!all.contains("presence") && !all.contains("Ana"));
    }

    #[test]
    fn kick_leave_and_stop_end_access() {
        let (_d, mut s, ana, rui, ana_key, rui_key) = shared();
        assert_eq!(
            callas(&mut s, Actor::OWNER, json!({"op":"kick","id":ana.id}))["ok"],
            true
        );
        assert!(s.authenticate(&ana_key).is_none());
        assert_eq!(callas(&mut s, rui, json!({"op":"leave"}))["ok"], true);
        assert!(s.authenticate(&rui_key).is_none());
        let again = callas(&mut s, Actor::OWNER, json!({"op":"kick","id":ana.id}));
        assert_eq!(again["ok"], false);
        // parar a partilha também tira o dono da lista
        let r = callas(&mut s, Actor::OWNER, json!({"op":"share_stop"}));
        assert_eq!(
            (
                r["collab"]["sharing"].clone(),
                r["collab"]["peers"].as_array().unwrap().len()
            ),
            (json!(false), 0)
        );
        assert!(s.join("qualquer", "x").is_err());
    }

    #[test]
    fn imports_and_single_user_flow_still_work_without_sharing() {
        // sem partilha, o dono continua a ter o comportamento de sempre (um só histórico, respostas completas)
        let (_d, mut s) = session();
        let r = callas(
            &mut s,
            Actor::OWNER,
            json!({"op":"dispatch","command":{"cmd":"create_character","id":id_str(1),"name":"M"}}),
        );
        assert_eq!(r["snapshot"]["can_undo"], true);
        assert_eq!(r["collab"]["sharing"], false);
        assert_eq!(r["collab"]["peers"].as_array().unwrap().len(), 0);
        let u = callas(&mut s, Actor::OWNER, json!({"op":"undo"}));
        assert_eq!(u["snapshot"]["can_redo"], true);
        // a importação também gera eventos para quem está a ver
        let ev = callas(
            &mut s,
            Actor::OWNER,
            json!({"op":"changes_since","since":0}),
        )["delta"]["ev"]
            .as_u64()
            .unwrap();
        assert!(ev >= 2);
    }
}
