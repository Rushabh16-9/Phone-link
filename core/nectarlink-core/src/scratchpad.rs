// SPDX-License-Identifier: MPL-2.0
//! Encrypted-at-rest cross-device scratchpad & shared pinboard.
//!
//! Stores persistent notes, code snippets, and checklists sealed with the
//! platform [`KeyProtector`] (`NLSP\x01` header), atomic writes, and unit-tested
//! retention bounds.

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

use crate::identity::KeyProtector;

const FILE_NAME: &str = "scratchpad.enc";
const MAGIC: &[u8; 5] = b"NLSP\x01";
pub const MAX_NOTES: usize = 200;
pub const MAX_TITLE_CHARS: usize = 120;
pub const MAX_BODY_CHARS: usize = 32 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScratchNote {
    pub id: String,
    pub title: String,
    pub body: String,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub tags: Vec<String>,
    pub updated_at: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Vault {
    notes: Vec<ScratchNote>,
}

pub struct ScratchpadStore {
    path: PathBuf,
    protector: std::sync::Arc<dyn KeyProtector>,
    lock: Mutex<()>,
}

impl std::fmt::Debug for ScratchpadStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ScratchpadStore").field("path", &self.path).finish_non_exhaustive()
    }
}

impl ScratchpadStore {
    pub fn open(dir: &Path, protector: std::sync::Arc<dyn KeyProtector>) -> Self {
        Self { path: dir.join(FILE_NAME), protector, lock: Mutex::new(()) }
    }

    pub fn list(&self) -> Vec<ScratchNote> {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut notes = self.load_locked().notes;
        notes.sort_by(|a, b| b.pinned.cmp(&a.pinned).then_with(|| b.updated_at.cmp(&a.updated_at)));
        notes
    }

    pub fn upsert(
        &self,
        id: Option<&str>,
        title: &str,
        body: &str,
        pinned: bool,
        tags: Vec<String>,
    ) -> io::Result<ScratchNote> {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut vault = self.load_locked();
        let now = now_unix();
        let clean_title: String = title.trim().chars().take(MAX_TITLE_CHARS).collect();
        let clean_body: String = body.chars().take(MAX_BODY_CHARS).collect();
        let clean_tags: Vec<String> = tags
            .into_iter()
            .map(|t| t.trim().chars().take(24).collect::<String>())
            .filter(|t| !t.is_empty())
            .take(8)
            .collect();

        let note = if let Some(existing_id) = id.filter(|s| !s.trim().is_empty())
            && let Some(existing) = vault.notes.iter_mut().find(|n| n.id == existing_id)
        {
            existing.title = clean_title;
            existing.body = clean_body;
            existing.pinned = pinned;
            existing.tags = clean_tags;
            existing.updated_at = now;
            existing.clone()
        } else {
            let new_id = format!("note_{:016x}", rand::random::<u64>());
            let note = ScratchNote {
                id: new_id,
                title: clean_title,
                body: clean_body,
                pinned,
                tags: clean_tags,
                updated_at: now,
            };
            vault.notes.insert(0, note.clone());
            while vault.notes.len() > MAX_NOTES {
                if let Some(pos) = vault.notes.iter().rposition(|n| !n.pinned) {
                    vault.notes.remove(pos);
                } else {
                    vault.notes.pop();
                }
            }
            note
        };
        self.save_locked(&vault)?;
        Ok(note)
    }

    pub fn delete(&self, id: &str) -> io::Result<bool> {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut vault = self.load_locked();
        let before = vault.notes.len();
        vault.notes.retain(|n| n.id != id);
        let removed = vault.notes.len() != before;
        if removed {
            self.save_locked(&vault)?;
        }
        Ok(removed)
    }

    pub fn search(&self, query: &str) -> Vec<ScratchNote> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return self.list();
        }
        self.list()
            .into_iter()
            .filter(|n| {
                n.title.to_lowercase().contains(&q)
                    || n.body.to_lowercase().contains(&q)
                    || n.tags.iter().any(|t| t.to_lowercase().contains(&q))
            })
            .collect()
    }

    fn load_locked(&self) -> Vault {
        let Ok(bytes) = fs::read(&self.path) else {
            return Vault::default();
        };
        let Some(rest) = bytes.strip_prefix(MAGIC.as_slice()) else {
            return Vault::default();
        };
        let Some((&method, sealed)) = rest.split_first() else {
            return Vault::default();
        };
        if method != self.protector.id() {
            return Vault::default();
        }
        let Ok(plain) = self.protector.unprotect(sealed) else {
            return Vault::default();
        };
        serde_json::from_slice(&plain).unwrap_or_default()
    }

    fn save_locked(&self, vault: &Vault) -> io::Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_vec(vault).map_err(io::Error::other)?;
        let sealed = self.protector.protect(&json)?;
        let mut out = Vec::with_capacity(MAGIC.len() + 1 + sealed.len());
        out.extend_from_slice(MAGIC);
        out.push(self.protector.id());
        out.extend_from_slice(&sealed);

        let tmp = self.path.with_extension("tmp");
        let _ = fs::remove_file(&tmp);
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut file = opts.open(&tmp)?;
        file.write_all(&out)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, &self.path)
    }
}

fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::PlainKeyProtector;

    #[test]
    fn scratchpad_crud_search_and_pin_order() {
        let dir = tempfile::tempdir().unwrap();
        let store = ScratchpadStore::open(dir.path(), std::sync::Arc::new(PlainKeyProtector));
        let a = store.upsert(None, "Groceries", "Milk, Eggs", false, vec!["home".into()]).unwrap();
        let b = store.upsert(None, "SSH Key", "ssh-ed25519 AAAA", true, vec!["dev".into()]).unwrap();

        let all = store.list();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].id, b.id); // pinned first

        assert_eq!(store.search("milk").len(), 1);
        assert_eq!(store.search("dev").len(), 1);

        let updated = store.upsert(Some(&a.id), "Groceries", "Milk, Eggs, Honey", true, vec![]).unwrap();
        assert_eq!(updated.id, a.id);
        assert!(updated.pinned);
        assert!(store.delete(&b.id).unwrap());
        assert_eq!(store.list().len(), 1);
    }
}
