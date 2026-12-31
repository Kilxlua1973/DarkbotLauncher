//! Deleted instances: `backups/deleted/<id>-<time>`. They can come back as they were.

use std::path::PathBuf;

use dbl_core::instance::Instance;
use uuid::Uuid;

use crate::{io, InstanceError, InstanceResult, InstanceStore, FILE};

/// A deleted instance that is still there.
#[derive(Debug, Clone, PartialEq)]
pub struct Deleted {
    /// Name of its folder in the trash, for [`InstanceStore::restore`] and [`InstanceStore::purge`].
    pub key: String,
    pub deleted_at: i64,
    pub instance: Instance,
}

/// `<id>-<time>`, and nothing else: the key comes from the window and becomes a path.
fn parse(key: &str) -> Option<(Uuid, i64)> {
    let (id, time) = key.split_at_checked(36)?;
    let time = time.strip_prefix('-').filter(|t| t.bytes().all(|b| b.is_ascii_digit()))?;
    Some((Uuid::parse_str(id).ok()?, time.parse().ok()?))
}

impl InstanceStore {
    fn trash_dir(&self) -> PathBuf {
        self.dirs.backups().join("deleted")
    }

    /// Moves the instance folder to the trash. Returns its key there.
    pub fn delete(&self, id: &Uuid, now: i64) -> InstanceResult<String> {
        let _guard = self.locked();
        let dir = self.dir(id);
        if !dir.join(FILE).is_file() {
            return Err(InstanceError::NotFound);
        }
        let trash = self.trash_dir();
        std::fs::create_dir_all(&trash).map_err(|e| io(&e))?;
        // Deleted, restored and deleted again within one second.
        let key = (now..).map(|t| format!("{id}-{t}")).find(|k| !trash.join(k).exists()).unwrap_or_default();
        // Windows moves no folder while a program still has a file in it open.
        std::fs::rename(&dir, trash.join(&key)).map_err(|e| InstanceError::Delete(e.to_string()))?;
        Ok(key)
    }

    /// What is in the trash, last deleted first. Folders that are not from here do not count.
    pub fn trash(&self) -> Vec<Deleted> {
        let Ok(rd) = std::fs::read_dir(self.trash_dir()) else { return Vec::new() };
        let mut found: Vec<Deleted> = rd
            .flatten()
            .filter_map(|e| {
                let key = e.file_name().into_string().ok()?;
                let (id, deleted_at) = parse(&key)?;
                let text = std::fs::read_to_string(e.path().join(FILE)).ok()?;
                let instance = Instance::from_json(&text).ok().filter(|i| i.id == id)?;
                Some(Deleted { key, deleted_at, instance })
            })
            .collect();
        found.sort_by(|a, b| b.deleted_at.cmp(&a.deleted_at).then_with(|| a.key.cmp(&b.key)));
        found
    }

    /// Brings a deleted instance back, with everything that was in it.
    pub fn restore(&self, key: &str) -> InstanceResult<Instance> {
        let _guard = self.locked();
        let (id, _) = parse(key).ok_or(InstanceError::NotFound)?;
        let from = self.trash_dir().join(key);
        if !from.join(FILE).is_file() {
            return Err(InstanceError::NotFound);
        }
        let to = self.dir(&id);
        if to.exists() {
            return Err(InstanceError::Io("Es gibt sie schon wieder.".into()));
        }
        std::fs::create_dir_all(self.dirs.instances()).map_err(|e| io(&e))?;
        std::fs::rename(&from, &to).map_err(|e| io(&e))?;
        self.load(&id)
    }

    /// Removes one deleted instance for good.
    pub fn purge(&self, key: &str) -> InstanceResult<()> {
        parse(key).ok_or(InstanceError::NotFound)?;
        let dir = self.trash_dir().join(key);
        if !dir.is_dir() {
            return Err(InstanceError::NotFound);
        }
        std::fs::remove_dir_all(dir).map_err(|e| InstanceError::Delete(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn only_keys_from_the_trash() {
        let id = "3fa85f64-5717-4562-b3fc-2c963f66afa6";
        assert_eq!(parse(&format!("{id}-17")).unwrap().1, 17);
        for bad in [
            "",
            "x",
            id,
            "../../etc",
            &format!("{id}-"),
            &format!("{id}-1/.."),
            &format!("{id}--1"),
            "ä".repeat(20).as_str(),
        ] {
            assert!(parse(bad).is_none(), "{bad}");
        }
    }
}
