use std::path::Path;

use crate::error::AppError;

/// 开机自启：写入 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`。
///
/// 注意：`tauri dev` 下 `current_exe()` 指向 `target\debug\*.exe`，
/// 真正发布时应改成安装后的可执行文件路径（或改用 tauri-plugin-autostart）。
#[cfg(target_os = "windows")]
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

#[cfg(target_os = "windows")]
const VALUE_NAME: &str = "WeWall";

#[cfg(target_os = "windows")]
pub fn set_auto_start(enabled: bool, exe: &Path) -> Result<(), AppError> {
    let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let (key, _) = hkcu.create_subkey(RUN_KEY)?;

    if enabled {
        let command = format!("\"{}\"", exe.display());
        key.set_value(VALUE_NAME, &command)?;
    } else {
        match key.delete_value(VALUE_NAME) {
            Ok(()) => {}
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => return Err(AppError::Io(err)),
        }
    }
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn is_auto_start_enabled() -> Result<bool, AppError> {
    let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    match hkcu.open_subkey(RUN_KEY) {
        Ok(key) => match key.get_value::<String, _>(VALUE_NAME) {
            Ok(_) => Ok(true),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(err) => Err(AppError::Io(err)),
        },
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(err) => Err(AppError::Io(err)),
    }
}

#[cfg(not(target_os = "windows"))]
pub fn set_auto_start(enabled: bool, _exe: &Path) -> Result<(), AppError> {
    log::warn!("当前平台不支持开机自启（stub），请求值 = {enabled}");
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn is_auto_start_enabled() -> Result<bool, AppError> {
    Ok(false)
}
