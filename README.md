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

> ⚠️ **Status: developer port / work in progress.** The core works — HTTP/FTP segmented downloads,
> resume, torrents, SQLite history, queues and scheduler, notifications. Some desktop-only pieces
> (browser integration, tray, self-updater, window material) are stubbed out on Android. The UI is
> the desktop layout running in a phone-sized WebView; a proper mobile layout is the main
> remaining work. Build artifacts come from the
> [GitHub Actions "Android build" workflow](https://github.com/gidtfrhipoppppp-sudo/prism-android/actions).
> APKs are **debug-signed** — install with "unknown sources" enabled.

## What works on Android (v1)

| Feature | Status |
| --- | --- |
| HTTP(S)/FTP segmented downloads, dynamic segmentation, resume, speed limits | ✅ (the whole `prism-engine`) |
| BitTorrent / magnet links (`librqbit`) | ✅ |
| Download list, categories, queues, scheduler, grabber, site batch | ✅ (UI-agnostic `prism-core`) |
| Notifications (download complete/failed) | ✅ (Android notifications) |
| Video downloading (yt-dlp / ffmpeg) | ⚠️ compiled, but needs Android builds of `yt-dlp` + `ffmpeg`; not bundled yet |
| Browser integration (native messaging host) | ❌ Android stub — use **Share → Prism** |
| System tray, mini window, drop zone, autostart | ❌ Android stub — no-ops |
| In-app updates | ❌ Android stub — update through the app store |
| Window material / system title bar | ❌ Android stub |
| Play Store packaging | ⏳ not done (no signing setup yet) |

## Build the APK

### Via GitHub Actions (easiest)

Push to this repository — the [`.github/workflows/android.yml`](.github/workflows/android.yml)
workflow builds an **aarch64 release APK**, signs it with an Android debug key, and
uploads it as an artifact. Trigger it manually from
the *Actions* tab (`workflow_dispatch`) if you only want the artifact.

### Locally

Prerequisites: Node 20, JDK 17, Android SDK + NDK 26, Rust with the
`aarch64-linux-android` target (or your device's ABI).

```sh
git clone https://github.com/gidtfrhipoppppp-sudo/prism-android
cd prism-android

npm ci --prefix app

# Generate the Android icons (from the 512px source icon), then the Gradle project.
# Tauri merges `src-tauri/tauri.android.conf.json` automatically for Android targets,
# so no extra flags are needed.
cd app/src-tauri && npx tauri icon icons/icon.png && cd ..

npx tauri android init
npx tauri android build --apk --target aarch64   # add --target armv7/i686/x86_64 for other ABIs

# The unsigned APK lands in:
#   app/src-tauri/gen/android/app/build/outputs/apk/universal/release/
```

### Release signing

The workflow signs the release APK with the Android debug key, so the artifact is installable. For a release APK,
create a keystore (`keytool -genkey -v -keystore release.keystore -alias prism -keyalg RSA -keysize 2048 -validity 10000`),
add it and its password as GitHub secrets (`KEYSTORE`, `KEYSTORE_PASSWORD`, `KEY_ALIAS`,
`KEY_PASSWORD`), and point the Gradle `release` signingConfig at them.

## Porting notes

The port keeps the upstream source tree and adds an Android path beside it:

- **`app/src-tauri/src/lib.rs`** — the app was a binary; Tauri mobile needs a `cdylib` with a
  `tauri::mobile_entry_point`, so the shell moved from `main.rs` into `lib.rs` (`main.rs` is now a
  thin wrapper). Desktop-only plugins (single-instance, updater, process, autostart,
  window-state, global-shortcut) are `cfg`'d out of Android builds.
- **`app/src-tauri/src/*_mobile.rs`** — Android implementations of the desktop shell modules:
  `windows` (Android has one webview; dialogs are SPA hash routes the webview navigates to),
  `tray`, `updates`, `integration` (browser host).
- **`app/src-tauri/tauri.android.conf.json`** — the mobile config (single `main` window, `apk`
  target, no sidecars/resources, `connect-src` for `http://tauri.localhost`). Tauri merges this
  automatically for Android builds (platform-specific config).
- **`crates/prism-core/src/platform.rs`** — an Android `imp` (power/keep-awake/wake timers are
  unsupported on the port).
- **`crates/prism-core/src/paths.rs`** — no `$HOME` on Android; the shell sets `PRISM_DATA_DIR`
  to the app's data directory before the core starts.
- The UI hides desktop-only settings on mobile (`IS_MOBILE` in `app/src/lib/platform.ts`).

## Credit

Prism is by **Jan Sechovec and contributors** —
[FortoGraphy/prism-download-manager](https://github.com/FortoGraphy/prism-download-manager)
(MIT). This repository is an independent port of that codebase; all trademarks belong to their
owners. Upstream feature ideas, issues and PRs should go to the
[upstream repository](https://github.com/FortoGraphy/prism-download-manager).

## License

[MIT](LICENSE) for Prism's own code. Bundled and downloaded components keep their own licenses
— see [`THIRD_PARTY.md`](THIRD_PARTY.md).
