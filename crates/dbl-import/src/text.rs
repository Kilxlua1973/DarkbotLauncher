//! Tolerant reading of other launchers' files: they are older, newer or hand-edited, so a
//! field of an unexpected type counts as missing and never as an error.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

use serde::de::DeserializeOwned;
use serde_json::Value;

/// Larger files are not read: in memory, JSON can take 30 times the space it has on the disk.
const MAX_BYTES: u64 = 16 * 1024 * 1024;
/// CurseForge and ATLauncher list every mod with all its details in one file: some tens of MB
/// for the biggest packs. Only a few fields of it are kept.
const MAX_BYTES_WITH_MODS: u64 = 128 * 1024 * 1024;

/// Text of a file: without byte order mark, broken characters replaced.
pub fn read_text(path: &Path) -> Option<String> {
    read_up_to(path, MAX_BYTES)
}

fn read_up_to(path: &Path, max: u64) -> Option<String> {
    // Opening something else (a named pipe) could wait forever.
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.take(max + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > max {
        return None;
    }
    let text = String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
    Some(match text.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_string(),
        None => text,
    })
}

pub fn read_json<T: DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_str(&read_text(path)?).ok()
}

/// For a file that lists all mods; `T` must only have the fields that are needed.
pub fn read_json_with_mods<T: DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_str(&read_up_to(path, MAX_BYTES_WITH_MODS)?).ok()
}

/// A text that is not empty, without spaces around it.
pub fn text(v: &Value) -> Option<String> {
    v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

/// A number, also if it was written as text or with a fraction.
pub fn number(v: &Value) -> Option<u64> {
    match v {
        Value::Number(n) => n.as_u64().or_else(|| n.as_f64().filter(|f| *f >= 0.0).map(|f| f as u64)),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// Unix time in seconds from `2024-01-02T03:04:05.678Z`; "never" (1970, year 1) is none.
pub fn iso_time(v: &Value) -> Option<i64> {
    let s = text(v)?;
    let t = time::OffsetDateTime::parse(&s, &time::format_description::well_known::Rfc3339).ok()?;
    Some(t.unix_timestamp()).filter(|t| *t > 0)
}

/// Unix time in seconds from a number of seconds or milliseconds.
pub fn unix_time(n: u64) -> Option<i64> {
    // 10^11 seconds would be the year 5138, 10^11 milliseconds the year 1973.
    let secs = if n > 100_000_000_000 { n / 1000 } else { n };
    i64::try_from(secs).ok().filter(|t| *t > 0)
}

/// Settings file of Prism, PolyMC and MultiMC (`instance.cfg`, `prismlauncher.cfg` …): the
/// entries without a section (or in `[General]`).
///
/// There are two ways to write it. With `ConfigVersion` it is an INI file as Qt writes it;
/// without, it is a plain list with `#` comments.
pub fn parse_cfg(text: &str) -> BTreeMap<String, String> {
    let qt = text.lines().any(|l| l.split_once('=').is_some_and(|(k, _)| k.trim() == "ConfigVersion"));
    let mut out = BTreeMap::new();
    let mut general = true;
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some(section) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            general = section.trim().eq_ignore_ascii_case("general");
            continue;
        }
        let Some((key, value)) = line.split_once('=').filter(|_| general) else { continue };
        let value = if qt { qt_value(value.trim()) } else { plain_value(value.trim()) };
        out.insert(key.trim().to_string(), value);
    }
    out
}

/// Qt INI value: `"in quotes"`, `\"`, `\\`, `\n` and `\x` with the number of a character.
fn qt_value(raw: &str) -> String {
    // Characters are numbered as in UTF-16: one outside the basic range is written as two.
    let mut out: Vec<u16> = Vec::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    let mut quoted = false;
    let mut buf = [0u16; 2];
    while let Some(c) = chars.next() {
        match c {
            '"' => quoted = !quoted,
            // A comment behind a value without quotes.
            ';' if !quoted => break,
            '\\' => match chars.next() {
                Some('n') => out.push(u16::from(b'\n')),
                Some('r') => out.push(u16::from(b'\r')),
                Some('t') => out.push(u16::from(b'\t')),
                Some('x') => {
                    let mut n: u32 = 0;
                    while let Some(d) = chars.peek().and_then(|c| c.to_digit(16)) {
                        n = (n << 4 | d) & 0xffff;
                        chars.next();
                    }
                    out.push(u16::try_from(n).unwrap_or(0xfffd));
                }
                Some(other) => out.extend_from_slice(other.encode_utf16(&mut buf)),
                None => {}
            },
            c => out.extend_from_slice(c.encode_utf16(&mut buf)),
        }
    }
    String::from_utf16_lossy(&out)
}

/// Value of the plain format: ends at a `#` (unless written as `\#`), `\n`, `\t`, `\\`.
/// Quotes only belong to the format if the value holds one of `;` `=` `,`.
fn plain_value(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        match c {
            '#' => break,
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(other) => out.push(other),
                None => {}
            },
            c => out.push(c),
        }
    }
    let out = out.trim();
    let inner = out.strip_prefix('"').and_then(|o| o.strip_suffix('"')).filter(|_| out.contains([';', '=', ',']));
    inner.unwrap_or(out).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn qt_format_with_quotes_and_escapes() {
        let cfg = parse_cfg(
            "[General]\nConfigVersion=1.2\niconKey=default\nname=\"Mein Pack, das \\\"Gro\\xdf\\x65\\\"; Teil=2\"\n\
             emoji=\\xd83d\\xde00 los\nMaxMemAlloc=8192 ; Kommentar\nplain=\u{fc}ber\n\n[UI]\nname=falsch\n",
        );
        assert_eq!(cfg["name"], "Mein Pack, das \"Große\"; Teil=2");
        assert_eq!(cfg["emoji"], "\u{1f600} los");
        assert_eq!(cfg["MaxMemAlloc"], "8192 ");
        assert_eq!(cfg["plain"], "über");
    }

    #[test]
    fn plain_format_of_multimc() {
        let cfg = parse_cfg(
            "InstanceType=OneSix\r\nname=Pack \\#2 # Kommentar\r\nnotes=eins\\nzwei\r\n\
             a=\"x,y\"\r\nb=\"ohne\"\r\nkaputt\r\nIntendedVersion=1.7.10\r\n",
        );
        assert_eq!(cfg["name"], "Pack #2");
        assert_eq!(cfg["notes"], "eins\nzwei");
        assert_eq!((cfg["a"].as_str(), cfg["b"].as_str()), ("x,y", "\"ohne\""));
        assert_eq!(cfg["IntendedVersion"], "1.7.10");
        assert!(!cfg.contains_key("kaputt"));
    }

    #[test]
    fn numbers_and_times_of_any_kind() {
        assert_eq!(number(&json!(42)), Some(42));
        assert_eq!(number(&json!(42.9)), Some(42));
        assert_eq!(number(&json!(" 42 ")), Some(42));
        for none in [json!(-1), json!("x"), json!(null), json!([1])] {
            assert_eq!(number(&none), None, "{none}");
        }
        assert_eq!(iso_time(&json!("2024-01-02T03:04:05.678Z")), Some(1_704_164_645));
        assert_eq!(iso_time(&json!("2024-01-02T03:04:05+01:00")), Some(1_704_161_045));
        for never in ["1970-01-01T00:00:00.000Z", "0001-01-01T00:00:00", "gestern", ""] {
            assert_eq!(iso_time(&json!(never)), None, "{never}");
        }
        assert_eq!(unix_time(1_704_164_645), Some(1_704_164_645));
        assert_eq!(unix_time(1_704_164_645_678), Some(1_704_164_645));
        assert_eq!(unix_time(0), None);
    }

    #[test]
    fn files_with_byte_order_mark_or_broken_characters() {
        let dir = std::env::temp_dir().join(format!("dbl-import-text-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.json");
        std::fs::write(&p, b"\xef\xbb\xbf{\"name\":\"a\"}").unwrap();
        assert_eq!(read_json::<Value>(&p), Some(json!({"name": "a"})));
        std::fs::write(&p, b"{\"name\":\"\xff\"}").unwrap();
        assert_eq!(read_json::<Value>(&p), Some(json!({"name": "\u{fffd}"})));
        assert_eq!(read_json::<Value>(&dir.join("fehlt")), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn huge_files_and_things_that_are_no_file() {
        let dir = std::env::temp_dir().join(format!("dbl-import-huge-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.json");
        let body = |len: u64| format!("{{\"a\":1}}{}", " ".repeat(usize::try_from(len).unwrap() - 7));
        std::fs::write(&p, body(MAX_BYTES)).unwrap();
        assert_eq!(read_json::<Value>(&p), Some(json!({"a": 1})));
        std::fs::write(&p, body(MAX_BYTES + 1)).unwrap();
        assert_eq!(read_json::<Value>(&p), None);
        assert_eq!(read_json_with_mods::<Value>(&p), Some(json!({"a": 1})));
        assert_eq!(read_text(&dir), None);
        #[cfg(unix)]
        {
            let pipe = dir.join("pipe");
            assert!(std::process::Command::new("mkfifo").arg(&pipe).status().unwrap().success());
            assert_eq!(read_text(&pipe), None, "does not wait for it");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
