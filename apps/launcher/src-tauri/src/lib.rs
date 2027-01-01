//! Tauri-Hülle des Darkbot Launchers. Hier steht nur Verdrahtung: Fenster, Tray, Befehle.
//! Die eigentliche Arbeit liegt in den `dbl-*`-Bausteinen unter `crates/`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

mod accounts;
mod capes;
mod companion;
mod content;
mod darkbot;
mod downloads;
mod game;
mod import;
mod java;
mod keychain;
mod link;
mod pictures;
mod profile;
mod settings;
mod shell;
mod skins;
mod storage;
mod updater;

use std::sync::Arc;

use dbl_core::brand;
use dbl_core::paths::DataDirs;
use serde::Serialize;
use tauri::Manager;

/// Grunddaten für Über-Seite und Ladebildschirm.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    name: &'static str,
    id: &'static str,
    version: &'static str,
    user_agent: String,
}

#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo { name: brand::APP_NAME, id: brand::APP_ID, version: brand::VERSION, user_agent: brand::user_agent() }
}

/// An error inside the window: without this nobody could tell later why a click did nothing.
#[tauri::command]
fn ui_error(message: String) {
    let line: String = message.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(1500).collect();
    log::error!("Oberfläche: {line}");
}

/// Datenordner bestimmen: neben der ausführbaren Datei, wenn dort `portable.txt` liegt
/// (portabler Modus), sonst `~/.darkbot-launcher`.
fn data_dirs(app: &tauri::App) -> Result<DataDirs, Box<dyn std::error::Error>> {
    let home = app.path().home_dir()?;
    let exe_dir = std::env::current_exe()?.parent().map(std::path::Path::to_path_buf).unwrap_or_else(|| home.clone());
    let portable = exe_dir.join("portable.txt").is_file();
    Ok(DataDirs::resolve(&home, &exe_dir, portable))
}

pub fn run() {
    // First: a second start (shortcut, `--launch`) goes to the running launcher.
    let mut builder =
        tauri::Builder::default().plugin(tauri_plugin_single_instance::init(
            |app, argv, _cwd| match shell::launch_arg(&argv) {
                Some(wanted) => shell::handle_launch_arg(app, &wanted),
                None => shell::show_main(app),
            },
        ));
    // Updates only in release builds with a key (see updater.rs).
    if let Some(p) = updater::plugin() {
        builder = builder.plugin(p);
    }
    let result = builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .register_asynchronous_uri_scheme_protocol(pictures::SCHEME, pictures::handle)
        .on_window_event(shell::on_window_event)
        .on_menu_event(|app, event| shell::handle_menu(app, event.id().as_ref()))
        .setup(|app| {
            let dirs = data_dirs(app)?;
            // Launcher log: logs/launcher.log, at most 2 MB, the last 5 kept. Only events and error
            // codes are written there, never tokens.
            // A log folder that cannot be written must not stop the launcher.
            let log_plugin = app.handle().plugin(
                tauri_plugin_log::Builder::new()
                    .targets([
                        tauri_plugin_log::Target::new(tauri_plugin_log::TargetKind::Folder {
                            path: dirs.logs(),
                            file_name: Some("launcher".into()),
                        }),
                        tauri_plugin_log::Target::new(tauri_plugin_log::TargetKind::Stdout),
                    ])
                    .level(log::LevelFilter::Info)
                    // Libraries that talk to servers: only warnings (never request details).
                    .level_for("reqwest", log::LevelFilter::Warn)
                    .level_for("tauri_plugin_updater", log::LevelFilter::Warn)
                    .max_file_size(2_000_000)
                    .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepSome(5))
                    .build(),
            );
            if let Err(e) = log_plugin {
                eprintln!("Log-Datei nicht verfügbar: {e}");
            }
            log::info!(
                "{} {} startet ({} {})",
                brand::APP_NAME,
                brand::VERSION,
                std::env::consts::OS,
                std::env::consts::ARCH
            );
            // Before anything of a new version touches the profiles.
            match profile::backup_before_new_version(&dirs.root, brand::VERSION) {
                Ok(true) => log::info!("Profile und Einstellungen gesichert"),
                Ok(false) => {}
                Err(e) => log::warn!("Sicherung vor der neuen Version: {e}"),
            }
            app.manage(settings::SettingsState::load(dirs.settings_file()));
            let dirs_root = dirs.root.clone();
            app.manage(updater::UpdateState::new());
            let keychain = Arc::new(keychain::Keychain::default());
            app.manage(accounts::AccountsState::new(dirs.accounts_file(), keychain.clone()));
            accounts::refresh_in_background(app.handle().clone());
            app.manage(darkbot::DarkbotState::new(dirs.darkbot_file(), keychain));
            darkbot::refresh_in_background(app.handle().clone());
            let game = game::GameState::new(dirs.clone());
            // Copies that were interrupted last time. Listed now, before a new one can start.
            let leftovers = game.store().unfinished();
            if !leftovers.is_empty() {
                log::info!("{} unfertige Kopien werden entfernt", leftovers.len());
                tauri::async_runtime::spawn_blocking(move || {
                    for dir in leftovers {
                        if let Err(e) = dbl_instances::discard(&dir) {
                            log::warn!("{}: {e}", dir.display());
                        }
                    }
                });
            }
            app.manage(game);
            app.manage(import::ImportState::default());
            app.manage(content::ContentState::new());
            app.manage(capes::Capes::new(&dirs));
            app.manage(downloads::DownloadsState::new(dirs));
            // A tray icon is optional (some Linux desktops have none).
            if let Err(e) = shell::setup_tray(app.handle()) {
                eprintln!("Tray nicht verfügbar: {e}");
            }
            updater::start_background(app.handle().clone());
            let args: Vec<String> = std::env::args().collect();
            let after_update = updater::take_restart_marker(&dirs_root);
            if let Some(wanted) = shell::launch_arg(&args).filter(|_| !after_update) {
                shell::handle_launch_arg(app.handle(), &wanted);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            ui_error,
            companion::companion_versions,
            accounts::accounts_list,
            accounts::account_login_browser,
            accounts::account_login_device,
            accounts::account_login_cancel,
            accounts::account_login_open_browser,
            accounts::account_open_help,
            accounts::account_refresh,
            accounts::account_set_active,
            accounts::account_remove,
            darkbot::darkbot_state,
            darkbot::darkbot_login_browser,
            darkbot::darkbot_login_code,
            darkbot::darkbot_login_second,
            darkbot::darkbot_login_confirm,
            darkbot::darkbot_login_cancel,
            darkbot::darkbot_login_open_browser,
            darkbot::darkbot_open_page,
            darkbot::darkbot_logout,
            darkbot::darkbot_keychain_retry,
            darkbot::darkbot_overview,
            darkbot::darkbot_messages,
            darkbot::darkbot_messages_read,
            darkbot::darkbot_devices,
            darkbot::darkbot_device_end,
            downloads::versions_list,
            downloads::version_install,
            downloads::version_install_cancel,
            downloads::instance_install,
            downloads::loader_versions,
            java::java_list,
            java::java_probe,
            game::instances_list,
            game::instance_create,
            game::instance_needs_files,
            game::instance_delete,
            game::game_launch,
            game::game_stop,
            game::game_running,
            game::game_failed_start,
            game::game_log_upload,
            game::game_log_open,
            settings::settings_get,
            settings::settings_update,
            settings::settings_file_existed,
            shell::instance_shortcut,
            game::instance_get,
            game::instance_update,
            game::instance_duplicate,
            game::instance_export,
            game::instance_import,
            game::instance_open_folder,
            game::system_memory,
            content::content_list,
            content::content_identify,
            content::content_set_enabled,
            content::content_remove,
            content::content_restore,
            content::content_add_files,
            content::content_add_missing,
            content::content_install,
            content::content_targets,
            content::content_updates,
            content::content_take,
            content::mods_search,
            content::mods_versions,
            content::mods_projects,
            content::mods_open_page,
            content::pack_check,
            content::pack_import,
            content::pack_install,
            skins::wardrobe_get,
            skins::skin_wear,
            skins::skin_reset,
            skins::cape_wear,
            capes::capes_list,
            capes::cape_add,
            capes::own_cape_wear,
            capes::cape_rename,
            capes::cape_favourite,
            capes::cape_delete,
            capes::cape_restore,
            capes::cape_template_save,
            skins::skins_list,
            skins::skin_add_file,
            skins::skin_add_worn,
            skins::skin_change,
            skins::skin_delete,
            skins::skin_restore,
            profile::worlds_list,
            profile::world_backup,
            profile::world_delete,
            profile::world_restore,
            profile::shots_list,
            profile::shots_all,
            profile::shot_delete,
            profile::shot_restore,
            profile::logs_list,
            profile::log_read,
            profile::files_list,
            profile::files_open,
            profile::picture_read,
            pictures::background_set,
            profile::instance_picture_set,
            profile::trash_list,
            profile::trash_restore,
            profile::trash_purge,
            import::import_scan,
            import::import_run,
            import::import_cancel,
            storage::storage_usage,
            storage::storage_open_folder,
            storage::storage_clear_cache,
            storage::storage_empty_trash,
            updater::update_status,
            updater::update_check,
            updater::update_install,
            updater::update_whats_new,
        ])
        .build(tauri::generate_context!())
        .map(|app| {
            app.run(|handle, event| {
                darkbot::on_run_event(handle, &event);
                updater::on_run_event(handle, &event);
            })
        });
    if let Err(err) = result {
        // Kein unwrap: Fehler verständlich ausgeben und mit Fehlercode beenden.
        eprintln!("{} konnte nicht starten: {err}", brand::APP_NAME);
        std::process::exit(1);
    }
}
