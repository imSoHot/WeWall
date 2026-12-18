import { useCallback, useEffect, useState } from "react";
import { emit } from "@tauri-apps/api/event";

import * as api from "../api";
import { DEFAULT_LOGO, FALLBACK_CATALOG } from "../constants";
import { isTauriRuntime } from "../runtime";
import { isThemeMode, useTheme } from "../hooks/useTheme";
import type { AppSettings } from "../types";
import ThemeSwitch from "./ThemeSwitch";
import { Section, Toggle } from "./Ui";

/**
 * 独立的设置窗口（托盘「设置」菜单打开，URL 带 ?window=settings 或窗口 label 为 settings）。
 * 把可调节的参数单独列成图形界面：外观主题、系统行为、数据源；保存后通知主界面同步。
 */
export default function SettingsWindow() {
  const { mode: themeMode, setMode: setThemeMode } = useTheme();
  const [logo, setLogo] = useState(DEFAULT_LOGO);
  const [syncLockScreen, setSyncLockScreen] = useState(true);
  const [autoUpdate, setAutoUpdate] = useState(true);
  const [autoStart, setAutoStart] = useState(true);
  const [catalogUrl, setCatalogUrl] = useState(FALLBACK_CATALOG);
  const [loaded, setLoaded] = useState(false);
  const [saving, setSaving] = useState(false);
  const [status, setStatus] = useState("");
  const [clearSignIn, setClearSignIn] = useState(false);
  const [idleLock, setIdleLock] = useState(false);
  const [acDisplay, setAcDisplay] = useState(false);
  const [idleMinutes, setIdleMinutes] = useState("60");
  const [displayMinutes, setDisplayMinutes] = useState("240");
  const [applyingPolicy, setApplyingPolicy] = useState(false);
  const [policyStatus, setPolicyStatus] = useState("");

  async function applyPolicy() {
    setApplyingPolicy(true);
    setPolicyStatus("等待 Windows 管理员确认…");
    try {
      await api.applyWindowsPolicy(clearSignIn, idleLock ? Number(idleMinutes) : null, acDisplay ? Number(displayMinutes) : null);
      setPolicyStatus("所选设置已写入。空闲锁屏策略可能需要重新登录。");
    } catch (error) {
      setPolicyStatus(String(error));
    } finally {
      setApplyingPolicy(false);
    }
  }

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
        if (isThemeMode(settings.theme)) setThemeMode(settings.theme);
        const registered = await api.getAutoStart();
        if (!cancelled) setAutoStart(registered);
      } catch (err) {
        if (!cancelled) setStatus(`读取设置失败：${String(err)}`);
      } finally {
        if (!cancelled) setLoaded(true);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [setThemeMode]);

  const toggleAutoStart = useCallback(async (value: boolean) => {
    try {
      const applied = await api.setAutoStart(value);
      setAutoStart(applied);
      setStatus(applied ? "已设置开机自启。" : "已取消开机自启。");
    } catch (err) {
      setStatus(`设置开机自启失败：${String(err)}`);
    }
  }, []);

  const save = useCallback(async () => {
    setSaving(true);
    try {
      const settings: AppSettings = {
        logo,
        sync_lock_screen: syncLockScreen,
        auto_start: autoStart,
        auto_update: autoUpdate,
        catalog_url: catalogUrl.trim() || FALLBACK_CATALOG,
        theme: themeMode,
      };
      await api.saveSettings(settings);
      // 通知主窗口同步（主界面监听该事件后直接采用这份设置）
      if (isTauriRuntime()) {
        try {
          await emit("wewall://settings-changed", settings);
        } catch {
          /* 主窗口未运行时忽略 */
        }
      }
      setStatus("设置已保存，主界面已同步。");
    } catch (err) {
      setStatus(`保存设置失败：${String(err)}`);
    } finally {
      setSaving(false);
    }
  }, [logo, syncLockScreen, autoStart, autoUpdate, catalogUrl, themeMode]);

  return (
    <div className="flex h-full flex-col bg-neutral-50 text-neutral-800 dark:bg-neutral-950 dark:text-neutral-200">
      <header className="border-b border-neutral-200 px-4 py-2.5 dark:border-neutral-800">
        <h1 className="text-[15px] font-medium text-neutral-900 dark:text-neutral-100">Welleast Wallpaper · 设置</h1>
      </header>

      <main className="flex-1 space-y-2 overflow-y-auto p-3">
        <Section title="外观主题">
          <ThemeSwitch mode={themeMode} onChange={setThemeMode} />
        </Section>

        <Section title="系统行为">
          <Toggle checked={syncLockScreen} label="同时设置锁屏背景" onChange={setSyncLockScreen} />
          <Toggle checked={autoUpdate} label="每日自动更新锁屏" onChange={setAutoUpdate} />
          <Toggle checked={autoStart} label="开机自启" onChange={(value) => void toggleAutoStart(value)} />
        </Section>

        {isTauriRuntime() && <Section title="Windows 登录与电源设置">
          <Toggle checked={clearSignIn} label="关闭登录背景模糊" onChange={setClearSignIn} disabled={applyingPolicy} />
          <form className="space-y-2" onSubmit={(event) => { event.preventDefault(); void applyPolicy(); }}>
            <div className="flex flex-wrap items-center justify-between gap-2">
              <Toggle checked={idleLock} label="空闲后锁屏" onChange={setIdleLock} disabled={applyingPolicy} />
              <label className="flex items-center gap-2 text-xs">
                <input aria-label="空闲锁屏等待时间（分钟）" className="input w-20" type="number" min="1" max="1440" step="1" required
                  value={idleMinutes} onChange={(event) => setIdleMinutes(event.currentTarget.value)} disabled={!idleLock || applyingPolicy} />
                分钟
              </label>
            </div>
            <div className="flex flex-wrap items-center justify-between gap-2">
              <Toggle checked={acDisplay} label="接通电源时关闭屏幕" onChange={setAcDisplay} disabled={applyingPolicy} />
              <label className="flex items-center gap-2 text-xs">
                <input aria-label="接电关屏等待时间（分钟）" className="input w-20" type="number" min="1" max="1440" step="1" required
                  value={displayMinutes} onChange={(event) => setDisplayMinutes(event.currentTarget.value)} disabled={!acDisplay || applyingPolicy} />
                分钟
              </label>
            </div>
            <button type="submit" className="btn" disabled={applyingPolicy || !(clearSignIn || idleLock || acDisplay)}>应用所选设置（管理员）</button>
          </form>
          {policyStatus && <p role="status" className="text-xs text-neutral-600 dark:text-neutral-300">{policyStatus}</p>}
        </Section>}

        <Section title="数据源" hint="留空使用默认清单">
          <label className="block">
            <span className="mb-1 block text-[12px] text-neutral-700 dark:text-neutral-300">壁纸清单地址</span>
            <input
              type="text"
              className="input w-full"
              value={catalogUrl}
              placeholder={FALLBACK_CATALOG}
              onChange={(event) => setCatalogUrl(event.currentTarget.value)}
            />
          </label>
        </Section>
      </main>

      <footer className="flex items-center gap-3 border-t border-neutral-200 px-3 py-2.5 dark:border-neutral-800">
        <span className="min-w-0 flex-1 truncate text-[12px] text-neutral-500 dark:text-neutral-400" title={status}>
          {status || (loaded ? "修改后点击保存生效。" : "正在读取设置…")}
        </span>
        <button type="button" className="btn-primary h-8 w-24" onClick={() => void save()} disabled={saving || !loaded}>
          {saving ? "保存中…" : "保存"}
        </button>
      </footer>
    </div>
  );
}
