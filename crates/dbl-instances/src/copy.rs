//! Copies whole game folders. The original is only read. Links inside are not followed, and
//! whatever cannot be read is an error: a copy that silently lacks a world would be worse.

use std::fs::Metadata;
use std::io::ErrorKind;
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

/// Called after every file with its size; `false` stops the copy.
pub type Step<'a> = &'a mut dyn FnMut(u64) -> bool;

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
    walk(from, skip, &mut |rel, item| out.count(rel, &item, step))?;
    Ok(out)
}

pub(crate) fn copy(from: &Path, to: &Path, skip: &dyn Fn(&Path) -> bool, step: Step) -> InstanceResult<Copied> {
    std::fs::create_dir_all(to).map_err(|e| at(to, &e))?;
    let mut out = Copied::default();
    walk(from, skip, &mut |rel, item| {
        match &item {
            Item::Folder => std::fs::create_dir(to.join(rel)).map_err(|e| at(rel, &e))?,
            Item::File(meta) => copy_file(&from.join(rel), &to.join(rel), meta).map_err(|e| at(rel, &e))?,
            Item::Link => {}
        }
        out.count(rel, &item, step)
    })?;
    Ok(out)
}

impl Copied {
    /// Space it takes on the disk: every file fills whole blocks, usually of 4 KB.
    pub fn on_disk(&self) -> u64 {
        self.bytes.saturating_add(self.files.saturating_mul(4096))
    }

    fn count(&mut self, rel: &Path, item: &Item, step: Step) -> InstanceResult<()> {
        let bytes = match item {
            Item::File(meta) => meta.len(),
            Item::Link => {
                self.links.push(rel.to_path_buf());
                return Ok(());
            }
            Item::Folder => return Ok(()),
        };
        self.files += 1;
        self.bytes += bytes;
        if step(bytes) {
            Ok(())
        } else {
            Err(InstanceError::Cancelled)
        }
    }
}

fn copy_file(from: &Path, to: &Path, meta: &Metadata) -> std::io::Result<()> {
    std::fs::copy(from, to)?;
    // Screenshots and logs are sorted by date. Windows keeps it by itself; a file system
    // without dates is no reason to stop.
    if cfg!(unix) {
        if let Ok(time) = meta.modified() {
            let _ = std::fs::File::open(to).and_then(|f| f.set_modified(time));
        }
    }
    Ok(())
}

/// The error with the file it happened at.
fn at(path: &Path, e: &std::io::Error) -> InstanceError {
    // Windows: a program has the file open (32), or a part of it (33, a world that is running).
    if cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33)) {
        return InstanceError::InUse(path.to_path_buf());
    }
    match e.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => InstanceError::NoSpace,
        _ => InstanceError::Copy { path: path.to_path_buf(), cause: e.to_string() },
    }
}
