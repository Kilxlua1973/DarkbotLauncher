//! What is known about a profile's files: their checksums and whose they are. Everything in it can be
//! found out again, so it may get lost at any time.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::modrinth::{ProjectInfo, Version};
use crate::mods::{Item, Kind};

/// Where a file comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Origin {
    pub project_id: String,
    pub version_id: String,
    pub number: String,
    /// `release`, `beta` or `alpha`
    pub kind: String,
    pub published: String,
    /// Minecraft versions it is made for.
    pub minecraft: Vec<String>,
    /// Projects it cannot do without.
    pub needs: Vec<String>,
    pub title: String,
    pub slug: String,
    pub icon_url: Option<String>,
}

impl Origin {
    pub fn new(v: &Version, project: Option<&ProjectInfo>) -> Self {
        let needed = v.dependencies.iter().filter(|d| d.dependency_type == "required");
        Self {
            project_id: v.project_id.clone(),
            version_id: v.id.clone(),
            number: v.version_number.clone(),
            kind: v.version_type.clone(),
            published: v.date_published.clone(),
            minecraft: v.game_versions.clone(),
            needs: needed.filter_map(|d| d.project_id.clone()).collect(),
            title: project.map_or_else(|| v.name.clone(), |p| p.title.clone()),
            slug: project.map_or_else(|| v.project_id.clone(), |p| p.slug.clone()),
            icon_url: project.and_then(|p| p.icon_url.clone()),
        }
    }

    /// Is `v` newer, or the only one of the two that fits this Minecraft version?
    pub fn is_older_than(&self, v: &Version, minecraft: &str) -> bool {
        v.id != self.version_id && (v.date_published > self.published || !self.fits(minecraft))
    }

    pub fn fits(&self, minecraft: &str) -> bool {
        self.minecraft.iter().any(|m| m == minecraft)
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Known {
    /// File (see [`key`]) → SHA-512
    hashes: BTreeMap<String, String>,
    /// SHA-512 → where it comes from. `None`: Modrinth does not know it.
    origins: BTreeMap<String, Option<Origin>>,
}

/// A file, as long as nobody changes it. Switched on or off, it is still the same one.
fn key(kind: Kind, item: &Item) -> String {
    let name = item.file.strip_suffix(".disabled").unwrap_or(&item.file);
    format!("{}/{name}|{}|{}", kind.folder(), item.bytes, item.changed)
}

impl Known {
    pub fn load(path: &Path) -> Self {
        std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) {
        if let (Some(dir), Ok(bytes)) = (path.parent(), serde_json::to_vec(self)) {
            // Lost at most: it is found out again.
            let _ = std::fs::create_dir_all(dir).and_then(|()| std::fs::write(path, bytes));
        }
    }

    pub fn hash(&self, kind: Kind, item: &Item) -> Option<&String> {
        self.hashes.get(&key(kind, item))
    }

    pub fn origin(&self, kind: Kind, item: &Item) -> Option<&Origin> {
        self.origins.get(self.hash(kind, item)?)?.as_ref()
    }

    /// Nobody has asked yet whose file this is.
    pub fn is_new(&self, kind: Kind, item: &Item) -> bool {
        !item.is_folder && self.hash(kind, item).is_none_or(|h| !self.origins.contains_key(h))
    }

    pub fn set_hash(&mut self, kind: Kind, item: &Item, sha512: String) {
        self.hashes.insert(key(kind, item), sha512);
    }

    pub fn set_origin(&mut self, sha512: String, origin: Option<Origin>) {
        self.origins.insert(sha512, origin);
    }
}
