//! Android tray stubs. There is no system tray on Android; every function is a no-op so the
//! desktop call sites (`lib.rs`, `commands.rs`) compile unchanged.

use tauri::{AppHandle, Manager};

pub const TRAY_ID: &str = "prism-tray";

pub fn create(_app: &AppHandle) -> tauri::Result<()> {
    Ok(())
}

pub fn sync_visibility(_app: &AppHandle, _hidden: bool) {}

pub fn refresh(_app: &AppHandle) {}

pub fn relabel(_app: &AppHandle) {}

pub fn update(_app: &AppHandle, _active: usize, _speed: u64, _icon_changed: bool) {}
