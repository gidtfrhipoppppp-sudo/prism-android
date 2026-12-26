<p align="center">
  <img src="assets/brand/png/app-icon-256.png" width="120" alt="Prism">
</p>

<h1 align="center">Prism for Android</h1>

<p align="center">
  <b>One beam. Many rays — now in your pocket.</b><br>
  An Android port of <a href="https://github.com/FortoGraphy/prism-download-manager">Prism</a>,
  the fast, open-source download manager for Windows, macOS and Linux.
</p>

<p align="center">
  <a href=".github/workflows/android.yml"><img alt="Android build" src="https://img.shields.io/github/actions/workflow/status/gidtfrhipoppppp-sudo/prism-android/android.yml?style=flat-square"></a>
  <a href="LICENSE"><img alt="MIT License" src="https://img.shields.io/badge/license-MIT-2ecc71?style=flat-square"></a>
  <img alt="Platform: Android" src="https://img.shields.io/badge/Android-3DDC84?style=flat-square">
</p>

Prism splits every download into up to **32 parallel connections**, keeps them all busy until the
last byte, and survives crashes and interruptions. This repository ports that engine and UI to
**Android** as a [Tauri 2](https://tauri.app/) mobile app: the same Rust engine, the same React
UI, running in the system WebView.

> ⚠️ **Status: Android port.** The core download engine and the main UI work on Android
> (minSdk 24 / Android 7+). Desktop-only features without an Android counterpart are either
> replaced by Android integrations (Share/Open with, system file picker, FileProvider, runtime
> permissions) or hidden/stubbed as listed below. Build artifacts come from the
> [GitHub Actions "Android build" workflow](https://github.com/gidtfrhipoppppp-sudo/prism-android/actions)
> as a debug-signed release APK for `aarch64` (install with "unknown sources" enabled).

## What works on Android

| Feature | Status |
| --- | --- |
| HTTP(S)/FTP segmented downloads, dynamic segmentation, resume, speed limits | ✅ the whole `prism-engine` |
| BitTorrent / magnet links (`librqbit`) | ✅ |
| Download list, categories, queues, scheduler, site grabber, site batch | ✅ (`prism-core` + SPA routes) |
| Notifications (download complete/failed) | ✅ runtime `POST_NOTIFICATIONS` permission requested on startup / when enabled |
| Downloads into shared storage | ✅ grant **All files access** in Settings › Downloads (public `Download/Prism`); without it downloads use the app's own folder |
| In-app folder picker | ✅ Android has no dialog-plugin directory picker, so Settings/Onboarding show a folder modal with a path field and quick choices |
| Import/export (download list, settings, diagnostics, custom sounds) | ✅ system file picker gives `content://` URIs; Prism reads/writes them through `ContentResolver` |
| Open finished files and "Show in folder" | ✅ `FileProvider` `content://` URIs with a system chooser / document-folder view |
| Share / Open with | ✅ share links (`text/plain`), magnet links, or `.torrent` files to Prism (handled in-app through `RunEvent::Opened`) |
| Clipboard copy/paste | ✅ Android `ClipboardManager` bridge (background clipboard watching is desktop-only and hidden on Android) |
| Video downloading (yt-dlp / ffmpeg) | ❌ not usable on Android yet — no Android builds of `yt-dlp`/`ffmpeg` are bundled; Video settings are hidden |
| Browser integration (native messaging host) | ❌ Android stub — use **Share → Prism** |
| System tray, mini window, drop zone, autostart | ❌ Android stub — no-ops and hidden in Settings |
| In-app updates | ❌ Android stub — update through the app store; update checks are hidden |
| Antivirus scanning, MCP/CLI helper, global keyboard shortcuts | ❌ desktop-only tools, hidden on Android |
| Window material / system title bar / tray icon | ❌ Android stub |
| Play Store packaging / release signing | ⏳ not done (artifact is debug-signed for sideloading) |

### Storage, permissions and paths on Android

- **App data** (SQLite database, logs, settings) lives in the app-private directory
  `/data/user/0/dev.prism.manager` (resolved at runtime from `app_data_dir()` and published to
  `prism-core`). Logs are in `.../logs/prism-YYYY-MM-DD.log`.
- **Downloads** default to the app-specific external folder
  `Android/data/dev.prism.manager/files/Download/Prism` (or an internal fallback if external
  storage is unavailable) until broad storage access is granted.
- **All files access** (`MANAGE_EXTERNAL_STORAGE` on Android 11 / API 30+, legacy
  `READ/WRITE_EXTERNAL_STORAGE` on API 24–29) lets Prism use the shared public folder
  `Download/Prism` (`Environment.getExternalStoragePublicDirectory(DIRECTORY_DOWNLOADS)`).
  Settings › Downloads shows the current folder, a **Grant access** button that opens the
  system screen, and the known folder paths. Once access is granted, a default folder that was
  never changed by hand automatically moves from the app folder to the shared `Download/Prism`.
  You can also pick another folder in the in-app folder modal. Without All files access, paths
  outside Prism's app folders may not be writable.
- The system picker's `content://` URIs are resolved for `.torrent` files, sound files,
  download-list/settings imports and exports (temporary zip for diagnostics).
- Opening files/folders and "Show in folder" use a `FileProvider` (`${applicationId}.fileprovider`)
  with read grants; folders in shared storage open through the system documents UI, while files
  in private storage fall back to opening the file itself.

## Build the APK

### Via GitHub Actions (easiest)

Push to `main` or run the workflow manually (`workflow_dispatch`). The
[`.github/workflows/android.yml`](.github/workflows/android.yml) workflow:

1. initializes the Android project (`npx tauri android init`),
2. runs `.github/scripts/patch-android-manifest.py` to add the storage/notification permissions,
   the `FileProvider`, `res/xml/file_paths.xml` and the Share/Open-with intent filters to the
   generated manifest (Tauri regenerates `gen/android`, so this is done on every CI build),
3. builds an **aarch64 release APK** (`npx tauri android build --apk --target aarch64`),
4. signs it with the repository's debug-only keystore (`.github/android-debug.p12`, fixed
   signature so later builds update the installed app in place) — so it is directly installable,
5. uploads the artifact **`prism-android-apk`** as `prism-android-debug-signed.apk`.

### Locally

Prerequisites: Node 20+, JDK 17, Android SDK + NDK 26, Rust with the
`aarch64-linux-android` target.

```sh
git clone https://github.com/gidtfrhipoppppp-sudo/prism-android
cd prism-android

npm ci --prefix app

# Generate the Android icons (from the 512px source icon), then the Gradle project.
# Tauri merges `src-tauri/tauri.android.conf.json` automatically for Android targets.
cd app/src-tauri && npx tauri icon icons/icon.png && cd ..

npx tauri android init
python3 .github/scripts/patch-android-manifest.py
npx tauri android build --apk --target aarch64   # add --target armv7/i686/x86_64 for other ABIs
```

The unsigned APK lands in
`app/src-tauri/gen/android/app/build/outputs/apk/universal/release/`; the CI artifact is the
debug-signed copy in the workflow run.

### Release signing

The workflow signs the sideload APK with `.github/android-debug.p12` — a debug-only key
(alias `androiddebugkey`, password `android`) committed on purpose so consecutive CI builds
keep the same signature and update in place. It is not a Play Store/release key.

For a proper release APK, create a private keystore
(`keytool -genkey -v -keystore release.keystore -alias prism -keyalg RSA -keysize 2048 -validity 10000`),
keep it out of the repository, and replace the signing step with your own keystore (or Gradle
`release` signingConfig) and CI secrets (`KEYSTORE`, `KEYSTORE_PASSWORD`, `KEY_ALIAS`,
`KEY_PASSWORD`).

## Porting notes

The port keeps the upstream source tree and adds an Android side beside it:

- **`app/src-tauri/src/lib.rs`** — the app was a binary; Tauri mobile needs a `cdylib` with a
  `tauri::mobile_entry_point`, so the shell moved from `main.rs` into `lib.rs` (`main.rs` is now a
  thin wrapper). Desktop-only plugins (single-instance, updater, process, autostart,
  window-state, global-shortcut) are `cfg`'d out of Android builds. On Android `RunEvent::Opened`
  receives Share/Open-with intents; startup sets `PRISM_DATA_DIR`, initializes logging and
  refreshes the download folder from the current storage permission.
- **`app/src-tauri/src/android.rs`** — JNI bridge: storage permission status/request and download
  paths (`PRISM_DOWNLOAD_DIR`), `content://` file read/write/display-name, `FileProvider`
  open/reveal with system chooser, clipboard, and (from JS) notification permission requests.
- **`app/src-tauri/src/*_mobile.rs`** — Android implementations of the desktop shell modules:
  `windows` (one webview; dialogs are SPA hash routes the webview navigates to), `tray`,
  `updates`, `integration` (browser host).
- **`app/src-tauri/tauri.android.conf.json`** — the mobile config (single `main` window, no
  bundled sidecars/resources, `connect-src` for `http://tauri.localhost`, minSdk 24). Tauri merges
  it automatically for Android builds; the workflow passes `--apk` to build the APK.
- **`app/src-tauri/capabilities/mobile.json`** — Android capability (dialog, notification,
  opener, window permissions).
- **`crates/prism-core/src/platform.rs`** — an Android `imp` (power/keep-awake/wake timers are
  unsupported on the port).
- **`crates/prism-core/src/paths.rs`** — no `$HOME` on Android; the shell sets `PRISM_DATA_DIR`
  to the app's data directory and `PRISM_DOWNLOAD_DIR` to the current default download folder.
  Android TLS uses the bundled `webpki-roots` with `aws-lc-rs` instead of the platform verifier.
- **`app/src/lib/paths.ts` / `platform.ts` / `win.ts` / `views/AndroidFolderPicker.tsx`** — UI
  hides desktop-only settings (`IS_MOBILE`), uses the in-app folder modal on Android, and
  requests notification/storage permissions through the runtime APIs.
- **`.github/scripts/patch-android-manifest.py`** — idempotent post-`tauri android init` patch
  for permissions, `requestLegacyExternalStorage`, `FileProvider`, `res/xml/file_paths.xml`, and
  the Share/Open-with intent filters.

## Credit

Prism is by **Jan Sechovec and contributors** —
[FortoGraphy/prism-download-manager](https://github.com/FortoGraphy/prism-download-manager)
(MIT). This repository is an independent port of that codebase; all trademarks belong to their
owners. Upstream feature ideas, issues and PRs should go to the
[upstream repository](https://github.com/FortoGraphy/prism-download-manager).

## License

[MIT](LICENSE) for Prism's own code. Bundled and downloaded components keep their own licenses
— see [`THIRD_PARTY.md`](THIRD_PARTY.md).
