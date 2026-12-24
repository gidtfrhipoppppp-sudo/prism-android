// Current-window controls. All are no-ops outside Tauri (browser preview).

import { create } from "zustand";
import { api, inTauri } from "./api";
import { parseRoute } from "./route";
import { IS_MOBILE } from "./platform";
import { demoHost } from "./demoHost";

async function current() {
  if (!inTauri) return null;
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  return getCurrentWindow();
}

export const win = {
  show: async () => {
    const w = await current();
    if (w) {
      await w.show();
      await w.setFocus();
    }
  },
  /** Closes this window for good (dialogs are destroyed, not kept hidden); the main window
   * goes through the normal close request (to the tray, if enabled). */
  close: async () => {
    demoHost()?.close(window);
    if (IS_MOBILE && parseRoute(location.hash).name !== "main") {
      // Android has a single webview ("main"): a dialog is a hash route, so closing it goes
      // back to the main view instead of closing the whole window.
      await api.disposeWindow().catch(() => undefined);
      return;
    }
    const w = await current();
    if (!w) return;
    if (w.label === "main") await w.close();
    else await api.disposeWindow().catch(() => w.destroy());
  },
  label: async () => (await current())?.label ?? null,
  hide: async () => (await current())?.hide(),
  minimize: async () => (await current())?.minimize(),
  toggleMaximize: async () => (await current())?.toggleMaximize(),
  isMaximized: async () => (await (await current())?.isMaximized()) ?? false,
  onResized: async (cb: () => void) => (await current())?.onResized(cb),
  setAlwaysOnTop: async (on: boolean) => (await current())?.setAlwaysOnTop(on),
};

interface FolderRequest {
  defaultPath: string;
  resolve: (path: string | null) => void;
}

/** Android has no system folder picker in the dialog plugin: the UI shows this in-app one. */
export const useFolderPicker = create<{ request: FolderRequest | null }>(() => ({ request: null }));

export function resolveFolderPicker(path: string | null) {
  const req = useFolderPicker.getState().request;
  if (!req) return;
  useFolderPicker.setState({ request: null });
  req.resolve(path);
}

/** Folder picker. Android enters a path or picks a well-known folder in the SPA; desktop uses
 *  the system dialog (plugin-dialog). Returns null when cancelled or outside Tauri. */
export async function pickFolder(defaultPath?: string): Promise<string | null> {
  if (!inTauri) return null;
  if (IS_MOBILE) {
    return new Promise((resolve) => {
      useFolderPicker.getState().request?.resolve(null);
      useFolderPicker.setState({ request: { defaultPath: defaultPath ?? "", resolve } });
    });
  }
  const { open } = await import("@tauri-apps/plugin-dialog");
  const r = await open({ directory: true, multiple: false, defaultPath });
  return typeof r === "string" ? r : null;
}

export async function pickFile(filters: { name: string; extensions: string[] }[]): Promise<string | null> {
  if (!inTauri) return null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const r = await open({ directory: false, multiple: false, filters });
  return typeof r === "string" ? r : null;
}

export async function pickSavePath(defaultPath: string, filters: { name: string; extensions: string[] }[]): Promise<string | null> {
  if (!inTauri) return null;
  const { save } = await import("@tauri-apps/plugin-dialog");
  return save({ defaultPath, filters });
}

// The clipboard goes through Rust in the app: WebView2 would show a permission prompt
// for navigator.clipboard.readText().
export async function copyText(text: string) {
  try {
    if (inTauri) {
      const { invoke } = await import("@tauri-apps/api/core");
      await invoke("clipboard_write", { text });
    } else {
      await navigator.clipboard.writeText(text);
    }
    return true;
  } catch {
    return false;
  }
}

export async function readClipboardText(): Promise<string> {
  try {
    if (inTauri) {
      const { invoke } = await import("@tauri-apps/api/core");
      return await invoke<string>("clipboard_read");
    }
    // The website's demo never asks to read the visitor's clipboard.
    if (demoHost()) return "";
    return await navigator.clipboard.readText();
  } catch {
    return "";
  }
}
