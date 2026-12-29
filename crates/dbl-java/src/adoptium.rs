//! Eclipse Temurin from Adoptium as fallback where Mojang has no runtime for this computer.

use serde::Deserialize;

use crate::{JavaError, JavaResult};

/// Official API. Downloads are redirected to GitHub release assets.
pub const API: &str = "https://api.adoptium.net";

/// Hosts the Adoptium download may go through (redirects).
pub const HOSTS: &[&str] = &["adoptium.net", "github.com", "githubusercontent.com"];

/// HTTPS and one of [`HOSTS`] (or a subdomain).
pub fn is_allowed_url(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|u| {
        u.scheme() == "https"
            && u.host_str().is_some_and(|h| HOSTS.iter().any(|a| h == *a || h.ends_with(&format!(".{a}"))))
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Release {
    pub binary: Binary,
    pub version: ReleaseVersion,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Binary {
    pub package: Package,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Package {
    pub name: String,
    pub link: String,
    /// SHA256
    pub checksum: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ReleaseVersion {
    pub semver: String,
}

/// `…/v3/assets/latest/<major>/hotspot?architecture=…&image_type=…&os=…&vendor=eclipse`
pub fn assets_url(base: &str, major: u32, os: &str, arch: &str, image: &str) -> String {
    format!(
        "{}/v3/assets/latest/{major}/hotspot?architecture={arch}&image_type={image}&os={os}&vendor=eclipse",
        base.trim_end_matches('/')
    )
}

pub fn parse_releases(json: &str) -> JavaResult<Vec<Release>> {
    let list: Vec<Release> =
        serde_json::from_str(json).map_err(|e| JavaError::Parse { source_name: "Adoptium", detail: e.to_string() })?;
    for r in &list {
        let p = &r.binary.package;
        // Used as a file name in the cache: plain name, known archive type (no `/`, `\\`, `:`, `..`).
        let lower = p.name.to_ascii_lowercase();
        let name_ok =
            dbl_core::paths::is_safe_file_name(&p.name) && (lower.ends_with(".zip") || lower.ends_with(".tar.gz"));
        let sum_ok = p.checksum.len() == 64 && p.checksum.bytes().all(|b| b.is_ascii_hexdigit());
        if !name_ok || !sum_ok {
            return Err(JavaError::Unsafe("ungültiger Paketname oder Prüfsumme bei Adoptium".into()));
        }
    }
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_answer() {
        let url = assets_url(API, 21, "linux", "aarch64", "jre");
        assert_eq!(url, "https://api.adoptium.net/v3/assets/latest/21/hotspot?architecture=aarch64&image_type=jre&os=linux&vendor=eclipse");
        let json = format!(
            r#"[{{"binary":{{"package":{{"name":"OpenJDK21U-jre_aarch64_linux_hotspot.tar.gz","link":"https://github.com/x","checksum":"{}","size":5}}}},"version":{{"semver":"21.0.5+11"}}}}]"#,
            "a".repeat(64)
        );
        assert_eq!(parse_releases(&json).unwrap()[0].version.semver, "21.0.5+11");
        let evil = json.replace("OpenJDK21U-jre_aarch64_linux_hotspot.tar.gz", "../../evil.tar.gz");
        assert!(parse_releases(&evil).is_err());
        for bad in ["C:evil.zip", "x.exe", ".hidden.zip", "a\\\\b.zip"] {
            assert!(
                parse_releases(&json.replace("OpenJDK21U-jre_aarch64_linux_hotspot.tar.gz", bad)).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn allowed_hosts() {
        assert!(is_allowed_url("https://github.com/adoptium/temurin21-binaries/releases/download/x.tar.gz"));
        assert!(is_allowed_url("https://objects.githubusercontent.com/x"));
        assert!(is_allowed_url("https://api.adoptium.net/v3/binary/x"));
        assert!(!is_allowed_url("http://github.com/x"));
        assert!(!is_allowed_url("https://evilgithub.com/x"));
        assert!(!is_allowed_url("https://github.com.evil.net/x"));
    }
}
