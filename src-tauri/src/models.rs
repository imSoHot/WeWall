use serde::{Deserialize, Serialize};

/// 单张壁纸。字段名与前端 `src/types.ts` 中的 `WallpaperItem` 一一对应（snake_case）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WallpaperItem {
    /// 发布日期，`YYYY-MM-DD`
    pub date: String,
    /// 标题（必应 `desc` 中 `(©` 之前的部分）
    pub title: String,
    /// 版权说明（必应 `desc` 中 `(© ...)` 部分）
    pub copyright: String,
    /// 4K / UHD 原图地址
    pub url: String,
    /// 高清（1920×1080）备用地址，下载失败时回退
    #[serde(default)]
    pub hd_url: Option<String>,
    /// 地区标识，例如 `zh-cn`
    #[serde(default)]
    pub region: Option<String>,
    #[serde(default)]
    pub local_path: Option<String>,
}

/// LOGO 水印配置。所有位置与尺寸均为 0.0 ~ 1.0 的归一化比例，
/// 语义是「LOGO 中心点」与「LOGO 宽度占画布宽度的比例」，
/// 前端画布（`left/top` + `translate(-50%,-50%)`）与 Rust 合成器的算法完全一致。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogoConfig {
    pub enabled: bool,
    #[serde(default)]
    pub logo_path: Option<String>,
    pub x_ratio: f64,
    pub y_ratio: f64,
    #[serde(deserialize_with = "deserialize_logo_width")]
    pub width_ratio: f64,
}

fn deserialize_logo_width<'de, D>(deserializer: D) -> Result<f64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let width = f64::deserialize(deserializer)?;
    Ok(if width < 0.25 {
        0.20
    } else if width > 0.35 {
        0.40
    } else {
        0.30
    })
}

impl Default for LogoConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            logo_path: None,
            x_ratio: 0.85,
            y_ratio: 0.80,
            width_ratio: 0.30,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_logo_width_maps_to_nearest_preset() {
        for (previous, preset) in [(0.05, 0.20), (0.20, 0.20), (0.31, 0.30), (0.40, 0.40), (0.80, 0.40)] {
            let mut stored = serde_json::to_value(LogoConfig::default()).unwrap();
            stored["width_ratio"] = serde_json::json!(previous);
            let logo: LogoConfig = serde_json::from_value(stored).unwrap();
            assert_eq!(logo.width_ratio, preset);
            assert_eq!(logo.x_ratio, LogoConfig::default().x_ratio);
        }
    }
}

fn default_true() -> bool {
    true
}

/// 一次「保存 / 应用」的参数。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplyOptions {
    pub wallpaper: WallpaperItem,
    pub logo: LogoConfig,
    #[serde(default = "default_true")]
    pub set_desktop: bool,
    #[serde(default)]
    pub set_lock_screen: bool,
    /// 为空时写入缓存目录 `composed/<date>.jpg`
    #[serde(default)]
    pub output_path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ApplyResult {
    pub output_path: String,
    pub width: u32,
    pub height: u32,
    pub applied_desktop: bool,
    pub applied_lock_screen: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default)]
    pub logo: LogoConfig,
    // 分发安装后的默认设置（与界面红框一致）：锁屏同步与开机自启默认开启。
    // 旧配置里显式写 false 时仍按 false 处理，只有字段缺失才走 default_true。
    #[serde(default = "default_true")]
    pub sync_lock_screen: bool,
    #[serde(default = "default_true")]
    pub auto_start: bool,
    #[serde(default = "default_true")]
    pub auto_update: bool,
    #[serde(default = "default_catalog_url")]
    pub catalog_url: String,
    #[serde(default)]
    pub local_wallpaper: Option<String>,
    /// 最近一次自动应用到锁屏的当日壁纸日期。旧版仅记录执行日期，升级时需重新检查。
    #[serde(default)]
    pub last_auto_lock_wallpaper_date: Option<String>,
    /// 界面主题偏好：`system`（跟随系统颜色主题）/ `light`（明亮）/ `dark`（黑暗）。
    /// 后端只负责持久化，具体解析与切换由前端 `useTheme` 完成。
    #[serde(default = "default_theme")]
    pub theme: String,
    /// 最近一次成功应用到桌面的壁纸日期（`YYYY-MM-DD`）。
    /// 自动更新靠它判断「上游是否已有新图」，避免重复合成与重复写盘。
    #[serde(default)]
    pub last_applied_date: Option<String>,
    /// 最近一次「手动挑选应用」的本地日期（`YYYY-MM-DD`，由后端维护）。
    /// 当天手动应用过壁纸/锁屏后，自动更新当天不再刷新，避免覆盖用户的选择。
    #[serde(default)]
    pub last_manual_date: Option<String>,
}

pub fn default_catalog_url() -> String {
    "https://bing.wdbyte.com/images.json".to_string()
}

pub const BUILTIN_WALLPAPER: &str = "builtin:system";

pub fn default_theme() -> String {
    "system".to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            logo: LogoConfig::default(),
            sync_lock_screen: true,
            auto_start: true,
            auto_update: true,
            catalog_url: default_catalog_url(),
            local_wallpaper: Some(BUILTIN_WALLPAPER.to_string()),
            last_auto_lock_wallpaper_date: None,
            theme: default_theme(),
            last_applied_date: None,
            last_manual_date: None,
        }
    }
}
