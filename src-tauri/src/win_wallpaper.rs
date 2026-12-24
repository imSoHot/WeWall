use std::path::Path;

use crate::error::AppError;

/// 水印初始位置常量（x/y 为 LOGO 中心点归一化坐标，与前端 `DEFAULT_LOGO` 保持一致）。
#[cfg(target_os = "windows")]
pub const LOGO_POS_RIGHT_BOTTOM: (f64, f64) = (0.80, 0.84);
#[cfg(target_os = "windows")]
pub const LOGO_POS_CENTER_BOTTOM: (f64, f64) = (0.5, 0.84);

/// 锁屏水印初始位置按 Windows 版本自动判断：
/// Windows 11（内部版本号 >= 22000）默认正下方居中，Windows 10 默认右下角。
/// 读取失败（注册表不可用等）时按右下角处理，与桌面默认一致。
#[cfg(target_os = "windows")]
pub fn lock_logo_position() -> (f64, f64) {
    match windows_build_number() {
        Some(build) if build >= 22000 => LOGO_POS_CENTER_BOTTOM,
        _ => LOGO_POS_RIGHT_BOTTOM,
    }
}

#[cfg(target_os = "windows")]
fn windows_build_number() -> Option<u32> {
    let hk = winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE);
    let key = hk
        .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
        .ok()?;
    let text: String = key.get_value("CurrentBuildNumber").ok()?;
    text.trim().parse().ok()
}

/// 非 Windows 平台的锁屏水印初始位置（stub，与桌面右下角默认一致）。
#[cfg(not(target_os = "windows"))]
pub fn lock_logo_position() -> (f64, f64) {
    (0.80, 0.84)
}

pub fn primary_screen_size() -> Option<(u32, u32)> {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
        let width = unsafe { GetSystemMetrics(SM_CXSCREEN) };
        let height = unsafe { GetSystemMetrics(SM_CYSCREEN) };
        (width > 0 && height > 0).then_some((width as u32, height as u32))
    }
    #[cfg(not(target_os = "windows"))]
    None
}

/// 去掉 `std::fs::canonicalize` 在 Windows 上附加的扩展长度前缀（`\\?\` / `\\?\UNC\`）。
///
/// `SystemParametersInfoW(SPI_SETDESKWALLPAPER)` 与 WinRT 的
/// `StorageFile.GetFileFromPathAsync` 都不接受这类前缀路径：前者会静默失败，
/// 后者直接抛 “指定的路径无效 (UNABLE_TO_MASK_PATH)”。因此统一还原成普通绝对路径。
#[cfg(target_os = "windows")]
fn normalize_windows_path(text: &str) -> String {
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = text.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        text.to_string()
    }
}

/// 把 PowerShell 写到 stderr 的报错整理成一行可读文本。
///
/// 重定向 stderr 时 Windows PowerShell 可能输出 CLIXML（`#< CLIXML ... <S S="Error">`），
/// 这里同时兼容纯文本与 CLIXML 两种格式。
#[cfg(target_os = "windows")]
fn clean_powershell_error(raw: &str) -> String {
    let text = raw.trim().trim_start_matches('\u{feff}');
    if let Some(rest) = text.strip_prefix("#< CLIXML") {
        let mut parts: Vec<String> = Vec::new();
        let mut cursor = rest;
        while let Some(start) = cursor.find("<S S=\"Error\">") {
            let after = &cursor[start + "<S S=\"Error\">".len()..];
            let Some(end) = after.find("</S>") else {
                break;
            };
            let piece = after[..end]
                .replace("_x000D__x000A_", " ")
                .replace("_x000D_", " ")
                .replace("_x000A_", " ");
            let piece = piece.trim().to_string();
            if !piece.is_empty() {
                parts.push(piece);
            }
            cursor = &after[end + "</S>".len()..];
        }
        if !parts.is_empty() {
            return parts.join(" ");
        }
    }
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// 设置 Windows 桌面壁纸。
///
/// 非 Windows 平台提供可编译的 stub，便于在 CI / 其他平台上做 `cargo check`。
#[cfg(target_os = "windows")]
pub fn set_desktop_wallpaper(path: &Path) -> Result<(), AppError> {
    use std::ffi::c_void;

    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_SETDESKWALLPAPER,
    };

    let absolute = path
        .canonicalize()
        .map_err(|err| AppError::Other(format!("壁纸路径无效：{err}")))?;
    // SPI 不接受 `\\?\` 前缀的路径
    let text = normalize_windows_path(&absolute.to_string_lossy());
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0u16)).collect();

    let ok = unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            wide.as_ptr() as *mut c_void,
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
    };

    if ok == 0 {
        return Err(AppError::Other(
            "SystemParametersInfoW(SPI_SETDESKWALLPAPER) 调用失败".to_string(),
        ));
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn set_desktop_wallpaper(_path: &Path) -> Result<(), AppError> {
    log::warn!("当前平台不支持设置桌面壁纸，已跳过（stub）。");
    Ok(())
}

/// 设置 Windows 锁屏背景。
///
/// Windows 没有公开的托管 API，这里沿用旧客户端验证过的做法：
/// 起一个隐藏的 `powershell.exe`，通过 WinRT `UserProfile.LockScreen.SetImageFileAsync` 设置。
#[cfg(target_os = "windows")]
pub fn set_lock_screen_wallpaper(path: &Path) -> Result<(), AppError> {
    use std::os::windows::process::CommandExt;

    use base64::Engine as _;
    use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

    let absolute = path
        .canonicalize()
        .map_err(|err| AppError::Other(format!("锁屏图片路径无效：{err}")))?;
    // WinRT 不接受 `\\?\` 前缀，必须先还原成普通绝对路径
    let image_path = normalize_windows_path(&absolute.to_string_lossy());

    let utf16: Vec<u8> = LOCK_SCREEN_SCRIPT
        .encode_utf16()
        .flat_map(|unit| unit.to_le_bytes())
        .collect();
    let encoded = base64::engine::general_purpose::STANDARD.encode(utf16);

    // `-EncodedCommand` 下 PowerShell 的 stderr 可能被包装成 CLIXML，编码也不稳定，
    // 因此让脚本把失败原因写入这个临时文件，由 Rust 直接按 UTF-8 读取。
    let report_path = std::env::temp_dir().join(format!("wewall-lock-{}.log", std::process::id()));
    let _ = std::fs::remove_file(&report_path);

    let output = std::process::Command::new("powershell.exe")
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-EncodedCommand",
            &encoded,
        ])
        .env("WEWALL_LOCK_IMAGE", &image_path)
        .env("WEWALL_LOCK_REPORT", &report_path)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|err| AppError::Other(format!("无法启动 PowerShell：{err}")))?;

    if output.status.success() {
        let _ = std::fs::remove_file(&report_path);
        return Ok(());
    }

    let mut detail = std::fs::read_to_string(&report_path)
        .map(|text| clean_powershell_error(&text))
        .unwrap_or_default();
    let _ = std::fs::remove_file(&report_path);
    if detail.is_empty() {
        detail = clean_powershell_error(&String::from_utf8_lossy(&output.stderr));
    }
    Err(AppError::Other(if detail.is_empty() {
        format!("设置锁屏失败，PowerShell 退出码 {:?}", output.status.code())
    } else {
        format!("设置锁屏失败：{detail}")
    }))
}

#[cfg(not(target_os = "windows"))]
pub fn set_lock_screen_wallpaper(_path: &Path) -> Result<(), AppError> {
    log::warn!("当前平台不支持设置锁屏背景，已跳过（stub）。");
    Ok(())
}

#[cfg(target_os = "windows")]
const LOCK_SCREEN_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
try {
  try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch {}
  $image = $env:WEWALL_LOCK_IMAGE
  if ([string]::IsNullOrWhiteSpace($image)) { throw '未提供锁屏图片路径' }
  if (-not (Test-Path -LiteralPath $image -PathType Leaf)) { throw "锁屏图片不存在: $image" }
  Add-Type -AssemblyName System.Runtime.WindowsRuntime
  $fileOperation = [Windows.Storage.StorageFile, Windows.Storage, ContentType=WindowsRuntime]::GetFileFromPathAsync($image)
  $methods = [System.WindowsRuntimeSystemExtensions].GetMethods()
  $asTask = $methods | Where-Object { $_.Name -eq 'AsTask' -and $_.IsGenericMethodDefinition -and $_.GetGenericArguments().Length -eq 1 -and $_.GetParameters().Length -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' }
  $fileTask = $asTask.MakeGenericMethod([Windows.Storage.StorageFile]).Invoke($null, @($fileOperation))
  $file = $fileTask.GetAwaiter().GetResult()
  $operation = [Windows.System.UserProfile.LockScreen, Windows.System.UserProfile, ContentType=WindowsRuntime]::SetImageFileAsync($file)
  $asActionTask = $methods | Where-Object { $_.Name -eq 'AsTask' -and -not $_.IsGenericMethod -and $_.GetParameters().Length -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncAction' }
  $actionTask = $asActionTask.Invoke($null, @($operation))
  $actionTask.GetAwaiter().GetResult()
} catch {
  $exception = $_.Exception
  while ($exception.InnerException) { $exception = $exception.InnerException }
  $message = $exception.Message
  $report = $env:WEWALL_LOCK_REPORT
  if (-not [string]::IsNullOrWhiteSpace($report)) {
    try { [System.IO.File]::WriteAllText($report, $message, (New-Object System.Text.UTF8Encoding($false))) } catch {}
  }
  [Console]::Error.WriteLine($message)
  exit 1
}
"#;

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use super::*;

    #[test]
    fn lock_logo_position_is_os_aware() {
        let pos = lock_logo_position();
        assert!(
            pos == LOGO_POS_RIGHT_BOTTOM || pos == LOGO_POS_CENTER_BOTTOM,
            "锁屏水印初始位置只能是两种默认之一：{pos:?}"
        );
        // 本机读取到内部版本号时，位置必须与版本判断规则一致
        if let Some(build) = windows_build_number() {
            let expected = if build >= 22000 {
                LOGO_POS_CENTER_BOTTOM
            } else {
                LOGO_POS_RIGHT_BOTTOM
            };
            assert_eq!(pos, expected, "CurrentBuildNumber={build}");
        }
    }

    #[test]
    fn normalize_strips_extended_length_prefix() {
        assert_eq!(
            normalize_windows_path(r"\\?\C:\Users\Admin\wewall\2026-12-15.jpg"),
            r"C:\Users\Admin\wewall\2026-12-15.jpg"
        );
        assert_eq!(
            normalize_windows_path(r"\\?\UNC\server\share\2026-12-15.jpg"),
            r"\\server\share\2026-12-15.jpg"
        );
        // 普通路径保持不变
        assert_eq!(
            normalize_windows_path(r"C:\already\normal.jpg"),
            r"C:\already\normal.jpg"
        );
    }

    #[test]
    fn powershell_error_is_readable_for_plain_and_clixml_output() {
        assert_eq!(
            clean_powershell_error("  指定的路径无效。 \r\n"),
            "指定的路径无效。"
        );
        let clixml = "#< CLIXML\r\n<Objs Version=\"1.1.0.1\" xmlns=\"http://schemas.microsoft.com/powershell/2004/04\"><S S=\"Error\">路径无效_x000D__x000A_</S></Objs>";
        assert_eq!(clean_powershell_error(clixml), "路径无效");
    }

    #[test]
    #[ignore = "需要真实调用 Windows 锁屏 API，会修改当前用户的锁屏背景"]
    fn lock_screen_accepts_canonical_path_with_verbatim_prefix() {
        let png = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("icons")
            .join("logo-default.png");
        // canonicalize 在 Windows 上一定带 `\\?\` 前缀，正是过去导致设置失败的原因
        let canonical = png.canonicalize().expect("内置 LOGO 应存在");
        assert!(canonical.to_string_lossy().starts_with(r"\\?\"));
        set_lock_screen_wallpaper(&png).expect("去掉前缀后应能成功设置锁屏");
    }

    #[test]
    #[ignore = "需要真实调用 Windows 锁屏 API"]
    fn lock_screen_failure_exposes_powershell_reason() {
        let txt = std::env::temp_dir().join("wewall-lock-not-an-image.txt");
        std::fs::write(&txt, b"not an image").expect("写临时文件");
        let err = set_lock_screen_wallpaper(&txt).expect_err("非图片文件应失败");
        let text = err.to_string();
        println!("锁屏失败报错：{text}");
        assert!(
            text.starts_with("设置锁屏失败："),
            "应携带具体原因而不是只有退出码：{text}"
        );
        let _ = std::fs::remove_file(&txt);
    }
}
