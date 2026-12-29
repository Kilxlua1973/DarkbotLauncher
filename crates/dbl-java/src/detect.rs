//! Java installations already on this computer (JAVA_HOME, PATH, usual folders).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use dbl_download::Os;

use crate::platform::java_binary_names;
use crate::probe::{probe, JavaInfo};

/// Candidate `java` binaries (not yet checked).
pub fn candidates(os: &Os) -> Vec<PathBuf> {
    let (java, _) = java_binary_names(os);
    let mut out = BTreeSet::new();
    let mut add_home = |home: &Path| {
        for p in [home.join("bin").join(java), home.join("Contents/Home/bin").join(java)] {
            if p.is_file() {
                out.insert(std::fs::canonicalize(&p).unwrap_or(p));
            }
        }
    };
    if let Some(h) = std::env::var_os("JAVA_HOME") {
        add_home(Path::new(&h));
    }
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            let p = dir.join(java);
            if p.is_file() {
                // bin/java → home
                if let Some(home) =
                    std::fs::canonicalize(&p).ok().and_then(|c| c.parent()?.parent().map(Path::to_path_buf))
                {
                    add_home(&home);
                }
            }
        }
    }
    let roots: &[&str] = match os.name {
        "windows" => &[
            "C:\\Program Files\\Java",
            "C:\\Program Files\\Eclipse Adoptium",
            "C:\\Program Files\\Zulu",
            "C:\\Program Files\\Microsoft",
        ],
        "osx" => &["/Library/Java/JavaVirtualMachines"],
        _ => &["/usr/lib/jvm", "/usr/java", "/opt/java"],
    };
    for root in roots {
        if let Ok(rd) = std::fs::read_dir(root) {
            for e in rd.flatten() {
                add_home(&e.path());
            }
        }
    }
    out.into_iter().collect()
}

/// All Java installations found, checked by running them.
pub async fn detect(os: &Os) -> Vec<JavaInfo> {
    let mut found = Vec::new();
    for c in candidates(os) {
        if let Ok(info) = probe(&c).await {
            found.push(info);
        }
    }
    found.sort_by_key(|j| std::cmp::Reverse(j.major));
    found
}
