//! Version lists of Forge and NeoForge. Each has one list for all Minecraft versions; it is
//! kept for some minutes, so that switching between Minecraft versions asks only once.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Deserialize;
use tokio::sync::Mutex;

use crate::{compare_versions, plain, split_version, LoaderError, LoaderResult, LoaderVersion};

const KEEP: Duration = Duration::from_secs(10 * 60);
/// Older versions have no installer the launcher could use.
const OLDEST_FORGE: [u64; 3] = [1, 7, 10];
/// The builds for 1.7.10 before this one stop at the start with Mojang's Java 8
/// (`ConcurrentModificationException` in `CoreModManager`).
const OLDEST_FORGE_1_7_10: &str = "10.13.1.1210";

/// A list that was loaded a short while ago.
pub(crate) struct Kept<T>(Mutex<Option<(Instant, Arc<T>)>>);

impl<T> Default for Kept<T> {
    fn default() -> Self {
        Self(Mutex::new(None))
    }
}

impl<T> Kept<T> {
    /// Two callers at the same time load it once.
    pub(crate) async fn get(&self, load: impl std::future::Future<Output = LoaderResult<T>>) -> LoaderResult<Arc<T>> {
        let mut slot = self.0.lock().await;
        if let Some((at, list)) = slot.as_ref() {
            if at.elapsed() < KEEP {
                return Ok(list.clone());
            }
        }
        let list = Arc::new(load.await?);
        *slot = Some((Instant::now(), list.clone()));
        Ok(list)
    }
}

/// One Forge build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ForgeBuild {
    pub shown: LoaderVersion,
    /// The version in the Maven, `1.20.1-47.4.32` or `1.7.10-10.13.4.1614-1.7.10`.
    pub maven: String,
}

/// Minecraft version → builds, newest first.
pub(crate) type ForgeList = HashMap<String, Vec<ForgeBuild>>;
/// Minecraft version → versions, newest first.
pub(crate) type NeoForgeList = HashMap<String, Vec<LoaderVersion>>;

/// `1.20.1` → [1, 20, 1]; None for snapshots and the like.
fn numbers(v: &str) -> Option<Vec<u64>> {
    v.split('.').map(|p| p.parse().ok()).collect()
}

/// `maven-metadata.json` (Minecraft version → `<minecraft>-<build>[-<branch>]`) and
/// `promotions_slim.json` (`1.20.1-recommended` → build), which may be missing.
pub(crate) fn parse_forge(metadata: &str, promotions: Option<&str>) -> LoaderResult<ForgeList> {
    #[derive(Deserialize)]
    struct Promotions {
        promos: HashMap<String, String>,
    }
    let all: HashMap<String, Vec<String>> =
        serde_json::from_str(metadata).map_err(|e| LoaderError::Parse(e.to_string()))?;
    let promos =
        promotions.and_then(|t| serde_json::from_str::<Promotions>(t).ok()).map(|p| p.promos).unwrap_or_default();
    let mut out = ForgeList::new();
    for (minecraft, versions) in all {
        if numbers(&minecraft).is_none_or(|n| n.as_slice() < OLDEST_FORGE.as_slice()) {
            continue;
        }
        let recommended = promos.get(&format!("{minecraft}-recommended"));
        let mut builds: Vec<ForgeBuild> = Vec::new();
        for maven in versions.into_iter().filter(|v| plain(v)) {
            let Some(rest) = maven.strip_prefix(&minecraft).and_then(|r| r.strip_prefix('-')) else { continue };
            let (version, branch) = rest.split_once('-').map_or((rest, None), |(v, b)| (v, Some(b)));
            let too_old = minecraft == "1.7.10" && compare_versions(version, OLDEST_FORGE_1_7_10).is_lt();
            if numbers(version).is_none() || too_old || builds.iter().any(|b| b.shown.version == version) {
                continue;
            }
            // The usual branch is called like the Minecraft version (`-1.7.10`, `-1.11.x`), others
            // (`-new`, `-failtests`) were trials.
            let stable = branch.is_none_or(|b| b.starts_with("1."));
            let recommended = recommended.is_some_and(|r| r == version);
            builds.push(ForgeBuild { shown: LoaderVersion { version: version.into(), stable, recommended }, maven });
        }
        builds.sort_by(|a, b| compare_versions(&b.shown.version, &a.shown.version));
        out.insert(minecraft, builds);
    }
    Ok(out)
}

/// The Minecraft version a NeoForge version belongs to: `21.1.269` → `1.21.1`, `21.0.167` →
/// `1.21`, `26.4.1.9-beta` → `26.4.1`, `26.3.0.119` → `26.3`,
/// `26.1.0.0-alpha.15+pre-3` → `26.1-pre-3`.
pub(crate) fn neoforge_minecraft(version: &str) -> Option<String> {
    let (rest, preview) = version.split_once('+').map_or((version, None), |(r, p)| (r, Some(p)));
    let (first, second, third) = match numbers(split_version(rest).0)?.as_slice() {
        [major, minor, _] => (1, *major, *minor),
        [year, drop, hotfix, _] => (*year, *drop, *hotfix),
        _ => return None,
    };
    let mut minecraft = format!("{first}.{second}");
    if third > 0 {
        minecraft.push_str(&format!(".{third}"));
    }
    if let Some(p) = preview {
        minecraft.push_str(&format!("-{p}"));
    }
    Some(minecraft)
}

/// `{"isSnapshot":false,"versions":["20.2.3-beta", …]}`
pub(crate) fn parse_neoforge(text: &str) -> LoaderResult<NeoForgeList> {
    #[derive(Deserialize)]
    struct Answer {
        versions: Vec<String>,
    }
    let answer: Answer = serde_json::from_str(text).map_err(|e| LoaderError::Parse(e.to_string()))?;
    let mut out = NeoForgeList::new();
    for version in answer.versions.into_iter().filter(|v| plain(v)) {
        let Some(minecraft) = neoforge_minecraft(&version) else { continue };
        let list = out.entry(minecraft).or_default();
        if !list.iter().any(|v| v.version == version) {
            let stable = split_version(&version).1.is_none();
            list.push(LoaderVersion { version, stable, recommended: false });
        }
    }
    for list in out.values_mut() {
        list.sort_by(|a, b| compare_versions(&b.version, &a.version));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neoforge_versions_name_their_minecraft_version() {
        for (version, minecraft) in [
            ("20.2.3-beta", "1.20.2"),
            ("20.4.253", "1.20.4"),
            ("21.0.167", "1.21"),
            ("21.1.269", "1.21.1"),
            ("21.11.48", "1.21.11"),
            ("26.3.0.119", "26.3"),
            ("26.4.1.9-beta", "26.4.1"),
            ("26.1.0.0-alpha.1+snapshot-1", "26.1-snapshot-1"),
            ("26.1.0.0-alpha.15+pre-3", "26.1-pre-3"),
        ] {
            assert_eq!(neoforge_minecraft(version).as_deref(), Some(minecraft), "{version}");
        }
        for odd in ["0.25w14craftmine.3-beta", "47.1", "", "x", "1.2.3.4.5"] {
            assert_eq!(neoforge_minecraft(odd), None, "{odd}");
        }
    }

    #[test]
    fn neoforge_list_per_minecraft_version_newest_first() {
        let list = parse_neoforge(
            r#"{"isSnapshot":false,"versions":["0.25w14craftmine.3-beta","21.1.9","21.1.10","21.1.10","21.1.0-beta",
                "26.4.1.0-beta","26.4.1.9-beta","26.4.1.10-beta","26.1.0.0-alpha.9+snapshot-6","26.1.0.0-alpha.10+snapshot-6",
                "26.1.0.5","../x"]}"#,
        )
        .unwrap();
        let of = |mc: &str| list[mc].iter().map(|v| (v.version.as_str(), v.stable)).collect::<Vec<_>>();
        assert_eq!(of("1.21.1"), [("21.1.10", true), ("21.1.9", true), ("21.1.0-beta", false)]);
        assert_eq!(of("26.4.1"), [("26.4.1.10-beta", false), ("26.4.1.9-beta", false), ("26.4.1.0-beta", false)]);
        assert_eq!(
            of("26.1-snapshot-6"),
            [("26.1.0.0-alpha.10+snapshot-6", false), ("26.1.0.0-alpha.9+snapshot-6", false)]
        );
        assert_eq!(of("26.1"), [("26.1.0.5", true)]);
        assert_eq!(list.len(), 4);
        assert_eq!(parse_neoforge("[]").unwrap_err().code(), "LOADER_FAILED");
    }

    #[test]
    fn forge_list_shows_the_build_and_keeps_the_maven_version() {
        let metadata = r#"{
            "1.6.4": ["1.6.4-9.11.1.1345"],
            "1.7.10_pre4": ["1.7.10_pre4-10.12.2.1149-prerelease"],
            "1.7.10": ["1.7.10-10.13.4.1614-1.7.10", "1.7.10-10.13.2.1300-new", "1.7.10-10.13.2.1291",
                       "1.7.10-10.13.0.1208"],
            "1.18.2": ["1.18.2-40.0.9", "1.18.2-40.0.12", "1.18.2-40.0.10", "other-1", "1.18.2-", "1.18.2-../x"],
            "1.20.1": ["1.20.1-47.4.0", "1.20.1-47.4.32"]
        }"#;
        let promos = r#"{"homepage":"x","promos":{"1.20.1-recommended":"47.4.0","1.20.1-latest":"47.4.32"}}"#;
        let list = parse_forge(metadata, Some(promos)).unwrap();
        let of = |mc: &str| {
            list[mc].iter().map(|b| (b.shown.version.as_str(), b.maven.as_str(), b.shown.stable)).collect::<Vec<_>>()
        };
        assert_eq!(
            of("1.7.10"),
            [
                ("10.13.4.1614", "1.7.10-10.13.4.1614-1.7.10", true),
                ("10.13.2.1300", "1.7.10-10.13.2.1300-new", false),
                ("10.13.2.1291", "1.7.10-10.13.2.1291", true)
            ]
        );
        assert_eq!(
            of("1.18.2").iter().map(|b| b.0).collect::<Vec<_>>(),
            ["40.0.12", "40.0.10", "40.0.9"],
            "the server does not sort them"
        );
        let recommended =
            |mc: &str| list[mc].iter().filter(|b| b.shown.recommended).map(|b| b.maven.as_str()).collect::<Vec<_>>();
        assert_eq!(recommended("1.20.1"), ["1.20.1-47.4.0"]);
        assert!(recommended("1.18.2").is_empty());
        assert!(!list.contains_key("1.6.4") && !list.contains_key("1.7.10_pre4"));
        // Without the second file there is just no recommendation.
        for none in [None, Some("<html>")] {
            let list = parse_forge(metadata, none).unwrap();
            assert!(list["1.20.1"].iter().all(|b| !b.shown.recommended));
        }
        assert_eq!(parse_forge("<html>", None).unwrap_err().code(), "LOADER_FAILED");
    }

    #[tokio::test]
    async fn a_list_is_loaded_once() {
        let kept = Kept::default();
        let failed = kept.get(async { Err::<u8, _>(LoaderError::Cancelled) }).await;
        assert!(failed.is_err(), "an error is not kept");
        assert_eq!(*kept.get(async { Ok(1) }).await.unwrap(), 1);
        assert_eq!(*kept.get(async { Ok(2) }).await.unwrap(), 1);
    }
}
