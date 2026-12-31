use std::path::PathBuf;
use std::sync::Mutex;

use tauri::{AppHandle, Manager};

use crate::autostart;
use crate::error::AppError;
use crate::models::AppSettings;

/// 是否为安装后的 exe（排除 cargo target 目录，避免 `tauri dev` / 本地构建写注册表自启）
pub fn is_installed_executable(exe: &std::path::Path) -> bool {
    let text = exe.to_string_lossy().to_lowercase();
    !text.contains("\\target\\") && !text.contains("/target/")
}

/// 本地日期（`YYYY-MM-DD`）。Windows 用 `GetLocalTime` 取本地时区日期；
/// 其它平台按 UTC 日期换算（当前发行目标只有 Windows，此处仅保证可编译）。
#[cfg(target_os = "windows")]
pub fn today_string() -> String {
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    let mut st: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut st) };
    format!("{:04}-{:02}-{:02}", st.wYear, st.wMonth, st.wDay)
}

#[cfg(not(target_os = "windows"))]
pub fn today_string() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

/// 全局应用状态：HTTP 客户端、缓存目录与持久化设置。
/// 由 `lib.rs` 的 `setup` 创建并 `app.manage(...)`，命令通过 `State<'_, AppState>` 读取。
pub struct AppState {
    pub client: reqwest::Client,
    pub cache_dir: PathBuf,
    pub config_path: PathBuf,
    settings: Mutex<AppSettings>,
}

impl AppState {
    pub fn init(app: &AppHandle) -> Result<Self, AppError> {
        let data_dir = app
            .path()
            .app_data_dir()
            .map_err(|err| AppError::Other(format!("无法定位应用数据目录：{err}")))?;
        let cache_dir = data_dir.join("cache");
        std::fs::create_dir_all(cache_dir.join("images"))?;
        std::fs::create_dir_all(cache_dir.join("composed"))?;

        // 可自定义选项统一放在规范化分离的 config 目录：config/（设置）与 cache/（缓存）互不混杂
        let config_dir = data_dir.join("config");
        std::fs::create_dir_all(&config_dir)?;
        let config_path = config_dir.join("settings.json");
        let fresh_install = !config_path.exists();
        if fresh_install {
            // 兼容旧版本：settings.json 曾直接放在数据根目录，首次升级时迁移到 config/
            let legacy = data_dir.join("settings.json");
            if legacy.exists() {
                let _ = std::fs::rename(&legacy, &config_path);
            }
        }
        let mut settings = std::fs::read_to_string(&config_path)
            .ok()
            .and_then(|text| serde_json::from_str::<AppSettings>(&text).ok())
            .unwrap_or_default();
        // 水印初始位置调整：旧版默认（0.85, 0.80）/（0.85, 0.89）升级到新默认，用户自定义位置保持不变
        let source_changed = settings.migrate_source();
        if settings.logo.migrate_legacy_default() || source_changed {
            if let Ok(text) = serde_json::to_string_pretty(&settings) {
                let _ = std::fs::write(&config_path, text);
            }
        }

        // 全新安装：按默认设置写入开机自启（安装目录里的 exe 才写，dev/本地构建不写），
        // 并把默认配置立即落盘，保证自动更新首检时四项默认状态已经稳定。
        if fresh_install && !config_path.exists() {
            if settings.auto_start {
                if let Ok(exe) = std::env::current_exe() {
                    if is_installed_executable(&exe) {
                        if let Err(err) = autostart::set_auto_start(true, &exe) {
                            eprintln!("写入默认开机自启失败（忽略）：{err}");
                        }
                    }
                }
            }
            if let Ok(text) = serde_json::to_string_pretty(&settings) {
                let _ = std::fs::write(&config_path, text);
            }
        }

        let client = reqwest::Client::builder()
            .user_agent(format!(
                "WeWall/{} (https://github.com/imSoHot/wewall)",
                env!("CARGO_PKG_VERSION")
            ))
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .map_err(|err| AppError::Other(format!("HTTP 客户端初始化失败：{err}")))?;

        Ok(Self {
            client,
            cache_dir,
            config_path,
            settings: Mutex::new(settings),
        })
    }

    /// 读取设置副本（避免把锁带出作用域）。
    pub fn settings(&self) -> AppSettings {
        self.settings
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    pub fn update_settings(&self, settings: AppSettings) -> Result<(), AppError> {
        if let Some(parent) = self.config_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(&settings)?;
        std::fs::write(&self.config_path, text)?;
        if let Ok(mut guard) = self.settings.lock() {
            *guard = settings;
        }
        Ok(())
    }
}
