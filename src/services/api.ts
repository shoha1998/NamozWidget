// Thin typed wrapper around the Rust commands and events. All data comes from
// the Rust backend; the UI never fabricates prayer times.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { AppErrorPayload, AppInfo, Location, Settings, Snapshot, Status } from "../types";

export const api = {
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<Settings>("save_settings", { settings }),
  getSnapshot: () => invoke<Snapshot | null>("get_snapshot"),
  getStatus: () => invoke<Status>("get_status"),
  refreshNow: () => invoke<Snapshot>("refresh_now"),
  detectLocation: () => invoke<Snapshot>("detect_location"),
  searchCity: (query: string, lang: string) => invoke<Location[]>("search_city", { query, lang }),
  setManualLocation: (location: Location) => invoke<Snapshot>("set_manual_location", { location }),
  closeWidget: () => invoke<void>("close_widget"),
  minimizeWidget: () => invoke<void>("minimize_widget"),
  quitApp: () => invoke<void>("quit_app"),
  testNotification: () => invoke<void>("test_notification"),
  appInfo: () => invoke<AppInfo>("app_info"),
  startDragging: () => getCurrentWindow().startDragging(),
};

export const events = {
  onSnapshot: (cb: (s: Snapshot) => void): Promise<UnlistenFn> => listen<Snapshot>("snapshot-updated", (e) => cb(e.payload)),
  onStatus: (cb: (s: Status) => void): Promise<UnlistenFn> => listen<Status>("status-changed", (e) => cb(e.payload)),
  onSettings: (cb: (s: Settings) => void): Promise<UnlistenFn> => listen<Settings>("settings-changed", (e) => cb(e.payload)),
  onOpenSettings: (cb: () => void): Promise<UnlistenFn> => listen("open-settings", () => cb()),
};

export function errorCode(e: unknown): string {
  if (e && typeof e === "object" && "code" in e) return String((e as AppErrorPayload).code);
  return "unknown";
}
