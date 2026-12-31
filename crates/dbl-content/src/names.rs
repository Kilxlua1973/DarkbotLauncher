//! File names and paths from outside (a download, a modpack, the window).

use std::path::{Path, PathBuf};

/// Names Windows keeps for devices, with or without an ending.
const DEVICES: [&str; 6] = ["con", "prn", "aux", "nul", "com", "lpt"];

/// One plain file or folder name that means the same on every system: no way out of its folder, no
/// drive, no device, nothing Windows would change by itself.
pub fn is_plain(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default().trim_end().to_ascii_lowercase();
    let device = DEVICES.iter().any(|d| match stem.strip_prefix(d) {
        Some("") => !matches!(*d, "com" | "lpt"),
        Some(n) => {
            matches!(*d, "com" | "lpt") && n.chars().count() == 1 && n.chars().all(|c| "0123456789¹²³".contains(c))
        }
        None => false,
    });
    !name.is_empty()
        && name.len() <= 200
        && name != "."
        && name != ".."
        && !device
        && !name.starts_with(' ')
        && !name.ends_with(['.', ' '])
        && !name.chars().any(|c| c.is_control() || "/\\:*?\"<>|".contains(c))
}

/// A path inside a folder, as modpacks write it (`mods/sodium.jar`). `None` if any part of it could
/// lead somewhere else.
pub fn inside(rel: &str) -> Option<PathBuf> {
    let parts: Vec<&str> = rel.split('/').collect();
    (parts.len() <= 32 && parts.iter().all(|p| is_plain(p))).then(|| parts.iter().collect())
}

/// Is `path` really below `root`, also after every link on the way is followed? For files that are
/// there already.
pub fn stays_in(root: &Path, path: &Path) -> bool {
    match (std::fs::canonicalize(root), std::fs::canonicalize(path)) {
        (Ok(root), Ok(path)) => path.starts_with(&root) && path != root,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_names() {
        for good in [
            "sodium-fabric-0.6.13+mc1.21.10.jar",
            "[Forge] Mod (1).jar",
            "§6Paket!.zip",
            ".fabric",
            "console.txt",
            "com.jar",
            "comb1.txt",
            "Größe.zip",
        ] {
            assert!(is_plain(good), "{good}");
        }
        for bad in [
            "", ".", "..", "a/b", "a\\b", "C:", "c:x.jar", "a\0", "a\n", "x.jar ", "x.", " x", "nul", "NUL.jar",
            "con.x.y", "Com1", "lpt9.txt", "a?", "a|b", "a*",
        ] {
            assert!(!is_plain(bad), "{bad:?}");
        }
        assert!(!is_plain(&"a".repeat(201)));
    }

    #[test]
    fn paths_stay_inside() {
        assert_eq!(inside("mods/a.jar"), Some(PathBuf::from("mods").join("a.jar")));
        for bad in [
            "",
            "/etc/passwd",
            "../a",
            "mods/../../a",
            "mods//a",
            "mods/./a",
            "C:/a",
            "mods\\..\\a",
            "a/",
            "~/../a",
            "mods/nul",
        ] {
            assert_eq!(inside(bad), None, "{bad}");
        }
        assert_eq!(inside(&vec!["a"; 33].join("/")), None);
    }
}
