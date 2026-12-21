//! Adaptador de persistência em pasta: JSON legível por entidade + assets por hash.
//!
//! ```text
//! meu-projeto/
//!   project.json                  { "format": 1, "name": "..." }
//!   characters/<id>.json          uma entidade por ficheiro (amigo de git e de sync)
//!   locations/ notes/ scripts/ mindmaps/ media/
//!   assets/ab/ab12...ef           bytes, endereçados pelo SHA-256 do conteúdo
//! ```

use domain::{Change, EntityKind, Entry, Id, Project};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use store::{ProjectRepository, RepoError};

const FORMAT: u32 = 1;

#[derive(Serialize, Deserialize)]
struct Meta {
    format: u32,
    name: String,
}

pub struct FolderRepo {
    root: PathBuf,
}

impl FolderRepo {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        FolderRepo { root: root.into() }
    }

    fn entity_path(&self, kind: EntityKind, id: Id) -> PathBuf {
        self.root.join(kind.dir()).join(format!("{id}.json"))
    }

    fn asset_path(&self, hash: &str) -> Result<PathBuf, RepoError> {
        // Só hex de 64 caracteres: impede "../" e afins.
        if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(RepoError::MissingAsset(hash.to_string()));
        }
        Ok(self.root.join("assets").join(&hash[..2]).join(hash))
    }
}

fn io<E: std::fmt::Display>(e: E) -> RepoError {
    RepoError::Io(e.to_string())
}

/// Escrita atómica: ficheiro temporário + fsync + rename. Um crash nunca deixa meio-ficheiro.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), RepoError> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(io)?;
    }
    let tmp = path.with_extension("tmp");
    {
        let mut f = File::create(&tmp).map_err(io)?;
        f.write_all(bytes).map_err(io)?;
        f.sync_all().map_err(io)?;
    }
    fs::rename(&tmp, path).map_err(io)
}

impl ProjectRepository for FolderRepo {
    fn load(&self) -> Result<Option<Project>, RepoError> {
        let meta_path = self.root.join("project.json");
        if !meta_path.exists() {
            return Ok(None);
        }
        let meta: Meta = serde_json::from_slice(&fs::read(&meta_path).map_err(io)?)
            .map_err(|e| RepoError::Corrupt(format!("project.json: {e}")))?;
        if meta.format > FORMAT {
            return Err(RepoError::Corrupt(format!(
                "formato {} é mais novo do que este programa suporta",
                meta.format
            )));
        }
        let mut entries: BTreeMap<Id, Entry> = BTreeMap::new();
        for kind in EntityKind::ALL {
            let dir = self.root.join(kind.dir());
            if !dir.exists() {
                continue;
            }
            for item in fs::read_dir(&dir).map_err(io)? {
                let path = item.map_err(io)?.path();
                if path.extension().and_then(|e| e.to_str()) != Some("json") {
                    continue; // ignora .tmp de uma escrita interrompida
                }
                let id = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .and_then(Id::parse)
                    .ok_or_else(|| {
                        RepoError::Corrupt(format!("nome inválido: {}", path.display()))
                    })?;
                let entry: Entry = serde_json::from_slice(&fs::read(&path).map_err(io)?)
                    .map_err(|e| RepoError::Corrupt(format!("{}: {e}", path.display())))?;
                if entry.entity.kind() != kind {
                    return Err(RepoError::Corrupt(format!(
                        "{} está na pasta errada",
                        path.display()
                    )));
                }
                entries.insert(id, entry);
            }
        }
        Ok(Some(Project::from_parts(meta.name, entries)))
    }

    fn save_all(&self, project: &Project) -> Result<(), RepoError> {
        let meta = Meta {
            format: FORMAT,
            name: project.name().to_string(),
        };
        write_atomic(
            &self.root.join("project.json"),
            &serde_json::to_vec_pretty(&meta).map_err(io)?,
        )?;
        for (id, entry) in project.entries() {
            let bytes = serde_json::to_vec_pretty(entry).map_err(io)?;
            write_atomic(&self.entity_path(entry.entity.kind(), *id), &bytes)?;
        }
        Ok(())
    }

    fn write_changes(&self, changes: &[Change]) -> Result<(), RepoError> {
        for c in changes {
            match (&c.before, &c.after) {
                (_, Some(after)) => {
                    let bytes = serde_json::to_vec_pretty(after).map_err(io)?;
                    write_atomic(&self.entity_path(after.entity.kind(), c.id), &bytes)?;
                }
                (Some(before), None) => {
                    let p = self.entity_path(before.entity.kind(), c.id);
                    match fs::remove_file(&p) {
                        Ok(()) => {}
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                        Err(e) => return Err(io(e)),
                    }
                }
                (None, None) => {}
            }
        }
        Ok(())
    }

    fn put_asset(&self, bytes: &[u8]) -> Result<String, RepoError> {
        let hash: String = Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let path = self.asset_path(&hash)?;
        if !path.exists() {
            write_atomic(&path, bytes)?;
        }
        Ok(hash)
    }

    fn get_asset(&self, hash: &str) -> Result<Vec<u8>, RepoError> {
        let path = self.asset_path(hash)?;
        fs::read(&path).map_err(|_| RepoError::MissingAsset(hash.to_string()))
    }
}
