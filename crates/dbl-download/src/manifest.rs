//! Liste aller Minecraft-Versionen (Mojang „version_manifest_v2.json“).

use serde::{Deserialize, Serialize};

use crate::{DownloadError, DownloadResult};

/// Offizielle Adresse der Versionsliste.
pub const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct VersionManifest {
    pub latest: Latest,
    pub versions: Vec<VersionEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Latest {
    pub release: String,
    pub snapshot: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: VersionType,
    pub url: String,
    /// SHA1 der Versionsdatei (wird beim Laden geprüft).
    pub sha1: String,
    pub release_time: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VersionType {
    Release,
    Snapshot,
    OldBeta,
    OldAlpha,
    /// Neue Arten, die Mojang später einführt, sollen die Liste nicht kaputt machen.
    #[serde(other)]
    Other,
}

impl VersionManifest {
    pub fn parse(json: &str) -> DownloadResult<Self> {
        serde_json::from_str(json)
            .map_err(|e| DownloadError::Parse { quelle: "Mojang-Versionsliste".into(), detail: e.to_string() })
    }

    pub fn find(&self, id: &str) -> Option<&VersionEntry> {
        self.versions.iter().find(|v| v.id == id)
    }

    /// Gefilterte Liste wie in den Einstellungen gewählt (Releases immer; Snapshots und
    /// alte Alpha/Beta nur auf Wunsch). Reihenfolge wie bei Mojang: neueste zuerst.
    pub fn filtered(&self, snapshots: bool, old: bool) -> Vec<&VersionEntry> {
        self.versions
            .iter()
            .filter(|v| match v.kind {
                VersionType::Release => true,
                VersionType::Snapshot => snapshots,
                VersionType::OldBeta | VersionType::OldAlpha => old,
                VersionType::Other => false,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const JSON: &str = r#"{
      "latest": {"release": "26.4.1", "snapshot": "26.5-snapshot-1"},
      "versions": [
        {"id":"26.5-snapshot-1","type":"snapshot","url":"https://piston-meta.mojang.com/v1/packages/a/x.json","time":"t","releaseTime":"2026-12-20T00:00:00+00:00","sha1":"aa","complianceLevel":1},
        {"id":"26.4.1","type":"release","url":"https://piston-meta.mojang.com/v1/packages/b/26.4.1.json","time":"t","releaseTime":"2026-12-17T14:36:40+00:00","sha1":"bb","complianceLevel":1},
        {"id":"1.14.2 Pre-Release 4","type":"snapshot","url":"u","time":"t","releaseTime":"r","sha1":"cc","complianceLevel":0},
        {"id":"b1.7.3","type":"old_beta","url":"u","time":"t","releaseTime":"r","sha1":"dd","complianceLevel":0},
        {"id":"x","type":"april_fools","url":"u","time":"t","releaseTime":"r","sha1":"ee","complianceLevel":0}
      ]
    }"#;

    #[test]
    fn liste_lesen_und_filtern() {
        let m = VersionManifest::parse(JSON).unwrap();
        assert_eq!(m.latest.release, "26.4.1");
        let ids = |v: Vec<&VersionEntry>| v.into_iter().map(|e| e.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(m.filtered(false, false)), ["26.4.1"]);
        assert_eq!(ids(m.filtered(true, false)), ["26.5-snapshot-1", "26.4.1", "1.14.2 Pre-Release 4"]);
        assert_eq!(ids(m.filtered(false, true)), ["26.4.1", "b1.7.3"]);
        assert_eq!(m.find("x").unwrap().kind, VersionType::Other, "unbekannte Art bricht nichts");
        assert!(m.find("gibt-es-nicht").is_none());
    }
}
