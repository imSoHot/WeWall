import { useCallback, useEffect, useState } from "react";

import { isTauriRuntime } from "../runtime";
import type { ThemeMode } from "../types";

export type { ThemeMode };
export type ResolvedTheme = "light" | "dark";

/** 与 index.html 内联防闪烁脚本、useTheme 共用同一个键名 */
export const THEME_STORAGE_KEY = "wewall.theme";

const DARK_QUERY = "(prefers-color-scheme: dark)";

export function isThemeMode(value: unknown): value is ThemeMode {
  return value === "system" || value === "light" || value === "dark";
}

/** 读取系统当前的颜色主题（WebView2 与浏览器均支持 prefers-color-scheme） */
function readSystemTheme(): ResolvedTheme {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") return "dark";
  return window.matchMedia(DARK_QUERY).matches ? "dark" : "light";
}

/** 首屏缓存的主题偏好；无缓存或不可读时回落到「跟随系统」 */
function readStoredMode(): ThemeMode {
  try {
    const raw = window.localStorage.getItem(THEME_STORAGE_KEY);
    if (isThemeMode(raw)) return raw;
  } catch {
    // 隐私模式等禁用本地存储的场景：忽略，按默认处理
  }
  return "system";
}

/** 把解析后的主题写到 <html>：Tailwind 的 dark: 变体与原生控件配色都依赖它 */
export function applyTheme(theme: ResolvedTheme): void {
  const root = document.documentElement;
  root.classList.toggle("dark", theme === "dark");
  root.style.colorScheme = theme;
  root.style.backgroundColor = theme === "dark" ? "#0a0a0a" : "#fafafa";
}

/**
 * 明暗主题状态：
 * - mode 是用户偏好（跟随系统 / 明亮 / 黑暗），会同步到 localStorage 与后端设置；
 * - 跟随系统时监听 prefers-color-scheme 变化，系统切换主题后界面实时跟随，无需重启；
 * - 在 Tauri 中额外调用原生窗口 setTheme，让标题栏与界面保持同一套明暗。
 */
export function useTheme() {
  const [mode, setModeState] = useState<ThemeMode>(readStoredMode);
  const [systemTheme, setSystemTheme] = useState<ResolvedTheme>(readSystemTheme);

  useEffect(() => {
    if (typeof window.matchMedia !== "function") return undefined;
    const media = window.matchMedia(DARK_QUERY);
    const handleChange = () => setSystemTheme(media.matches ? "dark" : "light");
    handleChange();
    media.addEventListener("change", handleChange);
    return () => media.removeEventListener("change", handleChange);
  }, []);

  const resolved: ResolvedTheme = mode === "system" ? systemTheme : mode;

  useEffect(() => {
    applyTheme(resolved);
  }, [resolved]);

  useEffect(() => {
    if (!isTauriRuntime()) return undefined;
    let cancelled = false;
    void (async () => {
      try {
        const { getCurrentWindow } = await import("@tauri-apps/api/window");
        if (cancelled) return;
        // null 表示恢复为跟随系统；旧版本或缺少权限时静默降级为仅网页内容切换
        await getCurrentWindow().setTheme(mode === "system" ? null : mode);
      } catch {
        /* 原生标题栏同步失败不影响界面主题 */
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [mode]);

  const setMode = useCallback((next: ThemeMode) => {
    setModeState(next);
    try {
      window.localStorage.setItem(THEME_STORAGE_KEY, next);
    } catch {
      // 忽略存储失败，当前会话内仍然生效
    }
  }, []);

  return { mode, resolved, setMode };
}
