//! Android browser-integration stubs. There is no browser native-messaging host on Android;
//! links can be handed to Prism through "Share" / the Android intent system instead. The
//! functions keep their desktop signatures so `commands.rs` compiles unchanged.

use std::path::PathBuf;
use tauri::AppHandle;

const CHROME_EXTENSION_ID: &str = "mmcdeiglkbfbicdjboocmhehodogilfl";
const FIREFOX_EXTENSION_ID: &str = "prism-download-manager";

pub fn register() -> Result<serde_json::Value, String> {
    Err("browser integration is not available on Android".into())
}

pub fn status() -> serde_json::Value {
    serde_json::json!({
        "hostExists": false,
        "hostPath": "",
        "browsers": [],
        "extensionId": CHROME_EXTENSION_ID,
        "firefoxExtensionId": FIREFOX_EXTENSION_ID,
    })
}

pub fn extension_dir(_app: &AppHandle) -> Option<PathBuf> {
    None
}

pub fn extension_folder(_app: &AppHandle, _firefox: bool) -> Option<PathBuf> {
    None
}

pub fn refresh_extension_copies(_app: &AppHandle) {}

pub fn open_browser(_browser: &str) -> Result<(), String> {
    Err("browser integration is not available on Android".into())
}

pub fn store_url(_browser: &str) -> &'static str {
    "https://prismdl.site"
}

pub fn open_extension_store(_browser: &str) -> Result<(), String> {
    Err("browser integration is not available on Android".into())
}
