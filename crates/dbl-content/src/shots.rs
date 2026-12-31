//! Screenshots of a profile (`screenshots/`), with small versions for the overview.

use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;
use sha1::{Digest, Sha1};

use crate::{changed, names, ContentError, ContentResult};

/// Longest side of a small version.
const SMALL: u32 = 480;
/// 8K with alpha channel fits.
const MAX_BYTES: usize = 160 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shot {
    pub file: String,
    pub taken: i64,
    pub bytes: u64,
}

/// All screenshots, newest first.
pub fn list(game_dir: &Path) -> Vec<Shot> {
    let Ok(rd) = std::fs::read_dir(game_dir.join("screenshots")) else { return Vec::new() };
    let mut found: Vec<Shot> = rd
        .flatten()
        .filter_map(|e| {
            let file = e.file_name().into_string().ok()?;
            let meta = e.metadata().ok().filter(std::fs::Metadata::is_file)?;
            file.to_ascii_lowercase().ends_with(".png").then(|| Shot { file, taken: changed(&meta), bytes: meta.len() })
        })
        .collect();
    found.sort_by(|a, b| b.taken.cmp(&a.taken).then_with(|| b.file.cmp(&a.file)));
    found
}

/// The file of a screenshot, if it is one.
pub fn file(game_dir: &Path, name: &str) -> ContentResult<PathBuf> {
    let dir = game_dir.join("screenshots");
    let path = dir.join(name);
    let ok = names::is_plain(name)
        && name.to_ascii_lowercase().ends_with(".png")
        && path.is_file()
        && names::stays_in(&dir, &path);
    ok.then_some(path).ok_or(ContentError::NotFound)
}

/// The small version as PNG, from `cache` if it was made before.
pub fn small(path: &Path, cache: &Path) -> ContentResult<Vec<u8>> {
    let meta = std::fs::metadata(path)?;
    let mut hash = Sha1::new();
    hash.update(path.to_string_lossy().as_bytes());
    hash.update(format!("|{}|{}", meta.len(), changed(&meta)));
    let saved = cache.join(format!("{}.png", dbl_download::hash::to_hex(&hash.finalize())));
    if let Ok(bytes) = std::fs::read(&saved) {
        return Ok(bytes);
    }
    let bytes = shrink(BufReader::new(File::open(path)?))?;
    // Without a cache it only takes longer the next time.
    if std::fs::create_dir_all(cache).is_ok() {
        let tmp = saved.with_extension("tmp");
        let written =
            File::create(&tmp).and_then(|mut f| f.write_all(&bytes)).and_then(|()| std::fs::rename(&tmp, &saved));
        if written.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }
    Ok(bytes)
}

/// Scales a PNG down; every new pixel is the average of the ones it stands for.
fn shrink(input: impl std::io::BufRead + std::io::Seek) -> ContentResult<Vec<u8>> {
    let bad = |e: &dyn std::fmt::Display| ContentError::BadFile(e.to_string());
    let mut decoder = png::Decoder::new_with_limits(input, png::Limits { bytes: MAX_BYTES });
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|e| bad(&e))?;
    let size = reader.output_buffer_size().filter(|s| *s <= MAX_BYTES).ok_or_else(|| bad(&"zu groß"))?;
    let mut pixels = vec![0; size];
    let info = reader.next_frame(&mut pixels).map_err(|e| bad(&e))?;
    let (width, height, channels) = (info.width as usize, info.height as usize, info.color_type.samples());
    let factor = info.width.max(info.height).div_ceil(SMALL).max(1) as usize;
    let (w, h) = (width.div_ceil(factor), height.div_ceil(factor));
    let mut out = Vec::with_capacity(w * h * 3);
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0usize; 3];
            let mut n = 0;
            for row in (y * factor)..((y + 1) * factor).min(height) {
                for column in (x * factor)..((x + 1) * factor).min(width) {
                    let at = row * info.line_size + column * channels;
                    let Some(p) = pixels.get(at..at + channels) else { continue };
                    // Gray: the same value three times. The alpha channel of a screenshot says nothing.
                    for (i, s) in sum.iter_mut().enumerate() {
                        *s += usize::from(p[if channels < 3 { 0 } else { i }]);
                    }
                    n += 1;
                }
            }
            out.extend(sum.map(|s| u8::try_from(s / n.max(1)).unwrap_or(u8::MAX)));
        }
    }
    let mut result = Vec::new();
    let side = |v: usize| u32::try_from(v).map_err(|e| bad(&e));
    let mut encoder = png::Encoder::new(BufWriter::new(&mut result), side(w)?, side(h)?);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().and_then(|mut w| w.write_image_data(&out)).map_err(|e| bad(&e))?;
    Ok(result)
}

/// A picture file for the window: only what its first bytes say is a picture, at most this large.
pub fn read_picture(path: &Path, max: u64) -> ContentResult<(Vec<u8>, &'static str)> {
    let mut bytes = Vec::new();
    File::open(path)?.take(max + 1).read_to_end(&mut bytes)?;
    let kind =
        mime(&bytes).filter(|_| bytes.len() as u64 <= max).ok_or_else(|| ContentError::BadFile("Bild".into()))?;
    Ok((bytes, kind))
}

/// What a file really is, from its first bytes. SVG is not in the list: it could contain scripts.
pub fn mime(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, ..] => Some("image/png"),
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', b'8', b'7' | b'9', b'a', ..] => Some("image/gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32, color: png::ColorType, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut e = png::Encoder::new(&mut out, width, height);
        e.set_color(color);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(data).unwrap();
        out
    }

    fn open(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
        let mut r = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().unwrap();
        let mut buf = vec![0; r.output_buffer_size().unwrap()];
        let i = r.next_frame(&mut buf).unwrap();
        (i.width, i.height, buf)
    }

    #[test]
    fn small_versions() {
        // 960 × 4: two pixels become one, the average of four.
        let data: Vec<u8> =
            (0..4).flat_map(|_| (0..960).flat_map(|x| if x % 2 == 0 { [200, 0, 10] } else { [100, 50, 10] })).collect();
        let (w, h, pixels) = open(&shrink(std::io::Cursor::new(png(960, 4, png::ColorType::Rgb, &data))).unwrap());
        assert_eq!((w, h), (480, 2));
        assert_eq!(pixels[..6], [150, 25, 10, 150, 25, 10]);
        // Smaller ones keep their size; gray and with alpha channel works too.
        let gray = png(2, 1, png::ColorType::GrayscaleAlpha, &[7, 255, 9, 0]);
        assert_eq!(open(&shrink(std::io::Cursor::new(gray)).unwrap()), (2, 1, vec![7, 7, 7, 9, 9, 9]));
        assert!(shrink(std::io::Cursor::new(b"kein Bild".to_vec())).is_err());
    }

    #[test]
    fn list_and_cache() {
        let game = std::env::temp_dir().join(format!("dbl-shots-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&game);
        std::fs::create_dir_all(game.join("screenshots")).unwrap();
        std::fs::write(game.join("screenshots/a.png"), png(1, 1, png::ColorType::Rgb, &[1, 2, 3])).unwrap();
        std::fs::write(game.join("screenshots/notiz.txt"), "x").unwrap();
        std::fs::write(game.join("geheim.png"), "x").unwrap();
        assert_eq!(list(&game).iter().map(|s| s.file.as_str()).collect::<Vec<_>>(), ["a.png"]);
        for bad in ["notiz.txt", "../geheim.png", "b.png", ""] {
            assert!(file(&game, bad).is_err(), "{bad}");
        }
        let path = file(&game, "a.png").unwrap();
        let first = small(&path, &game.join("cache")).unwrap();
        assert_eq!(open(&first), (1, 1, vec![1, 2, 3]));
        assert_eq!(small(&path, &game.join("cache")).unwrap(), first);
        assert_eq!(std::fs::read_dir(game.join("cache")).unwrap().count(), 1);
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(game.join("geheim.png"), game.join("screenshots/link.png")).unwrap();
            assert!(file(&game, "link.png").is_err(), "a link leads out of the folder");
        }
        std::fs::remove_dir_all(&game).unwrap();
    }

    #[test]
    fn only_real_pictures() {
        assert_eq!(mime(b"\x89PNG\r\n\x1a\n123"), Some("image/png"));
        assert_eq!(mime(b"RIFF1234WEBPVP8 "), Some("image/webp"));
        for bad in [b"<svg xmlns=".as_slice(), b"<html>", b"", b"RIFF1234WAVE"] {
            assert_eq!(mime(bad), None);
        }
    }
}
