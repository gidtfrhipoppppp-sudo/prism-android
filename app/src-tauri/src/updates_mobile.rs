// Android update stubs. The app is updated through the Play Store / package manager; there is
// no self-updater on Android (the desktop updater can't replace an installed app).

use serde::Serialize;
use tauri::AppHandle;

use crate::commands::CmdResult;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub current: String,
    pub notes: Option<String>,
    /// Never: the store updates the app.
    pub can_install: bool,
}

#[tauri::command]
pub async fn check_update(_app: AppHandle) -> CmdResult<Option<UpdateInfo>> {
    // No checksum-verified release channel for Android yet; the store updates the app.
    Ok(None)
}

#[tauri::command]
pub async fn install_update(_app: AppHandle) -> CmdResult<()> {
    Err("Android updates through the app store, not from inside Prism".into())
}
