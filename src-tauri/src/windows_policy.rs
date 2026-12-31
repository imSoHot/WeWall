use serde::Serialize;

// Order throughout: login background, inactivity (seconds), AC display (seconds).
type Values = [u32; 3];
type Snapshot = [Result<u32, String>; 3];

#[derive(Serialize)]
pub struct Report {
    current: Snapshot,
    results: [Option<String>; 3],
}

fn targets(clear: bool, idle: Option<u32>, display: Option<u32>) -> Result<Values, String> {
    if !clear && idle.is_none() && display.is_none() {
        return Err("请至少选择一项设置。".into());
    }
    if [idle, display]
        .into_iter()
        .flatten()
        .any(|n| !(1..=1440).contains(&n))
    {
        return Err("等待时间必须是 1 到 1440 分钟之间的整数。".into());
    }
    Ok([
        clear as u32,
        idle.unwrap_or(0) * 60,
        display.unwrap_or(0) * 60,
    ])
}

fn report(wanted: Values, errors: Values, current: Snapshot) -> Report {
    let results = std::array::from_fn(|i| {
        if wanted[i] == 0 {
            return None;
        }
        Some(match (&current[i], errors[i]) {
            (_, 1023) => "操作失败，系统错误码超出返回范围，请检查设备策略".into(),
            (_, code) if code != 0 => format!(
                "操作失败：{}",
                std::io::Error::from_raw_os_error(code as i32)
            ),
            (Err(e), _) => format!("无法回读：{e}"),
            (Ok(value), _) if *value != wanted[i] => "回读不一致，请检查设备策略".into(),
            _ if i == 1 => "已核对，策略更改需重启电脑生效".into(),
            _ => "已核对".into(),
        })
    });
    Report { current, results }
}

fn changes(wanted: Values, current: &Snapshot) -> Values {
    std::array::from_fn(|i| match current[i] {
        Ok(value) if value != wanted[i] => wanted[i],
        _ => 0,
    })
}

#[test]
fn only_known_changes_request_elevation() {
    for selection in 0..8 {
        for state in 0..27 {
            let wanted = std::array::from_fn(|i| if selection & (1 << i) == 0 { 0 } else { 1 });
            let current = std::array::from_fn(|i| match state / 3usize.pow(i as u32) % 3 {
                0 => Ok(0),
                1 => Ok(1),
                _ => Err("unavailable".into()),
            });
            let diff = changes(wanted, &current);
            for i in 0..3 {
                assert_eq!(diff[i] != 0, wanted[i] != 0 && current[i] == Ok(0));
            }
        }
    }
}

#[tauri::command]
pub fn read_windows_policy() -> Result<Snapshot, String> {
    #[cfg(windows)]
    return Ok(native::read());
    #[cfg(not(windows))]
    Err("仅支持 Windows".into())
}

#[tauri::command]
pub async fn apply_windows_policy(
    clear_sign_in: bool,
    idle_lock_minutes: Option<u32>,
    ac_display_minutes: Option<u32>,
) -> Result<Report, String> {
    let wanted = targets(clear_sign_in, idle_lock_minutes, ac_display_minutes)?;
    #[cfg(windows)]
    return tauri::async_runtime::spawn_blocking(move || {
        let before = native::read();
        let diff = changes(wanted, &before);
        let mut result = if diff == [0; 3] {
            report(wanted, [0; 3], before)
        } else {
            report(wanted, native::elevate(diff)?, native::read())
        };
        for i in 0..3 {
            if diff[i] == 0 && wanted[i] != 0 && result.current[i] == Ok(wanted[i]) {
                result.results[i] = Some("与系统一致，未修改".into());
            }
        }
        Ok(result)
    })
    .await
    .map_err(|e| e.to_string())?;
    #[cfg(not(windows))]
    Err("仅支持 Windows".into())
}

#[cfg(windows)]
pub use native::run_helper_if_requested;

#[cfg(windows)]
mod native {
    use super::*;
    use std::{
        io,
        os::windows::{
            ffi::OsStrExt,
            io::{AsRawHandle, FromRawHandle, OwnedHandle},
        },
        ptr::null_mut,
    };
    use windows_sys::{
        core::{w, GUID},
        Win32::{
            Foundation::{LocalFree, ERROR_CANCELLED, WAIT_OBJECT_0},
            System::{
                Power::*,
                SystemServices::{GUID_VIDEO_POWERDOWN_TIMEOUT, GUID_VIDEO_SUBGROUP},
                Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE},
            },
            UI::Shell::{
                ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
            },
        },
    };
    use winreg::{
        enums::{HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, KEY_SET_VALUE},
        RegKey,
    };

    const KEYS: [(&str, &str); 2] = [
        (
            r"SOFTWARE\Policies\Microsoft\Windows\System",
            "DisableAcrylicBackgroundOnLogon",
        ),
        (
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System",
            "InactivityTimeoutSecs",
        ),
    ];
    const FLAG: &str = "--wewall-apply-policy";
    const MARK: u32 = 1 << 30;

    fn check(code: u32) -> io::Result<()> {
        if code == 0 {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(code as i32))
        }
    }

    fn active() -> io::Result<GUID> {
        let mut ptr = null_mut();
        // PowerGetActiveScheme allocates one GUID on success; copy and release it.
        unsafe {
            check(PowerGetActiveScheme(null_mut(), &mut ptr))?;
            if ptr.is_null() {
                return Err(io::Error::other("无法获取电源计划"));
            }
            let id = *ptr;
            LocalFree(ptr.cast());
            Ok(id)
        }
    }

    fn display_seconds() -> io::Result<u32> {
        let id = active()?;
        let mut seconds = 0;
        // All pointers refer to live GUIDs and the local output variable.
        unsafe {
            check(PowerReadACValueIndex(
                null_mut(),
                &id,
                &GUID_VIDEO_SUBGROUP,
                &GUID_VIDEO_POWERDOWN_TIMEOUT,
                &mut seconds,
            ))?;
        }
        Ok(seconds)
    }

    fn reg_read(i: usize) -> io::Result<u32> {
        let (path, name) = KEYS[i];
        match RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey_with_flags(path, KEY_QUERY_VALUE)
            .and_then(|key| key.get_value(name))
        {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(0),
            other => other,
        }
    }

    pub fn read() -> Snapshot {
        [reg_read(0), reg_read(1), display_seconds()].map(|v| v.map_err(|e| e.to_string()))
    }

    fn write(i: usize, value: u32) -> io::Result<()> {
        if i < 2 {
            let (path, name) = KEYS[i];
            // RegCreateKeyEx opens an existing key without replacing its contents.
            let (key, _) =
                RegKey::predef(HKEY_LOCAL_MACHINE).create_subkey_with_flags(path, KEY_SET_VALUE)?;
            return key.set_value(name, &value);
        }
        let id = active()?;
        // Only the AC timeout of this scheme is changed, never the battery value.
        unsafe {
            check(PowerWriteACValueIndex(
                null_mut(),
                &id,
                &GUID_VIDEO_SUBGROUP,
                &GUID_VIDEO_POWERDOWN_TIMEOUT,
                value,
            ))?;
            let now = active()?;
            if (id.data1, id.data2, id.data3, id.data4)
                != (now.data1, now.data2, now.data3, now.data4)
            {
                return Err(io::Error::from_raw_os_error(995));
            }
            check(PowerSetActiveScheme(null_mut(), &id))
        }
    }

    // A marked exit status carries three independent 10-bit error slots.
    // Never wrap an out-of-range code into success.
    fn encode(errors: Values) -> u32 {
        errors
            .iter()
            .enumerate()
            .fold(MARK, |out, (i, &e)| out | (e.min(1023) << (10 * i)))
    }
    fn decode(code: u32) -> Result<Values, String> {
        if code >> 30 != 1 {
            return Err(format!("管理员进程异常退出（{code}），请重新读取设置。"));
        }
        Ok(std::array::from_fn(|i| (code >> (10 * i)) & 1023))
    }

    pub fn run_helper_if_requested() {
        let mut args = std::env::args_os().skip(1);
        if args.next().as_deref() != Some(std::ffi::OsStr::new(FLAG)) {
            return;
        }
        // Validate again across the elevation boundary. No paths or commands are accepted.
        let parse = |v: Option<std::ffi::OsString>| v?.to_str()?.parse::<u32>().ok();
        let (Some(clear), Some(idle), Some(ac)) =
            (parse(args.next()), parse(args.next()), parse(args.next()))
        else {
            std::process::exit(2)
        };
        if clear > 1 || args.next().is_some() {
            std::process::exit(2);
        }
        let Ok(values) = targets(
            clear == 1,
            (idle != 0).then_some(idle),
            (ac != 0).then_some(ac),
        ) else {
            std::process::exit(2)
        };
        let errors = std::array::from_fn(|i| {
            if values[i] == 0 {
                return 0;
            }
            match write(i, values[i]) {
                Ok(()) => 0,
                Err(e) => (e.raw_os_error().unwrap_or(1023) as u32).max(1),
            }
        });
        std::process::exit(encode(errors) as i32)
    }

    pub fn elevate([clear, idle, ac]: Values) -> Result<Values, String> {
        let exe: Vec<u16> = std::env::current_exe()
            .map_err(|e| e.to_string())?
            .as_os_str()
            .encode_wide()
            .chain([0])
            .collect();
        let args: Vec<u16> = format!("{FLAG} {clear} {} {}", idle / 60, ac / 60)
            .encode_utf16()
            .chain([0])
            .collect();
        // Zero initializes optional fields. Both UTF-16 buffers outlive ShellExecuteExW.
        unsafe {
            let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
            info.cbSize = std::mem::size_of_val(&info) as u32;
            info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
            info.lpVerb = w!("runas");
            info.lpFile = exe.as_ptr();
            info.lpParameters = args.as_ptr();
            if ShellExecuteExW(&mut info) == 0 {
                let e = io::Error::last_os_error();
                if e.raw_os_error() == Some(ERROR_CANCELLED as i32) {
                    return Err("已取消管理员授权，未写入设置。".into());
                }
                return Err(format!("无法启动管理员进程：{e}"));
            }
            if info.hProcess.is_null() {
                return Err("无法获取管理员进程，请重新读取设置。".into());
            }
            let child = OwnedHandle::from_raw_handle(info.hProcess);
            let mut code = 0;
            if WaitForSingleObject(child.as_raw_handle(), INFINITE) != WAIT_OBJECT_0
                || GetExitCodeProcess(child.as_raw_handle(), &mut code) == 0
            {
                return Err(format!("无法获取执行结果：{}", io::Error::last_os_error()));
            }
            decode(code)
        }
    }

    #[test]
    fn status_roundtrip() {
        for a in [0, 1, 5, 995, 1022, 1023, 65536] {
            for b in [0, 5, 87, 1023] {
                for c in [0, 5, 995, 1024] {
                    let v = [a, b, c];
                    assert_eq!(decode(encode(v)).unwrap(), v.map(|x| x.min(1023)));
                }
            }
        }
        assert!(decode(0).is_err());
        assert!(decode(0xc0000005).is_err());
    }

    #[test]
    fn inspect_only() {
        println!("{:?}", read());
    }
}

#[test]
fn selection_and_readback() {
    assert!(targets(false, None, None).is_err());
    for n in [0, 1441, u32::MAX] {
        assert!(targets(true, Some(n), None).is_err());
        assert!(targets(false, None, Some(n)).is_err());
    }
    assert_eq!(targets(false, Some(1), Some(1440)).unwrap(), [0, 60, 86400]);
    let r = report([1, 60, 120], [5, 0, 0], [Ok(1), Ok(30), Err("test".into())]);
    for s in r.results.into_iter().flatten() {
        assert!(!s.contains("已核对"));
    }
    let r = report([0, 60, 0], [0; 3], [Ok(1), Ok(60), Ok(0)]);
    assert!(r.results[0].is_none() && r.results[2].is_none());
    assert!(r.results[1].as_ref().unwrap().contains("重启"));
}
