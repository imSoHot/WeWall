//! 历史安装残留清理（启动时执行，保守策略）。
//!
//! 背景：同一应用先后用过 NSIS（用户级）与 MSI（机器级）两种安装器，二者互不
//! 感知，升级后「安装的应用」会同时出现多条同名条目；更早的 WeWallpaper 1.0.2
//! （旧 C# 客户端）也以 NSIS 用户级形式残留，其开机自启注册表值会在系统托盘
//! 产生第二个图标。
//!
//! 策略：
//! 1. 每次启动：HKCU Run 中 `WeWallpaper` 自启值存在则删除（先结束旧客户端进程，
//!    托盘图标随进程退出消失）；
//! 2. 一次性（`config/legacy-cleanup.done` 标记，只尝试一轮）：
//!    - 机器上存在 MSI 版 WeWall（HKLM 卸载项）且 HKCU 的 NSIS 卸载项 `WeWall`
//!      版本低于当前版本时，视为 NSIS 残留：仅删除其卸载注册表键与 uninstall.exe，
//!      不触碰共享安装目录里的文件与快捷方式，MSI 安装不受影响；
//!    - HKCU NSIS 卸载项 `WeWallpaper` 存在时：调用其官方静默卸载器（独立目录，
//!      无共享文件风险），失败则退化为直接删除卸载键。

#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::Path;
#[cfg(windows)]
use std::path::PathBuf;

/// 按数字段比较 `x.y.z` 形式的版本号；缺省段按 0 处理，无法解析的段按字典序兜底。
fn version_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let mut sa = a.split('.');
    let mut sb = b.split('.');
    loop {
        let pa = sa.next();
        let pb = sb.next();
        match (pa, pb) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, Some(_)) => {
                // a 缺段：只有 b 剩余段全为 0 才相等
                return if sb.all(|s| s.parse::<u64>().map(|v| v == 0).unwrap_or(false)) {
                    std::cmp::Ordering::Equal
                } else {
                    std::cmp::Ordering::Less
                };
            }
            (Some(_), None) => {
                return if sa.all(|s| s.parse::<u64>().map(|v| v == 0).unwrap_or(false)) {
                    std::cmp::Ordering::Equal
                } else {
                    std::cmp::Ordering::Greater
                };
            }
            (Some(x), Some(y)) => {
                let ox = x.parse::<u64>().ok();
                let oy = y.parse::<u64>().ok();
                let ord = match (ox, oy) {
                    (Some(vx), Some(vy)) => vx.cmp(&vy),
                    _ => x.cmp(y),
                };
                if ord != std::cmp::Ordering::Equal {
                    return ord;
                }
            }
        }
    }
}

#[cfg(not(windows))]
pub fn run_startup_cleanup(_config_dir: &Path) {}

#[cfg(windows)]
pub fn run_startup_cleanup(config_dir: &Path) {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE};

    // 1) 旧客户端的开机自启残留：托盘多图标的来源，每次启动都尝试清理
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(run_key) = hkcu.open_subkey_with_flags(RUN_KEY, KEY_QUERY_VALUE | KEY_SET_VALUE) {
        if let Ok(value) = run_key.get_value::<String, _>(LEGACY_AUTOSTART_VALUE) {
            if value.to_ascii_lowercase().contains("wewallpaper") {
                kill_legacy_process(&value);
                match run_key.delete_value(LEGACY_AUTOSTART_VALUE) {
                    Ok(()) => eprintln!("已移除旧 WeWallpaper 开机自启项"),
                    Err(err) => eprintln!("移除旧 WeWallpaper 自启项失败：{err}"),
                }
            }
        }
    }

    // 2) 卸载项清理只做一轮（无论成败都写标记，避免每次启动反复尝试）
    let marker = config_dir.join("legacy-cleanup.done");
    if marker.exists() {
        return;
    }

    if detect_msi_install(PRODUCT_NAME) {
        remove_stale_nsis_self(&hkcu);
    }
    uninstall_legacy_product(&hkcu);

    if let Err(err) = std::fs::write(&marker, format!("attempted at startup, v{}\n", env!("CARGO_PKG_VERSION"))) {
        eprintln!("写入清理标记失败：{err}");
    }

    // 3) 从机器级 MSI 迁移到用户级 MSI/MSI 后，旧 HKLM 卸载条目会与新条目
    //    同时出现在「安装的应用」里；单独用一个标记做一次性清理。
    let migration_marker = config_dir.join("peruser-migration.done");
    if migration_marker.exists() {
        return;
    }
    if detect_user_msi_install(PRODUCT_NAME) {
        remove_stale_nsis_self(&hkcu);
        remove_stale_machine_msi(PRODUCT_NAME);
    }
    if let Err(err) = std::fs::write(&migration_marker, format!("attempted at startup, v{}\n", env!("CARGO_PKG_VERSION"))) {
        eprintln!("写入迁移清理标记失败：{err}");
    }
}

#[cfg(windows)]
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
#[cfg(windows)]
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
const PRODUCT_NAME: &str = "WeWall";
#[cfg(windows)]
const LEGACY_PRODUCT: &str = "WeWallpaper";
#[cfg(windows)]
const LEGACY_AUTOSTART_VALUE: &str = "WeWallpaper";
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[cfg(windows)]
use winreg::RegKey;

/// 从 Run 值（形如 `"C:\...\x.exe" args` 或 `C:\...\x.exe args`）里取出镜像文件名并结束进程。
#[cfg(windows)]
fn kill_legacy_process(run_value: &str) {
    let exe_path = run_value
        .split('"')
        .nth(1)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            run_value
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .to_string()
        });
    let Some(image) = Path::new(&exe_path).file_name().and_then(|n| n.to_str()) else {
        return;
    };
    let result = std::process::Command::new("taskkill")
        .args(["/F", "/IM", image, "/T"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    match result {
        Ok(output) if output.status.success() => eprintln!("已结束旧客户端进程：{image}"),
        _ => {}
    }
}

/// 是否存在指定的 MSI 卸载项（HKLM，`WindowsInstaller` 标记非零）。
#[cfg(windows)]
fn detect_msi_install(product: &str) -> bool {
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ};

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    for sub in [
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
    ] {
        let Ok(root) = hklm.open_subkey_with_flags(sub, KEY_READ) else {
            continue;
        };
        for key_name in root.enum_keys().flatten() {
            let Ok(key) = root.open_subkey_with_flags(&key_name, winreg::enums::KEY_QUERY_VALUE)
            else {
                continue;
            };
            let display = key.get_value::<String, _>("DisplayName").ok();
            let is_msi = key
                .get_value::<u32, _>("WindowsInstaller")
                .map(|v| v != 0)
                .unwrap_or(false);
            if display.as_deref() == Some(product) && is_msi {
                return true;
            }
        }
    }
    false
}

/// 是否存在用户级（HKCU）的 MSI 卸载项。
#[cfg(windows)]
fn detect_user_msi_install(product: &str) -> bool {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    for sub in [
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
    ] {
        let Ok(root) = hkcu.open_subkey_with_flags(sub, KEY_READ) else {
            continue;
        };
        for key_name in root.enum_keys().flatten() {
            let Ok(key) = root.open_subkey_with_flags(&key_name, winreg::enums::KEY_QUERY_VALUE)
            else {
                continue;
            };
            let display = key.get_value::<String, _>("DisplayName").ok();
            let is_msi = key
                .get_value::<u32, _>("WindowsInstaller")
                .map(|v| v != 0)
                .unwrap_or(false);
            if display.as_deref() == Some(product) && is_msi {
                return true;
            }
        }
    }
    false
}

/// 当前已是用户级安装时，移除 HKLM 里版本更低的机器级 MSI 卸载条目，
/// 避免「安装的应用」出现两条同名记录。共享文件与快捷方式不动。
#[cfg(windows)]
fn remove_stale_machine_msi(product: &str) {
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_ALL_ACCESS};

    let current = env!("CARGO_PKG_VERSION");
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    for sub in [
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
    ] {
        let Ok(root) = hklm.open_subkey_with_flags(sub, KEY_ALL_ACCESS) else {
            continue;
        };
        let names: Vec<String> = root.enum_keys().flatten().collect();
        for name in names {
            let Ok(key) = root.open_subkey_with_flags(&name, winreg::enums::KEY_QUERY_VALUE)
            else {
                continue;
            };
            let display = key.get_value::<String, _>("DisplayName").ok();
            let is_msi = key
                .get_value::<u32, _>("WindowsInstaller")
                .map(|v| v != 0)
                .unwrap_or(false);
            if display.as_deref() != Some(product) || !is_msi {
                continue;
            }
            let version = key.get_value::<String, _>("DisplayVersion").unwrap_or_default();
            if version_cmp(&version, current) == std::cmp::Ordering::Less {
                match root.delete_subkey_all(&name) {
                    Ok(()) => eprintln!("已移除机器级 MSI 残留卸载项（{product} {version}）"),
                    Err(err) => eprintln!("移除机器级 MSI 残留卸载项失败：{err}"),
                }
            }
        }
    }
}

/// 读取 HKCU NSIS 卸载项的 `DisplayVersion`。
#[cfg(windows)]
fn nsis_display_version(hkcu: &RegKey, product: &str) -> Option<String> {
    let key = hkcu
        .open_subkey_with_flags(format!("{UNINSTALL_KEY}\\{product}"), winreg::enums::KEY_QUERY_VALUE)
        .ok()?;
    key.get_value("DisplayVersion").ok()
}

/// 当前本应用以 MSI 形式安装（或机器上存在 MSI 版）时，HKCU 里版本更低的同名
/// NSIS 卸载项必然是残留：删键 + 删卸载器。共享目录文件与快捷方式一律不动。
#[cfg(windows)]
fn remove_stale_nsis_self(hkcu: &RegKey) {
    let Some(version) = nsis_display_version(hkcu, PRODUCT_NAME) else {
        return;
    };
    let current = env!("CARGO_PKG_VERSION");
    if version_cmp(&version, current) != std::cmp::Ordering::Less {
        // 同版本或更高：说明当前安装就是 NSIS 版本身，绝不能动
        return;
    }

    let key_path = format!("{UNINSTALL_KEY}\\{PRODUCT_NAME}");
    let uninstaller = read_nsis_uninstaller(hkcu, PRODUCT_NAME);
    match hkcu.delete_subkey_all(&key_path) {
        Ok(()) => eprintln!("已移除 NSIS 残留卸载项（{PRODUCT_NAME} {version}）"),
        Err(err) => eprintln!("移除 NSIS 残留卸载项失败：{err}"),
    }
    if let Some(path) = uninstaller {
        delete_quiet(&path);
    }
}

/// 旧 WeWallpaper（独立目录、与本项目无共享文件）：调用其官方静默卸载器；
/// 卸载器不存在或调用失败时退化为直接删除卸载键。
#[cfg(windows)]
fn uninstall_legacy_product(hkcu: &RegKey) {
    let Some(uninstaller) = read_nsis_uninstaller(hkcu, LEGACY_PRODUCT) else {
        return;
    };
    let result = std::process::Command::new(&uninstaller)
        .arg("/S")
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    match result {
        Ok(output) if output.status.success() => {
            eprintln!("已调用旧 {LEGACY_PRODUCT} 静默卸载器");
            return;
        }
        Ok(_) => eprintln!("旧 {LEGACY_PRODUCT} 卸载器返回非零，改为直接移除卸载项"),
        Err(err) => eprintln!("运行旧 {LEGACY_PRODUCT} 卸载器失败：{err}"),
    }
    let key_path = format!("{UNINSTALL_KEY}\\{LEGACY_PRODUCT}");
    if let Err(err) = hkcu.delete_subkey_all(&key_path) {
        eprintln!("移除旧 {LEGACY_PRODUCT} 卸载项失败：{err}");
    }
}

#[cfg(windows)]
fn read_nsis_uninstaller(hkcu: &RegKey, product: &str) -> Option<PathBuf> {
    let key = hkcu
        .open_subkey_with_flags(format!("{UNINSTALL_KEY}\\{product}"), winreg::enums::KEY_QUERY_VALUE)
        .ok()?;
    let raw: String = key.get_value("UninstallString").ok()?;
    let path = PathBuf::from(raw.trim().trim_matches('"'));
    if path.is_file() { Some(path) } else { None }
}

#[cfg(windows)]
fn delete_quiet(path: &Path) {
    if let Err(err) = std::fs::remove_file(path) {
        eprintln!("删除残留文件失败（忽略）：{} - {err}", path.display());
    }
}

#[cfg(test)]
mod tests {
    use super::version_cmp;
    use std::cmp::Ordering;

    #[test]
    fn version_cmp_numeric() {
        assert_eq!(version_cmp("1.0.5", "1.0.6"), Ordering::Less);
        assert_eq!(version_cmp("1.0.6", "1.0.6"), Ordering::Equal);
        assert_eq!(version_cmp("1.0.10", "1.0.9"), Ordering::Greater);
        assert_eq!(version_cmp("1.0", "1.0.0"), Ordering::Equal);
        assert_eq!(version_cmp("1.0.6", "1.1"), Ordering::Less);
        assert_eq!(version_cmp("2", "1.9.9"), Ordering::Greater);
        // 非数字段字典序兜底（"6-beta" > "6"），保证不 panic 即可
        assert_eq!(version_cmp("1.0.6-beta", "1.0.6"), Ordering::Greater);
    }
}
