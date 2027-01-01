//! Minecraft version and mod loader from the many ways other launchers write them.

use dbl_core::instance::{GameVersion, Loader};

/// A loader by its name (`Fabric`, `NeoForge`, `net.minecraftforge` …). An error is a loader
/// this launcher does not know, or one without a version.
pub fn loader(name: &str, version: Option<&str>, minecraft: &str) -> Result<Loader, UnknownLoader> {
    let key: String = name.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase();
    if matches!(key.as_str(), "" | "vanilla" | "minecraft" | "none") {
        return Ok(Loader::Vanilla);
    }
    let mut version = strip_minecraft(version.unwrap_or_default().trim(), minecraft).to_string();
    // Forge called a branch by the Minecraft version, but not always exactly: `12.18.0.2000-1.10.0`
    // for 1.10, `13.19.0.2129-1.11.x`. Its builds are known without that.
    if matches!(key.as_str(), "forge" | "minecraftforge" | "netminecraftforge") {
        // Not a folder somebody copied: `…-1.8.9 - Kopie`.
        let branch = |b: &str| b.starts_with("1.") && b.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | 'x'));
        if let Some((build, _)) = version.split_once('-').filter(|(_, b)| branch(b)) {
            version = build.to_string();
        }
    }
    // Only OptiFine's do not begin with a number (`HD_U_I6`). Anything else is not a version but
    // e.g. a folder somebody renamed: `1.8.9-Forge PvP`.
    if version.is_empty() || !(version.starts_with(|c: char| c.is_ascii_digit()) || key == "optifine") {
        return Err(UnknownLoader);
    }
    match key.as_str() {
        // Before 1.14 there is no Fabric; what runs there is the separate project Legacy Fabric.
        "fabric" | "fabricloader" | "netfabricmcfabricloader" if before_1_14(minecraft) => {
            Ok(Loader::LegacyFabric { version })
        }
        "fabric" | "fabricloader" | "netfabricmcfabricloader" => Ok(Loader::Fabric { version }),
        "legacyfabric" => Ok(Loader::LegacyFabric { version }),
        "quilt" | "quiltloader" | "orgquiltmcquiltloader" => Ok(Loader::Quilt { version }),
        "forge" | "minecraftforge" | "netminecraftforge" => Ok(Loader::Forge { version }),
        "neoforge" | "neoforged" | "netneoforged" => Ok(Loader::NeoForge { version }),
        "optifine" => Ok(Loader::OptiFine { version }),
        "liteloader" | "commumfreyliteloader" => Ok(Loader::LiteLoader { version }),
        _ => Err(UnknownLoader),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnknownLoader;

/// `1.20.1-47.2.0` and `10.13.4.1614-1.7.10` → without the Minecraft version. A loader version
/// that IS the Minecraft version (LiteLoader) stays.
fn strip_minecraft<'a>(version: &'a str, minecraft: &str) -> &'a str {
    if minecraft.is_empty() {
        return version;
    }
    let v = version.strip_prefix(minecraft).and_then(|v| v.strip_prefix('-')).unwrap_or(version);
    v.strip_suffix(minecraft).and_then(|v| v.strip_suffix('-')).unwrap_or(v)
}

fn before_1_14(minecraft: &str) -> bool {
    let mut parts = minecraft.split('.');
    parts.next() == Some("1") && parts.next().and_then(|p| p.parse::<u32>().ok()).is_some_and(|minor| minor < 14)
}

/// The name of a version folder of the official launcher, as the loaders' installers write it:
/// `1.20.1-forge-47.2.0`, `fabric-loader-0.15.0-1.20.1`, `neoforge-20.4.80`,
/// `1.12.2-OptiFine_HD_U_G5` … `base` is the Minecraft version if it is known already.
/// `None`: the name does not tell which Minecraft version it is.
pub fn from_version_id(id: &str, base: Option<&str>) -> Option<Parsed> {
    let id = id.trim();
    let lower = id.to_ascii_lowercase();
    let parsed = |minecraft: Option<&str>, name: &str, version: &str| {
        let minecraft = base.or(minecraft).filter(|m| looks_like_minecraft(m))?;
        Some(Parsed::new(minecraft, loader(name, Some(version), minecraft)))
    };

    // <loader>-loader-<version>-<minecraft>
    for name in ["fabric", "quilt"] {
        if let Some(at) = lower.strip_prefix(name).and_then(|r| r.strip_prefix("-loader-")).map(|r| id.len() - r.len())
        {
            let rest = &id[at..];
            // The Minecraft version may hold a "-" itself (1.21-pre1), the loader's as well
            // (0.26.0-beta.1): the known version decides, then the first part that looks right.
            let split = base.and_then(|b| rest.strip_suffix(b)?.strip_suffix('-').map(|v| (v, b))).or_else(|| {
                rest.match_indices('-')
                    .map(|(i, _)| (&rest[..i], &rest[i + 1..]))
                    .find(|(_, m)| looks_like_minecraft(m))
            });
            return match split {
                Some((version, minecraft)) => parsed(Some(minecraft), name, version),
                None => parsed(None, name, rest),
            };
        }
    }
    // <loader>-<version>; the Minecraft version is not part of the name.
    for name in ["neoforge", "forge", "fabric", "quilt"] {
        if let Some(at) = lower.strip_prefix(name).and_then(|r| r.strip_prefix('-')).map(|r| id.len() - r.len()) {
            return parsed(None, name, &id[at..]);
        }
    }
    // <minecraft>-<loader>[-]<version>
    for name in ["neoforge", "forge", "optifine", "liteloader"] {
        if let Some(at) = lower.find(&format!("-{name}")) {
            let rest = id[at + 1 + name.len()..].trim_start_matches(['-', '_']);
            return parsed(Some(&id[..at]), name, rest);
        }
    }
    match base {
        // Something installed on top of a known version, but the name does not tell what.
        Some(b) if b != id => looks_like_minecraft(b).then(|| Parsed::new(b, Err(UnknownLoader))),
        _ => looks_like_minecraft(id).then(|| Parsed::new(id, Ok(Loader::Vanilla))),
    }
}

/// What was read; an unknown loader becomes vanilla with a hint (the worlds count most).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed {
    pub game: GameVersion,
    pub loader_unknown: bool,
}

impl Parsed {
    pub fn new(minecraft: &str, loader: Result<Loader, UnknownLoader>) -> Self {
        Self {
            loader_unknown: loader.is_err(),
            game: GameVersion { minecraft: minecraft.to_string(), loader: loader.unwrap_or(Loader::Vanilla) },
        }
    }
}

/// Releases (`1.20.1`, `26.4.1`, with `-pre1`, `-rc2`, `-snapshot-3`), weekly snapshots
/// (`24w14a`) and the old ones (`b1.7.3`, `a1.0.4`, `c0.30_01c`, `rd-132211`, `inf-20100618`).
pub fn looks_like_minecraft(v: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if v.starts_with("rd-") || v.starts_with("inf-") {
        return true;
    }
    if let Some((year, rest)) = v.split_once('w') {
        if digits(year) && year.len() == 2 {
            return rest.get(..2).is_some_and(digits) && rest.len() > 2;
        }
    }
    let number = v.strip_prefix(['a', 'b', 'c']).unwrap_or(v);
    let end = number.find(['-', '_', ' ']).unwrap_or(number.len());
    let (number, extra) = number.split_at(end);
    let old = v.starts_with(['a', 'b', 'c']);
    let numbers_ok = if old {
        // `0.30`, `1.0.17`, `0.0.11a`: letters at the end are fine.
        number.contains('.') && number.starts_with(|c: char| c.is_ascii_digit())
    } else {
        (2..=4).contains(&number.split('.').count()) && number.split('.').all(digits)
    };
    let extra = extra.trim_start_matches(['-', ' ']).to_ascii_lowercase();
    numbers_ok && (old || extra.is_empty() || ["pre", "rc", "snapshot"].iter().any(|p| extra.starts_with(p)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(id: &str, base: Option<&str>) -> (String, String) {
        let p = from_version_id(id, base).unwrap_or_else(|| panic!("{id}"));
        let l = if p.loader_unknown {
            "?".to_string()
        } else {
            serde_json::to_value(&p.game.loader)
                .map(|v| match v["version"].as_str() {
                    Some(ver) => format!("{} {ver}", v["kind"].as_str().unwrap()),
                    None => v["kind"].as_str().unwrap().to_string(),
                })
                .unwrap()
        };
        (p.game.minecraft, l)
    }

    #[test]
    fn version_folder_names() {
        for (name, base, minecraft, loader) in [
            ("1.20.1", None, "1.20.1", "vanilla"),
            ("26.4.1", None, "26.4.1", "vanilla"),
            ("24w14a", None, "24w14a", "vanilla"),
            ("1.20.1-forge-47.2.0", None, "1.20.1", "forge 47.2.0"),
            ("1.12.2-forge1.12.2-14.23.5.2860", None, "1.12.2", "forge 14.23.5.2860"),
            ("1.7.10-Forge10.13.4.1614-1.7.10", None, "1.7.10", "forge 10.13.4.1614"),
            ("1.10-forge1.10-12.18.0.2000-1.10.0", None, "1.10", "forge 12.18.0.2000"),
            ("1.9-forge1.9-12.16.1.1938-1.9.0", None, "1.9", "forge 12.16.1.1938"),
            ("1.11-forge1.11-13.19.0.2129-1.11.x", None, "1.11", "forge 13.19.0.2129"),
            ("1.20.1-neoforge-47.1.79", None, "1.20.1", "neo-forge 47.1.79"),
            ("neoforge-20.4.80-beta", Some("1.20.4"), "1.20.4", "neo-forge 20.4.80-beta"),
            ("fabric-loader-0.15.0-1.20.1", None, "1.20.1", "fabric 0.15.0"),
            ("fabric-loader-0.15.0-1.21-pre1", None, "1.21-pre1", "fabric 0.15.0"),
            ("fabric-loader-0.14.9-1.8.9", None, "1.8.9", "legacy-fabric 0.14.9"),
            ("quilt-loader-0.26.0-beta.1-1.20.1", None, "1.20.1", "quilt 0.26.0-beta.1"),
            ("quilt-loader-0.26.0-beta.1-24w14a", Some("24w14a"), "24w14a", "quilt 0.26.0-beta.1"),
            ("1.20.1-OptiFine_HD_U_I6", None, "1.20.1", "opti-fine HD_U_I6"),
            ("1.12.2-LiteLoader1.12.2", None, "1.12.2", "lite-loader 1.12.2"),
            ("Mein Client", Some("1.8.9"), "1.8.9", "?"),
            ("1.8.9-Forge PvP", None, "1.8.9", "?"),
        ] {
            assert_eq!(id(name, base), (minecraft.to_string(), loader.to_string()), "{name}");
        }
        // Which Minecraft version? The name alone does not tell.
        for name in ["neoforge-20.4.80-beta", "forge-47.2.0", "Mein Client", "", "ForgeOptiFine 1.12.2"] {
            assert_eq!(from_version_id(name, None), None, "{name}");
        }
    }

    #[test]
    fn loader_names_of_all_launchers() {
        let l = |n: &str, v: &str, mc: &str| loader(n, Some(v), mc);
        assert_eq!(l("net.neoforged", "21.1.80", "1.21.1"), Ok(Loader::NeoForge { version: "21.1.80".into() }));
        assert_eq!(l("Forge", "1.20.1-47.2.0", "1.20.1"), Ok(Loader::Forge { version: "47.2.0".into() }));
        assert_eq!(l("fabric", "0.15.0-1.20.1", "1.20.1"), Ok(Loader::Fabric { version: "0.15.0".into() }));
        assert_eq!(l("LegacyFabric", "0.14.9", "1.8.9"), Ok(Loader::LegacyFabric { version: "0.14.9".into() }));
        assert_eq!(l("Vanilla", "", "1.21"), Ok(Loader::Vanilla));
        assert_eq!(loader("fabric", None, "1.21"), Err(UnknownLoader), "without a version");
        assert_eq!(l("Paper", "1", "1.21"), Err(UnknownLoader));
    }

    #[test]
    fn minecraft_versions() {
        for ok in [
            "1.21",
            "1.21.4",
            "26.1",
            "26.4.1",
            "1.21-pre1",
            "1.21-rc2",
            "26.1-snapshot-3",
            "1.14 Pre-Release 2",
            "24w14a",
            "13w26a",
            "b1.7.3",
            "a1.0.17_04",
            "c0.30_01c",
            "rd-132211",
            "inf-20100618",
            "20w14infinite",
        ] {
            assert!(looks_like_minecraft(ok), "{ok}");
        }
        for no in ["", "1", "1.20.1-forge", "client", "a", "b", "latest-release", "1..2", "../1.20", "1.20/x", "24wxya"]
        {
            assert!(!looks_like_minecraft(no), "{no}");
        }
    }
}
