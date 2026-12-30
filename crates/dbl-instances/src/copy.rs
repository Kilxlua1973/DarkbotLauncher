//! Copies whole game folders. The original is only read. Links inside are not followed, and
//! whatever cannot be read is an error: a copy that silently lacks a world would be worse.

use std::fs::{File, Metadata};
use std::io::{BufWriter, ErrorKind, Read};
use std::path::{Path, PathBuf};

use crate::{InstanceError, InstanceResult};

/// What was copied, or would be.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Copied {
    pub files: u64,
    pub bytes: u64,
    /// Links that were left out. They may lead anywhere, e.g. to worlds that several instances
    /// share; the user should know that they are missing.
    pub links: Vec<PathBuf>,
}

/// Called after every file (large ones: after every piece) with the bytes; `false` stops it.
pub type Step<'a> = &'a mut dyn FnMut(u64) -> bool;

/// A larger file is copied in pieces of this size, so that the progress goes on and "cancel" does
/// not have to wait for a file of several GB.
pub(crate) const PIECE: u64 = 16 * 1024 * 1024;

pub(crate) enum Item {
    Folder,
    File(Metadata),
    Link,
}

/// Goes through everything below `from`, a folder always before what is in it. `skip` and
/// `visit` get the path relative to `from`.
pub(crate) fn walk(
    from: &Path,
    skip: &dyn Fn(&Path) -> bool,
    visit: &mut dyn FnMut(&Path, Item) -> InstanceResult<()>,
) -> InstanceResult<()> {
    if !from.is_dir() {
        return Err(InstanceError::SourceMissing);
    }
    let mut stack = vec![PathBuf::new()];
    while let Some(folder) = stack.pop() {
        for entry in std::fs::read_dir(from.join(&folder)).map_err(|e| at(&folder, &e))? {
            let entry = entry.map_err(|e| at(&folder, &e))?;
            let rel = folder.join(entry.file_name());
            if skip(&rel) {
                continue;
            }
            let kind = entry.file_type().map_err(|e| at(&rel, &e))?;
            if kind.is_symlink() {
                visit(&rel, Item::Link)?;
            } else if kind.is_dir() {
                visit(&rel, Item::Folder)?;
                stack.push(rel);
            } else if kind.is_file() {
                let meta = entry.metadata().map_err(|e| at(&rel, &e))?;
                visit(&rel, Item::File(meta))?;
            }
        }
    }
    Ok(())
}

pub(crate) fn measure(from: &Path, skip: &dyn Fn(&Path) -> bool, step: Step) -> InstanceResult<Copied> {
    let mut out = Copied::default();
    walk(from, skip, &mut |rel, item| {
        out.count(rel, &item);
        match item {
            Item::File(meta) if !step(meta.len()) => Err(InstanceError::Cancelled),
            _ => Ok(()),
        }
    })?;
    Ok(out)
}

pub(crate) fn copy(from: &Path, to: &Path, skip: &dyn Fn(&Path) -> bool, step: Step) -> InstanceResult<Copied> {
    std::fs::create_dir_all(to).map_err(|e| at(to, &e))?;
    let mut out = Copied::default();
    walk(from, skip, &mut |rel, item| {
        match &item {
            Item::Folder => std::fs::create_dir(to.join(rel)).map_err(|e| at(rel, &e))?,
            Item::File(meta) => {
                if !copy_file(&from.join(rel), &to.join(rel), meta, step).map_err(|e| at(rel, &e))? {
                    return Err(InstanceError::Cancelled);
                }
            }
            Item::Link => {}
        }
        out.count(rel, &item);
        Ok(())
    })?;
    Ok(out)
}

impl Copied {
    /// Space it takes on the disk: every file fills whole blocks, usually of 4 KB.
    pub fn on_disk(&self) -> u64 {
        self.bytes.saturating_add(self.files.saturating_mul(4096))
    }

    fn count(&mut self, rel: &Path, item: &Item) {
        match item {
            Item::File(meta) => {
                self.files += 1;
                self.bytes += meta.len();
            }
            Item::Link => self.links.push(rel.to_path_buf()),
            Item::Folder => {}
        }
    }
}

/// `false`: stopped by `step`.
fn copy_file(from: &Path, to: &Path, meta: &Metadata, step: Step) -> std::io::Result<bool> {
    // macOS does not really copy on its usual file system (both share the data), so even large
    // files take no time.
    if meta.len() <= PIECE || cfg!(target_os = "macos") {
        std::fs::copy(from, to)?;
        // Windows keeps the date by itself.
        if cfg!(unix) {
            let _ = File::open(to).map(|f| keep_date(&f, meta));
        }
        return Ok(step(meta.len()));
    }
    let mut input = File::open(from)?;
    let mut output = BufWriter::with_capacity(1024 * 1024, File::create(to)?);
    loop {
        match std::io::copy(&mut input.by_ref().take(PIECE), &mut output)? {
            0 => break,
            n if step(n) => {}
            _ => return Ok(false),
        }
    }
    let output = output.into_inner().map_err(std::io::IntoInnerError::into_error)?;
    keep_date(&output, meta);
    let _ = output.set_permissions(meta.permissions());
    Ok(true)
}

/// Screenshots and logs are sorted by date. A file system without dates is no reason to stop.
fn keep_date(copy: &File, meta: &Metadata) {
    if let Ok(time) = meta.modified() {
        let _ = copy.set_modified(time);
    }
}

pub(crate) fn is_full(e: &std::io::Error) -> bool {
    matches!(e.kind(), ErrorKind::StorageFull | ErrorKind::QuotaExceeded)
}

/// The error with the file it happened at.
pub(crate) fn at(path: &Path, e: &std::io::Error) -> InstanceError {
    // Windows: a program has the file open (32), or a part of it (33, a world that is running).
    if cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33)) {
        return InstanceError::InUse(path.to_path_buf());
    }
    if is_full(e) {
        return InstanceError::NoSpace;
    }
    InstanceError::Copy { path: path.to_path_buf(), cause: e.to_string() }
}
