//! Tauri commands for Java: list runtimes and check a path. Logic lives in `dbl-java`.

use std::path::PathBuf;

use dbl_download::Os;
use dbl_java::{probe, JavaInfo};
use serde::Serialize;
use tauri::State;

use crate::downloads::{CommandError, DownloadsState, JavaView};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaListView {
    /// Installed by the launcher (ready to use).
    installed: Vec<JavaView>,
    /// Found on this computer (JAVA_HOME, PATH, usual folders).
    detected: Vec<JavaInfo>,
}

#[tauri::command]
pub async fn java_list(state: State<'_, DownloadsState>) -> Result<JavaListView, CommandError> {
    let java = state.java()?;
    let installed = tokio::task::spawn_blocking(move || java.installed())
        .await
        .map_err(|e| CommandError { code: "error", message: e.to_string() })?;
    let detected = dbl_java::detect::detect(&Os::current()).await;
    Ok(JavaListView { installed: installed.iter().map(JavaView::from).collect(), detected })
}

/// Checks a Java path the user picked: it must be named `java`/`java.exe`/`javaw.exe`,
/// and is then run once with `-XshowSettings:properties -version` (no shell).
#[tauri::command]
pub async fn java_probe(path: String) -> Result<JavaInfo, CommandError> {
    let p = PathBuf::from(path.trim());
    if !probe::is_java_binary(&p) {
        return Err(dbl_java::JavaError::NotFound(p.display().to_string()).into());
    }
    Ok(probe::probe(&p).await?)
}
