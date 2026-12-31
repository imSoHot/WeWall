import { invoke } from "@tauri-apps/api/core";

import { mockInvoke } from "./devMock";
import { isTauriRuntime } from "./runtime";
import type { AppSettings, ApplyOptions, ApplyResult, WallpaperItem } from "./types";

async function call<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  if (!isTauriRuntime()) {
    return mockInvoke(command, args) as T;
  }
  return invoke<T>(command, args);
}

export async function openSettings() {
  if (isTauriRuntime()) return invoke<void>("open_settings");
  window.open("?window=settings", "wewall-settings", "width=460,height=540");
}

export function lockLogoPosition() {
  return call<[number, number]>("lock_logo_position");
}

export function getWallpapers(refresh = false, limit?: number, lockPreview?: boolean): Promise<WallpaperItem[]> {
  return call<WallpaperItem[]>("get_wallpapers", { refresh, limit: limit ?? null, lockPreview: lockPreview ?? null });
}

export function saveAndApplyWallpaper(options: ApplyOptions): Promise<ApplyResult> {
  return call<ApplyResult>("save_and_apply_wallpaper", { options });
}

export function setLocalWallpaper(path: string | null): Promise<void> {
  return call<void>("set_local_wallpaper", { path });
}

export function quickSwitchNow(): Promise<ApplyResult> {
  return call<ApplyResult>("quick_switch_now");
}

export function setAutoStart(enabled: boolean): Promise<boolean> {
  return call<boolean>("set_auto_start", { enabled });
}

export function getAutoStart(): Promise<boolean> {
  return call<boolean>("get_auto_start");
}

export function readLogoDataUrl(path: string): Promise<string> {
  return call<string>("read_logo_data_url", { path });
}

/** 内置默认 LOGO 落盘后返回本地路径，用户未自选时用它做水印。 */
export function ensureDefaultLogo(): Promise<string> {
  return call<string>("ensure_default_logo");
}

export function loadSettings(): Promise<AppSettings> {
  return call<AppSettings>("load_settings");
}

export function saveSettings(settings: AppSettings): Promise<void> {
  return call<void>("save_settings", { settings });
}

type Reading = { Ok: number } | { Err: string };
export type PolicySnapshot = [Reading, Reading, Reading];
export function readWindowsPolicy() {
  return call<PolicySnapshot>("read_windows_policy");
}

export function applyWindowsPolicy(clearSignIn: boolean, idleLockMinutes: number | null, acDisplayMinutes: number | null) {
  return call<{ current: PolicySnapshot; results: (string | null)[] }>("apply_windows_policy", { clearSignIn, idleLockMinutes, acDisplayMinutes });
}
