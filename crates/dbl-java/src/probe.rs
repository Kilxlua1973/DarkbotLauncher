//! Asks a `java` binary who it is: version, vendor, architecture.

use std::path::Path;
use std::time::Duration;

use tokio::io::AsyncReadExt;

use serde::Serialize;

use crate::{JavaError, JavaResult};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaInfo {
    pub path: String,
    pub version: String,
    pub major: u32,
    pub vendor: String,
    pub arch: String,
}

/// Major version from `java.version`: `1.8.0_202` → 8, `17.0.9` → 17, `25` → 25.
pub fn major_from_version(v: &str) -> Option<u32> {
    let mut parts = v.trim().split(['.', '_', '-', '+']);
    let first: u32 = parts.next()?.parse().ok()?;
    if first == 1 {
        parts.next()?.parse().ok()
    } else {
        Some(first)
    }
}

/// Reads `java -XshowSettings:properties -version` output (it goes to stderr).
pub fn parse_properties(output: &str, path: &str) -> JavaResult<JavaInfo> {
    let prop = |key: &str| {
        output.lines().find_map(|l| {
            let (k, v) = l.trim().split_once(" = ")?;
            (k == key).then(|| v.trim().to_string())
        })
    };
    let version = prop("java.version").ok_or_else(|| JavaError::Broken("keine java.version".into()))?;
    let major =
        major_from_version(&version).ok_or_else(|| JavaError::Broken(format!("unbekannte Version {version}")))?;
    Ok(JavaInfo {
        path: path.to_string(),
        major,
        version,
        vendor: prop("java.vendor").unwrap_or_default(),
        arch: prop("os.arch").unwrap_or_default(),
    })
}

/// A path the user typed in must point at a Java binary by name (`java`, `java.exe`,
/// `javaw.exe`), so the check never runs some other program.
pub fn is_java_binary(path: &Path) -> bool {
    path.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
        let n = n.to_ascii_lowercase();
        n == "java" || n == "java.exe" || n == "javaw.exe"
    })
}

const MAX_OUTPUT: u64 = 1024 * 1024;

/// Runs the binary (arguments as a list, never through a shell) with a time limit.
pub async fn probe(java: &Path) -> JavaResult<JavaInfo> {
    if !java.is_file() {
        return Err(JavaError::NotFound(java.display().to_string()));
    }
    let mut cmd = tokio::process::Command::new(java);
    cmd.args(["-XshowSettings:properties", "-version"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    // The launcher is a window app: without this every check would flash a console window.
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let mut child = dbl_core::program::start(|| cmd.spawn()).map_err(|e| JavaError::Broken(e.to_string()))?;
    let (mut out, mut err) = (child.stdout.take(), child.stderr.take());
    let run = async {
        // At most 1 MB per stream; the properties are a few KB.
        let (mut a, mut b) = (Vec::new(), Vec::new());
        let read_out = async {
            if let Some(o) = out.as_mut() {
                let _ = o.take(MAX_OUTPUT).read_to_end(&mut a).await;
            }
        };
        let read_err = async {
            if let Some(e) = err.as_mut() {
                let _ = e.take(MAX_OUTPUT).read_to_end(&mut b).await;
            }
        };
        tokio::join!(read_out, read_err);
        let _ = child.wait().await;
        (a, b)
    };
    let (stdout, stderr) = tokio::time::timeout(Duration::from_secs(15), run)
        .await
        .map_err(|_| JavaError::Broken("antwortet nicht".into()))?;
    let text = String::from_utf8_lossy(&stderr).into_owned() + &String::from_utf8_lossy(&stdout);
    parse_properties(&text, &java.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_java_binaries_are_run() {
        assert!(is_java_binary(Path::new("/opt/jdk/bin/java")));
        assert!(is_java_binary(Path::new("C:/Java/bin/javaw.exe")));
        assert!(!is_java_binary(Path::new("/bin/rm")));
    }

    #[test]
    fn versions() {
        assert_eq!(major_from_version("1.8.0_202"), Some(8));
        assert_eq!(major_from_version("17.0.9"), Some(17));
        assert_eq!(major_from_version("21"), Some(21));
        assert_eq!(major_from_version("25.0.1+8-LTS"), Some(25));
        assert_eq!(major_from_version("kaputt"), None);
    }

    #[test]
    fn properties_output() {
        let out = "Property settings:\n    java.home = /opt/jre\n    java.vendor = Eclipse Adoptium\n    java.version = 21.0.5\n    os.arch = amd64\n\nopenjdk version \"21.0.5\"";
        let i = parse_properties(out, "/opt/jre/bin/java").unwrap();
        assert_eq!((i.major, i.vendor.as_str(), i.arch.as_str()), (21, "Eclipse Adoptium", "amd64"));
        assert!(parse_properties("Error: could not open", "x").is_err());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn runs_a_binary_safely() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("dbl-probe-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fake = dir.join("java");
        std::fs::write(&fake, "#!/bin/sh\necho '    java.version = 17.0.9' >&2\necho '    java.vendor = Test' >&2\necho '    os.arch = amd64' >&2\n").unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(probe(&fake).await.unwrap().major, 17);
        assert!(matches!(probe(&dir.join("nichts")).await, Err(JavaError::NotFound(_))));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
