import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import { version } from "../package.json";

import * as api from "./api";
import ActionBar from "./components/ActionBar";
import DateBar from "./components/DateBar";
import LogoSettings from "./components/LogoSettings";
import PreviewCanvas from "./components/PreviewCanvas";
import SettingsPanel from "./components/SettingsPanel";
import ThemeSwitch from "./components/ThemeSwitch";
import WallpaperInfo from "./components/WallpaperInfo";
import { BUILTIN_WALLPAPER, DEFAULT_LOGO, FALLBACK_CATALOG, todayString } from "./constants";
import { isThemeMode, useTheme } from "./hooks/useTheme";
import { useWallpapers } from "./hooks/useWallpapers";
import { useFitWindow } from "./hooks/useFitWindow";
import { isTauriRuntime } from "./runtime";
import type { AppSettings, LogoConfig } from "./types";

export default function App() {
  const { items, index, current, loading, error, selectIndex, selectDate, refresh } = useWallpapers();
  const { mode: themeMode, setMode: setThemeMode } = useTheme();

  const [logo, setLogo] = useState<LogoConfig>(DEFAULT_LOGO);
  const [logoDataUrl, setLogoDataUrl] = useState<string | null>(null);
  const [syncLockScreen, setSyncLockScreen] = useState(true);
  const [autoUpdate, setAutoUpdate] = useState(true);
  const [autoStart, setAutoStart] = useState(true);
  const [catalogUrl, setCatalogUrl] = useState(FALLBACK_CATALOG);
  const [localWallpaper, setLocalWallpaper] = useState<string | null>(null);
  const [localTarget, setLocalTarget] = useState("both");
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState("准备就绪");
  const hydrated = useRef(false);
  const builtin = localWallpaper === BUILTIN_WALLPAPER;
  const [aspect, setAspect] = useState(16 / 9);
  const fit = useFitWindow(aspect, Boolean(current));

  useEffect(() => {
    if (!builtin || !isTauriRuntime()) return;
    let disposed = false;
    const subscription = listen("wewall://builtin-theme-changed", () => {
      if (!disposed) void refresh();
    });
    return () => {
      disposed = true;
      void subscription.then((unlisten) => unlisten());
    };
  }, [builtin, refresh]);

  // 独立设置窗口保存后同步主界面（托盘「设置」打开设置窗口，保存时发来最新设置）
  useEffect(() => {
    if (!isTauriRuntime()) return undefined;
    let active = true;
    let unlisten: (() => void) | null = null;
    void listen("wewall://settings-changed", (event) => {
      if (!active) return;
      const settings = event.payload as AppSettings;
      setLogo(settings.logo);
      setSyncLockScreen(settings.sync_lock_screen);
      setAutoUpdate(settings.auto_update);
      setCatalogUrl(settings.catalog_url || FALLBACK_CATALOG);
      if (isThemeMode(settings.theme)) setThemeMode(settings.theme);
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      active = false;
      unlisten?.();
    };
  }, [setThemeMode]);

  useEffect(() => {
    let cancelled = false;
    void (async () => {
      try {
        const settings = await api.loadSettings();
        if (cancelled) return;
        setLogo(settings.logo);
        setSyncLockScreen(settings.sync_lock_screen);
        setAutoUpdate(settings.auto_update);
        setCatalogUrl(settings.catalog_url || FALLBACK_CATALOG);
        setLocalWallpaper(settings.local_wallpaper ?? null);
        if (isThemeMode(settings.theme)) setThemeMode(settings.theme);
        let logoPath = settings.logo.logo_path;
        if (!logoPath) {
          // 用户从未选过 LOGO：回落到内置水印，界面立即有可拖拽的默认水印
          try {
            logoPath = await api.ensureDefaultLogo();
            if (!cancelled) setLogo((prev) => ({ ...prev, logo_path: logoPath }));
          } catch {
            logoPath = null;
          }
        }
        if (logoPath) {
          try {
            const dataUrl = await api.readLogoDataUrl(logoPath);
            if (!cancelled) setLogoDataUrl(dataUrl);
          } catch {
            if (!cancelled) setStatus("上次使用的 LOGO 文件已不可读，请重新选择。");
          }
        }
        const registered = await api.getAutoStart();
        if (!cancelled) setAutoStart(registered);
      } catch (err) {
        if (!cancelled) setStatus(`读取设置失败：${String(err)}`);
      } finally {
        hydrated.current = true;
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    if (!hydrated.current) return;
    const settings: AppSettings = {
      logo,
      sync_lock_screen: syncLockScreen,
      auto_start: autoStart,
      auto_update: autoUpdate,
      catalog_url: catalogUrl || FALLBACK_CATALOG,
      theme: themeMode,
    };
    void api.saveSettings(settings).catch((err) => setStatus(`保存设置失败：${String(err)}`));
  }, [logo, syncLockScreen, autoStart, autoUpdate, catalogUrl, themeMode]);

  const patchLogo = useCallback((patch: Partial<LogoConfig>) => {
    setLogo((prev) => ({ ...prev, ...patch }));
  }, []);

  const pickLogo = useCallback(async () => {
    try {
      if (!isTauriRuntime()) {
        const dataUrl = await api.readLogoDataUrl("demo");
        setLogoDataUrl(dataUrl);
        setStatus("浏览器预览模式：已载入内置示例 LOGO，真实文件选择需在 Tauri 中运行。");
        return;
      }
      const selected = await open({
        multiple: false,
        directory: false,
        filters: [{ name: "LOGO 图片", extensions: ["png", "jpg", "jpeg", "bmp", "webp"] }],
      });
      if (typeof selected !== "string") return;
      const dataUrl = await api.readLogoDataUrl(selected);
      setLogoDataUrl(dataUrl);
      patchLogo({ logo_path: selected, enabled: true });
      setStatus("已载入 LOGO，可在预览中拖动位置。");
    } catch (err) {
      setStatus(`载入 LOGO 失败：${String(err)}`);
    }
  }, [patchLogo]);

  const resetLogo = useCallback(() => {
    patchLogo({
      x_ratio: DEFAULT_LOGO.x_ratio,
      y_ratio: DEFAULT_LOGO.y_ratio,
    });
  }, [patchLogo]);

  async function changeWallpaperSource(source: "builtin" | "custom" | "bing") {
    setBusy(true);
    try {
      const path = source === "custom" ? await open({
        multiple: false,
        filters: [{ name: "壁纸图片", extensions: ["jpg", "jpeg", "png", "webp"] }],
      }) : null;
      if (source === "custom" && typeof path !== "string") return;
      const selected = source === "builtin" ? BUILTIN_WALLPAPER : typeof path === "string" ? path : null;
      await api.setLocalWallpaper(selected);
      setLocalWallpaper(selected);
      await refresh();
      setStatus(selected ? "已使用本地壁纸。" : "已切换到在线图源。");
    } catch (err) {
      setStatus(`切换图源失败：${String(err)}`);
    } finally {
      setBusy(false);
    }
  }

  const handleDateChange = useCallback(
    (date: string) => {
      if (!date) return;
      if (!selectDate(date)) setStatus(`${date} 没有可用壁纸，请换一天。`);
    },
    [selectDate],
  );

  const toggleAutoStart = useCallback(async (value: boolean) => {
    try {
      const applied = await api.setAutoStart(value);
      setAutoStart(applied);
      setStatus(applied ? "已设置开机自启。" : "已取消开机自启。");
    } catch (err) {
      setStatus(`设置开机自启失败：${String(err)}`);
    }
  }, []);

  const apply = useCallback(
    async (saveOnly: boolean) => {
      if (!current) return;
      setBusy(true);
      try {
        let outputPath: string | null = null;
        if (saveOnly) {
          if (isTauriRuntime()) {
            const target = await save({
              defaultPath: `WeWall-${current.date}.jpg`,
              filters: [{ name: "JPEG 图片", extensions: ["jpg", "jpeg"] }],
            });
            if (!target) {
              setStatus("已取消保存。");
              return;
            }
            outputPath = target;
          } else {
            outputPath = "浏览器预览模式.jpg";
          }
        }
        setStatus(saveOnly ? "正在合成并写入文件…" : "正在合成并应用壁纸…");
        const result = await api.saveAndApplyWallpaper({
          wallpaper: current.local_path ? { ...current, url: "" } : current,
          logo,
          set_desktop: !saveOnly && (!current.local_path || localTarget !== "lock"),
          set_lock_screen: !saveOnly && (current.local_path ? localTarget !== "desktop" : syncLockScreen),
          output_path: outputPath,
        });
        const parts = [`${result.width}×${result.height}`, result.output_path];
        if (result.applied_desktop) parts.push("桌面已更新");
        if (result.applied_lock_screen) parts.push("锁屏已更新");
        setStatus(parts.join(" · "));
      } catch (err) {
        setStatus(`操作失败：${String(err)}`);
      } finally {
        setBusy(false);
      }
    },
    [current, logo, syncLockScreen, localTarget],
  );

  return (
    <div className="flex h-full flex-col bg-neutral-50 text-neutral-800 dark:bg-neutral-950 dark:text-neutral-200">
      <header ref={fit.header} className="flex shrink-0 flex-wrap items-center gap-3 border-b border-neutral-200 px-4 py-2 dark:border-neutral-800">
        {/* 工具栏贴左排布，主题切换固定在最右 */}
        {!localWallpaper ? <DateBar
          align="start"
          date={current?.date ?? ""}
          canOlder={index < items.length - 1}
          canNewer={index > 0}
          loading={loading}
          busy={busy}
          onOlder={() => selectIndex(index + 1)}
          onNewer={() => selectIndex(index - 1)}
          onToday={() => {
            if (!selectDate(todayString())) void refresh(true, true);
          }}
          onDateChange={handleDateChange}
          onRefresh={() => void refresh(true)}
        /> : <span className="text-sm">本地壁纸</span>}
        <div className="ml-auto flex items-center gap-3">
          <span className="text-xs tabular-nums text-neutral-500 dark:text-neutral-400">v{version}</span>
          <ThemeSwitch mode={themeMode} onChange={setThemeMode} />
        </div>
      </header>

      <main className="flex min-h-0 flex-1">
        {/* 左列：预览图与信息栏同处一个舞台，预览按可用高度等比适配并紧贴顶部，多余高度留在底部而不是夹在组件之间 */}
        <section ref={fit.preview} className="flex min-h-0 min-w-0 flex-1 flex-col p-4 pb-3">
          <PreviewCanvas
            item={current}
            logo={logo}
            logoDataUrl={logoDataUrl}
            disabled={busy}
            onLogoChange={patchLogo}
            onAspectChange={setAspect}
            footer={
              <div ref={fit.info} className="flex items-start justify-between gap-4">
                <WallpaperInfo item={current} total={items.length} index={index} />
                {error ? (
                  <span className="shrink-0 rounded bg-amber-500/10 px-2 py-1 text-[11px] text-amber-600 dark:text-amber-400">
                    清单：{error}
                  </span>
                ) : null}
              </div>
            }
          />
        </section>

        {/* 右列：设置卡片 + 停靠在底部的状态与操作区，整列高度被充分利用；宽度压缩给预览更多空间 */}
        <aside className="w-[272px] shrink-0 overflow-y-auto border-l border-neutral-200 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden dark:border-neutral-800">
          <div ref={fit.controls} className="flex flex-col gap-2 p-3">
          <div className="space-y-2 rounded-lg border border-neutral-200 p-3 dark:border-neutral-800">
            <label className="flex items-center justify-between gap-2 text-sm">
              壁纸来源
              <select className="input min-w-0" value={builtin ? "builtin" : localWallpaper ? "" : "bing"}
                disabled={busy || !isTauriRuntime()}
                onChange={(event) => void changeWallpaperSource(event.currentTarget.value as "builtin" | "bing")}>
                <option value="" disabled hidden>选择图源</option>
                <option value="builtin">内置壁纸</option>
                <option value="bing">Bing 每日壁纸</option>
              </select>
            </label>
            <button type="button" className="btn w-full aria-pressed:border-sky-400 aria-pressed:bg-sky-50 aria-pressed:text-sky-800 dark:aria-pressed:bg-sky-950 dark:aria-pressed:text-sky-200"
              disabled={busy || !isTauriRuntime()} aria-pressed={Boolean(localWallpaper && !builtin)}
              onClick={() => void changeWallpaperSource("custom")}>
              自选壁纸
            </button>
            {localWallpaper && <>
              <label className="flex items-center justify-between gap-2 text-xs">
                应用位置
                <select className="input min-w-0" value={localTarget} disabled={busy}
                  onChange={(event) => setLocalTarget(event.currentTarget.value)}>
                  <option value="both">桌面和锁屏</option>
                  <option value="desktop">仅桌面</option>
                  <option value="lock">仅锁屏</option>
                </select>
              </label>
            </>}
          </div>
          <LogoSettings
            logo={logo}
            busy={busy}
            onPatch={patchLogo}
            onPick={() => void pickLogo()}
            onReset={resetLogo}
          />
          <SettingsPanel
            localMode={Boolean(localWallpaper)}
            syncLockScreen={syncLockScreen}
            autoUpdate={autoUpdate}
            autoStart={autoStart}
            onSyncLockScreen={setSyncLockScreen}
            onAutoUpdate={setAutoUpdate}
            onAutoStart={(value) => void toggleAutoStart(value)}
          />
          <ActionBar
            busy={busy || loading}
            canApply={Boolean(current)}
            status={status}
            onSaveOnly={() => void apply(true)}
            onApply={() => void apply(false)}
          />
          </div>
        </aside>
      </main>
    </div>
  );
}
