//! Just enough of Minecraft's NBT format to read names and dates from `level.dat`.

use std::collections::HashMap;
use std::io::Read;

/// A `level.dat` is far smaller; a damaged or hostile one must not fill the memory.
const MAX_BYTES: u64 = 32 * 1024 * 1024;
const MAX_DEPTH: u8 = 64;

#[derive(Debug, Clone, PartialEq)]
pub enum Tag {
    /// Byte, short, int and long.
    Number(i64),
    Text(String),
    Map(HashMap<String, Tag>),
    /// What nobody asks for here: fractions, lists, arrays.
    Other,
}

impl Tag {
    pub fn get(&self, key: &str) -> Option<&Tag> {
        match self {
            Tag::Map(m) => m.get(key),
            _ => None,
        }
    }

    pub fn number(&self) -> Option<i64> {
        match self {
            Tag::Number(n) => Some(*n),
            _ => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Tag::Text(t) => Some(t),
            _ => None,
        }
    }
}

struct Input<'a> {
    left: &'a [u8],
}

impl<'a> Input<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (now, rest) = self.left.split_at_checked(n)?;
        self.left = rest;
        Some(now)
    }

    fn int(&mut self, bytes: usize) -> Option<i64> {
        let raw = self.take(bytes)?;
        let first = i64::from(i8::from_be_bytes([*raw.first()?]));
        Some(raw.iter().skip(1).fold(first, |n, b| (n << 8) | i64::from(*b)))
    }

    fn count(&mut self) -> Option<usize> {
        usize::try_from(self.int(4)?).ok()
    }

    fn string(&mut self) -> Option<String> {
        let len = usize::from(u16::from_be_bytes(self.take(2)?.try_into().ok()?));
        // "Modified UTF-8": the same for everything but emoji and NUL.
        Some(String::from_utf8_lossy(self.take(len)?).into_owned())
    }

    fn tag(&mut self, kind: u8, depth: u8) -> Option<Tag> {
        if depth > MAX_DEPTH {
            return None;
        }
        Some(match kind {
            1 => Tag::Number(self.int(1)?),
            2 => Tag::Number(self.int(2)?),
            3 => Tag::Number(self.int(4)?),
            4 => Tag::Number(self.int(8)?),
            5 => self.take(4).map(|_| Tag::Other)?,
            6 => self.take(8).map(|_| Tag::Other)?,
            7 => self.skip(1)?,
            8 => Tag::Text(self.string()?),
            9 => {
                let kind = *self.take(1)?.first()?;
                // A list of nothing has the kind 0.
                for _ in 0..if kind == 0 { 0 } else { self.count()? } {
                    self.tag(kind, depth + 1)?;
                }
                if kind == 0 {
                    self.take(4)?;
                }
                Tag::Other
            }
            10 => {
                let mut map = HashMap::new();
                loop {
                    let kind = *self.take(1)?.first()?;
                    if kind == 0 {
                        break;
                    }
                    let name = self.string()?;
                    let value = self.tag(kind, depth + 1)?;
                    map.insert(name, value);
                }
                Tag::Map(map)
            }
            11 => self.skip(4)?,
            12 => self.skip(8)?,
            _ => return None,
        })
    }

    fn skip(&mut self, each: usize) -> Option<Tag> {
        let n = self.count()?.checked_mul(each)?;
        self.take(n).map(|_| Tag::Other)
    }
}

/// Reads a file packed with gzip (as Minecraft writes it) or not packed.
pub fn read(raw: &[u8]) -> Option<Tag> {
    let mut bytes = Vec::new();
    if raw.starts_with(&[0x1f, 0x8b]) {
        flate2::read::GzDecoder::new(raw).take(MAX_BYTES).read_to_end(&mut bytes).ok()?;
    } else {
        bytes.extend_from_slice(raw);
    }
    let mut input = Input { left: &bytes };
    let kind = *input.take(1)?.first()?;
    input.string()?;
    input.tag(kind, 0)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// `level.dat` as Minecraft writes it, for the tests here and in `worlds`.
    pub(crate) fn level(name: &str, last_played_ms: i64, extra: &[(&str, i64)]) -> Vec<u8> {
        let text = |out: &mut Vec<u8>, s: &str| {
            out.extend(u16::try_from(s.len()).unwrap().to_be_bytes());
            out.extend(s.as_bytes());
        };
        let mut b = vec![10, 0, 0, 10];
        text(&mut b, "Data");
        // Things in between that nobody reads: a list of maps, numbers, arrays, an empty list.
        b.push(9);
        text(&mut b, "ServerBrands");
        b.extend([10, 0, 0, 0, 2, 0, 0]);
        b.push(9);
        text(&mut b, "leer");
        b.extend([0, 0, 0, 0, 0]);
        b.push(12);
        text(&mut b, "lang");
        b.extend([0, 0, 0, 1, 1, 2, 3, 4, 5, 6, 7, 8]);
        b.push(6);
        text(&mut b, "BorderSize");
        b.extend(1.5f64.to_be_bytes());
        b.push(8);
        text(&mut b, "LevelName");
        text(&mut b, name);
        b.push(4);
        text(&mut b, "LastPlayed");
        b.extend(last_played_ms.to_be_bytes());
        for (key, value) in extra {
            b.push(3);
            text(&mut b, key);
            b.extend(i32::try_from(*value).unwrap().to_be_bytes());
        }
        b.push(10);
        text(&mut b, "Version");
        b.push(8);
        text(&mut b, "Name");
        text(&mut b, "1.21.10");
        b.extend([0, 0, 0]);
        b
    }

    fn gzip(bytes: &[u8]) -> Vec<u8> {
        use std::io::Write;
        let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        e.write_all(bytes).unwrap();
        e.finish().unwrap()
    }

    #[test]
    fn reads_what_minecraft_writes() {
        let raw = level("Größe", -5, &[("GameType", 1)]);
        for bytes in [raw.clone(), gzip(&raw)] {
            let tag = read(&bytes).unwrap();
            let data = tag.get("Data").unwrap();
            assert_eq!(data.get("LevelName").and_then(Tag::text), Some("Größe"));
            assert_eq!(data.get("LastPlayed").and_then(Tag::number), Some(-5));
            assert_eq!(data.get("GameType").and_then(Tag::number), Some(1));
        }
    }

    #[test]
    fn damaged_files_are_no_problem() {
        let raw = level("Welt", 1, &[]);
        for cut in 0..raw.len() {
            let _ = read(&raw[..cut]);
        }
        assert!(read(b"").is_none() && read(b"kein NBT").is_none());
        // A list that claims to be huge, and maps in maps without end.
        assert!(read(&[9, 0, 0, 7, 0x7f, 0xff, 0xff, 0xff]).is_none());
        assert!(read(&[10, 0, 0].iter().copied().cycle().take(3000).collect::<Vec<_>>()).is_none());
        // An empty kind with a count: nothing follows.
        assert!(read(&[9, 0, 0, 0, 0x7f, 0xff, 0xff, 0xff]).is_some());
    }
}
