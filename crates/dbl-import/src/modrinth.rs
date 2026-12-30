//! Modrinth App: the list of instances is an SQLite database (`app.db`), the game files lie in
//! `profiles/<folder>/`.
//!
//! The database also holds the sign-in of the Modrinth App. Only the tables below are read, and
//! no copy of the file is made. The way it is opened does not change a single file there.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};
use serde_json::Value;

use crate::text::{number, unix_time};
use crate::version::{loader, Parsed};
use crate::{folder_missing, plain_name, Found, Launcher, Problem, Scan, Why};

// Broken JSON in a single row would end the whole query, so it is checked first (`10`: as text or
// in SQLite's own form).

/// Since June 2026.
const NEW: &str = "
    SELECT i.path, i.name, c.game_version, c.loader, c.loader_version,
        (SELECT g.group_name FROM instance_groups g WHERE g.instance_id = i.id ORDER BY g.group_name LIMIT 1),
        i.last_played, i.submitted_time_played + i.recent_time_played,
        (SELECT iif(json_valid(o.overrides, 10), json(o.overrides), NULL)
            FROM instance_launch_overrides o WHERE o.instance_id = i.id)
    FROM instances i LEFT JOIN instance_content_sets c ON c.id = coalesce(i.applied_content_set_id,
        (SELECT s.id FROM instance_content_sets s WHERE s.instance_id = i.id ORDER BY s.created LIMIT 1))";

/// Before; brought into the same shape.
const OLD: &str = "
    SELECT path, name, game_version, mod_loader, mod_loader_version,
        iif(json_valid(groups, 10), json_extract(groups, '$[0]'), NULL),
        last_played, submitted_time_played + recent_time_played,
        json_object('memory', json_object('maximum', override_mc_memory_max),
            'game_resolution', json_array(override_mc_game_resolution_x, override_mc_game_resolution_y),
            'force_fullscreen', override_mc_force_fullscreen)
    FROM profiles";

/// `only`: a folder the user picked inside of it (all profiles or a single one).
pub fn scan(root: &Path, only: Option<&Path>, scan: &mut Scan) {
    let problem = |name: &str, why| Problem { launcher: Launcher::Modrinth, name: name.to_string(), why };
    let db = root.join("app.db");
    if !db.is_file() {
        // Before there was a database, every profile had a file. The app takes them over when it
        // is started.
        let old = |e: std::fs::DirEntry| e.path().join("profile.json").is_file();
        if std::fs::read_dir(root.join("profiles")).is_ok_and(|rd| rd.flatten().any(old)) {
            scan.add(Err(problem("", Why::OpenOnce)));
        }
        return;
    }
    // While the app runs, or if it did not close the database when it ended, the latest changes
    // are in a second file (`-wal`). SQLite needs a third one (`-shm`) to read them.
    let newest = std::fs::metadata(root.join("app.db-wal")).is_ok_and(|m| m.len() > 0);
    let complete = match newest {
        false => read(&db, ALONE).ok(),
        true if root.join("app.db-shm").is_file() => read(&db, WITH_NEWEST).ok(),
        true => None,
    };
    let all = complete.is_some();
    let Some((base, rows)) = complete.or_else(|| read(&db, ALONE).ok()) else {
        return scan.add(Err(problem("app.db", Why::Unreadable)));
    };
    if !all {
        scan.add(Err(problem("", Why::OpenOnce)));
    }
    let base = base.unwrap_or_else(|| root.to_path_buf());
    if !base.is_dir() {
        // Moved to a drive that is not connected.
        return scan.add(Err(folder_missing(Launcher::Modrinth, &base)));
    }
    let only = only.map(|o| std::fs::canonicalize(o).unwrap_or_else(|_| o.to_path_buf()));
    for row in rows {
        let Some(folder) = plain_name(&row.folder) else { continue };
        let dir = base.join("profiles").join(folder);
        if only.as_ref().is_none_or(|o| std::fs::canonicalize(&dir).is_ok_and(|d| d.starts_with(o))) {
            scan.add(row.into_found(&dir));
        }
    }
}

struct Row {
    folder: String,
    name: Option<String>,
    minecraft: Option<String>,
    loader: Option<String>,
    loader_version: Option<String>,
    group: Option<String>,
    last_played: Option<u64>,
    played_secs: Option<u64>,
    settings: Value,
}

impl Row {
    fn into_found(self, dir: &Path) -> crate::Read {
        let parsed = self.minecraft.filter(|m| !m.trim().is_empty()).map(|minecraft| {
            let minecraft = minecraft.trim().to_string();
            Parsed::new(
                &minecraft,
                loader(&self.loader.unwrap_or_default(), self.loader_version.as_deref(), &minecraft),
            )
        });
        let mut f = Found::new(Launcher::Modrinth, dir, self.name, parsed, dir.to_path_buf())?;
        f.set_group(self.group.as_deref());
        f.playtime_secs = self.played_secs.unwrap_or(0);
        f.last_played_at = self.last_played.and_then(unix_time);
        let s = &self.settings;
        f.set_memory(None, number(&s["memory"]["maximum"]));
        let fullscreen =
            matches!(&s["force_fullscreen"], Value::Bool(true)) || number(&s["force_fullscreen"]) == Some(1);
        f.set_window(number(&s["game_resolution"][0]), number(&s["game_resolution"][1]), fullscreen);
        f.launcher_file = |name| matches!(name, "profile.json" | "natives");
        Ok(f)
    }
}

/// Only `app.db`: SQLite neither locks it nor looks at or creates other files.
const ALONE: &str = "immutable=1";
/// Together with `-wal` and `-shm`, but the latter is not written either.
const WITH_NEWEST: &str = "readonly_shm=1";

/// The data folder, if it was moved, and all instances.
fn read(db: &Path, how: &str) -> rusqlite::Result<(Option<PathBuf>, Vec<Row>)> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(format!("{}?{how}", uri(db)), flags)?;
    let has = |table: &str| {
        conn.query_row("SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1", [table], |r| {
            r.get::<_, i64>(0)
        })
        .map(|n| n > 0)
    };
    let moved = if has("settings")? {
        conn.query_row("SELECT custom_dir FROM settings LIMIT 1", [], |r| r.get::<_, Option<String>>(0)).ok().flatten()
    } else {
        None
    };
    let mut rows = Vec::new();
    // An app that was just installed has neither.
    let query = if has("instances")? { Some(NEW) } else { has("profiles")?.then_some(OLD) };
    if let Some(query) = query {
        let mut stmt = conn.prepare(query)?;
        let mut found = stmt.query([])?;
        while let Some(r) = found.next()? {
            let text = |i: usize| r.get::<_, Option<String>>(i).ok().flatten();
            let count = |i: usize| r.get::<_, Option<i64>>(i).ok().flatten().and_then(|n| u64::try_from(n).ok());
            let Some(folder) = text(0) else { continue };
            rows.push(Row {
                folder,
                name: text(1),
                minecraft: text(2),
                loader: text(3),
                loader_version: text(4),
                group: text(5),
                last_played: count(6),
                played_secs: count(7),
                settings: text(8).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(),
            });
        }
    }
    Ok((moved.filter(|d| !d.trim().is_empty()).map(PathBuf::from), rows))
}

fn uri(db: &Path) -> String {
    #[cfg(unix)]
    let path = std::os::unix::ffi::OsStrExt::as_bytes(db.as_os_str()).to_vec();
    #[cfg(not(unix))]
    let path = db.to_string_lossy().replace('\\', "/").into_bytes();
    let mut out = String::from("file://");
    // `C:/Users/…` → `/C:/Users/…`
    if !path.starts_with(b"/") {
        out.push('/');
    }
    for b in path {
        if b.is_ascii_alphanumeric() || b"/:._-".contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
