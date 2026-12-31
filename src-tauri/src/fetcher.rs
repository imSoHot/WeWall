use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use reqwest::Client;

use crate::error::AppError;
use crate::models::WallpaperItem;

/// 上游默认清单地址（必应每日壁纸归档生成的扁平 JSON）。
pub const DEFAULT_CATALOG_URL: &str = "https://bing.wdbyte.com/images.json";
const BING_CN_ORIGIN: &str = "https://cn.bing.com";
const BING_CN_FEED: &str = "https://cn.bing.com/HPImageArchive.aspx?format=js&idx=0&n=8&mkt=zh-CN";

/// 清单格式。`ArchiveIndex` 为 niumoo/bing-wallpaper 仓库的归档索引（Markdown 表格），
/// 目前仅占位，待第二步接入。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogFormat {
    WdbyteJson,
    ArchiveIndex,
}

impl CatalogFormat {
    pub fn detect(url: &str) -> Self {
        if url.to_ascii_lowercase().ends_with(".json") {
            Self::WdbyteJson
        } else {
            Self::ArchiveIndex
        }
    }
}

#[derive(Debug, serde::Deserialize)]
struct RawRecord {
    #[serde(default)]
    date: String,
    #[serde(default)]
    region: Option<String>,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    urlbase: Option<String>,
    #[serde(default)]
    desc: Option<String>,
    #[serde(default)]
    copyright: Option<String>,
}

#[derive(serde::Deserialize)]
struct BingFeed {
    images: Vec<BingImage>,
}

#[derive(serde::Deserialize)]
struct BingImage {
    enddate: String,
    url: String,
    urlbase: String,
    copyright: String,
}

/// 缓存含当天壁纸时可直接使用。默认归档缺少当天记录时查询 Bing 中国区。
pub async fn load_catalog(
    client: &Client,
    cache_dir: &Path,
    catalog_url: &str,
    refresh: bool,
) -> Result<Vec<WallpaperItem>, AppError> {
    let cache_file = cache_dir.join("catalog.json");

    let cached = tokio::fs::read_to_string(&cache_file)
        .await
        .ok()
        .and_then(|text| serde_json::from_str::<Vec<WallpaperItem>>(&text).ok())
        .unwrap_or_default();
    let today = crate::settings::today_string();
    if !refresh && cached.iter().any(|item| item.date == today) {
        return Ok(cached);
    }

    let mut items = match fetch_remote(client, catalog_url).await {
        Ok(items) => items,
        Err(err) => {
            log::warn!("远端清单获取失败：{err}");
            Vec::new()
        }
    };
    if catalog_url == DEFAULT_CATALOG_URL {
        if !items.iter().any(|item| item.date == today) {
            match fetch_bing_cn(client).await {
                Ok(recent) => items.extend(recent),
                Err(err) => log::warn!("Bing 中国区清单获取失败：{err}"),
            }
        }
    }
    if items.is_empty() {
        return Ok(if cached.is_empty() {
            mock_items()
        } else {
            cached
        });
    }
    if catalog_url == DEFAULT_CATALOG_URL {
        let by_date: BTreeMap<_, _> = cached
            .into_iter()
            .chain(items)
            .map(|item| (item.date.clone(), item))
            .collect();
        items = by_date.into_values().rev().collect();
    }
    if let Ok(text) = serde_json::to_string(&items) {
        let _ = tokio::fs::write(&cache_file, text).await;
    }
    Ok(items)
}

async fn fetch_bing_cn(client: &Client) -> Result<Vec<WallpaperItem>, AppError> {
    let response = client.get(BING_CN_FEED).send().await?.error_for_status()?;
    parse_bing_cn(&response.text().await?)
}

fn parse_bing_cn(text: &str) -> Result<Vec<WallpaperItem>, AppError> {
    let feed: BingFeed = serde_json::from_str(text)?;
    Ok(feed
        .images
        .into_iter()
        .filter_map(|image| {
            // 中国区的 startdate 按 UTC 记录，16:00 UTC 对应 enddate 当天的北京时间零点。
            let day = image.enddate;
            if day.len() != 8 || !day.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            let (title, copyright) = split_desc(&image.copyright);
            Some(WallpaperItem {
                date: format!("{}-{}-{}", &day[..4], &day[4..6], &day[6..]),
                title,
                copyright,
                url: format!("{BING_CN_ORIGIN}{}_UHD.jpg", image.urlbase),
                hd_url: Some(format!("{BING_CN_ORIGIN}{}", image.url)),
                region: Some("zh-cn".to_string()),
                local_path: None,
            })
        })
        .collect())
}

async fn fetch_remote(client: &Client, catalog_url: &str) -> Result<Vec<WallpaperItem>, AppError> {
    match CatalogFormat::detect(catalog_url) {
        CatalogFormat::WdbyteJson => {
            let response = client.get(catalog_url).send().await?.error_for_status()?;
            let text = response.text().await?;
            parse_wdbyte_json(&text)
        }
        CatalogFormat::ArchiveIndex => {
            let response = client.get(catalog_url).send().await?.error_for_status()?;
            let text = response.text().await?;
            parse_archive_index(&text, catalog_url)
        }
    }
}

/// 解析 wdbyte 扁平 JSON：过滤地区、按日期去重、按日期倒序。
pub fn parse_wdbyte_json(text: &str) -> Result<Vec<WallpaperItem>, AppError> {
    let records: Vec<RawRecord> = serde_json::from_str(text)?;
    let mut by_date: BTreeMap<String, WallpaperItem> = BTreeMap::new();

    for record in records {
        if let Some(region) = record.region.as_deref() {
            if !region.eq_ignore_ascii_case("zh-cn") {
                continue;
            }
        }
        let url = match record.url.or(record.urlbase) {
            Some(value) if !value.trim().is_empty() => value,
            _ => continue,
        };
        if record.date.trim().is_empty() {
            continue;
        }
        let desc = record.desc.unwrap_or_default();
        let (title, derived_copyright) = split_desc(&desc);
        by_date.insert(
            record.date.clone(),
            WallpaperItem {
                date: record.date,
                title,
                copyright: record
                    .copyright
                    .filter(|value| !value.trim().is_empty())
                    .unwrap_or(derived_copyright),
                url,
                hd_url: None,
                region: record.region,
                local_path: None,
            },
        );
    }

    let mut items: Vec<WallpaperItem> = by_date.into_values().collect();
    items.reverse();
    if items.is_empty() {
        return Err(AppError::Other("壁纸清单为空".to_string()));
    }
    Ok(items)
}

/// 预留：解析 niumoo/bing-wallpaper 的归档索引。
///
/// 该仓库把每日壁纸归档为 Markdown 表格（`| 日期 | 标题 | 图片 |`）与
/// `picture/`、`zh-cn/` 目录下的按日期文件。接入时需要：
/// 1. 按行切分 Markdown 表格并跳过表头；
/// 2. 把相对路径补成 `https://raw.githubusercontent.com/...` 绝对地址；
/// 3. 把标题与版权说明拆成 `title` / `copyright` 两个字段。
pub fn parse_archive_index(text: &str, base_url: &str) -> Result<Vec<WallpaperItem>, AppError> {
    let _ = (text, base_url);
    Err(AppError::Other(
        "归档索引（ArchiveIndex）解析尚未实现，当前请使用 .json 清单地址".to_string(),
    ))
}

/// 把「标题 (© 版权)」拆成标题与版权两段。
fn split_desc(desc: &str) -> (String, String) {
    match desc.rfind("(©") {
        Some(index) => (
            desc[..index]
                .trim()
                .trim_end_matches(['，', ','])
                .trim()
                .to_string(),
            desc[index + 1..]
                .trim_end_matches(|ch: char| ch == ')' || ch.is_whitespace())
                .trim()
                .to_string(),
        ),
        None => (desc.trim().to_string(), String::new()),
    }
}

/// 确保图片已缓存到本地，返回本地路径；UHD 失败时回退到高清地址。
pub async fn ensure_image_cached(
    client: &Client,
    cache_dir: &Path,
    item: &WallpaperItem,
) -> Result<PathBuf, AppError> {
    if let Some(path) = &item.local_path {
        return Ok(PathBuf::from(path));
    }
    let images_dir = cache_dir.join("images");
    tokio::fs::create_dir_all(&images_dir).await?;

    let path = images_dir.join(format!("{}.jpg", item.date));
    if item.date.len() != 10 || !item.date.bytes().all(|c| c.is_ascii_digit() || c == b'-') {
        return Err(AppError::Other("壁纸日期无效".into()));
    }
    // A preview and the background job can request the same image concurrently.
    static DOWNLOAD: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _guard = DOWNLOAD.lock().await;
    if let Ok(bytes) = tokio::fs::read(&path).await {
        if valid_image(bytes).await.is_some() {
            return Ok(path);
        }
    }

    let mut errors: Vec<String> = Vec::new();
    let candidates = std::iter::once(item.url.as_str()).chain(item.hd_url.as_deref());
    for url in candidates {
        match download(client, url).await {
            Ok(bytes) => {
                let Some(bytes) = valid_image(bytes).await else {
                    errors.push("图片数据不完整".into());
                    continue;
                };
                let staging = path.with_extension("part");
                tokio::fs::write(&staging, &bytes).await?;
                tokio::fs::rename(staging, &path).await?;
                return Ok(path);
            }
            Err(err) => errors.push(format!("{url} -> {err}")),
        }
    }

    Err(AppError::Other(format!(
        "图片下载失败：{}",
        errors.join("；")
    )))
}

async fn valid_image(bytes: Vec<u8>) -> Option<Vec<u8>> {
    tauri::async_runtime::spawn_blocking(move || {
        image::load_from_memory(&bytes).ok().map(|_| bytes)
    })
    .await
    .ok()
    .flatten()
}

#[tokio::test]
async fn corrupt_image_is_not_a_cache_hit() {
    assert!(valid_image(vec![0; 2048]).await.is_none());
    assert!(
        valid_image(include_bytes!("../icons/logo-default.png").to_vec())
            .await
            .is_some()
    );
}

async fn download(client: &Client, url: &str) -> Result<Vec<u8>, AppError> {
    let response = client.get(url).send().await?.error_for_status()?;
    Ok(response.bytes().await?.to_vec())
}

/// 内置降级数据：远端与缓存都不可用时至少让界面可用。
/// 两条记录均为真实存在的必应原图，便于离线联调合成链路。
pub fn mock_items() -> Vec<WallpaperItem> {
    vec![
        WallpaperItem {
            date: "2026-12-10".to_string(),
            title: "黎明时分的黇鹿，柴郡，英格兰".to_string(),
            copyright: "© Ben Hall/Nature Picture Library".to_string(),
            url: "https://cn.bing.com/th?id=OHR.CheshireDeer_ZH-CN4262413621_UHD.jpg".to_string(),
            hd_url: None,
            region: Some("zh-cn".to_string()),
            local_path: None,
        },
        WallpaperItem {
            date: "2023-02-15".to_string(),
            title: "河马妈妈和宝宝，乔贝国家公园，博茨瓦纳".to_string(),
            copyright: "© jacobeukman/Getty Images".to_string(),
            url: "https://cn.bing.com/th?id=OHR.HippoDayChobe_ZH-CN2883647954_UHD.jpg".to_string(),
            hd_url: None,
            region: Some("zh-cn".to_string()),
            local_path: None,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bing_cn_uses_china_release_date() {
        let json = r#"{"images":[{
            "startdate":"20261216",
            "fullstartdate":"202612161600",
            "enddate":"20261217",
            "url":"/th?id=OHR.Train_ZH-CN_1920x1080.jpg",
            "urlbase":"/th?id=OHR.Train_ZH-CN",
            "copyright":"第一只见川桥梁 (© Getty Images)"
        }]}"#;
        let items = parse_bing_cn(json).unwrap();
        assert_eq!(items[0].date, "2026-12-17");
        assert_eq!(items[0].title, "第一只见川桥梁");
        assert_eq!(
            items[0].url,
            "https://cn.bing.com/th?id=OHR.Train_ZH-CN_UHD.jpg"
        );
        assert_eq!(
            items[0].hd_url.as_deref(),
            Some("https://cn.bing.com/th?id=OHR.Train_ZH-CN_1920x1080.jpg")
        );
    }

    #[test]
    fn splits_title_and_copyright() {
        let (title, copyright) =
            split_desc("河马妈妈和宝宝，博茨瓦纳 (© jacobeukman/Getty Images)");
        assert_eq!(title, "河马妈妈和宝宝，博茨瓦纳");
        assert_eq!(copyright, "© jacobeukman/Getty Images");
    }

    #[test]
    fn parses_and_sorts_desc() {
        let json = r#"[
            {"date":"2023-02-15","region":"zh-cn","url":"https://a/1.jpg","desc":"A (© X)"},
            {"date":"2026-12-10","region":"zh-cn","url":"https://a/2.jpg","desc":"B (© Y)"},
            {"date":"2026-12-10","region":"en-us","url":"https://a/3.jpg","desc":"C (© Z)"}
        ]"#;
        let items = parse_wdbyte_json(json).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].date, "2026-12-10");
        assert_eq!(items[1].date, "2023-02-15");
    }
}
