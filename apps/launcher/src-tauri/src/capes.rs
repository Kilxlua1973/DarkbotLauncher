//! Tauri commands for the player's own capes. They are only on this computer: `capes/<id>.png` and
//! what is known about them in `capes/capes.json`. Minecraft itself never hears of them: the DarkBot
//! menu in the game paints the one that is on, for this player alone (`companion-mod/`). Capes that
//! belong to an account are in `skins.rs`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use dbl_auth::wardrobe::png_size;
use dbl_core::paths::DataDirs;
use dbl_launch::link::LinkCape;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};
use tokio::sync::watch;
use uuid::Uuid;

use crate::content::blocking;
use crate::downloads::CommandError;
use crate::game::{err, now};

/// A game changed something: the window gets the whole collection with it.
const CHANGED_EVENT: &str = "capes-changed";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cape {
    id: Uuid,
    name: String,
    added_at: i64,
    /// Wings are drawn in it too; without, the game keeps its own ones.
    #[serde(default)]
    wings: bool,
}

/// What is in `capes.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Collection {
    /// The newest first.
    capes: Vec<Cape>,
    /// The one that is on.
    worn: Option<Uuid>,
    /// Ids, also of capes that belong to an account.
    favourites: BTreeSet<String>,
}

/// Our own ones: with these the collection starts (see `branding/scripts/cape.mjs`).
const OWN: [(&str, &[u8]); 4] = [
    ("DarkBot", include_bytes!("../../src/assets/capes/darkbot.png")),
    ("Asche", include_bytes!("../../src/assets/capes/asche.png")),
    ("Glut", include_bytes!("../../src/assets/capes/glut.png")),
    ("Knochen", include_bytes!("../../src/assets/capes/knochen.png")),
];

/// Ids of capes at Minecraft are as long as one of ours.
const MAX_ID: usize = 64;
const MAX_FAVOURITES: usize = 1000;

fn io(e: impl std::fmt::Display) -> CommandError {
    err("CONTENT_IO", e.to_string())
}

fn gone() -> CommandError {
    err("CONTENT_NOT_FOUND", "Dieses Cape gibt es nicht mehr.")
}

/// Laid out like Minecraft's own capes: 64 × 32 pixels or a multiple of it.
fn is_cape(png: &[u8]) -> bool {
    matches!(png_size(png), Some((w, h)) if (64..=2048).contains(&w) && w % 64 == 0 && h * 2 == w)
        && png.len() <= 8 * 1024 * 1024
}

fn plain_name(name: &str) -> String {
    let name: String = name.chars().filter(|c| !c.is_control()).take(40).collect();
    Some(name.trim().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| "Cape".into())
}

/// The collection, shared by the window and all running games.
#[derive(Clone)]
pub struct Capes(Arc<Inner>);

struct Inner {
    dir: PathBuf,
    trash: PathBuf,
    /// One change at a time.
    list: Mutex<()>,
    /// What the games are told.
    on: watch::Sender<Option<LinkCape>>,
}

impl Capes {
    pub fn new(dirs: &DataDirs) -> Self {
        let inner = Inner {
            dir: dirs.root.join("capes"),
            trash: dirs.backups().join("removed").join("capes"),
            list: Mutex::new(()),
            on: watch::Sender::new(None),
        };
        let capes = Self(Arc::new(inner));
        capes.0.on.send_replace(capes.on(&capes.load()));
        capes
    }

    /// The cape that is on, and every change of it.
    pub fn worn(&self) -> watch::Receiver<Option<LinkCape>> {
        self.0.on.subscribe()
    }

    fn locked(&self) -> MutexGuard<'_, ()> {
        self.0.list.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn png(&self, id: Uuid) -> PathBuf {
        self.0.dir.join(format!("{id}.png"))
    }

    /// The file of a cape in the collection. `id` comes from the window.
    pub fn file(&self, id: &str) -> Option<PathBuf> {
        Some(self.png(Uuid::parse_str(id).ok()?)).filter(|p| p.is_file())
    }

    fn for_game(&self, cape: &Cape) -> LinkCape {
        let file = self.png(cape.id).to_string_lossy().into_owned();
        LinkCape { id: cape.id.to_string(), name: cape.name.clone(), file }
    }

    fn on(&self, all: &Collection) -> Option<LinkCape> {
        all.capes.iter().find(|c| Some(c.id) == all.worn).map(|c| self.for_game(c))
    }

    fn load(&self) -> Collection {
        let read = std::fs::read(self.0.dir.join("capes.json")).ok();
        let mut all: Collection = read.and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        // Somebody took the file away.
        all.capes.retain(|c| self.png(c.id).is_file());
        all.worn = all.worn.filter(|id| all.capes.iter().any(|c| c.id == *id));
        all
    }

    fn save(&self, all: &Collection) -> Result<(), CommandError> {
        let tmp = self.0.dir.join("capes.json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(all).map_err(io)?).map_err(io)?;
        std::fs::rename(&tmp, self.0.dir.join("capes.json")).map_err(io)?;
        let on = self.on(all);
        self.0.on.send_if_modified(|before| std::mem::replace(before, on.clone()) != on);
        Ok(())
    }

    /// One change of the collection, on the very first look with our own capes in it.
    fn change(&self, f: impl FnOnce(&mut Collection) -> Result<(), CommandError>) -> Result<Collection, CommandError> {
        let _guard = self.locked();
        let fresh = !self.0.dir.join("capes.json").exists();
        let before = self.load();
        let mut all = before.clone();
        if fresh {
            std::fs::create_dir_all(&self.0.dir).map_err(io)?;
            for (name, png) in OWN.iter().rev() {
                self.insert(&mut all, name, png, true)?;
            }
        }
        f(&mut all)?;
        if fresh || all != before {
            self.save(&all)?;
        }
        Ok(all)
    }

    fn insert(&self, all: &mut Collection, name: &str, png: &[u8], wings: bool) -> Result<(), CommandError> {
        let cape = Cape { id: Uuid::new_v4(), name: plain_name(name), added_at: now(), wings };
        std::fs::write(self.png(cape.id), png).map_err(io)?;
        all.capes.insert(0, cape);
        Ok(())
    }

    fn all(&self) -> Result<Collection, CommandError> {
        self.change(|_| Ok(()))
    }

    fn add(&self, name: &str, png: &[u8], wings: bool) -> Result<Collection, CommandError> {
        if !is_cape(png) {
            return Err(err(
                "CAPE_INVALID",
                "Ein Cape ist ein PNG-Bild mit 64 × 32 Punkten oder einem Vielfachen davon.",
            ));
        }
        self.change(|all| self.insert(all, name, png, wings))
    }

    /// Puts one of them on. `None`: none of them.
    pub fn wear(&self, id: Option<Uuid>) -> Result<Collection, CommandError> {
        self.change(|all| {
            if id.is_some_and(|id| !all.capes.iter().any(|c| c.id == id)) {
                return Err(gone());
            }
            all.worn = id;
            Ok(())
        })
    }

    fn rename(&self, id: Uuid, name: &str) -> Result<Collection, CommandError> {
        self.change(|all| {
            all.capes.iter_mut().find(|c| c.id == id).ok_or_else(gone)?.name = plain_name(name);
            Ok(())
        })
    }

    fn favourite(&self, id: &str, on: bool) -> Result<Collection, CommandError> {
        self.change(|all| {
            if !on {
                all.favourites.remove(id);
            } else if !id.is_empty() && id.len() <= MAX_ID && all.favourites.len() < MAX_FAVOURITES {
                all.favourites.insert(id.to_string());
            }
            Ok(())
        })
    }

    /// Into the trash; [`Capes::restore`] brings it back.
    fn delete(&self, id: Uuid) -> Result<Collection, CommandError> {
        self.change(|all| {
            std::fs::create_dir_all(&self.0.trash).map_err(io)?;
            std::fs::rename(self.png(id), self.0.trash.join(format!("{id}.png"))).map_err(io)?;
            all.capes.retain(|c| c.id != id);
            all.worn = all.worn.filter(|w| *w != id);
            all.favourites.remove(&id.to_string());
            Ok(())
        })
    }

    fn restore(&self, cape: Cape, worn: bool, favourite: bool) -> Result<Collection, CommandError> {
        self.change(|all| {
            let id = cape.id;
            std::fs::rename(self.0.trash.join(format!("{id}.png")), self.png(id)).map_err(io)?;
            all.capes.push(Cape { name: plain_name(&cape.name), ..cape });
            all.capes.sort_by_key(|c| std::cmp::Reverse(c.added_at));
            if worn {
                all.worn = Some(id);
            }
            if favourite {
                all.favourites.insert(id.to_string());
            }
            Ok(())
        })
    }

    /// All of them, as a game gets them.
    pub fn for_games(&self) -> Result<Vec<LinkCape>, CommandError> {
        Ok(self.all()?.capes.iter().map(|c| self.for_game(c)).collect())
    }
}

/// The window shows what a game changed.
pub fn tell(app: &AppHandle, all: &Collection) {
    let _ = app.emit(CHANGED_EVENT, all);
}

#[tauri::command]
pub async fn capes_list(capes: State<'_, Capes>) -> Result<Collection, CommandError> {
    let capes = capes.inner().clone();
    blocking(move || capes.all()).await
}

/// Adds a cape the window has drawn (PNG as base64).
#[tauri::command]
pub async fn cape_add(
    capes: State<'_, Capes>,
    name: String,
    data: String,
    wings: bool,
) -> Result<Collection, CommandError> {
    let capes = capes.inner().clone();
    blocking(move || capes.add(&name, &decoded(&data), wings)).await
}

/// What is no base64 is no picture either.
fn decoded(data: &str) -> Vec<u8> {
    STANDARD.decode(data).unwrap_or_default()
}

#[tauri::command]
pub async fn own_cape_wear(capes: State<'_, Capes>, id: Option<Uuid>) -> Result<Collection, CommandError> {
    let capes = capes.inner().clone();
    blocking(move || capes.wear(id)).await
}

#[tauri::command]
pub async fn cape_rename(capes: State<'_, Capes>, id: Uuid, name: String) -> Result<Collection, CommandError> {
    let capes = capes.inner().clone();
    blocking(move || capes.rename(id, &name)).await
}

#[tauri::command]
pub async fn cape_favourite(capes: State<'_, Capes>, id: String, on: bool) -> Result<Collection, CommandError> {
    let capes = capes.inner().clone();
    blocking(move || capes.favourite(&id, on)).await
}

#[tauri::command]
pub async fn cape_delete(capes: State<'_, Capes>, id: Uuid) -> Result<Collection, CommandError> {
    let capes = capes.inner().clone();
    blocking(move || capes.delete(id)).await
}

#[tauri::command]
pub async fn cape_restore(
    capes: State<'_, Capes>,
    cape: Cape,
    worn: bool,
    favourite: bool,
) -> Result<Collection, CommandError> {
    let capes = capes.inner().clone();
    blocking(move || capes.restore(cape, worn, favourite)).await
}

/// Writes the template the window has drawn to where the player wants it.
#[tauri::command]
pub async fn cape_template_save(path: String, data: String) -> Result<(), CommandError> {
    blocking(move || {
        let png = decoded(&data);
        if !is_cape(&png) {
            return Err(err("CAPE_INVALID", "keine Vorlage"));
        }
        std::fs::write(Path::new(&path), png).map_err(io)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(name: &str) -> (PathBuf, Capes) {
        let home = std::env::temp_dir().join(format!("dbl-app-capes-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let capes = Capes::new(&DataDirs::in_home(&home));
        (home, capes)
    }

    fn names(all: &Collection) -> Vec<&str> {
        all.capes.iter().map(|c| c.name.as_str()).collect()
    }

    #[test]
    fn it_starts_with_our_own_ones() {
        let (home, capes) = place("own");
        assert!(!home.exists(), "nothing is written before somebody looks");
        assert_eq!(names(&capes.all().unwrap()), ["DarkBot", "Asche", "Glut", "Knochen"]);
        assert!(OWN.iter().all(|(_, png)| is_cape(png)));
        // Only once: whoever deletes them does not want them back.
        for cape in capes.all().unwrap().capes {
            capes.delete(cape.id).unwrap();
        }
        assert!(capes.all().unwrap().capes.is_empty());
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn only_pictures_laid_out_like_a_cape() {
        let png = |w: u32, h: u32| {
            let mut png = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13];
            png.extend_from_slice(b"IHDR");
            png.extend_from_slice(&w.to_be_bytes());
            png.extend_from_slice(&h.to_be_bytes());
            png
        };
        for (w, h) in [(64, 32), (128, 64), (1024, 512), (2048, 1024)] {
            assert!(is_cape(&png(w, h)), "{w} × {h}");
        }
        for (w, h) in [(64, 64), (32, 16), (100, 50), (4096, 2048), (0, 0)] {
            assert!(!is_cape(&png(w, h)), "{w} × {h}");
        }
        assert!(!is_cape(b"GIF89a"));
        let (home, capes) = place("bad");
        assert_eq!(capes.add("x", b"kein Bild", false).unwrap_err().code, "CAPE_INVALID");
        assert!(!home.exists());
    }

    #[test]
    fn on_off_and_what_the_games_hear() {
        let (home, capes) = place("worn");
        let mut heard = capes.worn();
        let all = capes.add(" \u{7}Mein Cape ", OWN[0].1, true).unwrap();
        assert_eq!(names(&all)[..2], ["Mein Cape", "DarkBot"]);
        assert!(!heard.has_changed().unwrap(), "nothing is on yet");
        let id = all.capes[0].id;
        assert_eq!(capes.wear(Some(id)).unwrap().worn, Some(id));
        assert!(heard.has_changed().unwrap());
        let on = heard.borrow_and_update().clone().unwrap();
        assert_eq!((on.id.as_str(), on.name.as_str()), (id.to_string().as_str(), "Mein Cape"));
        assert_eq!(std::fs::read(&on.file).unwrap(), OWN[0].1);
        // The same one again is no news, another name is.
        capes.wear(Some(id)).unwrap();
        assert!(!heard.has_changed().unwrap());
        capes.rename(id, "Nacht").unwrap();
        assert_eq!(heard.borrow_and_update().clone().unwrap().name, "Nacht");
        // The next start knows it still.
        let again = Capes::new(&DataDirs::in_home(&home));
        assert_eq!(again.worn().borrow().clone().unwrap().name, "Nacht");
        assert_eq!(again.for_games().unwrap().len(), 5);
        assert_eq!(capes.wear(Some(Uuid::new_v4())).unwrap_err().code, "CONTENT_NOT_FOUND");
        assert_eq!(capes.wear(None).unwrap().worn, None);
        assert!(heard.borrow_and_update().is_none());
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn deleted_and_brought_back_as_it_was() {
        let (home, capes) = place("trash");
        let all = capes.all().unwrap();
        let cape = all.capes[1].clone();
        let id = cape.id;
        capes.wear(Some(id)).unwrap();
        capes.favourite(&id.to_string(), true).unwrap();
        // Capes of an account are only remembered.
        capes.favourite("aa-bb", true).unwrap();
        capes.favourite(&"x".repeat(MAX_ID + 1), true).unwrap();
        let without = capes.delete(id).unwrap();
        assert_eq!((without.capes.len(), without.worn), (3, None));
        assert_eq!(without.favourites, BTreeSet::from(["aa-bb".to_string()]));
        assert!(capes.worn().borrow().is_none(), "the games take it off");
        assert!(capes.file(&id.to_string()).is_none());
        let back = capes.restore(cape, true, true).unwrap();
        assert_eq!((back.capes.len(), back.worn), (4, Some(id)));
        assert!(back.favourites.contains(&id.to_string()));
        assert!(capes.file(&id.to_string()).is_some());
        for bad in ["../capes", "capes.json", "", &Uuid::new_v4().to_string()] {
            assert!(capes.file(bad).is_none(), "{bad}");
        }
        // Taken away by hand: it only disappears from the list.
        std::fs::remove_file(capes.png(id)).unwrap();
        let left = capes.all().unwrap();
        assert_eq!((left.capes.len(), left.worn), (3, None));
        std::fs::remove_dir_all(&home).unwrap();
    }
}
