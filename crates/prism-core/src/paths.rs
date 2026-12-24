//! Well-known locations of Prism's per-user data.
//!
//! The layout must stay in sync with `prism-native-host`, which reads `ipc.json`
//! from the same directory to find the running app.

use std::path::PathBuf;

/// Environment variable that overrides the data directory (tests, portable mode).
pub const DATA_DIR_ENV: &str = "PRISM_DATA_DIR";

/// Per-user application data directory.
///
/// * Windows: `%APPDATA%\Prism`
/// * Linux:   `$XDG_DATA_HOME/prism` (default `~/.local/share/prism`)
/// * macOS:   `~/Library/Application Support/Prism`
///
/// A `portable.txt` file next to the executable switches to `<exe dir>/data`.
pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os(DATA_DIR_ENV) {
        return PathBuf::from(dir);
    }
    if let Some(portable) = portable_dir() {
        return portable;
    }
    #[cfg(target_os = "android")]
    {
        // Android has no `$HOME`, `%APPDATA%` or XDG dirs, and the app's working directory is
        // `/` (not writable). The shell sets `PRISM_DATA_DIR` to the app's data folder before
        // the core starts; without it there is no safe place, so refuse to guess.
        PathBuf::from(".")
    }
    #[cfg(not(target_os = "android"))]
    {
        let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
        if cfg!(target_os = "linux") {
            base.join("prism")
        } else {
            base.join("Prism")
        }
    }
}

fn portable_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    dir.join("portable.txt").exists().then(|| dir.join("data"))
}

pub fn database_path() -> PathBuf {
    data_dir().join("prism.db")
}

pub fn ipc_file() -> PathBuf {
    data_dir().join("ipc.json")
}

pub fn logs_dir() -> PathBuf {
    data_dir().join("logs")
}

/// Directory for managed tools (yt-dlp, ffmpeg).
pub fn tools_dir() -> PathBuf {
    data_dir().join("tools")
}

/// Android: folder chosen by the shell from the storage permission state (public Download/Prism
/// when All files access is granted, the app's external Download folder otherwise).
#[cfg(target_os = "android")]
pub const DOWNLOAD_DIR_ENV: &str = "PRISM_DOWNLOAD_DIR";

/// Default folder for finished downloads (`~/Downloads/Prism` style is avoided:
/// IDM users expect category sub-folders directly under Downloads).
pub fn default_download_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    {
        if let Some(dir) = std::env::var_os(DOWNLOAD_DIR_ENV)
            && !dir.is_empty()
        {
            return PathBuf::from(dir);
        }
        data_dir().join("Downloads")
    }
    #[cfg(not(target_os = "android"))]
    {
        dirs::download_dir()
            .or_else(|| dirs::home_dir().map(|h| h.join("Downloads")))
            .unwrap_or_else(|| PathBuf::from("."))
    }
}

pub fn ensure_dirs() -> std::io::Result<()> {
    std::fs::create_dir_all(data_dir())?;
    std::fs::create_dir_all(logs_dir())?;
    std::fs::create_dir_all(tools_dir())?;
    Ok(())
}
