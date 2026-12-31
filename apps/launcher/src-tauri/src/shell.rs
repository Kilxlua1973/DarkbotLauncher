//! Window, tray and command line: what happens at the game start (keep open / minimize /
//! tray), quick start of the last instances from the tray, `--launch <instance>`, desktop
//! shortcuts.

use std::path::{Path, PathBuf};

use dbl_core::instance::Instance;
use dbl_core::settings::{Language, LaunchBehavior};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, State, Window, WindowEvent, Wry};
use uuid::Uuid;

use crate::downloads::{CommandError, Target};
use crate::game::GameState;
use crate::settings::SettingsState;

pub const TRAY_ID: &str = "main";
const RECENT: usize = 5;

/// The user closed the window while a game ran: quit once the last game has ended.
static CLOSE_AFTER_GAMES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn has_tray(app: &AppHandle) -> bool {
    app.tray_by_id(TRAY_ID).is_some()
}

/// Menu labels: `&` would be read as a keyboard shortcut (the menu library escapes `_` on
/// Linux itself).
fn menu_label(s: &str) -> String {
    s.replace('&', "&&")
}

fn lang(app: &AppHandle) -> Language {
    app.try_state::<SettingsState>().map(|s| s.get().language).unwrap_or_default()
}

fn text(app: &AppHandle, de: &'static str, en: &'static str) -> &'static str {
    if lang(app) == Language::En {
        en
    } else {
        de
    }
}

fn recent_instances(app: &AppHandle) -> Vec<Instance> {
    // Only what can start (not with every mod loader yet).
    let recent =
        |g: State<GameState>| g.store().list().0.into_iter().filter(|i| Target::of(i).is_ok()).take(RECENT).collect();
    app.try_state::<GameState>().map(recent).unwrap_or_default()
}

fn build_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let menu = Menu::new(app)?;
    menu.append(&MenuItem::with_id(app, "open", text(app, "Launcher öffnen", "Open launcher"), true, None::<&str>)?)?;
    let recent = recent_instances(app);
    if !recent.is_empty() {
        menu.append(&PredefinedMenuItem::separator(app)?)?;
        for inst in recent {
            let label = menu_label(&format!("▶ {} ({})", inst.name, inst.game.minecraft));
            menu.append(&MenuItem::with_id(app, format!("play:{}", inst.id), label, true, None::<&str>)?)?;
        }
    }
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(app, "quit", text(app, "Beenden", "Quit"), true, None::<&str>)?)?;
    Ok(menu)
}

/// The tray icon with its menu. Clicking the icon opens the window. Menu clicks go to
/// [`handle_menu`], registered once in `lib.rs`: the tray builder would add it again each time.
pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let menu = build_menu(app)?;
    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .tooltip(dbl_core::brand::APP_NAME)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

/// After instances or the language changed: new menu.
pub fn refresh_tray(app: &AppHandle) {
    if let (Some(tray), Ok(menu)) = (app.tray_by_id(TRAY_ID), build_menu(app)) {
        let _ = tray.set_menu(Some(menu));
    }
}

pub fn handle_menu(app: &AppHandle, id: &str) {
    match id {
        "open" => show_main(app),
        // The game keeps running (it is its own process).
        "quit" => app.exit(0),
        other => {
            if let Some(uuid) = other.strip_prefix("play:").and_then(|s| Uuid::parse_str(s).ok()) {
                start_from_shell(app.clone(), uuid);
            }
        }
    }
}

pub fn show_main(app: &AppHandle) {
    // Opened again: the user does not want it to quit after the game any more.
    CLOSE_AFTER_GAMES.store(false, std::sync::atomic::Ordering::SeqCst);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Tauri has cleaned up for the end of the program (`cleanup_before_exit`), but it goes on.
pub fn come_back(app: &AppHandle) {
    if !has_tray(app) {
        if let Err(e) = setup_tray(app) {
            log::warn!("Tray: {e}");
        }
    }
    show_main(app);
}

/// Starts an instance from the tray or the command line. If that fails, the window opens and
/// shows why.
pub fn start_from_shell(app: AppHandle, id: Uuid) {
    tauri::async_runtime::spawn(async move {
        if let Err(e) = crate::game::start(app.clone(), id, None).await {
            crate::game::tell_failed_start(&app, Some(id), e);
            show_main(&app);
        }
    });
}

pub fn on_game_started(app: &AppHandle, behavior: LaunchBehavior) {
    let Some(w) = app.get_webview_window("main") else { return };
    match behavior {
        LaunchBehavior::KeepOpen => {}
        LaunchBehavior::Minimize => {
            let _ = w.minimize();
        }
        // Without a tray icon the window could never come back: minimize instead.
        LaunchBehavior::Tray if has_tray(app) => {
            let _ = w.hide();
        }
        LaunchBehavior::Tray => {
            let _ = w.minimize();
        }
    }
}

/// The window comes back when the last game ended (unless it was "keep open").
/// `crashed`: the game ended with an error; then the window always comes back (the cause
/// is shown there) instead of quitting.
pub fn on_game_ended(app: &AppHandle, behavior: LaunchBehavior, crashed: bool) {
    let others = app.try_state::<GameState>().is_some_and(|g| g.any_running());
    if others {
        return;
    }
    let window_away = app
        .get_webview_window("main")
        .is_none_or(|w| !w.is_visible().unwrap_or(true) || w.is_minimized().unwrap_or(false));
    let busy = app.try_state::<crate::downloads::DownloadsState>().is_some_and(|d| d.is_busy())
        || crate::import::is_running(app);
    if CLOSE_AFTER_GAMES.load(std::sync::atomic::Ordering::SeqCst) && window_away && !crashed && !busy {
        // The user wanted to close the launcher (and did not open it again); that happens now.
        app.exit(0);
    } else if behavior != LaunchBehavior::KeepOpen
        || crashed
        || CLOSE_AFTER_GAMES.load(std::sync::atomic::Ordering::SeqCst)
    {
        show_main(app);
    }
}

/// Closing the window while a game runs only hides it (log and play time keep working;
/// the tray brings it back). Otherwise the launcher quits normally.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    // Opened again (also through the task bar): it should stay open after the game.
    if let WindowEvent::Focused(true) = event {
        CLOSE_AFTER_GAMES.store(false, std::sync::atomic::Ordering::SeqCst);
    }
    if let WindowEvent::CloseRequested { api, .. } = event {
        let app = window.app_handle();
        let running = app.try_state::<GameState>().is_some_and(|g| g.any_running());
        if running {
            api.prevent_close();
            CLOSE_AFTER_GAMES.store(true, std::sync::atomic::Ordering::SeqCst);
            if has_tray(app) {
                let _ = window.hide();
            } else {
                let _ = window.minimize();
            }
        }
    }
}

/// `--launch <id or name>` from the arguments.
pub fn launch_arg(args: &[String]) -> Option<String> {
    let i = args.iter().position(|a| a == "--launch")?;
    args.get(i + 1).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Instance by id, or by name (case ignored) when exactly one has that name.
pub fn find_instance(list: &[Instance], wanted: &str) -> Option<Uuid> {
    if let Ok(id) = Uuid::parse_str(wanted) {
        return list.iter().find(|i| i.id == id).map(|i| i.id);
    }
    let matches: Vec<&Instance> = list.iter().filter(|i| i.name.eq_ignore_ascii_case(wanted)).collect();
    match matches.as_slice() {
        [one] => Some(one.id),
        _ => None,
    }
}

pub fn handle_launch_arg(app: &AppHandle, wanted: &str) {
    let list = app.try_state::<GameState>().map(|g| g.store().list().0).unwrap_or_default();
    match find_instance(&list, wanted) {
        Some(id) => start_from_shell(app.clone(), id),
        // Deleted since, only the shortcut is still there.
        None => {
            crate::game::tell_failed_start(app, None, dbl_instances::InstanceError::NotFound.into());
            show_main(app);
        }
    }
}

#[cfg_attr(all(unix, not(target_os = "macos"), not(test)), allow(dead_code))]
/// File name from an instance name: letters, digits, space, `-`, `_`, at most 48 characters.
fn safe_name(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' { c } else { '_' })
        .take(48)
        .collect();
    let s = s.trim().to_string();
    if s.is_empty() {
        "Minecraft".into()
    } else {
        s
    }
}

/// The program to start: inside an AppImage the real file is `$APPIMAGE`, not the mounted copy.
fn program() -> std::io::Result<PathBuf> {
    if let Some(p) = std::env::var_os("APPIMAGE") {
        return Ok(PathBuf::from(p));
    }
    std::env::current_exe()
}

#[cfg(windows)]
fn write_shortcut(desktop: &Path, inst: &Instance) -> Result<PathBuf, String> {
    let exe = program().map_err(|e| e.to_string())?;
    let path = desktop.join(format!("{}.lnk", shortcut_name(inst)));
    let mut link = mslnk::ShellLink::new(&exe).map_err(|e| e.to_string())?;
    link.set_arguments(Some(format!("--launch {}", inst.id)));
    link.set_name(Some(inst.name.clone()));
    link.create_lnk(&path).map_err(|e| e.to_string())?;
    Ok(path)
}

#[cfg(target_os = "macos")]
fn write_shortcut(desktop: &Path, inst: &Instance) -> Result<PathBuf, String> {
    use std::os::unix::fs::PermissionsExt;
    let exe = program().map_err(|e| e.to_string())?;
    // …/Darkbot Launcher.app/Contents/MacOS/darkbot-launcher → the .app bundle
    let bundle = exe.ancestors().nth(3).map(Path::to_path_buf).ok_or("kein App-Paket")?;
    let path = desktop.join(format!("{}.command", shortcut_name(inst)));
    // `-n`: a new process, so the arguments arrive (single instance passes them on).
    let script =
        format!("#!/bin/sh\nopen -n -a {} --args --launch {}\n", shell_quote(&bundle.display().to_string()), inst.id);
    std::fs::write(&path, script).map_err(|e| e.to_string())?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    Ok(path)
}

#[cfg(all(unix, not(target_os = "macos")))]
fn write_shortcut(desktop: &Path, inst: &Instance) -> Result<PathBuf, String> {
    use std::os::unix::fs::PermissionsExt;
    let exe = program().map_err(|e| e.to_string())?;
    let path = desktop.join(format!("darkbot-{}.desktop", inst.id));
    // Desktop entry: the name is one line without control characters; Exec quotes the path.
    let name: String = inst.name.chars().filter(|c| !c.is_control()).collect();
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName={name}\nComment=Minecraft {} mit dem Darkbot Launcher\nExec={} --launch {}\nTerminal=false\nCategories=Game;\n",
        inst.game.minecraft,
        desktop_exec_quote(&exe.display().to_string()),
        inst.id
    );
    std::fs::write(&path, entry).map_err(|e| e.to_string())?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    Ok(path)
}

/// `Name (1a2b3c4d)`: unique per instance, and never a reserved Windows name like `CON`.
#[cfg_attr(all(unix, not(target_os = "macos"), not(test)), allow(dead_code))]
fn shortcut_name(inst: &Instance) -> String {
    let id = inst.id.simple().to_string();
    format!("{} ({})", safe_name(&inst.name), &id[..8])
}

#[cfg(target_os = "macos")]
fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// `Exec=` value (freedesktop spec): first the argument quoting (in double quotes, `"`,
/// `` ` ``, `$`, `\` escaped with a backslash), then the key-file string escaping (every
/// backslash doubled) and `%` as `%%` (field codes).
#[cfg(any(test, all(unix, not(target_os = "macos"))))]
fn desktop_exec_quote(s: &str) -> String {
    let mut quoted = String::from("\"");
    for c in s.chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            quoted.push('\\');
        }
        quoted.push(c);
    }
    quoted.push('"');
    quoted.replace('\\', "\\\\").replace('%', "%%")
}

/// Puts a shortcut on the desktop that starts this instance directly.
#[tauri::command]
pub async fn instance_shortcut(
    app: AppHandle,
    state: State<'_, GameState>,
    id: String,
) -> Result<String, CommandError> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| CommandError { code: "INSTANCE_NOT_FOUND", message: "unbekannte Instanz".into() })?;
    let inst = state.store().load(&id)?;
    let desktop =
        app.path().desktop_dir().map_err(|e| CommandError { code: "SHORTCUT_FAILED", message: e.to_string() })?;
    let path = tokio::task::spawn_blocking(move || write_shortcut(&desktop, &inst))
        .await
        .map_err(|e| CommandError { code: "SHORTCUT_FAILED", message: e.to_string() })?
        .map_err(|message| CommandError { code: "SHORTCUT_FAILED", message })?;
    Ok(path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launch_argument_and_lookup() {
        let args: Vec<String> = ["launcher", "--launch", "Survival"].map(String::from).to_vec();
        assert_eq!(launch_arg(&args).as_deref(), Some("Survival"));
        assert_eq!(launch_arg(&["launcher".to_string(), "--launch".to_string()]), None);
        let a = Instance::new("Survival", "1.21", 0);
        let b = Instance::new("survival", "1.20", 0);
        let c = Instance::new("Creative", "1.20", 0);
        let list = vec![a.clone(), b, c.clone()];
        assert_eq!(find_instance(&list, "creative"), Some(c.id));
        assert_eq!(find_instance(&list, "Survival"), None, "two instances with this name: ambiguous");
        assert_eq!(find_instance(&list, &a.id.to_string()), Some(a.id));
        assert_eq!(find_instance(&list, &Uuid::new_v4().to_string()), None);
    }

    #[test]
    fn names_and_quoting() {
        assert_eq!(safe_name("My/World:1"), "My_World_1");
        assert_eq!(safe_name("  "), "Minecraft");
        // Path `/opt/a b/$x"y%` → quoted `"/opt/a b/\$x\"y%"` → in the file `"/opt/a b/\\$x\\"y%%"`
        assert_eq!(desktop_exec_quote("/opt/a b/$x\"y%"), "\"/opt/a b/\\\\$x\\\\\"y%%\"");
        let inst = Instance::new("CON", "1.21", 0);
        assert!(shortcut_name(&inst).starts_with("CON ("));
        assert_eq!(menu_label("a_b & c"), "a_b && c");
    }
}
