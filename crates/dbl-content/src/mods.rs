//! What lies in a profile's folders: mods, resource packs, shaders and data packs. Who they are and
//! what they need is read from the files themselves, so it also works offline and with files the
//! player put there by hand.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::File;
use std::io::{BufReader, Cursor, Read, Seek};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use zip::ZipArchive;

use crate::{changed, clean, names, ContentError, ContentResult};

/// Behind this ending the game does not see a file. Other launchers and the mods' own tools use it too.
const OFF: &str = ".disabled";
/// Description files are small.
const MAX_TEXT: u64 = 2 * 1024 * 1024;
/// Mods inside of mods (libraries): how large one may be and how deep it goes.
const MAX_NESTED: u64 = 64 * 1024 * 1024;
const MAX_DEPTH: u8 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Mod,
    ResourcePack,
    Shader,
    /// In the `datapacks` folder of one world.
    DataPack,
}

impl Kind {
    /// The folder below the game folder (for data packs: below the world).
    pub fn folder(self) -> &'static str {
        match self {
            Self::Mod => "mods",
            Self::ResourcePack => "resourcepacks",
            Self::Shader => "shaderpacks",
            Self::DataPack => "datapacks",
        }
    }

    fn ending(self) -> &'static str {
        match self {
            Self::Mod => ".jar",
            _ => ".zip",
        }
    }

    /// Is a file with this name one of its kind? (switched off or not)
    pub fn fits(self, name: &str) -> bool {
        let name = name.to_ascii_lowercase();
        name.strip_suffix(OFF).unwrap_or(&name).ends_with(self.ending())
    }
}

/// What a file says about itself.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Meta {
    pub id: Option<String>,
    pub name: Option<String>,
    pub version: Option<String>,
    pub description: Option<String>,
    pub authors: Vec<String>,
    /// Mod loaders it is made for: `fabric`, `quilt`, `forge`, `neo-forge`. Empty: unknown.
    pub loaders: BTreeSet<String>,
    /// Its picture (path inside the file).
    pub icon: Option<String>,
    /// Ids it cannot do without.
    pub needs: BTreeSet<String>,
    /// Ids that are there with it: its own and those of the mods inside it.
    pub provides: BTreeSet<String>,
    /// The oldest Fabric Loader it works with. Modrinth does not know this, only the file does.
    pub min_loader: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub file: String,
    pub enabled: bool,
    /// An unpacked pack.
    pub is_folder: bool,
    pub bytes: u64,
    pub changed: i64,
    /// Made for another mod loader than this profile has.
    pub wrong_loader: bool,
    #[serde(flatten)]
    pub meta: Meta,
}

/// Something is needed that is not there (or switched off).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Missing {
    pub id: String,
    pub needed_by: Vec<String>,
    /// It is there, only switched off: the file.
    pub disabled: Option<String>,
}

/// Which files a profile's mod loader reads. `loader` as in `instance.json` (`vanilla`, `fabric` …).
fn accepts(loader: &str) -> &'static [&'static str] {
    match loader {
        "fabric" | "legacy-fabric" => &["fabric"],
        "quilt" => &["quilt", "fabric"],
        "forge" => &["forge"],
        // Until Minecraft 1.20.1 both were the same; later such a mod says what it is made for.
        "neo-forge" => &["neo-forge", "forge"],
        _ => &[],
    }
}

/// Everything of one kind in `dir`, by name. `cache`: a file in which the results are kept, so only
/// new files have to be opened.
pub fn list(dir: &Path, kind: Kind, loader: &str, cache: Option<&Path>) -> Vec<Item> {
    let known: HashMap<String, Meta> =
        cache.and_then(|c| std::fs::read(c).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let mut seen: BTreeMap<String, Meta> = BTreeMap::new();
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut found = Vec::new();
    for e in rd.flatten() {
        let Ok(file) = e.file_name().into_string() else { continue };
        // Links are followed here: some players keep their mods in one place.
        let Ok(info) = std::fs::metadata(e.path()) else { continue };
        let is_folder = info.is_dir();
        if is_folder && (kind == Kind::Mod || !is_pack_folder(&e.path(), kind)) || !is_folder && !kind.fits(&file) {
            continue;
        }
        // The number: what is read from a file has changed since the cache was written.
        let key = format!("2|{loader}|{}|{}|{file}", info.len(), changed(&info));
        let meta = match known.get(&key).filter(|_| !is_folder) {
            Some(meta) => meta.clone(),
            None => read(&e.path(), kind, loader),
        };
        if !is_folder {
            seen.insert(key, meta.clone());
        }
        let fits = kind != Kind::Mod
            || meta.loaders.is_empty()
            || meta.loaders.iter().any(|l| accepts(loader).contains(&l.as_str()));
        found.push(Item {
            enabled: !file.to_ascii_lowercase().ends_with(OFF),
            is_folder,
            bytes: if is_folder { 0 } else { info.len() },
            changed: changed(&info),
            wrong_loader: !fits,
            meta,
            file,
        });
    }
    if let Some(cache) = cache.filter(|_| seen.len() != known.len() || seen.keys().any(|k| !known.contains_key(k))) {
        if let Ok(bytes) = serde_json::to_vec(&seen) {
            let _ = cache.parent().map(std::fs::create_dir_all);
            let _ = std::fs::write(cache, bytes);
        }
    }
    let title = |i: &Item| i.meta.name.as_ref().unwrap_or(&i.file).to_lowercase();
    found.sort_by(|a, b| title(a).cmp(&title(b)).then_with(|| a.file.cmp(&b.file)));
    found
}

fn is_pack_folder(dir: &Path, kind: Kind) -> bool {
    dir.join(if kind == Kind::Shader { "shaders" } else { "pack.mcmeta" }).exists()
}

fn read(path: &Path, kind: Kind, loader: &str) -> Meta {
    if path.is_dir() {
        let text = std::fs::read_to_string(path.join("pack.mcmeta")).unwrap_or_default();
        return pack_meta(&text, path.join("pack.png").is_file());
    }
    let Ok(mut zip) = File::open(path)
        .map_err(ContentError::from)
        .and_then(|f| ZipArchive::new(BufReader::new(f)).map_err(|e| ContentError::BadFile(e.to_string())))
    else {
        return Meta::default();
    };
    match kind {
        Kind::Mod => mod_meta(&mut zip, loader, 0),
        Kind::Shader => Meta::default(),
        Kind::ResourcePack | Kind::DataPack => {
            let icon = zip.by_name("pack.png").is_ok();
            pack_meta(&text(&mut zip, "pack.mcmeta").unwrap_or_default(), icon)
        }
    }
}

fn text<R: Read + Seek>(zip: &mut ZipArchive<R>, name: &str) -> Option<String> {
    let mut bytes = Vec::new();
    zip.by_name(name).ok()?.take(MAX_TEXT).read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    Some(text.trim_start_matches('\u{feff}').to_string())
}

/// JSON as the mod loaders read it: line breaks inside of a text are allowed there.
fn json(text: &str) -> Option<Value> {
    serde_json::from_str(&text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>()).ok()
}

fn pack_meta(text: &str, icon: bool) -> Meta {
    let pack = json(text);
    let description = pack.as_ref().and_then(|p| p.get("pack")).and_then(|p| p.get("description")).map(plain_text);
    Meta {
        description: description.map(|d| clean(&d, 300)).filter(|d| !d.is_empty()),
        icon: icon.then(|| "pack.png".to_string()),
        ..Meta::default()
    }
}

/// Minecraft's text format: plain, or in pieces.
fn plain_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(parts) => parts.iter().map(plain_text).collect(),
        Value::Object(o) => {
            let own = ["text", "fallback", "translate"]
                .iter()
                .find_map(|k| o.get(*k))
                .and_then(Value::as_str)
                .unwrap_or_default();
            format!("{own}{}", o.get("extra").map(plain_text).unwrap_or_default())
        }
        _ => String::new(),
    }
}

/// Everything a mod says about itself, from the file its loader reads.
fn mod_meta<R: Read + Seek>(zip: &mut ZipArchive<R>, loader: &str, depth: u8) -> Meta {
    let fabric = text(zip, "fabric.mod.json").and_then(|t| json(&t)).map(|v| fabric_meta(&v));
    let quilt = text(zip, "quilt.mod.json").and_then(|t| json(&t)).map(|v| quilt_meta(&v));
    let neo = text(zip, "META-INF/neoforge.mods.toml").and_then(|t| toml_meta(&t, "neo-forge"));
    let forge = text(zip, "META-INF/mods.toml")
        .and_then(|t| toml_meta(&t, "forge"))
        .or_else(|| text(zip, "mcmod.info").and_then(|t| json(&t)).and_then(|v| old_forge_meta(&v)));
    let loaders: BTreeSet<String> = [
        ("fabric", fabric.is_some()),
        ("quilt", quilt.is_some()),
        ("neo-forge", neo.is_some()),
        ("forge", forge.is_some()),
    ]
    .into_iter()
    .filter(|(_, there)| *there)
    .map(|(l, _)| l.to_string())
    .collect();
    let mut order = match loader {
        "quilt" => [quilt, fabric, neo, forge],
        "neo-forge" => [neo, forge, fabric, quilt],
        "forge" => [forge, neo, fabric, quilt],
        _ => [fabric, quilt, neo, forge],
    };
    let Some((mut meta, inner)) = order.iter_mut().find_map(Option::take) else { return Meta::default() };
    meta.loaders = loaders;
    if meta.version.as_deref().is_none_or(|v| v.contains("${")) {
        meta.version = text(zip, "META-INF/MANIFEST.MF").and_then(|m| {
            let line = m.lines().find_map(|l| l.strip_prefix("Implementation-Version:"))?;
            Some(clean(line, 60)).filter(|v| !v.is_empty())
        });
    }
    if depth < MAX_DEPTH {
        let mut inner = inner;
        if let Some(jars) = text(zip, "META-INF/jarjar/metadata.json").and_then(|t| json(&t)) {
            let paths = jars.get("jars").and_then(Value::as_array).into_iter().flatten();
            inner.extend(paths.filter_map(|j| j.get("path")).filter_map(Value::as_str).map(str::to_string));
        }
        for path in inner.iter().take(300) {
            let mut bytes = Vec::new();
            let Ok(entry) = zip.by_name(path) else { continue };
            if entry.size() > MAX_NESTED || entry.take(MAX_NESTED).read_to_end(&mut bytes).is_err() {
                continue;
            }
            if let Ok(mut zip) = ZipArchive::new(Cursor::new(bytes)) {
                meta.provides.extend(mod_meta(&mut zip, loader, depth + 1).provides);
            }
        }
    }
    meta
}

type Found = (Meta, Vec<String>);

fn string(v: &Value, key: &str, max: usize) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(|s| clean(s, max)).filter(|s| !s.is_empty())
}

fn strings(v: Option<&Value>) -> impl Iterator<Item = String> + '_ {
    v.and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string)
}

/// `>=0.19.5` → `0.19.5`. Anything else (several ranges, `*`) the loader has to judge itself.
fn at_least(range: &Value) -> Option<String> {
    let range = match range {
        Value::Array(one) if one.len() == 1 => &one[0],
        other => other,
    };
    let version = range.as_str()?.trim().strip_prefix(">=")?.trim();
    let plain = |c: char| c.is_ascii_alphanumeric() || ".-+".contains(c);
    (version.starts_with(|c: char| c.is_ascii_digit()) && version.len() <= 60 && version.chars().all(plain))
        .then(|| version.to_string())
}

fn fabric_meta(v: &Value) -> Found {
    let id = string(v, "id", 80);
    let person = |p: &Value| p.as_str().or_else(|| p.get("name").and_then(Value::as_str)).map(|n| clean(n, 60));
    // One picture, or several in different sizes: the largest.
    let icon = v.get("icon").and_then(|i| match i {
        Value::String(s) => Some(s.clone()),
        Value::Object(o) => o
            .iter()
            .max_by_key(|(size, _)| size.parse::<u32>().unwrap_or(0))
            .and_then(|(_, p)| p.as_str())
            .map(str::to_string),
        _ => None,
    });
    let needs = v.get("depends").and_then(Value::as_object).into_iter().flat_map(|o| o.keys().cloned()).collect();
    let jars = v.get("jars").and_then(Value::as_array).into_iter().flatten();
    let meta = Meta {
        name: string(v, "name", 80).or_else(|| id.clone()),
        version: string(v, "version", 60),
        description: string(v, "description", 300),
        authors: v.get("authors").and_then(Value::as_array).into_iter().flatten().filter_map(person).take(6).collect(),
        icon,
        needs,
        // A mod only for servers is not loaded here, so it cannot stop the start.
        min_loader: v
            .get("depends")
            .filter(|_| v.get("environment").and_then(Value::as_str) != Some("server"))
            .and_then(|d| d.get("fabricloader"))
            .and_then(at_least),
        provides: strings(v.get("provides")).chain(id.clone()).collect(),
        id,
        ..Meta::default()
    };
    (meta, jars.filter_map(|j| j.get("file")).filter_map(Value::as_str).map(str::to_string).collect())
}

fn quilt_meta(v: &Value) -> Found {
    let empty = Value::Null;
    let q = v.get("quilt_loader").unwrap_or(&empty);
    let m = q.get("metadata").unwrap_or(&empty);
    let id = string(q, "id", 80);
    let one = |d: &Value| match d {
        Value::String(s) => Some(s.clone()),
        Value::Object(o) if o.get("optional").and_then(Value::as_bool) != Some(true) => {
            o.get("id").and_then(Value::as_str).map(str::to_string)
        }
        _ => None,
    };
    let each =
        |key: &str| q.get(key).and_then(Value::as_array).into_iter().flatten().filter_map(one).collect::<Vec<_>>();
    let meta = Meta {
        name: string(m, "name", 80).or_else(|| id.clone()),
        version: string(q, "version", 60),
        description: string(m, "description", 300),
        authors: m
            .get("contributors")
            .and_then(Value::as_object)
            .into_iter()
            .flat_map(|o| o.keys())
            .map(|n| clean(n, 60))
            .take(6)
            .collect(),
        icon: m.get("icon").and_then(Value::as_str).map(str::to_string),
        // "group:id" or only the id.
        needs: each("depends").iter().filter_map(|d| d.rsplit(':').next()).map(str::to_string).collect(),
        provides: each("provides").into_iter().chain(id.clone()).collect(),
        id,
        ..Meta::default()
    };
    (meta, strings(q.get("jars")).collect())
}

/// `mods.toml` of Forge and NeoForge.
fn toml_meta(text: &str, loader: &str) -> Option<Found> {
    let table: toml::Table = text.parse().ok()?;
    let mods = table.get("mods")?.as_array()?;
    let first = mods.first()?;
    let get =
        |key: &str, max| first.get(key).and_then(toml::Value::as_str).map(|s| clean(s, max)).filter(|s| !s.is_empty());
    let id = get("modId", 80);
    let needed = |d: &toml::Value| {
        let kind = d.get("type").and_then(toml::Value::as_str);
        let must = kind
            .map(|k| k.eq_ignore_ascii_case("required"))
            .or_else(|| d.get("mandatory").and_then(toml::Value::as_bool));
        // Only what this computer needs, not a server.
        let server = d.get("side").and_then(toml::Value::as_str).is_some_and(|s| s.eq_ignore_ascii_case("server"));
        (must.unwrap_or(loader == "neo-forge") && !server)
            .then(|| d.get("modId").and_then(toml::Value::as_str))
            .flatten()
            .map(str::to_string)
    };
    let meta = Meta {
        name: get("displayName", 80).or_else(|| id.clone()),
        version: get("version", 60),
        description: get("description", 300),
        authors: get("authors", 120).into_iter().collect(),
        icon: get("logoFile", 200).or_else(|| table.get("logoFile").and_then(toml::Value::as_str).map(str::to_string)),
        needs: id
            .as_ref()
            .and_then(|id| table.get("dependencies")?.get(id)?.as_array())
            .into_iter()
            .flatten()
            .filter_map(needed)
            .collect(),
        provides: mods
            .iter()
            .filter_map(|m| m.get("modId"))
            .filter_map(toml::Value::as_str)
            .map(str::to_string)
            .collect(),
        id,
        ..Meta::default()
    };
    Some((meta, Vec::new()))
}

/// `mcmod.info`, until Minecraft 1.12.
fn old_forge_meta(v: &Value) -> Option<Found> {
    let mods = v.as_array().or_else(|| v.get("modList").and_then(Value::as_array))?;
    let first = mods.first()?;
    let id = string(first, "modid", 80);
    let meta = Meta {
        name: string(first, "name", 80).or_else(|| id.clone()),
        version: string(first, "version", 60).or_else(|| Some("${".into())),
        description: string(first, "description", 300),
        authors: strings(first.get("authorList").or_else(|| first.get("authors")))
            .map(|a| clean(&a, 60))
            .take(6)
            .collect(),
        icon: string(first, "logoFile", 200).map(|p| p.trim_start_matches('/').to_string()),
        provides: mods.iter().filter_map(|m| string(m, "modid", 80)).collect(),
        id,
        ..Meta::default()
    };
    Some((meta, Vec::new()))
}

/// Parts of the game and the loaders: always there, or the loader itself says clearly what is wrong.
const GAME: [&str; 12] = [
    "minecraft",
    "java",
    "fabricloader",
    "fabric-loader",
    "quilt_loader",
    "quilt_base",
    "forge",
    "neoforge",
    "fml",
    "javafml",
    "mixinextras",
    "mcp",
];

/// What the switched-on mods need and do not find.
pub fn missing(items: &[Item]) -> Vec<Missing> {
    let on = || items.iter().filter(|i| i.enabled);
    let there: BTreeSet<&str> = on().flat_map(|i| i.meta.provides.iter().map(String::as_str)).collect();
    let mut result: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for item in on() {
        for id in item.meta.needs.iter().map(String::as_str).filter(|id| !GAME.contains(id) && !there.contains(id)) {
            result.entry(id).or_default().push(item.meta.name.clone().unwrap_or_else(|| item.file.clone()));
        }
    }
    let off = |id: &str| items.iter().find(|i| !i.enabled && i.meta.provides.contains(id)).map(|i| i.file.clone());
    result.into_iter().map(|(id, needed_by)| Missing { id: id.to_string(), disabled: off(id), needed_by }).collect()
}

/// The file `name` of a profile's folder, if it is one of its kind.
pub fn file(dir: &Path, kind: Kind, name: &str) -> ContentResult<PathBuf> {
    let path = dir.join(name);
    let there = std::fs::symlink_metadata(&path).is_ok_and(|m| kind.fits(name) || (kind != Kind::Mod && m.is_dir()));
    (names::is_plain(name) && there).then_some(path).ok_or(ContentError::NotFound)
}

/// Switches a file on or off by its ending. Returns its new name.
pub fn set_enabled(dir: &Path, kind: Kind, name: &str, on: bool) -> ContentResult<String> {
    let path = file(dir, kind, name)?;
    let is_on = !name.to_ascii_lowercase().ends_with(OFF);
    if is_on == on {
        return Ok(name.to_string());
    }
    let new = if on { name[..name.len() - OFF.len()].to_string() } else { format!("{name}{OFF}") };
    let to = dir.join(&new);
    if to.exists() {
        return Err(ContentError::Exists(new));
    }
    std::fs::rename(path, to)?;
    Ok(new)
}

/// Copies a file the player picked into the profile. Never over one that is there.
pub fn add(dir: &Path, kind: Kind, from: &Path) -> ContentResult<String> {
    let name = from.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    let is_zip = || File::open(from).map(BufReader::new).is_ok_and(|f| ZipArchive::new(f).is_ok());
    if !names::is_plain(name) || !kind.fits(name) || !from.is_file() || !is_zip() {
        return Err(ContentError::BadFile(clean(name, 80)));
    }
    let bare = name.strip_suffix(OFF).unwrap_or(name);
    if dir.join(bare).exists() || dir.join(format!("{bare}{OFF}")).exists() {
        return Err(ContentError::Exists(bare.to_string()));
    }
    std::fs::create_dir_all(dir)?;
    // Under another name until it is complete: the game may start any moment.
    let tmp = dir.join(format!("{bare}.neu"));
    let copied = std::fs::copy(from, &tmp).and_then(|_| std::fs::rename(&tmp, dir.join(bare)));
    if let Err(e) = copied {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(bare.to_string())
}

/// Moves a file into the trash of the profile. Returns its key there, for [`put_back`].
pub fn remove(dir: &Path, kind: Kind, name: &str, trash: &Path, now: i64) -> ContentResult<String> {
    to_trash(&file(dir, kind, name)?, trash, now)
}

/// Moves a file or folder into a trash folder. Returns its key there, for [`put_back`].
pub fn to_trash(path: &Path, trash: &Path, now: i64) -> ContentResult<String> {
    let name = path.file_name().and_then(|n| n.to_str()).ok_or(ContentError::NotFound)?;
    std::fs::create_dir_all(trash)?;
    let key = (now..).map(|t| format!("{t}~{name}")).find(|k| !trash.join(k).exists()).unwrap_or_default();
    move_to(path, &trash.join(&key))?;
    Ok(key)
}

/// Moves something, also to another drive (a linked game folder can be on one).
pub fn move_to(from: &Path, to: &Path) -> ContentResult<()> {
    match std::fs::rename(from, to) {
        Err(e) if e.kind() == std::io::ErrorKind::CrossesDevices => {
            let copied = copy_all(from, to);
            // The half that is too much: the original, or the unfinished copy.
            let rest = if copied.is_ok() { from } else { to };
            let removed = if rest.is_dir() { std::fs::remove_dir_all(rest) } else { std::fs::remove_file(rest) };
            Ok(copied.and(removed)?)
        }
        moved => Ok(moved?),
    }
}

fn copy_all(from: &Path, to: &Path) -> std::io::Result<()> {
    if !std::fs::symlink_metadata(from)?.is_dir() {
        return std::fs::copy(from, to).map(|_| ());
    }
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        copy_all(&e.path(), &to.join(e.file_name()))?;
    }
    Ok(())
}

/// Brings a removed file back into its folder.
pub fn put_back(dir: &Path, trash: &Path, key: &str) -> ContentResult<String> {
    let time = |t: &str| !t.is_empty() && t.len() <= 20 && t.bytes().all(|b| b.is_ascii_digit());
    // Only the name has to be a short one: with the time in front it is longer than it was.
    let name = key.split_once('~').filter(|(t, n)| time(t) && names::is_plain(n)).ok_or(ContentError::NotFound)?.1;
    if !trash.join(key).exists() {
        return Err(ContentError::NotFound);
    }
    let to = dir.join(name);
    if to.exists() {
        return Err(ContentError::Exists(name.to_string()));
    }
    std::fs::create_dir_all(dir)?;
    move_to(&trash.join(key), &to)?;
    Ok(name.to_string())
}

/// The picture of a file, for the window.
pub fn picture(dir: &Path, kind: Kind, name: &str) -> ContentResult<Vec<u8>> {
    const MAX: u64 = 4 * 1024 * 1024;
    let path = file(dir, kind, name)?;
    let mut bytes = Vec::new();
    if path.is_dir() {
        File::open(path.join("pack.png"))?.take(MAX).read_to_end(&mut bytes)?;
        return Ok(bytes);
    }
    let mut zip =
        ZipArchive::new(BufReader::new(File::open(&path)?)).map_err(|e| ContentError::BadFile(e.to_string()))?;
    let icon = match kind {
        Kind::Mod => mod_meta(&mut zip, "", MAX_DEPTH).icon.ok_or(ContentError::NotFound)?,
        _ => "pack.png".to_string(),
    };
    zip.by_name(icon.trim_start_matches("./"))
        .map_err(|_| ContentError::NotFound)?
        .take(MAX)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}
