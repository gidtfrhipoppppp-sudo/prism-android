//! Android window handling.
//!
//! Android runs one webview (the activity); Tauri can't open extra windows there. Every dialog
//! is the same SPA with a hash route, so "opening a window" navigates the single webview to
//! that route, and "closing" navigates back to the main view. The desktop-only window state
//! (position, size, decorations, tray interplay) has no meaning here.

use prism_core::manager::Core;
use prism_core::model::{DownloadItem, Progress};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Manager};

/// Whether the main window should be visible once its page painted (the webview is already
/// shown with the activity; the UI may still show itself again).
pub const SHOW_ON_CREATE: bool = false;

/// Windows remember dialog positions; Android has no free-floating dialogs to remember.
pub const REMEMBER_POSITION: &[&str] = &[];

/// Set once the user opens the main window (see `commands::main_window_starts_visible`).
pub static MAIN_WANTED: AtomicBool = AtomicBool::new(false);

/// Navigate the single webview to a hash route (`/capture/abc`, `/tools`, …).
fn navigate(app: &AppHandle, route: &str) -> tauri::Result<()> {
    let Some(main) = app.get_webview_window("main") else {
        return Err(tauri::Error::WindowNotFound);
    };
    let mut url = main.url()?;
    url.set_fragment(Some(route));
    main.navigate(url)
}

/// Open (navigate to) a dialog view for `kind` with an optional entity id.
pub fn open(app: &AppHandle, kind: &str, id: Option<&str>) -> tauri::Result<()> {
    let route = match id {
        Some(id) => format!("/{kind}/{id}"),
        None => format!("/{kind}"),
    };
    navigate(app, &route)
}

/// How many windows of a per-download `kind` are open. There is only one webview: the dialog is
/// either shown or not, so this always reports none (the desktop caps are about windows).
pub fn count(_app: &AppHandle, _kind: &str) -> usize {
    0
}

pub fn open_details(app: &AppHandle, id: &str) -> tauri::Result<()> {
    open(app, "details", Some(id))
}

/// The auto-opened progress popup: on Android the details view is shown the same way.
pub fn open_progress(app: &AppHandle, id: &str) -> tauri::Result<()> {
    open(app, "progress", Some(id))
}

pub fn close_progress(_app: &AppHandle, _id: &str) {}

/// The Tools window (one view; an open one just navigates again).
pub fn open_tools(app: &AppHandle, request: &serde_json::Value) -> tauri::Result<()> {
    let tab = match request.get("tab").and_then(|t| t.as_str()) {
        Some("shrink") => "shrink",
        _ => "convert",
    };
    navigate(app, &format!("/tools/{tab}"))
}

/// The Prism Send view.
pub fn open_send(app: &AppHandle, _paths: Vec<std::path::PathBuf>) -> tauri::Result<()> {
    navigate(app, "/send")
}

/// Closes a dialog: back to the main view.
pub fn dispose(window: &tauri::WebviewWindow) {
    if let Ok(mut url) = window.url() {
        url.set_fragment(Some("/"));
        let _ = window.navigate(url);
    }
}

pub fn toggle_mini(_app: &AppHandle) -> tauri::Result<bool> {
    Ok(false)
}

pub fn toggle_dropzone(_app: &AppHandle) -> tauri::Result<bool> {
    Ok(false)
}

/// The main window is the activity: it is always there (the system can pause the app).
pub fn show_main(app: &AppHandle) {
    MAIN_WANTED.store(true, Ordering::SeqCst);
    let _ = app;
}

pub fn main_is_open(_app: &AppHandle) -> bool {
    true
}

pub fn release_main_later(_app: &AppHandle) {}

pub fn update_dock(_app: &AppHandle, _main_open: bool) {}

pub fn apply_zoom(_app: &AppHandle, _zoom: f64) {}

/// Never replace the webview because of a title bar change (there is no title bar).
pub fn match_main_title_bar(_app: &AppHandle, _show: bool) -> bool {
    false
}

pub fn restore_main(_app: &AppHandle, _main: &tauri::WebviewWindow) {}

/// Every view keeps its label as its window-state key (there is no saved window state).
pub fn state_label(label: &str) -> &str {
    label
}

/// Android has one webview; window titles come from the system, not from per-download windows.
#[derive(Default)]
pub struct DownloadTitles;

impl DownloadTitles {
    pub fn progress(&mut self, _app: &AppHandle, _core: &Core, _list: &[Progress]) {}
    pub fn item(&mut self, _app: &AppHandle, _item: &DownloadItem) {}
}
