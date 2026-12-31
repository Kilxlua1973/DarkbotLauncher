//! `settings.json`: loaded once, changed only through `settings_update` (checked, written
//! atomically). A broken file is kept as `settings.json.broken` and the defaults are used.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use dbl_core::settings::Settings;
use serde_json::Value;
use tauri::{AppHandle, Emitter, State};

use crate::downloads::CommandError;

pub const CHANGED_EVENT: &str = "settings-changed";

pub struct SettingsState {
    path: PathBuf,
    current: Mutex<Settings>,
    /// Was there a settings.json at start? (If not, the UI's own values are taken over.)
    existed: bool,
    /// The file exists but could not be read (e.g. locked): never overwrite it then.
    read_failed: bool,
}

impl SettingsState {
    pub fn load(path: PathBuf) -> Self {
        let (current, existed, read_failed) = match std::fs::read_to_string(&path) {
            Ok(text) => match Settings::from_json(&text) {
                Ok(s) => (s, true, false),
                Err(_) => {
                    // Kept with a time stamp, so an older broken copy is never overwritten.
                    let secs = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or_default();
                    let _ = std::fs::rename(&path, path.with_extension(format!("json.broken-{secs}")));
                    (Settings::default(), false, false)
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Settings::default(), false, false),
            Err(_) => (Settings::default(), true, true),
        };
        Self { path, current: Mutex::new(current), existed, read_failed }
    }

    pub fn existed(&self) -> bool {
        self.existed
    }

    pub fn get(&self) -> Settings {
        self.current.lock().map(|s| s.clone()).unwrap_or_default()
    }

    fn update(&self, patch: &Value) -> Result<Settings, CommandError> {
        if self.read_failed {
            return Err(CommandError {
                code: "SETTINGS_IO",
                message: "settings.json ist gesperrt. Bitte den Launcher neu starten.".into(),
            });
        }
        let mut guard = self.current.lock().map_err(|_| bad("intern"))?;
        let mut value = serde_json::to_value(&*guard).map_err(|e| bad(e.to_string()))?;
        merge(&mut value, patch);
        let next: Settings = serde_json::from_value(value).map_err(|e| bad(e.to_string()))?;
        next.validate().map_err(|e| bad(e.to_string()))?;
        let json = serde_json::to_string_pretty(&next).map_err(|e| bad(e.to_string()))?;
        write_atomic(&self.path, json.as_bytes())
            .map_err(|e| CommandError { code: "SETTINGS_IO", message: e.to_string() })?;
        *guard = next.clone();
        Ok(next)
    }
}

fn bad(message: impl Into<String>) -> CommandError {
    CommandError { code: "SETTINGS_INVALID", message: message.into() }
}

/// Objects are merged key by key; everything else is replaced.
pub fn merge(target: &mut Value, patch: &Value) {
    match (target, patch) {
        (Value::Object(t), Value::Object(p)) => {
            for (k, v) in p {
                match t.get_mut(k) {
                    Some(existing) => merge(existing, v),
                    None => {
                        t.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        (t, p) => *t = p.clone(),
    }
}

fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, path)
}

#[tauri::command]
pub async fn settings_get(state: State<'_, SettingsState>) -> Result<Settings, CommandError> {
    Ok(state.get())
}

/// Changes only the given fields (e.g. `{"launchBehavior":"tray"}`), checks everything.
#[tauri::command]
pub async fn settings_update(
    app: AppHandle,
    state: State<'_, SettingsState>,
    patch: Value,
) -> Result<Settings, CommandError> {
    let before = state.get().language;
    let next = state.update(&patch)?;
    let _ = app.emit(CHANGED_EVENT, &next);
    // The tray menu only depends on the language.
    if next.language != before {
        crate::shell::refresh_tray(&app);
    }
    Ok(next)
}

/// Was there a settings.json when the launcher started?
#[tauri::command]
pub async fn settings_file_existed(state: State<'_, SettingsState>) -> Result<bool, CommandError> {
    Ok(state.existed())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_and_validate() {
        let dir = std::env::temp_dir().join(format!("dbl-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("settings.json");
        let s = SettingsState::load(path.clone());
        let next = s.update(&serde_json::json!({"launchBehavior": "tray", "downloads": {"parallel": 4}})).unwrap();
        assert_eq!(next.downloads.parallel, 4);
        assert!(next.downloads.use_mirrors, "untouched nested values stay");
        assert!(s.update(&serde_json::json!({"downloads": {"parallel": 99}})).is_err());
        let pink = s.update(&serde_json::json!({"accentColor": "#EC4899"})).unwrap();
        assert_eq!(pink.accent_color.as_deref(), Some("#EC4899"));
        assert!(s.update(&serde_json::json!({"accentColor": "url(x)"})).is_err());
        assert_eq!(s.update(&serde_json::json!({"accentColor": null})).unwrap(), next, "null = back to the theme");
        assert_eq!(SettingsState::load(path.clone()).get(), next, "saved");

        std::fs::write(&path, "{kaputt").unwrap();
        assert_eq!(SettingsState::load(path.clone()).get(), Settings::default());
        let kept = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with("settings.json.broken-"));
        assert!(kept, "broken file kept");
        assert!(!SettingsState::load(path.clone()).existed());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
