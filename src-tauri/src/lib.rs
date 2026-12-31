mod autostart;
mod cleanup;
mod desktop;
mod commands;
mod compositor;
mod error;
mod fetcher;
mod models;
mod settings;
mod win_wallpaper;
mod windows_policy;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, WindowEvent};

#[tauri::command]
async fn open_settings(app: tauri::AppHandle) -> Result<(), String> {
    // Serialize tray and toolbar requests without blocking the Windows event loop.
    static OPEN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _guard = OPEN.lock().await;
    let window = match app.get_webview_window("settings") {
        Some(window) => window,
        None => tauri::WebviewWindowBuilder::new(
            &app,
            "settings",
            tauri::WebviewUrl::App("index.html?window=settings".into()),
        )
        .title("Welleast Wallpaper · 设置")
        .inner_size(460.0, 540.0)
        .min_inner_size(420.0, 480.0)
        .resizable(true)
        .center()
        .build()
        .map_err(|err| err.to_string())?,
    };
    window.unminimize().map_err(|err| err.to_string())?;
    window.show().map_err(|err| err.to_string())?;
    window.set_focus().map_err(|err| err.to_string())
}

pub fn run() {
    #[cfg(windows)]
    windows_policy::run_helper_if_requested();
    let mut app = tauri::Builder::default()
        // 单实例必须最先注册：再次双击桌面快捷方式时，新进程在插件初始化阶段就会把请求转给
        // 已运行的实例并退出，不会创建第二个窗口、托盘图标或后台任务。
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            open_settings,
            commands::get_wallpapers,
            commands::lock_logo_position,
            commands::set_local_wallpaper,
            commands::save_and_apply_wallpaper,
            commands::quick_switch_now,
            commands::set_auto_start,
            commands::get_auto_start,
            commands::ensure_default_logo,
            commands::read_logo_data_url,
            commands::load_settings,
            commands::save_settings,
            windows_policy::read_windows_policy,
            windows_policy::apply_windows_policy,
        ])
        .on_window_event(|window, event| {
            // 仅主窗口「关闭 = 收进托盘」；独立的设置窗口直接正常关闭
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("构建 Tauri 应用失败");

    // 显式初始化状态与托盘（不依赖 setup 钩子），保证前端首个 invoke 之前状态已就绪
    let init = (|| -> Result<(), Box<dyn std::error::Error>> {
        let state = settings::AppState::init(app.handle())?;
        app.manage(state);
        build_tray(&mut app)?;
        Ok(())
    })();

    if let Err(err) = init {
        eprintln!("状态/托盘初始化失败：{err}");
    }

    // 一次性清理历史安装残留（NSIS 旧卸载项 / 旧 WeWallpaper 客户端），放后台线程避免拖慢启动
    if let Some(state) = app.try_state::<settings::AppState>() {
        if let Some(config_dir) = state.config_path.parent().map(std::path::Path::to_path_buf) {
            std::thread::spawn(move || cleanup::run_startup_cleanup(&config_dir));
        }
    }

    spawn_auto_update(app.handle().clone());

    app.run(|_, _| {});
}

fn retry_due(changed: bool, elapsed: std::time::Duration) -> bool {
    changed || elapsed >= std::time::Duration::from_secs(30 * 60)
}

#[test]
fn retry_interval_and_day_change() {
    use std::time::Duration;
    assert!(!retry_due(false, Duration::from_secs(1799)));
    assert!(retry_due(false, Duration::from_secs(1800)));
    assert!(retry_due(true, Duration::ZERO));
}

/// 启动后检查，失败时每 30 分钟重试，跨日重新检查。
fn spawn_auto_update(app: tauri::AppHandle) {
    use std::time::{Duration, Instant};

    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(20)).await;
        let mut last_check = None;
        loop {
            let settings = app.state::<settings::AppState>().settings();
            let source = (settings::today_string(), settings.catalog_url);
            let due = last_check.as_ref().map_or(true, |(previous, checked): &(_, Instant)| {
                retry_due(previous != &source, checked.elapsed())
            });
            if !settings.auto_update {
                last_check = None;
            } else if due {
                last_check = Some((source, Instant::now()));
                match commands::auto_update_once(&app).await {
                    Ok(Some(result)) => {
                        eprintln!("自动更新已应用：{}", result.output_path);
                    }
                    Ok(None) => {}
                    Err(err) => eprintln!("自动更新失败：{err}"),
                }
            }
            tokio::time::sleep(Duration::from_secs(20)).await;
        }
    });
}

/// 系统托盘：打开主界面 / 设置 / 立即更新锁屏 / 退出。
fn build_tray(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let show = MenuItem::with_id(app, "show", "打开主界面", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "设置", true, None::<&str>)?;
    let switch = MenuItem::with_id(app, "switch", "立即切换壁纸", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &settings, &switch, &quit])?;

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("每日壁纸 WeWall");
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            "settings" => {
                let handle = app.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(err) = open_settings(handle).await {
                        eprintln!("打开设置窗口失败：{err}");
                    }
                });
            }
            "switch" => {
                let handle = app.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(err) = commands::quick_switch(&handle).await {
                        eprintln!("立即切换壁纸失败：{err}");
                    }
                });
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
        })
        .build(app)?;

    Ok(())
}
