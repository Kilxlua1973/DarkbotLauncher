//! The own picture of an instance: one image file next to its `instance.json`.

use std::path::{Path, PathBuf};

use dbl_core::instance::Instance;
use uuid::Uuid;

use crate::{io, InstanceError, InstanceResult, InstanceStore};

/// Pictures are small (the window scales them down before they come here).
pub const MAX_PICTURE_BYTES: u64 = 2 * 1024 * 1024;
const PREFIX: &str = "icon-";

/// Which kind of picture this really is, from its first bytes; the name of a file says nothing.
/// Returned as the file ending.
pub fn picture_kind(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, ..] => Some("png"),
        [0xff, 0xd8, 0xff, ..] => Some("jpg"),
        [b'G', b'I', b'F', b'8', b'7' | b'9', b'a', ..] => Some("gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("webp"),
        _ => None,
    }
}

/// A picture file of an instance (not one of the built-in pictures).
pub(crate) fn own(inst: &Instance) -> Option<&str> {
    inst.icon.as_deref().filter(|i| !i.starts_with("builtin:"))
}

/// Writes the picture into the folder of an instance and names it there.
pub(crate) fn store_in(dir: &Path, inst: &mut Instance, bytes: &[u8], now: i64) -> InstanceResult<()> {
    let kind =
        picture_kind(bytes).filter(|_| bytes.len() as u64 <= MAX_PICTURE_BYTES).ok_or(InstanceError::BadPicture)?;
    // A new name every time: a window never shows the picture before from its memory.
    let name = format!("{PREFIX}{now}.{kind}");
    std::fs::write(dir.join(&name), bytes).map_err(|e| io(&e))?;
    inst.icon = Some(name);
    Ok(())
}

impl InstanceStore {
    /// Gives the instance a picture of its own (PNG, JPEG, WebP or GIF, at most 2 MB).
    pub fn set_picture(&self, id: &Uuid, bytes: &[u8], now: i64) -> InstanceResult<Instance> {
        let _guard = self.locked();
        let old = self.load(id)?;
        let mut inst = old.clone();
        store_in(&self.dir(id), &mut inst, bytes, now)?;
        self.save(&inst)?;
        self.drop_picture(&old, &inst);
        Ok(inst)
    }

    /// The file of the own picture, if there is one.
    pub fn picture(&self, inst: &Instance) -> Option<PathBuf> {
        own(inst).map(|name| self.dir(&inst.id).join(name)).filter(|p| p.is_file())
    }

    /// Removes the picture the instance had before, once another one is saved. Only files that
    /// were written here.
    pub(crate) fn drop_picture(&self, old: &Instance, new: &Instance) {
        if let Some(name) = own(old).filter(|n| n.starts_with(PREFIX) && new.icon.as_deref() != Some(*n)) {
            let _ = std::fs::remove_file(self.dir(&old.id).join(name));
        }
    }
}
