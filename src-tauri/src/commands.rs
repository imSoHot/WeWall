use std::path::{Path, PathBuf};

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use tauri::{AppHandle, Manager, State};

use crate::error::AppError;
use crate::models::{AppSettings, ApplyOptions, ApplyResult, WallpaperItem};
use crate::settings::AppState;
use crate::{autostart, compositor, fetcher, win_wallpaper};

const MAX_LOGO_BYTES: usize = 8 * 1024 * 1024;

/// 内置默认水印（沿用旧 C# 客户端的 `DefaultLogo.png`），编译期嵌入，
/// 首次使用时释放到数据目录，用户未自选 LOGO 也能合成出带水印的壁纸。
const DEFAULT_LOGO_BYTES: &[u8] = include_bytes!("../icons/logo-default.png");

fn default_logo_path(cache_dir: &Path) -> PathBuf {
    match cache_dir.parent() {
        Some(dir) => dir.join("logo-default.png"),
        None => cache_dir.join("logo-default.png"),
    }
}

/// 把内置 LOGO 落盘（已存在且大小一致则跳过），返回本地路径。
pub(crate) fn ensure_default_logo_on_disk(cache_dir: &Path) -> Result<PathBuf, AppError> {
    let path = default_logo_path(cache_dir);
    let up_to_date = std::fs::metadata(&path)
        .map(|meta| meta.len() as usize == DEFAULT_LOGO_BYTES.len())
        .unwrap_or(false);
    if !up_to_date {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, DEFAULT_LOGO_BYTES)?;
    }
    Ok(path)
}

/// 返回内置默认 LOGO 的本地路径，供前端画布预览与首次配置使用。
#[tauri::command]
pub fn ensure_default_logo(state: State<'_, AppState>) -> Result<String, AppError> {
    let path = ensure_default_logo_on_disk(&state.cache_dir)?;
    Ok(path.to_string_lossy().to_string())
}

/// 拉取壁纸清单。`refresh = true` 时跳过本地缓存直连上游。
#[tauri::command]
pub async fn get_wallpapers(
    state: State<'_, AppState>,
    refresh: Option<bool>,
    limit: Option<usize>,
    builtin_dark: Option<bool>,
) -> Result<Vec<WallpaperItem>, AppError> {
    if let Some(path) = state.settings().local_wallpaper {
        let cache_dir = state.cache_dir.clone();
        let item = tauri::async_runtime::spawn_blocking(move || {
            let path = resolve_local_wallpaper(&cache_dir, &path, builtin_dark)?;
            let mut item = local_item(path.clone());
            item.url = local_preview(&path)?;
            Ok::<_, AppError>(item)
        })
            .await
            .map_err(|err| AppError::Other(err.to_string()))??;
        return Ok(vec![item]);
    }
    let client = state.client.clone();
    let cache_dir = state.cache_dir.clone();
    let configured = state.settings().catalog_url;
    let catalog_url = if configured.trim().is_empty() {
        fetcher::DEFAULT_CATALOG_URL.to_string()
    } else {
        configured
    };
    let items =
        fetcher::load_catalog(&client, &cache_dir, &catalog_url, refresh.unwrap_or(false)).await?;
    Ok(match limit {
        Some(count) => items.into_iter().take(count).collect(),
        None => items,
    })
}

const LIGHT_WALLPAPER: &str = "windows_xp_1080p.jpg";
const DARK_WALLPAPER: &str = "merging_bubbles_1080p.jpg";

fn resolve_local_wallpaper(
    cache_dir: &Path,
    source: &str,
    builtin_dark: Option<bool>,
) -> Result<String, AppError> {
    if source != crate::models::BUILTIN_WALLPAPER {
        return Ok(source.to_string());
    }
    let name = match builtin_dark {
        Some(true) => DARK_WALLPAPER,
        Some(false) => LIGHT_WALLPAPER,
        None => builtin_wallpaper_name(),
    };
    let bytes: &[u8] = match name {
        DARK_WALLPAPER => include_bytes!("../wallpapers/merging_bubbles_1080p.jpg"),
        _ => include_bytes!("../wallpapers/windows_xp_1080p.jpg"),
    };
    let dir = cache_dir.join("builtin-wallpapers");
    static ASSET_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = ASSET_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(name);
    if std::fs::read(&path).ok().as_deref() != Some(bytes) {
        std::fs::write(&path, bytes)?;
    }
    Ok(path.to_string_lossy().into_owned())
}

fn builtin_wallpaper_name() -> &'static str {
    #[cfg(windows)]
    {
        use winreg::{enums::HKEY_CURRENT_USER, RegKey};
        let theme = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
            .and_then(|key| key.get_value::<u32, _>("AppsUseLightTheme"));
        if matches!(theme, Ok(0)) {
            return DARK_WALLPAPER;
        }
    }
    LIGHT_WALLPAPER
}

fn local_item(path: String) -> WallpaperItem {
    let title = Path::new(&path)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    WallpaperItem {
        date: crate::settings::today_string(),
        title,
        copyright: String::new(),
        url: String::new(),
        hd_url: None,
        region: None,
        local_path: Some(path),
    }
}

fn local_preview(path: &str) -> Result<String, AppError> {
    let image = image::ImageReader::open(path)?
        .with_guessed_format()?
        .decode()?;
    let preview = image.thumbnail(1600, 1600).into_rgb8();
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 85).encode_image(&preview)?;
    Ok(format!("data:image/jpeg;base64,{}", STANDARD.encode(bytes)))
}

#[tauri::command]
pub async fn set_local_wallpaper(
    path: Option<String>,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    if let Some(selected) = path.as_ref().filter(|path| path.as_str() != crate::models::BUILTIN_WALLPAPER).cloned() {
        tauri::async_runtime::spawn_blocking(move || local_preview(&selected))
            .await
            .map_err(|err| AppError::Other(err.to_string()))??;
    }
    let mut settings = state.settings();
    settings.local_wallpaper = path;
    settings.last_auto_lock_wallpaper_date = None;
    state.update_settings(settings)
}

/// 下载原图 -> 合成 LOGO -> 输出 JPEG，并按需应用到桌面 / 锁屏。
#[tauri::command]
pub async fn save_and_apply_wallpaper(
    state: State<'_, AppState>,
    options: ApplyOptions,
) -> Result<ApplyResult, AppError> {
    let client = state.client.clone();
    let cache_dir = state.cache_dir.clone();
    let date = options.wallpaper.date.clone();
    let applied_lock = options.set_lock_screen;
    let result = apply_with_state(&client, &cache_dir, options).await?;
    if applied_lock {
        // 前端「保存并生效 / 应用壁纸」是用户手动挑选，记录当天日期供自动更新让位
        record_applied_date(&state, &date, true);
    }
    Ok(result)
}

/// 托盘「立即切换壁纸」：取清单里最新一张 + 已保存的 LOGO 配置直接应用。
#[tauri::command]
pub async fn quick_switch_now(app: AppHandle) -> Result<ApplyResult, AppError> {
    quick_switch(&app).await
}

/// 开机自启开关。
#[tauri::command]
pub async fn set_auto_start(enabled: bool, state: State<'_, AppState>) -> Result<bool, AppError> {
    let exe = std::env::current_exe()
        .map_err(|err| AppError::Other(format!("无法获取可执行文件路径：{err}")))?;
    autostart::set_auto_start(enabled, &exe)?;

    let mut settings = state.settings();
    settings.auto_start = enabled;
    state.update_settings(settings)?;
    Ok(enabled)
}

#[tauri::command]
pub async fn get_auto_start(state: State<'_, AppState>) -> Result<bool, AppError> {
    if autostart::is_auto_start_enabled()? {
        return Ok(true);
    }
    // 设置里声明自启但注册表没有（旧版配置或升级覆盖）：按当前设置补齐，仅安装版 exe
    if state.settings().auto_start {
        if let Ok(exe) = std::env::current_exe() {
            if crate::settings::is_installed_executable(&exe) {
                autostart::set_auto_start(true, &exe)?;
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// 读取 LOGO 文件为 data URL，供前端画布直接预览（避免开 asset 协议）。
#[tauri::command]
pub async fn read_logo_data_url(path: String) -> Result<String, AppError> {
    let file = PathBuf::from(&path);
    let meta = tokio::fs::metadata(&file)
        .await
        .map_err(|err| AppError::Other(format!("读取 LOGO 失败：{err}")))?;
    if meta.len() as usize > MAX_LOGO_BYTES {
        return Err(AppError::Other("LOGO 文件过大（上限 8 MB）".to_string()));
    }

    let bytes = tokio::fs::read(&file).await?;
    let mime = match file
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        Some("bmp") => "image/bmp",
        Some("gif") => "image/gif",
        _ => "image/jpeg",
    };

    Ok(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
}

#[tauri::command]
pub async fn load_settings(state: State<'_, AppState>) -> Result<AppSettings, AppError> {
    Ok(state.settings())
}

#[tauri::command]
pub async fn save_settings(
    mut settings: AppSettings,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    let current = state.settings();
    settings.local_wallpaper = current.local_wallpaper;
    settings.last_auto_lock_wallpaper_date = current.last_auto_lock_wallpaper_date;
    // `last_applied_date` / `last_manual_date` 只由后端维护，前端保存设置时不覆盖它们
    if settings.last_applied_date.is_none() {
        settings.last_applied_date = state.settings().last_applied_date;
    }
    if settings.last_manual_date.is_none() {
        settings.last_manual_date = state.settings().last_manual_date;
    }
    state.update_settings(settings)
}

/// 记录一次成功落地的壁纸日期，供自动更新做增量判断。
///
/// `manual = true` 表示用户当天手动挑选应用了壁纸/锁屏（主界面应用按钮或托盘
/// 「立即切换」），自动更新当天不再刷新；`false` 表示自动更新自己写入的。
fn record_applied_date(state: &AppState, date: &str, manual: bool) {
    let mut settings = state.settings();
    settings.last_applied_date = Some(date.to_string());
    if manual {
        settings.last_manual_date = Some(crate::settings::today_string());
    }
    if let Err(err) = state.update_settings(settings) {
        eprintln!("记录已应用壁纸日期失败：{err}");
    }
}

fn snapshot(app: &AppHandle) -> (reqwest::Client, PathBuf, AppSettings) {
    let state = app.state::<AppState>();
    (
        state.client.clone(),
        state.cache_dir.clone(),
        state.settings(),
    )
}

/// 命令与托盘共用的核心流程。
pub(crate) async fn apply_with_state(
    client: &reqwest::Client,
    cache_dir: &Path,
    options: ApplyOptions,
) -> Result<ApplyResult, AppError> {
    let source = fetcher::ensure_image_cached(client, cache_dir, &options.wallpaper).await?;
    let builtin = source.parent() == Some(cache_dir.join("builtin-wallpapers").as_path());
    let prefix = if builtin {
        match source.file_name().and_then(|name| name.to_str()) {
            Some(DARK_WALLPAPER) => "builtin-dark-",
            _ => "builtin-light-",
        }
    } else if options.wallpaper.local_path.is_some() {
        "local-"
    } else {
        ""
    };
    let lock_only = options.set_lock_screen && !options.set_desktop;
    let suffix = if lock_only { "-auto" } else { "" };
    let asset_version = if builtin { concat!(env!("CARGO_PKG_VERSION"), "-") } else { "" };
    let name = format!("{prefix}{asset_version}{}{suffix}", options.wallpaper.date);

    let output = match options.output_path.as_deref().map(str::trim) {
        Some(path) if !path.is_empty() => PathBuf::from(path),
        _ => cache_dir.join("composed").join(format!("{name}.jpg")),
    };
    if let Some(parent) = output.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    let mut logo = options.logo.clone();
    // 用户没选 LOGO 时回落到内置水印，保证「保存并生效」一定有水印
    if logo.enabled
        && logo
            .logo_path
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .is_empty()
    {
        let fallback = ensure_default_logo_on_disk(cache_dir)?;
        logo.logo_path = Some(fallback.to_string_lossy().to_string());
    }
    // 桌面合成用用户拖拽后的位置；锁屏稍后单独按系统版本默认位置合成
    let desktop_logo = logo.clone();
    let compose_source = source.clone();
    let compose_output = output.clone();
    let composed = tauri::async_runtime::spawn_blocking(move || {
        compositor::compose(&compose_source, &compose_output, &desktop_logo,
            options.set_desktop.then(win_wallpaper::primary_screen_size).flatten())
    })
    .await
    .map_err(|err| AppError::Other(format!("合成任务执行失败：{err}")))??;

    let mut applied_desktop = false;
    let mut applied_lock_screen = false;

    if options.set_desktop {
        let path = composed.path.clone();
        tauri::async_runtime::spawn_blocking(move || win_wallpaper::set_desktop_wallpaper(&path))
            .await
            .map_err(|err| AppError::Other(format!("设置桌面壁纸失败：{err}")))??;
        applied_desktop = true;
    }

    if options.set_lock_screen {
        // 锁屏水印初始位置按 Windows 版本自动判断：Win11 正下方居中，Win10 右下角。
        // 桌面用用户拖拽后的位置，锁屏单独合成一张，两张图互不影响。
        let lock_logo = {
            let (x_ratio, y_ratio) = win_wallpaper::lock_logo_position();
            let mut config = logo.clone();
            config.x_ratio = x_ratio;
            config.y_ratio = y_ratio;
            config
        };
        let lock_output = cache_dir.join("composed").join(format!("{name}-lock.jpg"));
        let compose_source = source.clone();
        let compose_output = lock_output.clone();
        let lock_composed = tauri::async_runtime::spawn_blocking(move || {
            compositor::compose(&compose_source, &compose_output, &lock_logo, win_wallpaper::primary_screen_size())
        })
        .await
        .map_err(|err| AppError::Other(format!("锁屏合成任务执行失败：{err}")))??;

        let path = lock_composed.path;
        tauri::async_runtime::spawn_blocking(move || {
            win_wallpaper::set_lock_screen_wallpaper(&path)
        })
        .await
        .map_err(|err| AppError::Other(format!("设置锁屏壁纸失败：{err}")))??;
        applied_lock_screen = true;
    }

    Ok(ApplyResult {
        output_path: composed.path.to_string_lossy().to_string(),
        width: composed.width,
        height: composed.height,
        applied_desktop,
        applied_lock_screen,
    })
}

async fn active_wallpaper(
    client: &reqwest::Client,
    cache_dir: &Path,
    settings: &AppSettings,
    refresh: bool,
) -> Result<WallpaperItem, AppError> {
    if let Some(path) = &settings.local_wallpaper {
        return Ok(local_item(resolve_local_wallpaper(cache_dir, path, None)?));
    }
    fetcher::load_catalog(client, cache_dir, &settings.catalog_url, refresh)
        .await?
        .into_iter()
        .next()
        .ok_or_else(|| AppError::Other("壁纸清单为空".to_string()))
}

pub(crate) async fn quick_switch(app: &AppHandle) -> Result<ApplyResult, AppError> {
    let (client, cache_dir, settings) = snapshot(app);
    let latest = active_wallpaper(&client, &cache_dir, &settings, false).await?;
    let date = latest.date.clone();

    let result = apply_with_state(
        &client,
        &cache_dir,
        ApplyOptions {
            wallpaper: latest,
            logo: settings.logo,
            set_desktop: settings.local_wallpaper.as_deref() != Some(crate::models::BUILTIN_WALLPAPER),
            set_lock_screen: settings.sync_lock_screen || settings.local_wallpaper.as_deref() == Some(crate::models::BUILTIN_WALLPAPER),
            output_path: None,
        },
    )
    .await?;

    if result.applied_lock_screen {
        record_applied_date(&app.state::<AppState>(), &date, true);
    }
    Ok(result)
}

/// 每天自动更新一次锁屏，手动设置锁屏后当天让位。
pub(crate) async fn auto_update_once(app: &AppHandle) -> Result<Option<ApplyResult>, AppError> {
    let (client, cache_dir, settings) = snapshot(app);
    let today = crate::settings::today_string();
    let builtin = settings.local_wallpaper.as_deref() == Some(crate::models::BUILTIN_WALLPAPER);
    let builtin_name = builtin.then(builtin_wallpaper_name);
    let completed = if let Some(name) = builtin_name {
        format!("{today}:{}:{name}", env!("CARGO_PKG_VERSION"))
    } else {
        today.clone()
    };
    if !settings.auto_update
        || settings.last_manual_date.as_deref() == Some(&today)
        || settings.last_auto_lock_wallpaper_date.as_deref() == Some(&completed)
    {
        return Ok(None);
    }
    let latest = active_wallpaper(&client, &cache_dir, &settings, true).await?;
    if latest.date != today || builtin_name.is_some_and(|name| latest.title != name) {
        return Ok(None);
    }
    let state = app.state::<AppState>();
    let current = state.settings();
    if !current.auto_update
        || current.local_wallpaper != settings.local_wallpaper
        || current.catalog_url != settings.catalog_url
        || current.last_manual_date.as_deref() == Some(&today)
    {
        return Ok(None);
    }

    let result = apply_with_state(
        &client,
        &cache_dir,
        ApplyOptions {
            wallpaper: latest,
            logo: current.logo,
            set_desktop: false,
            set_lock_screen: true,
            output_path: None,
        },
    )
    .await?;

    let mut current = state.settings();
    if result.applied_lock_screen
        && current.local_wallpaper == settings.local_wallpaper
        && current.catalog_url == settings.catalog_url
    {
        current.last_auto_lock_wallpaper_date = Some(completed);
        state.update_settings(current)?;
    }
    Ok(Some(result))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_preview_selects_each_theme_and_refreshes_cached_wallpaper() {
        let cache = std::env::temp_dir().join(format!("wewall-builtin-preview-{}", std::process::id()));
        let original = include_bytes!("../wallpapers/merging_bubbles_1080p.jpg");
        let builtin_dir = cache.join("builtin-wallpapers");
        std::fs::create_dir_all(&builtin_dir).unwrap();
        std::fs::write(builtin_dir.join(DARK_WALLPAPER), vec![0; original.len()]).unwrap();
        let builtin = crate::models::BUILTIN_WALLPAPER;
        let dark = resolve_local_wallpaper(&cache, builtin, Some(true)).unwrap();
        let light = resolve_local_wallpaper(&cache, builtin, Some(false)).unwrap();
        assert!(Path::new(&dark).ends_with(DARK_WALLPAPER));
        assert!(Path::new(&light).ends_with(LIGHT_WALLPAPER));
        assert_eq!(std::fs::read(dark).unwrap(), original.as_slice());
        assert_eq!(resolve_local_wallpaper(&cache, "custom.jpg", Some(true)).unwrap(), "custom.jpg");
    }

    #[test]
    fn new_settings_use_builtin_wallpaper_and_preserve_explicit_online_source() {
        assert_eq!(
            AppSettings::default().local_wallpaper.as_deref(),
            Some(crate::models::BUILTIN_WALLPAPER)
        );
        let old: AppSettings = serde_json::from_str(r#"{"local_wallpaper":null}"#).unwrap();
        assert_eq!(old.local_wallpaper, None);
        for asset in [
            include_bytes!("../wallpapers/windows_xp_1080p.jpg").as_slice(),
            include_bytes!("../wallpapers/merging_bubbles_1080p.jpg").as_slice(),
        ] {
            let image = image::load_from_memory(asset).unwrap();
            assert_eq!((image.width(), image.height()), (1920, 1080));
        }
    }

    #[test]
    fn legacy_settings_recheck_auto_lock_wallpaper() {
        let settings: AppSettings = serde_json::from_str(
            r#"{"last_auto_lock_day":"2026-12-23","last_manual_date":"2026-12-22"}"#,
        )
        .unwrap();
        assert_eq!(settings.last_auto_lock_wallpaper_date, None);
        assert_eq!(settings.last_manual_date.as_deref(), Some("2026-12-22"));
    }

    #[tokio::test]
    async fn local_wallpaper_preview_and_source_work_without_catalog() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("icons/logo-default.png");
        let path_text = path.to_str().unwrap();
        let settings = AppSettings {
            local_wallpaper: Some(path_text.to_string()),
            catalog_url: "invalid-online-catalog".to_string(),
            ..AppSettings::default()
        };
        let client = reqwest::Client::new();
        let item = active_wallpaper(&client, Path::new("unused-cache"), &settings, true)
            .await
            .unwrap();
        assert!(item.url.is_empty());
        assert_eq!(
            fetcher::ensure_image_cached(&client, Path::new("unused-cache"), &item)
                .await
                .unwrap(),
            path
        );
        assert!(local_preview(path_text)
            .unwrap()
            .starts_with("data:image/jpeg;base64,"));
    }

    #[test]
    fn embedded_default_logo_is_decodable() {
        let image = image::load_from_memory(DEFAULT_LOGO_BYTES).expect("内置 LOGO 应可解码");
        assert!(image.width() > 100, "内置 LOGO 宽度异常：{}", image.width());
        assert!(
            image.height() > 50,
            "内置 LOGO 高度异常：{}",
            image.height()
        );
    }

    #[test]
    fn default_logo_released_to_data_dir() {
        let root = std::env::temp_dir().join("ww_logo_release_test");
        let cache = root.join("cache");
        std::fs::create_dir_all(&cache).unwrap();

        let path = ensure_default_logo_on_disk(&cache).unwrap();
        assert!(path.exists(), "默认 LOGO 未落盘：{}", path.display());
        assert_eq!(
            std::fs::metadata(&path).unwrap().len() as usize,
            DEFAULT_LOGO_BYTES.len()
        );
        // 落在数据目录（cache 的上一级），而不是 cache 内部
        assert_eq!(path.parent(), Some(cache.parent().unwrap()));

        // 重复调用应幂等
        let again = ensure_default_logo_on_disk(&cache).unwrap();
        assert_eq!(path, again);
    }
}
