//! Tauri commands for skins and capes. The collection is only on this computer:
//! `skins/<id>.png` and their names in `skins/skins.json`. What the account wears is at Minecraft.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use dbl_auth::wardrobe::{is_skin, Change, Wardrobe};
use dbl_core::account::SkinModel;
use dbl_core::paths::DataDirs;
use dbl_download::{Cancel, Downloader, Options, Progress, Task};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};
use tokio::sync::watch;
use uuid::Uuid;

use crate::accounts::AccountsState;
use crate::content::blocking;
use crate::downloads::{noted, CommandError};
use crate::game::{err, now, GameState};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Skin {
    id: Uuid,
    name: String,
    model: SkinModel,
    added_at: i64,
    /// Its name at Minecraft's own picture server, once it was worn: this is how the page knows
    /// which one the account wears.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    texture: Option<String>,
}

struct Own {
    /// Always the same, so that none of them can be in the collection twice.
    id: Uuid,
    name: &'static str,
    png: &'static [u8],
}

const fn own(id: u128, name: &'static str, png: &'static [u8]) -> Own {
    Own { id: Uuid::from_u128(id), name, png }
}

/// Our own ones: with these the collection starts (see `branding/scripts/skin.mjs`).
/// New ones go to the end, `OWN_BEFORE` stays as it is.
const OWN: [Own; 5] = [
    own(0xdb1d_0000_0000_4000_8000_0000_0000_0001, "DarkBot", include_bytes!("../../src/assets/skins/darkbot.png")),
    own(0xdb1d_0000_0000_4000_8000_0000_0000_0002, "Asche", include_bytes!("../../src/assets/skins/asche.png")),
    own(0xdb1d_0000_0000_4000_8000_0000_0000_0003, "Glut", include_bytes!("../../src/assets/skins/glut.png")),
    own(0xdb1d_0000_0000_4000_8000_0000_0000_0004, "Knochen", include_bytes!("../../src/assets/skins/knochen.png")),
    own(0xdb1d_0000_0000_4000_8000_0000_0000_0005, "Ritter", include_bytes!("../../src/assets/skins/ritter.png")),
];
/// So many of them had a collection from before `own.txt` was written.
const OWN_BEFORE: usize = 4;

/// One change of the list at a time.
static LIST: Mutex<()> = Mutex::new(());

fn locked() -> MutexGuard<'static, ()> {
    LIST.lock().unwrap_or_else(PoisonError::into_inner)
}

fn folder(dirs: &DataDirs) -> PathBuf {
    dirs.root.join("skins")
}

/// The file of a skin in the collection. `id` comes from the window.
pub fn file(dirs: &DataDirs, id: &str) -> Option<PathBuf> {
    let id = Uuid::parse_str(id).ok()?;
    Some(folder(dirs).join(format!("{id}.png"))).filter(|p| p.is_file())
}

fn io(e: impl std::fmt::Display) -> CommandError {
    err("CONTENT_IO", e.to_string())
}

/// `skins.json` as it is, also with skins whose picture is missing right now. None: there is none yet.
fn read(dir: &Path) -> std::io::Result<Option<Vec<Skin>>> {
    match std::fs::read(dir.join("skins.json")) {
        Ok(text) => Ok(Some(serde_json::from_slice(&text)?)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// What the page shows.
fn load(dir: &Path) -> Vec<Skin> {
    let all = read(dir).inspect_err(|e| log::warn!("Skin-Sammlung: {e}")).ok().flatten().unwrap_or_default();
    // Somebody took the file away.
    all.into_iter().filter(|s| dir.join(format!("{}.png", s.id)).is_file()).collect()
}

/// The list to change and [`save`]. One that cannot be read never gets overwritten: damaged, it is put aside,
/// and if something only holds the file right now, this fails.
fn to_change(dir: &Path) -> Result<Vec<Skin>, CommandError> {
    match read(dir) {
        Ok(all) => Ok(all.unwrap_or_default()),
        Err(e) if matches!(e.kind(), ErrorKind::InvalidData | ErrorKind::UnexpectedEof) => {
            log::warn!("Skin-Sammlung beschädigt: {e}");
            std::fs::rename(dir.join("skins.json"), dir.join(format!("skins-{}.broken.json", Uuid::new_v4())))
                .map_err(io)?;
            Ok(Vec::new())
        }
        Err(e) => Err(io(e)),
    }
}

fn save(dir: &Path, all: &[Skin]) -> Result<(), CommandError> {
    let tmp = dir.join("skins.json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(all).map_err(io)?).map_err(io)?;
    std::fs::rename(&tmp, dir.join("skins.json")).map_err(io)
}

fn plain_name(name: &str) -> String {
    let name: String = name.chars().filter(|c| !c.is_control()).take(40).collect();
    Some(name.trim().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| "Skin".into())
}

/// The collection, with each of our own skins put in once. One that cannot be read must not look like an empty one.
fn list(dir: &Path) -> Result<Vec<Skin>, CommandError> {
    let own = add_own(dir);
    if read(dir).map_err(io)?.is_none() {
        // The very first time, and nothing could be written.
        own?;
    } else if let Err(e) = own {
        // Looking at what is there works without it.
        log::warn!("Eigene Skins: {} ({})", e.code, e.message);
    }
    Ok(load(dir))
}

/// `own.txt` says how many of them the collection already got: whoever deletes one does not want it back.
fn add_own(dir: &Path) -> Result<(), CommandError> {
    let _guard = locked();
    let given = dir.join("own.txt");
    let all = read(dir).map_err(io)?;
    let had = match std::fs::read_to_string(&given) {
        Ok(text) => text.trim().parse().unwrap_or(OWN.len()),
        Err(e) if e.kind() == ErrorKind::NotFound => all.as_ref().map_or(0, |_| OWN_BEFORE),
        Err(e) => return Err(io(e)),
    };
    if had >= OWN.len() {
        return Ok(());
    }
    let all = all.unwrap_or_default();
    let new: Vec<&Own> = OWN[had..].iter().filter(|o| all.iter().all(|s| s.id != o.id)).collect();
    if !new.is_empty() {
        std::fs::create_dir_all(dir).map_err(io)?;
        for o in &new {
            std::fs::write(dir.join(format!("{}.png", o.id)), o.png).map_err(io)?;
        }
        let skin = |o: &&Own| Skin {
            id: o.id,
            name: o.name.into(),
            model: SkinModel::Classic,
            added_at: now(),
            texture: None,
        };
        // All in one go: after a stop in the middle it starts over.
        save(dir, &new.iter().map(skin).chain(all).collect::<Vec<_>>())?;
    }
    std::fs::write(&given, OWN.len().to_string()).map_err(io)
}

fn add(dir: &Path, png: &[u8], name: &str, model: SkinModel, texture: Option<String>) -> Result<Skin, CommandError> {
    if !is_skin(png) {
        return Err(err("SKIN_INVALID", "Ein Skin ist ein PNG-Bild mit 64 × 64 Punkten."));
    }
    let _guard = locked();
    std::fs::create_dir_all(dir).map_err(io)?;
    let skin = Skin { id: Uuid::new_v4(), name: plain_name(name), model, added_at: now(), texture };
    let mut all = to_change(dir)?;
    std::fs::write(dir.join(format!("{}.png", skin.id)), png).map_err(io)?;
    all.insert(0, skin.clone());
    save(dir, &all)?;
    Ok(skin)
}

/// The skin and all capes of an account, as Minecraft knows them right now.
#[tauri::command]
pub async fn wardrobe_get(
    app: AppHandle,
    accounts: State<'_, AccountsState>,
    account: String,
) -> Result<Wardrobe, CommandError> {
    Ok(accounts.wardrobe(&app, &account, None).await?)
}

async fn change(
    app: &AppHandle,
    accounts: &AccountsState,
    account: &str,
    change: Change,
) -> Result<Wardrobe, CommandError> {
    let changed = accounts.wardrobe(app, account, Some(change)).await.map_err(|e| match e.code {
        // Everything else has a code of its own: Minecraft said no to exactly this.
        "UNEXPECTED_RESPONSE" => err("SKIN_REJECTED", e.message),
        _ => e.into(),
    });
    noted("Skin oder Cape ändern", changed)
}

/// Puts on a skin from the collection.
#[tauri::command]
pub async fn skin_wear(
    app: AppHandle,
    state: State<'_, GameState>,
    accounts: State<'_, AccountsState>,
    account: String,
    id: Uuid,
) -> Result<Wardrobe, CommandError> {
    let dir = folder(state.dirs());
    let from = dir.clone();
    let (png, model) = blocking(move || {
        let dir = from;
        let gone = || err("CONTENT_NOT_FOUND", "Diesen Skin gibt es nicht mehr.");
        let skin = load(&dir).into_iter().find(|s| s.id == id).ok_or_else(gone)?;
        Ok((std::fs::read(dir.join(format!("{id}.png"))).map_err(io)?, skin.model))
    })
    .await?;
    let worn = change(&app, &accounts, &account, Change::Skin { png, model }).await?;
    let texture = worn.skin_url.as_deref().and_then(|u| u.rsplit('/').next()).map(str::to_string);
    // It is on already: that the page may not mark it is no reason to say it failed.
    let _ = blocking(move || remember(&dir, id, texture)).await;
    Ok(worn)
}

fn remember(dir: &Path, id: Uuid, texture: Option<String>) -> Result<(), CommandError> {
    let _guard = locked();
    let mut all = to_change(dir)?;
    if let Some(skin) = all.iter_mut().find(|s| s.id == id) {
        skin.texture = texture;
    }
    save(dir, &all)
}

#[tauri::command]
pub async fn skin_reset(
    app: AppHandle,
    accounts: State<'_, AccountsState>,
    account: String,
) -> Result<Wardrobe, CommandError> {
    change(&app, &accounts, &account, Change::NoSkin).await
}

/// One of the account's own capes; none: take it off.
#[tauri::command]
pub async fn cape_wear(
    app: AppHandle,
    accounts: State<'_, AccountsState>,
    account: String,
    cape: Option<String>,
) -> Result<Wardrobe, CommandError> {
    change(&app, &accounts, &account, cape.map_or(Change::NoCape, Change::Cape)).await
}

#[tauri::command]
pub async fn skins_list(state: State<'_, GameState>) -> Result<Vec<Skin>, CommandError> {
    let dir = folder(state.dirs());
    blocking(move || list(&dir)).await
}

/// Adds a picture the player picked.
#[tauri::command]
pub async fn skin_add_file(state: State<'_, GameState>, path: String, model: SkinModel) -> Result<Skin, CommandError> {
    let dir = folder(state.dirs());
    blocking(move || {
        let path = Path::new(&path);
        let too_big = std::fs::metadata(path).map_err(io)?.len() > 1024 * 1024;
        let png = if too_big { Vec::new() } else { std::fs::read(path).map_err(io)? };
        let name = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        add(&dir, &png, &name, model, None)
    })
    .await
}

/// Keeps the skin the account wears in the collection. `texture`: its name at Minecraft's own
/// picture server.
#[tauri::command]
pub async fn skin_add_worn(
    state: State<'_, GameState>,
    texture: String,
    name: String,
    model: SkinModel,
) -> Result<Skin, CommandError> {
    if texture.is_empty() || texture.len() > 80 || !texture.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(err("SKIN_INVALID", "unbekannte Textur"));
    }
    let to = state.dirs().cache().join("new").join(format!("{}.png", Uuid::new_v4()));
    let client = Downloader::client_for_hosts(&["textures.minecraft.net"])?;
    let task = Task::new(format!("https://textures.minecraft.net/texture/{texture}"), &to, None, None);
    let (tx, _) = watch::channel(Progress::default());
    Downloader::new(client).run(vec![task], Options::default(), tx, Cancel::default()).await?;
    let dir = folder(state.dirs());
    blocking(move || {
        let png = std::fs::read(&to).map_err(io);
        let _ = std::fs::remove_file(&to);
        add(&dir, &png?, &name, model, Some(texture))
    })
    .await
}

/// Another name or arm width.
#[tauri::command]
pub async fn skin_change(
    state: State<'_, GameState>,
    id: Uuid,
    name: Option<String>,
    model: Option<SkinModel>,
) -> Result<(), CommandError> {
    let dir = folder(state.dirs());
    blocking(move || {
        let _guard = locked();
        let mut all = to_change(&dir)?;
        if let Some(skin) = all.iter_mut().find(|s| s.id == id) {
            skin.name = name.map_or_else(|| skin.name.clone(), |n| plain_name(&n));
            skin.model = model.unwrap_or(skin.model);
        }
        save(&dir, &all)
    })
    .await
}

fn trash(dirs: &DataDirs) -> PathBuf {
    dirs.backups().join("removed").join("skins")
}

/// Out of the collection; [`skin_restore`] brings it back.
#[tauri::command]
pub async fn skin_delete(state: State<'_, GameState>, id: Uuid) -> Result<(), CommandError> {
    let (dir, trash) = (folder(state.dirs()), trash(state.dirs()));
    blocking(move || {
        let _guard = locked();
        let mut all = to_change(&dir)?;
        std::fs::create_dir_all(&trash).map_err(io)?;
        std::fs::rename(dir.join(format!("{id}.png")), trash.join(format!("{id}.png"))).map_err(io)?;
        all.retain(|s| s.id != id);
        save(&dir, &all)
    })
    .await
}

#[tauri::command]
pub async fn skin_restore(state: State<'_, GameState>, skin: Skin) -> Result<(), CommandError> {
    let (dir, trash) = (folder(state.dirs()), trash(state.dirs()));
    blocking(move || restore(&dir, &trash, skin)).await
}

fn restore(dir: &Path, trash: &Path, skin: Skin) -> Result<(), CommandError> {
    let _guard = locked();
    let mut all = to_change(dir)?;
    std::fs::rename(trash.join(format!("{}.png", skin.id)), dir.join(format!("{}.png", skin.id))).map_err(io)?;
    all.retain(|s| s.id != skin.id);
    all.push(Skin { name: plain_name(&skin.name), ..skin });
    all.sort_by_key(|s| std::cmp::Reverse(s.added_at));
    save(dir, &all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_collection() {
        let home = std::env::temp_dir().join(format!("dbl-app-skins-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let dirs = DataDirs::in_home(&home);
        let dir = folder(&dirs);
        let mut png = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13];
        png.extend_from_slice(b"IHDR\0\0\0\x40\0\0\0\x40");

        assert!(load(&dir).is_empty());
        assert_eq!(add(&dir, b"kein Bild", "x", SkinModel::Classic, None).unwrap_err().code, "SKIN_INVALID");
        let a = add(&dir, &png, "  \u{7}Ritter ", SkinModel::Slim, None).unwrap();
        let b = add(&dir, &png, "", SkinModel::Classic, None).unwrap();
        assert_eq!((a.name.as_str(), b.name.as_str()), ("Ritter", "Skin"));
        assert_eq!(load(&dir), [b.clone(), a.clone()]);
        assert!(file(&dirs, &a.id.to_string()).is_some());
        for bad in ["../skins", "skins.json", "", &Uuid::new_v4().to_string()] {
            assert!(file(&dirs, bad).is_none(), "{bad}");
        }
        // Taken away by hand: it only disappears from the list.
        let bin = trash(&dirs);
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::rename(dir.join(format!("{}.png", a.id)), bin.join(format!("{}.png", a.id))).unwrap();
        assert_eq!(load(&dir), std::slice::from_ref(&b));
        restore(&dir, &bin, a.clone()).unwrap();
        assert_eq!(load(&dir).len(), 2);
        remember(&dir, b.id, Some("abc".into())).unwrap();
        let worn = |id| list(&dir).unwrap().into_iter().find(|s| s.id == id).unwrap().texture;
        assert_eq!((worn(b.id).as_deref(), worn(a.id)), (Some("abc"), None));
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn it_starts_with_our_own_ones() {
        let dir = std::env::temp_dir().join(format!("dbl-app-skins-own-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let names = |all: Vec<Skin>| all.into_iter().map(|s| s.name).collect::<Vec<_>>();
        assert_eq!(names(list(&dir).unwrap()), ["DarkBot", "Asche", "Glut", "Knochen", "Ritter"]);
        // Only once: whoever deletes them does not want them back.
        save(&dir, &[]).unwrap();
        assert!(list(&dir).unwrap().is_empty());
        // A collection from before the knight gets him, and nothing else, once.
        std::fs::remove_file(dir.join("own.txt")).unwrap();
        assert_eq!(names(list(&dir).unwrap()), ["Ritter"]);
        save(&dir, &[]).unwrap();
        assert!(list(&dir).unwrap().is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_old_collection_survives() {
        let dir = std::env::temp_dir().join(format!("dbl-app-skins-old-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let names = || list(&dir).unwrap().into_iter().map(|s| s.name).collect::<Vec<_>>();
        let (json, given) = (dir.join("skins.json"), dir.join("own.txt"));
        let a = add(&dir, OWN[0].png, "A", SkinModel::Slim, None).unwrap();
        let b = add(&dir, OWN[1].png, "B", SkinModel::Classic, None).unwrap();

        // `own.txt` cannot be written: no error, no second knight.
        std::fs::create_dir(&given).unwrap();
        assert_eq!([names(), names()], [["B", "A"], ["B", "A"]]);
        std::fs::remove_dir(&given).unwrap();
        // The picture of A is away for a moment, just when the knight comes.
        let (pic, away) = (dir.join(format!("{}.png", a.id)), dir.join("away"));
        std::fs::rename(&pic, &away).unwrap();
        assert_eq!(names(), ["Ritter", "B"]);
        std::fs::rename(&away, &pic).unwrap();
        assert_eq!(names(), ["Ritter", "B", "A"]);
        // Written, but it stopped before `own.txt`.
        std::fs::remove_file(&given).unwrap();
        assert_eq!([names().len(), names().len()], [3, 3]);

        // Damaged: looking changes nothing, and adding puts it aside.
        std::fs::remove_file(&given).unwrap();
        let good = std::fs::read(&json).unwrap();
        for bad in [&good[..good.len() / 2], b"", b"{}"] {
            std::fs::write(&json, bad).unwrap();
            assert_eq!(list(&dir).unwrap_err().code, "CONTENT_IO");
            assert_eq!(std::fs::read(&json).unwrap(), bad);
            assert!(!given.exists());
        }
        std::fs::write(&json, &good[..40]).unwrap();
        add(&dir, OWN[2].png, "C", SkinModel::Classic, None).unwrap();
        let broken: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|f| f.ok().map(|f| f.path()))
            .filter(|p| p.to_string_lossy().ends_with(".broken.json"))
            .collect();
        assert_eq!(broken.len(), 1);
        assert_eq!(std::fs::read(&broken[0]).unwrap(), &good[..40]);
        assert!(dir.join(format!("{}.png", b.id)).is_file());
        // Something holds the list: nothing is written, adding says so.
        std::fs::remove_file(&json).unwrap();
        std::fs::create_dir(&json).unwrap();
        assert_eq!(list(&dir).unwrap_err().code, "CONTENT_IO");
        assert_eq!(add(&dir, OWN[2].png, "D", SkinModel::Classic, None).unwrap_err().code, "CONTENT_IO");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_first_start_that_stops_starts_over() {
        let dir = std::env::temp_dir().join(format!("dbl-app-skins-stop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // The list cannot be written: its temporary name is taken by a folder.
        std::fs::create_dir_all(dir.join("skins.json.tmp")).unwrap();
        assert_eq!(list(&dir).unwrap_err().code, "CONTENT_IO");
        std::fs::remove_dir(dir.join("skins.json.tmp")).unwrap();
        assert_eq!(list(&dir).unwrap().len(), OWN.len());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), OWN.len() + 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
