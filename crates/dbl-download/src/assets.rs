//! Asset-Index: Liste aller Spieldateien wie Sounds, Sprachen und Texturen.
//! Jede Datei liegt bei Mojang unter ihrem SHA1: `resources.download.minecraft.net/ab/abcd…`.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::{DownloadError, DownloadResult};

pub const RESOURCES_URL: &str = "https://resources.download.minecraft.net";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct AssetIndex {
    pub objects: BTreeMap<String, AssetObject>,
    /// Sehr alte Versionen: Dateien zusätzlich unter ihrem Namen in `resources/` ablegen.
    #[serde(default)]
    pub map_to_resources: bool,
    /// Alte Versionen (bis 1.7): Dateien unter ihrem Namen in `assets/virtual/<id>/`.
    #[serde(default, rename = "virtual")]
    pub is_virtual: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct AssetObject {
    pub hash: String,
    pub size: u64,
}

impl AssetIndex {
    pub fn parse(json: &str) -> DownloadResult<Self> {
        serde_json::from_str(json)
            .map_err(|e| DownloadError::Parse { quelle: "Asset-Index".into(), detail: e.to_string() })
    }

    pub fn total_size(&self) -> u64 {
        self.objects.values().map(|o| o.size).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_lesen() {
        let i = AssetIndex::parse(
            r#"{"map_to_resources":true,"objects":{"icons/a.png":{"hash":"bdf48ef6b5d0d23bbb02e17d04865216179f510a","size":3665}}}"#,
        )
        .unwrap();
        assert!(i.map_to_resources && !i.is_virtual);
        assert_eq!(i.total_size(), 3665);
    }
}
