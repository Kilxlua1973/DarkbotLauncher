//! Mojang's Java runtimes.
//!
//! The index (`all.json`) lists per platform and component (e.g. `java-runtime-epsilon`
//! = Java 25) a manifest. The manifest lists every file of the runtime with SHA1, plus
//! directories and symbolic links. Files come only from Mojang's servers (checked).

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use dbl_download::plan::{is_official_url, safe_relative};
use dbl_download::Task;
use serde::Deserialize;

use crate::{JavaError, JavaResult};

/// Official address of the runtime index.
pub const INDEX_URL: &str =
    "https://piston-meta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";

/// `platform → component → entries`
pub type RuntimeIndex = BTreeMap<String, BTreeMap<String, Vec<IndexEntry>>>;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct IndexEntry {
    pub manifest: Ref,
    pub version: VersionName,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Ref {
    pub sha1: String,
    pub size: u64,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct VersionName {
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct RuntimeManifest {
    pub files: BTreeMap<String, ManifestEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ManifestEntry {
    Directory,
    File {
        #[serde(default)]
        executable: bool,
        downloads: FileDownloads,
    },
    Link {
        target: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct FileDownloads {
    pub raw: Ref,
}

pub fn parse_index(json: &str) -> JavaResult<RuntimeIndex> {
    serde_json::from_str(json).map_err(|e| JavaError::Parse { source_name: "Mojang", detail: e.to_string() })
}

pub fn parse_manifest(json: &str) -> JavaResult<RuntimeManifest> {
    serde_json::from_str(json).map_err(|e| JavaError::Parse { source_name: "Mojang", detail: e.to_string() })
}

/// The newest entry of a component for a platform (`None` if Mojang has nothing).
pub fn find<'a>(index: &'a RuntimeIndex, platform: &str, component: &str) -> Option<&'a IndexEntry> {
    index.get(platform)?.get(component)?.first()
}

/// What to do for one runtime.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct RuntimePlan {
    pub dirs: Vec<PathBuf>,
    pub tasks: Vec<Task>,
    pub executables: Vec<PathBuf>,
    /// `(link, target as written in the manifest)`
    pub links: Vec<(PathBuf, String)>,
}

/// Where a link target points, relative to the runtime folder (lexically, from the link's
/// folder). `None` if it would leave the folder, uses `..` after a name, or is not a plain
/// relative path. Together with "no link on the way" (checked by the callers) the lexical
/// result is also where the link really points.
pub fn resolve_link(link_rel: &Path, target: &str) -> Option<PathBuf> {
    if target.is_empty() || target.contains('\\') || target.contains(':') || Path::new(target).is_absolute() {
        return None;
    }
    let mut out: Vec<std::ffi::OsString> =
        link_rel.parent().map(|p| p.iter().map(|c| c.to_os_string()).collect()).unwrap_or_default();
    // `..` only at the start (`../java.base/X`, as in all real runtimes). After a name it could
    // step back out of a folder that is really a link somewhere else (`x/../..`).
    let mut seen_name = false;
    for c in Path::new(target).components() {
        match c {
            Component::ParentDir if !seen_name => {
                out.pop()?;
            }
            Component::Normal(n) => {
                seen_name = true;
                out.push(n.to_os_string());
            }
            Component::CurDir => {}
            _ => return None,
        }
    }
    Some(out.iter().collect())
}

/// Does a link target stay inside the runtime folder?
pub fn link_stays_inside(link_rel: &Path, target: &str) -> bool {
    resolve_link(link_rel, target).is_some()
}

/// Comparison key: components joined, lower case (macOS and Windows ignore case, so `A` and
/// `a` are the same folder there).
pub(crate) fn key(p: &Path) -> String {
    p.iter().map(|c| c.to_string_lossy().to_lowercase()).collect::<Vec<_>>().join("/")
}

pub(crate) fn has_link_ancestor(rel: &Path, links: &std::collections::HashSet<String>) -> bool {
    rel.ancestors().skip(1).filter(|a| !a.as_os_str().is_empty()).any(|a| links.contains(&key(a)))
}

/// Checks the manifest and turns it into download tasks, folders and links.
///
/// Links are only accepted as leaves: nothing may lie below a link, and a link must point at a
/// file or folder of the manifest itself (not at another link, not at something below one).
/// Otherwise a chain like `a → .`, `a/b → ..` would lead out of the runtime folder.
pub fn plan(manifest: &RuntimeManifest, root: &Path, official_only: bool) -> JavaResult<RuntimePlan> {
    let mut entries = BTreeMap::new();
    for (path, entry) in &manifest.files {
        let rel = safe_relative(path).map_err(|e| JavaError::Unsafe(e.to_string()))?;
        entries.insert(key(&rel), (rel, entry));
    }
    let links: std::collections::HashSet<String> =
        entries.iter().filter(|(_, (_, e))| matches!(e, ManifestEntry::Link { .. })).map(|(k, _)| k.clone()).collect();

    let mut plan = RuntimePlan::default();
    for (path, entry) in &manifest.files {
        let rel = safe_relative(path).map_err(|e| JavaError::Unsafe(e.to_string()))?;
        if has_link_ancestor(&rel, &links) {
            return Err(JavaError::Unsafe(format!("Eintrag liegt unter einer Verknüpfung: {path}")));
        }
        let dest = root.join(&rel);
        match entry {
            ManifestEntry::Directory => plan.dirs.push(dest),
            ManifestEntry::File { executable, downloads } => {
                let r = &downloads.raw;
                if official_only && !is_official_url(&r.url) {
                    return Err(JavaError::Unsafe(format!("kein offizieller Mojang-Server: {}", r.url)));
                }
                let sha1 = dbl_core::paths::normalize_sha1(&r.sha1).map_err(|e| JavaError::Unsafe(e.to_string()))?;
                plan.tasks.push(Task::new(&r.url, &dest, Some(sha1), Some(r.size)));
                if *executable {
                    plan.executables.push(dest);
                }
            }
            ManifestEntry::Link { target } => {
                let resolved = resolve_link(&rel, target)
                    .ok_or_else(|| JavaError::Unsafe(format!("Verknüpfung zeigt aus dem Java-Ordner: {path}")))?;
                let target_ok = !has_link_ancestor(&resolved, &links)
                    && entries
                        .get(&key(&resolved))
                        .is_some_and(|(_, e)| matches!(e, ManifestEntry::File { .. } | ManifestEntry::Directory));
                if !target_ok {
                    return Err(JavaError::Unsafe(format!("Verknüpfung zeigt auf nichts Gültiges: {path}")));
                }
                plan.links.push((dest, target.clone()));
            }
        }
    }
    Ok(plan)
}

/// Is `path` itself a symbolic link (without following it)?
fn is_symlink(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink())
}

/// Folders between `root` and `path` (exclusive) that are symbolic links on disk.
fn linked_ancestors(root: &Path, path: &Path) -> Vec<PathBuf> {
    let Ok(rel) = path.strip_prefix(root) else { return vec![root.to_path_buf()] };
    let mut cur = root.to_path_buf();
    let mut found = Vec::new();
    let mut parts: Vec<_> = rel.iter().collect();
    parts.pop();
    for part in parts {
        cur.push(part);
        if is_symlink(&cur) {
            found.push(cur.clone());
        }
    }
    found
}

/// Before downloading: removes links left on disk where the manifest expects folders or files
/// (e.g. from an older, different manifest). Files are then never written through a link.
pub fn clear_stray_links(root: &Path, plan: &RuntimePlan) -> JavaResult<()> {
    if is_symlink(root) {
        std::fs::remove_file(root).map_err(|e| JavaError::io(&e))?;
    }
    let paths = plan.tasks.iter().map(|t| &t.dest).chain(&plan.dirs).chain(plan.links.iter().map(|(l, _)| l));
    for p in paths {
        for a in linked_ancestors(root, p) {
            std::fs::remove_file(&a).map_err(|e| JavaError::io(&e))?;
        }
    }
    for p in plan.tasks.iter().map(|t| &t.dest).chain(&plan.dirs) {
        if is_symlink(p) {
            std::fs::remove_file(p).map_err(|e| JavaError::io(&e))?;
        }
    }
    // Links from an older manifest that the new one no longer has.
    let wanted: std::collections::HashSet<&Path> = plan.links.iter().map(|(l, _)| l.as_path()).collect();
    for link in symlinks_below(root) {
        if !wanted.contains(link.as_path()) {
            std::fs::remove_file(&link).map_err(|e| JavaError::io(&e))?;
        }
    }
    Ok(())
}

/// All symbolic links below `dir` (links are not followed).
pub(crate) fn symlinks_below(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_symlink() {
                found.push(e.path());
            } else if ft.is_dir() {
                stack.push(e.path());
            }
        }
    }
    found
}

/// Every link below `root` must really (all links resolved) end inside `root`. A link whose
/// target does not exist is checked by its text: it must not lead out either.
pub(crate) fn check_links_on_disk(root: &Path) -> JavaResult<()> {
    let base = std::fs::canonicalize(root).map_err(|e| JavaError::io(&e))?;
    for link in symlinks_below(root) {
        let ok = match std::fs::canonicalize(&link) {
            Ok(real) => real.starts_with(&base),
            Err(_) => match (link.strip_prefix(root), std::fs::read_link(&link)) {
                (Ok(rel), Ok(target)) => resolve_link(rel, &target.to_string_lossy()).is_some(),
                _ => false,
            },
        };
        if !ok {
            return Err(JavaError::Unsafe(format!("Verknüpfung zeigt aus dem Java-Ordner: {}", link.display())));
        }
    }
    Ok(())
}

/// Directories, executable bits and links (after all files are downloaded).
pub fn finish(root: &Path, plan: &RuntimePlan) -> JavaResult<()> {
    for d in &plan.dirs {
        std::fs::create_dir_all(d).map_err(|e| JavaError::io(&e))?;
    }
    #[cfg(unix)]
    for f in &plan.executables {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(f, std::fs::Permissions::from_mode(0o755)).map_err(|e| JavaError::io(&e))?;
    }
    for (link, target) in &plan.links {
        if let Some(dir) = link.parent() {
            std::fs::create_dir_all(dir).map_err(|e| JavaError::io(&e))?;
        }
        // Checked once more on disk: no folder on the way may be a link (also catches
        // case-insensitive file systems).
        if !linked_ancestors(root, link).is_empty() {
            return Err(JavaError::Unsafe(format!("Verknüpfung über eine Verknüpfung: {}", link.display())));
        }
        match std::fs::symlink_metadata(link) {
            Ok(m) if m.is_dir() => std::fs::remove_dir_all(link).map_err(|e| JavaError::io(&e))?,
            Ok(_) => std::fs::remove_file(link).map_err(|e| JavaError::io(&e))?,
            Err(_) => {}
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(target, link).map_err(|e| JavaError::io(&e))?;
        #[cfg(not(unix))]
        {
            // Windows runtimes contain (almost) no links; copy the target file instead.
            // `plan` made sure the target is a file or folder of the manifest.
            let src = link.parent().map(|p| p.join(target)).unwrap_or_default();
            if src.is_file() {
                std::fs::copy(&src, link).map_err(|e| JavaError::io(&e))?;
            }
        }
    }
    check_links_on_disk(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_targets_must_stay_inside() {
        assert!(link_stays_inside(Path::new("legal/java.compiler/X"), "../java.base/X"));
        assert!(link_stays_inside(Path::new("bin/a"), "b"));
        assert!(!link_stays_inside(Path::new("bin/a"), "../../etc/passwd"));
        assert!(!link_stays_inside(Path::new("a"), "/etc/passwd"));
        assert!(!link_stays_inside(Path::new("a"), "..\\x"));
        assert!(!link_stays_inside(Path::new("a"), "C:x"));
        assert_eq!(resolve_link(Path::new("lib/a/b"), "../../bin/./java"), Some(PathBuf::from("bin/java")));
        // `..` after a name: refused (could step out of a folder that is really a link).
        assert_eq!(resolve_link(Path::new("a/b/q"), "x/../../../bin/java"), None);
    }

    fn manifest(json: &str) -> RuntimeManifest {
        parse_manifest(json).unwrap()
    }

    const FILE: &str = r#"{"type":"file","downloads":{"raw":{"sha1":"0000000000000000000000000000000000000000","size":1,"url":"https://piston-data.mojang.com/x"}}}"#;

    #[test]
    fn link_chains_are_refused() {
        let root = Path::new("/r");
        // a → . and a/b → .. : each harmless alone, together b would sit in the root and point above it.
        let chain = manifest(r#"{"files":{"a":{"type":"link","target":"."},"a/b":{"type":"link","target":".."}}}"#);
        assert!(plan(&chain, root, true).is_err());
        // Something below a link (also with different case, macOS/Windows).
        let below = manifest(&format!(
            r#"{{"files":{{"lib":{{"type":"directory"}},"A":{{"type":"link","target":"lib"}},"a/x":{FILE}}}}}"#
        ));
        assert!(plan(&below, root, true).is_err());
        // Link to a link.
        let to_link = manifest(&format!(
            r#"{{"files":{{"f":{FILE},"l1":{{"type":"link","target":"f"}},"l2":{{"type":"link","target":"l1"}}}}}}"#
        ));
        assert!(plan(&to_link, root, true).is_err());
        // Link to nothing in the manifest.
        let dangling = manifest(r#"{"files":{"l":{"type":"link","target":"nothing"}}}"#);
        assert!(plan(&dangling, root, true).is_err());
        // Through a link and back with `..`: a/b/x → ../../d (a folder), a/b/q → x/../../../bin/java.
        let detour = manifest(&format!(
            r#"{{"files":{{"d":{{"type":"directory"}},"bin/java":{FILE},"a/b/x":{{"type":"link","target":"../../d"}},"a/b/q":{{"type":"link","target":"x/../../../bin/java"}}}}}}"#
        ));
        assert!(plan(&detour, root, true).is_err());
        // Normal case as in Mojang's manifests: link next to a file.
        let ok = manifest(&format!(
            r#"{{"files":{{"bin":{{"type":"directory"}},"bin/java":{FILE},"lib/j":{{"type":"link","target":"../bin/java"}}}}}}"#
        ));
        assert_eq!(plan(&ok, root, true).unwrap().links.len(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn stray_links_on_disk_are_removed_before_writing() {
        let base = std::env::temp_dir().join(format!("dbl-stray-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("rt");
        let outside = base.join("outside");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::os::unix::fs::symlink(&outside, root.join("bin")).unwrap();
        let m = manifest(&format!(r#"{{"files":{{"bin":{{"type":"directory"}},"bin/java":{FILE}}}}}"#));
        let p = plan(&m, &root, true).unwrap();
        clear_stray_links(&root, &p).unwrap();
        assert!(!is_symlink(&root.join("bin")));
        finish(&root, &p).unwrap();
        assert!(root.join("bin").is_dir());
        assert!(outside.read_dir().unwrap().next().is_none());

        // A leftover link from an older manifest is removed as well.
        std::os::unix::fs::symlink("/etc", root.join("old-link")).unwrap();
        clear_stray_links(&root, &p).unwrap();
        assert!(!root.join("old-link").exists() && !is_symlink(&root.join("old-link")));

        // The check after finishing: a link that leads out is an error, also a dangling one.
        std::os::unix::fs::symlink("../../nowhere/x.so", root.join("bin/evil")).unwrap();
        assert!(check_links_on_disk(&root).is_err());
        std::fs::remove_file(root.join("bin/evil")).unwrap();
        std::os::unix::fs::symlink(&outside, root.join("bin/out")).unwrap();
        assert!(check_links_on_disk(&root).is_err());
        std::fs::remove_dir_all(&base).unwrap();
    }
}
