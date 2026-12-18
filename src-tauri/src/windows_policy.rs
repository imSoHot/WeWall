#[tauri::command]
pub async fn apply_windows_policy(
    clear_sign_in: bool,
    idle_lock_minutes: Option<u32>,
    ac_display_minutes: Option<u32>,
) -> Result<(), String> {
    if !clear_sign_in && idle_lock_minutes.is_none() && ac_display_minutes.is_none() {
        return Err("请至少选择一项设置。".into());
    }
    if [idle_lock_minutes, ac_display_minutes]
        .into_iter()
        .flatten()
        .any(|minutes| !(1..=1440).contains(&minutes))
    {
        return Err("等待时间必须是 1 到 1440 分钟之间的整数。".into());
    }
    #[cfg(not(target_os = "windows"))]
    return Err("此功能仅适用于 Windows。".into());

    #[cfg(target_os = "windows")]
    tauri::async_runtime::spawn_blocking(move || {
        apply(clear_sign_in, idle_lock_minutes, ac_display_minutes)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[cfg(target_os = "windows")]
fn apply(
    clear_sign_in: bool,
    idle_lock_minutes: Option<u32>,
    ac_display_minutes: Option<u32>,
) -> Result<(), String> {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    use std::{os::windows::process::CommandExt, process::Command};
    use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

    let mut script = String::from("$ErrorActionPreference = 'Stop'\ntry {\n");
    if clear_sign_in {
        script.push_str(r"
        $path = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\System'
        New-Item -Path $path -Force | Out-Null
        New-ItemProperty -Path $path -Name DisableAcrylicBackgroundOnLogon -Value 1 -PropertyType DWord -Force | Out-Null
        ");
    }
    if let Some(minutes) = idle_lock_minutes {
        let seconds = minutes * 60;
        script.push_str(&format!(r"
        $path = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System'
        New-Item -Path $path -Force | Out-Null
        New-ItemProperty -Path $path -Name InactivityTimeoutSecs -Value {seconds} -PropertyType DWord -Force | Out-Null
        "));
    }
    if let Some(minutes) = ac_display_minutes {
        script.push_str(&format!(r"
        & (Join-Path ([Environment]::SystemDirectory) 'powercfg.exe') /change monitor-timeout-ac {minutes}
        if ($LASTEXITCODE -ne 0) {{ throw 'powercfg failed' }}
        "));
    }
    script.push_str("\nexit 0\n} catch { exit 1 }");
    let encode = |text: &str| {
        STANDARD.encode(
            text.encode_utf16()
                .flat_map(u16::to_le_bytes)
                .collect::<Vec<_>>(),
        )
    };
    let payload = encode(&script);
    let launcher = format!(
        "$ErrorActionPreference = 'Stop'\ntry {{ \
         $child = Start-Process -FilePath (Join-Path $PSHOME 'powershell.exe') \
         -ArgumentList '-NoProfile -NonInteractive -EncodedCommand {payload}' \
         -Verb RunAs -WindowStyle Hidden -PassThru -Wait\nexit $child.ExitCode \
         }} catch {{ exit 2 }}"
    );
    let powershell = std::path::PathBuf::from(
        std::env::var_os("SystemRoot").ok_or("无法定位 Windows 系统目录。")?,
    )
    .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let status = Command::new(powershell)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-EncodedCommand",
            &encode(&launcher),
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|error| format!("无法启动系统设置工具：{error}"))?;
    match status.code() {
        Some(0) => Ok(()),
        Some(2) => Err("未取得管理员权限，系统设置未应用。".into()),
        _ => Err("系统设置未全部应用，部分选项可能已生效。请检查设备策略后重试。".into()),
    }
}
