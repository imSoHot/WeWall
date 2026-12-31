//! Keep an immutable original for each generated desktop. No backup on preview.
use crate::error::AppError;
use std::{
    fs,
    path::{Path, PathBuf},
};

#[cfg(windows)]
fn system_path() -> Result<PathBuf, AppError> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETDESKWALLPAPER,
    };
    let mut buf = [0u16; 32768];
    // The buffer holds the full UTF-16 character count passed to Windows.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buf.len() as u32,
            buf.as_mut_ptr().cast(),
            0,
        )
    };
    if ok != 0 && buf[0] != 0 {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        return Ok(String::from_utf16_lossy(&buf[..len]).into());
    }
    Err(AppError::Other("未找到桌面壁纸，请自选原图。".into()))
}

#[cfg(not(windows))]
fn system_path() -> Result<PathBuf, AppError> {
    Err(AppError::Other("请自选桌面壁纸。".into()))
}

pub fn resolve(cache: &Path, source: &str) -> Result<String, AppError> {
    let path = if source == crate::models::CURRENT_DESKTOP {
        system_path()?
    } else {
        PathBuf::from(source)
    };
    let original = original_for(cache, &path)?;
    if !original.is_file() {
        return Err(AppError::Other("壁纸原图不可用，请重新选择原图。".into()));
    }
    Ok(original.to_string_lossy().into_owned())
}

fn original_for(cache: &Path, path: &Path) -> Result<PathBuf, AppError> {
    let composed = cache.join("composed");
    if !path.parent().is_some_and(|p| {
        p.to_string_lossy()
            .eq_ignore_ascii_case(&composed.to_string_lossy())
    }) {
        return Ok(path.to_owned());
    }
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    if let Some(id) = stem.strip_prefix("desktop-") {
        if id.len() == 16 && id.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Ok(cache.join("originals").join(id));
        }
    }
    // Prior versions already cached the input for bundled images and Bing.
    for (prefix, name) in [
        ("builtin-light-", "windows_xp_1080p.jpg"),
        ("builtin-dark-", "merging_bubbles_1080p.jpg"),
    ] {
        if stem.starts_with(prefix) {
            return Ok(cache.join("builtin-wallpapers").join(name));
        }
    }
    if stem.len() == 10 && stem.bytes().all(|c| c.is_ascii_digit() || c == b'-') {
        return Ok(cache.join("images").join(path.file_name().unwrap()));
    }
    Err(AppError::Other(
        "这是 WeWall 已合成的壁纸，请重新选择无水印原图。".into(),
    ))
}

pub fn prepare(cache: &Path, source: &Path) -> Result<(PathBuf, PathBuf), AppError> {
    use std::hash::{DefaultHasher, Hasher};
    let bytes = fs::read(original_for(cache, source)?)?;
    let mut hash = DefaultHasher::new();
    hash.write(&bytes);
    let id = format!("{:016x}", hash.finish());
    let dir = cache.join("originals");
    fs::create_dir_all(&dir)?;
    let backup = dir.join(&id);
    if backup.exists() {
        if fs::read(&backup)? != bytes {
            return Err(AppError::Other("原图备份不一致，已停止覆盖。".into()));
        }
    } else {
        let tmp = backup.with_extension("tmp");
        fs::write(&tmp, bytes)?;
        fs::rename(tmp, &backup)?;
    }
    Ok((
        backup,
        cache.join("composed").join(format!("desktop-{id}.jpg")),
    ))
}

#[test]
fn repeat_uses_clean_backup_and_missing_original_stops() {
    let cache = std::env::temp_dir().join(format!(
        "wewall-original-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(cache.join("composed")).unwrap();
    let input = cache.join("input.png");
    fs::write(&input, include_bytes!("../icons/logo-default.png")).unwrap();
    let (backup, output) = prepare(&cache, &input).unwrap();
    let mut logo = crate::models::LogoConfig::default();
    logo.logo_path = Some(input.to_string_lossy().into_owned());
    crate::compositor::compose(&backup, &output, &logo, None).unwrap();
    let first = fs::read(&output).unwrap();
    let (again, _) = prepare(&cache, &output).unwrap();
    crate::compositor::compose(&again, &output, &logo, None).unwrap();
    assert_eq!(first, fs::read(&output).unwrap());
    assert_eq!(fs::read(&input).unwrap(), fs::read(&backup).unwrap());
    fs::remove_file(backup).unwrap();
    assert!(resolve(&cache, output.to_str().unwrap()).is_err());
    fs::remove_dir_all(cache).unwrap();
}

#[cfg(windows)]
#[test]
#[ignore = "Read current Windows wallpaper without applying it"]
fn inspect_current() {
    let path = system_path().unwrap();
    let cache = PathBuf::from(std::env::var_os("APPDATA").unwrap())
        .join("com.wewall.wallpaper")
        .join("cache");
    let original = original_for(&cache, &path).unwrap();
    println!(
        "WeWall output resolved to a separate original: {}",
        original != path
    );
    assert!(image::ImageReader::open(original)
        .unwrap()
        .with_guessed_format()
        .unwrap()
        .decode()
        .is_ok());
}
