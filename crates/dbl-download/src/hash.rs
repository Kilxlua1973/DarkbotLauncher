//! SHA1 von Dateien und Bytes (Mojang gibt für jede Datei den SHA1 an).

use std::io::Read;
use std::path::Path;

use sha1::{Digest, Sha1};
use sha2::{Sha256, Sha512};

/// Kleinbuchstaben-Hex eines Hash-Ergebnisses.
pub fn to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(char::from(HEX[usize::from(b >> 4)]));
        s.push(char::from(HEX[usize::from(b & 0x0f)]));
    }
    s
}

pub fn sha1_bytes(data: &[u8]) -> String {
    to_hex(&Sha1::digest(data))
}

/// SHA1 einer Datei.
pub fn sha1_file(path: &Path) -> std::io::Result<String> {
    hash_file::<Sha1>(path)
}

/// In Blöcken gelesen (auch große Dateien ohne viel Speicher).
fn hash_file<D: Digest>(path: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(path)?;
    let mut h = D::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(to_hex(&h.finalize()))
}

/// SHA256 einer Datei (Adoptium und andere Quellen außer Mojang nutzen SHA256).
pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    hash_file::<Sha256>(path)
}

/// SHA512 einer Datei (Modrinth).
pub fn sha512_file(path: &Path) -> std::io::Result<String> {
    hash_file::<Sha512>(path)
}

/// Wie [`file_is_valid`], zusätzlich mit SHA256 und SHA512.
pub fn file_matches(
    path: &Path,
    sha1: Option<&str>,
    sha256: Option<&str>,
    sha512: Option<&str>,
    size: Option<u64>,
) -> bool {
    file_is_valid(path, sha1, size)
        && sha256.is_none_or(|expected| sha256_file(path).is_ok_and(|h| h.eq_ignore_ascii_case(expected)))
        && sha512.is_none_or(|expected| sha512_file(path).is_ok_and(|h| h.eq_ignore_ascii_case(expected)))
}

/// Liegt die Datei schon korrekt vor? (Größe und, falls bekannt, SHA1 stimmen.)
pub fn file_is_valid(path: &Path, sha1: Option<&str>, size: Option<u64>) -> bool {
    let Ok(meta) = std::fs::metadata(path) else { return false };
    if !meta.is_file() || size.is_some_and(|s| s != meta.len()) {
        return false;
    }
    match sha1 {
        Some(expected) => sha1_file(path).is_ok_and(|h| h.eq_ignore_ascii_case(expected)),
        // Ohne Prüfsumme reicht die Größe (bzw. dass die Datei existiert).
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bekannte_werte() {
        assert_eq!(sha1_bytes(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(sha1_bytes(b""), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
    }

    #[test]
    fn sha256_pruefung() {
        let p = std::env::temp_dir().join(format!("dbl-hash256-{}", std::process::id()));
        std::fs::write(&p, b"abc").unwrap();
        let good = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(sha256_file(&p).unwrap(), good);
        assert!(file_matches(&p, None, Some(good), None, Some(3)));
        assert!(!file_matches(&p, None, Some(&"0".repeat(64)), None, Some(3)));
        let good = "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f";
        assert_eq!(sha512_file(&p).unwrap(), good);
        assert!(file_matches(&p, None, None, Some(good), None));
        assert!(!file_matches(&p, None, None, Some(&"0".repeat(128)), None));
        std::fs::remove_file(&p).unwrap();
    }

    #[test]
    fn datei_pruefen() {
        let p = std::env::temp_dir().join(format!("dbl-hash-{}", std::process::id()));
        std::fs::write(&p, b"abc").unwrap();
        assert!(file_is_valid(&p, Some("A9993E364706816ABA3E25717850C26C9CD0D89D"), Some(3)));
        assert!(!file_is_valid(&p, Some("a9993e364706816aba3e25717850c26c9cd0d89d"), Some(4)));
        assert!(!file_is_valid(&p, Some("0000000000000000000000000000000000000000"), None));
        assert!(file_is_valid(&p, None, None));
        std::fs::remove_file(&p).unwrap();
        assert!(!file_is_valid(&p, None, None));
    }
}
