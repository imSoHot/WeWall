import { useCallback, useEffect, useRef, useState } from "react";
import { emit } from "@tauri-apps/api/event";

import * as api from "../api";
import { DEFAULT_LOGO, FALLBACK_CATALOG } from "../constants";
import { isTauriRuntime } from "../runtime";
import { isThemeMode, useTheme } from "../hooks/useTheme";
import type { AppSettings } from "../types";
import ThemeSwitch from "./ThemeSwitch";
import { Toggle } from "./Ui";
import "./settings.css";

function minutes(reading: api.PolicySnapshot[number]) {
  if ("Err" in reading || !reading.Ok || reading.Ok % 60 || reading.Ok > 86400) return "";
  return String(reading.Ok / 60);
}

function currentValue(snapshot: api.PolicySnapshot | undefined, index: number) {
  if (!snapshot) return "当前值未知";
  const reading = snapshot[index];
  if ("Err" in reading) return "读取失败：" + reading.Err;
  if (index === 0) return reading.Ok === 1 ? "已关闭模糊" : "未强制关闭模糊";
  if (!reading.Ok) return index === 1 ? "未设置" : "从不";
  return reading.Ok % 60 ? reading.Ok + " 秒" : reading.Ok / 60 + " 分钟";
}

/**
 * 独立的设置窗口（托盘「设置」菜单打开，URL 带 ?window=settings 或窗口 label 为 settings）。
 * 把可调节的参数单独列成图形界面：外观主题、系统行为、数据源；保存后通知主界面同步。
 */
export default function SettingsWindow() {
  const [page, setPage] = useState(isTauriRuntime() ? "Windows 策略" : "基础设置");
  const { mode: themeMode, setMode: setThemeMode } = useTheme();
  const [logo, setLogo] = useState(DEFAULT_LOGO);
  const [lockOnly, setLockOnly] = useState(false);
  const [syncLockScreen, setSyncLockScreen] = useState(true);
  const [autoUpdate, setAutoUpdate] = useState(true);
  const [autoStart, setAutoStart] = useState(true);
  const [catalogUrl, setCatalogUrl] = useState(FALLBACK_CATALOG);
  const [loaded, setLoaded] = useState(false);
  const [saving, setSaving] = useState(false);
  const [status, setStatus] = useState("");
  const [clearSignIn, setClearSignIn] = useState(true);
  const [idleLock, setIdleLock] = useState(false);
  const [acDisplay, setAcDisplay] = useState(false);
  const [idleMinutes, setIdleMinutes] = useState("");
  const [displayMinutes, setDisplayMinutes] = useState("");
  const [current, setCurrent] = useState<api.PolicySnapshot>();
  const [reading, setReading] = useState(false);
  const [results, setResults] = useState<(string | null)[]>([]);
  const [applyingPolicy, setApplyingPolicy] = useState(false);
  const [policyStatus, setPolicyStatus] = useState("");
  const policyFeedback = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (policyStatus || results.length) policyFeedback.current?.scrollIntoView({ block: "nearest" });
  }, [policyStatus, results]);

  useEffect(() => {
    if (page !== "Windows 策略") return;
    let cancelled = false;
    setReading(true);
    void api.readWindowsPolicy().then(snapshot => {
      if (cancelled) return;
      setCurrent(snapshot);
      setResults([]);
      setPolicyStatus("");
      const idle = minutes(snapshot[1]);
      const display = minutes(snapshot[2]);
      setIdleMinutes(idle);
      setDisplayMinutes(display);
      setIdleLock(Boolean(idle));
      setAcDisplay(Boolean(display));
    }).catch(error => {
      if (!cancelled) { setCurrent(undefined); setPolicyStatus("读取失败：" + String(error)); }
    }).finally(() => { if (!cancelled) setReading(false); });
    return () => { cancelled = true; };
  }, [page]);

  async function applyPolicy() {
    setApplyingPolicy(true);
    setResults([]);
    setPolicyStatus("正在核对系统配置…");
    try {
      const report = await api.applyWindowsPolicy(clearSignIn, idleLock ? Number(idleMinutes) : null, acDisplay ? Number(displayMinutes) : null);
      setCurrent(report.current);
      setResults(report.results);
      setPolicyStatus("");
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
        setLockOnly(Boolean(settings.lock_only));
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
        lock_only: syncLockScreen && lockOnly,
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
      setStatus("设置已保存。");
    } catch (err) {
      setStatus(`保存设置失败：${String(err)}`);
    } finally {
      setSaving(false);
    }
  }, [logo, syncLockScreen, lockOnly, autoStart, autoUpdate, catalogUrl, themeMode]);

  return (
    <div className="preferences">
      <main onChangeCapture={() => setStatus("")}>
        <h1>外观主题</h1>
        <div className="landscapes">
          <ThemeSwitch mode={themeMode} onChange={value => { setThemeMode(value); setStatus(""); }} />
        </div>
        <nav aria-label="设置分类">
          {[...(isTauriRuntime() ? ["Windows 策略"] : []), "基础设置", "数据源"].map(name =>
            <button key={name} disabled={applyingPolicy} aria-pressed={page === name} onClick={() => setPage(name)}>{name}</button>
          )}
        </nav>
        <section hidden={page !== "基础设置"} className="switches">
          <Toggle checked={syncLockScreen} label="同时设置锁屏背景" onChange={enabled => { setLockOnly(false); setSyncLockScreen(enabled); }} />
          <Toggle checked={autoUpdate} label="每日自动更新锁屏" onChange={setAutoUpdate} />
          <Toggle checked={autoStart} label="开机自启" description="切换后立即生效" onChange={(value) => void toggleAutoStart(value)} />
        </section>

        {isTauriRuntime() && <section hidden={page !== "Windows 策略"} className="policy"
          onChangeCapture={() => { setResults([]); setPolicyStatus(""); }}>
          <p className="mb-2 text-xs">仅在勾选项有变化时请求管理员授权。</p>
          <Toggle checked={clearSignIn} label="关闭登录背景模糊" description={currentValue(current, 0)} onChange={setClearSignIn} disabled={applyingPolicy || reading} />
          <form className="space-y-2" onSubmit={(event) => { event.preventDefault(); void applyPolicy(); }}>
            <div className="flex flex-wrap items-center justify-between gap-2">
              <Toggle checked={idleLock} label="空闲后锁屏" description={currentValue(current, 1)} onChange={enabled => {
                if (enabled) setIdleMinutes(current ? minutes(current[1]) : "");
                setIdleLock(enabled);
              }} disabled={applyingPolicy || reading} />
              <label className="flex items-center gap-2 text-xs">
                <input aria-label="空闲锁屏等待时间（分钟）" className="input w-20" type="number" min="1" max="1440" step="1" required
                  value={idleLock ? idleMinutes : current ? minutes(current[1]) : ""} onChange={(event) => setIdleMinutes(event.currentTarget.value)} disabled={!idleLock || applyingPolicy} />
                分钟
              </label>
            </div>
            <div className="flex flex-wrap items-center justify-between gap-2">
              <Toggle checked={acDisplay} label="接通电源时关闭屏幕" description={currentValue(current, 2)} onChange={enabled => {
                if (enabled) setDisplayMinutes(current ? minutes(current[2]) : "");
                setAcDisplay(enabled);
              }} disabled={applyingPolicy || reading} />
              <label className="flex items-center gap-2 text-xs">
                <input aria-label="接电关屏等待时间（分钟）" className="input w-20" type="number" min="1" max="1440" step="1" required
                  value={acDisplay ? displayMinutes : current ? minutes(current[2]) : ""} onChange={(event) => setDisplayMinutes(event.currentTarget.value)} disabled={!acDisplay || applyingPolicy} />
                分钟
              </label>
            </div>
            <button type="submit" className="btn" disabled={reading || applyingPolicy || !(clearSignIn || idleLock || acDisplay)}>应用所选设置（管理员）</button>
          </form>
          <div ref={policyFeedback} role="status" className="text-xs">
            {policyStatus}
            {results.map((result, i) => result && <p key={i}>{["登录背景", "空闲锁屏", "接电关屏"][i]}：{result}</p>)}
          </div>
        </section>}

        <section hidden={page !== "数据源"} className="catalog">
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
          <button type="button" onClick={() => { setCatalogUrl(FALLBACK_CATALOG); setStatus(""); }}>恢复默认地址</button>
        </section>
      </main>

      <footer>
        <span role="status">
          {status || (loaded ? page === "Windows 策略" ? "Windows 策略需单独应用" : "保存后同步到主窗口" : "正在读取设置…")}
        </span>
        <button type="button" className="w-24 font-medium disabled:opacity-50" onClick={() => void save()} disabled={saving || !loaded}>
          {saving ? "保存中…" : "保存设置"}
        </button>
      </footer>
    </div>
  );
}
