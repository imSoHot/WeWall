use std::path::{Path, PathBuf};

use image::imageops::FilterType;
use image::RgbaImage;

use crate::error::AppError;
use crate::models::LogoConfig;

pub struct ComposeResult {
    pub path: PathBuf,
    pub width: u32,
    pub height: u32,
}

/// 按目标屏幕比例或原图比例合成 LOGO 并输出 JPEG。
///
/// 坐标语义与前端画布严格一致：
/// - `x_ratio` / `y_ratio` 是 LOGO **中心点**在画布中的归一化坐标；
/// - `width_ratio` 是 LOGO 宽度占画布宽度的比例；
/// - 越界时按 LOGO 可见像素范围夹紧到画布内（透明留白允许超出画布），避免水印主体被裁切。
pub fn compose(source: &Path, output: &Path, logo: &LogoConfig, screen: Option<(u32, u32)>) -> Result<ComposeResult, AppError> {
    let mut base = image::ImageReader::open(source)?.with_guessed_format()?.decode()?;
    if let Some((width, height)) = screen {
        let source_width = u64::from(base.width());
        let source_height = u64::from(base.height());
        let screen_width = u64::from(width);
        let screen_height = u64::from(height);
        let crop_width = source_width.min((source_height * screen_width / screen_height).max(1));
        let crop_height = source_height.min((source_width * screen_height / screen_width).max(1));
        base = base.crop_imm(
            ((source_width - crop_width) / 2) as u32,
            ((source_height - crop_height) / 2) as u32,
            crop_width as u32,
            crop_height as u32,
        );
    }
    let width = base.width();
    let height = base.height();
    let mut canvas: RgbaImage = base.to_rgba8();

    if logo.enabled {
        let logo_path = logo
            .logo_path
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());
        if let Some(logo_path) = logo_path {
            let mark = image::open(logo_path)?.to_rgba8();
            overlay_logo(&mut canvas, &mark, logo);
        }
    }

    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = std::fs::File::create(output)?;
    let mut encoder =
        image::codecs::jpeg::JpegEncoder::new_with_quality(std::io::BufWriter::new(file), 92);
    // JPEG 不支持 alpha，先降到 RGB 再编码
    let rgb = image::DynamicImage::ImageRgba8(canvas).to_rgb8();
    encoder.encode_image(&rgb)?;

    Ok(ComposeResult {
        path: output.to_path_buf(),
        width,
        height,
    })
}

/// 返回 LOGO 非透明像素的包围盒（像素坐标，`x1`/`y1` 为开区间）。
/// 全透明图片退回整张图，避免出现空区间。
fn visible_bounds(mark: &RgbaImage) -> (u32, u32, u32, u32) {
    let (width, height) = mark.dimensions();
    let mut min_x = width;
    let mut min_y = height;
    let mut max_x = 0;
    let mut max_y = 0;
    let mut has_visible = false;
    for (x, y, pixel) in mark.enumerate_pixels() {
        if pixel[3] > 0 {
            has_visible = true;
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x + 1);
            max_y = max_y.max(y + 1);
        }
    }
    if has_visible {
        (min_x, min_y, max_x, max_y)
    } else {
        (0, 0, width, height)
    }
}

fn overlay_logo(canvas: &mut RgbaImage, mark: &RgbaImage, logo: &LogoConfig) {
    let canvas_width = canvas.width() as i64;
    let canvas_height = canvas.height() as i64;
    if canvas_width <= 0 || canvas_height <= 0 || mark.width() == 0 || mark.height() == 0 {
        return;
    }

    let width_ratio = logo.width_ratio.clamp(0.02, 1.0);
    let target_width = ((canvas_width as f64 * width_ratio).round() as i64)
        .max(1)
        .min(canvas_width) as u32;
    let scale = target_width as f64 / mark.width() as f64;
    let target_height = ((mark.height() as f64 * scale).round() as i64)
        .max(1)
        .min(canvas_height) as u32;

    let resized = image::imageops::resize(mark, target_width, target_height, FilterType::Lanczos3);

    // 透明留白不参与边界约束：只要可见像素留在画布内，整张 LOGO 图允许越过画布底边/右边，
    // 这样带透明边距的 LOGO 才能真正贴边，且不会裁到水印主体。
    let (bx0, by0, bx1, by1) = visible_bounds(mark);
    let scale_x = target_width as f64 / mark.width() as f64;
    let scale_y = target_height as f64 / mark.height() as f64;
    let visible_left = (bx0 as f64 * scale_x).round() as i64;
    let visible_right = (bx1 as f64 * scale_x).round() as i64;
    let visible_top = (by0 as f64 * scale_y).round() as i64;
    let visible_bottom = (by1 as f64 * scale_y).round() as i64;

    let center_x = (canvas_width as f64 * logo.x_ratio.clamp(0.0, 1.0)).round() as i64;
    let center_y = (canvas_height as f64 * logo.y_ratio.clamp(0.0, 1.0)).round() as i64;
    let min_left = -visible_left;
    let max_left = (canvas_width - visible_right).max(min_left);
    let min_top = -visible_top;
    let max_top = (canvas_height - visible_bottom).max(min_top);
    let left = (center_x - target_width as i64 / 2).clamp(min_left, max_left);
    let top = (center_y - target_height as i64 / 2).clamp(min_top, max_top);

    image::imageops::overlay(canvas, &resized, left, top);
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    fn solid(width: u32, height: u32, color: Rgba<u8>) -> RgbaImage {
        RgbaImage::from_pixel(width, height, color)
    }

    #[test]
    fn overlay_centers_logo_on_canvas() {
        let mut canvas = solid(1000, 500, Rgba([0, 0, 0, 255]));
        let mark = solid(100, 50, Rgba([255, 0, 0, 255]));
        let logo = LogoConfig {
            enabled: true,
            logo_path: None,
            x_ratio: 0.5,
            y_ratio: 0.5,
            width_ratio: 0.2,
        };
        overlay_logo(&mut canvas, &mark, &logo);

        // 宽度 1000 * 0.2 = 200，高度按比例 100；中心落在 (500, 250) -> 左上角 (400, 200)
        assert_eq!(canvas.get_pixel(400, 200), &Rgba([255, 0, 0, 255]));
        assert_eq!(canvas.get_pixel(599, 299), &Rgba([255, 0, 0, 255]));
        assert_eq!(canvas.get_pixel(399, 200), &Rgba([0, 0, 0, 255]));
    }

    #[test]
    fn overlay_clamps_logo_inside_canvas() {
        let mut canvas = solid(800, 600, Rgba([0, 0, 0, 255]));
        let mark = solid(100, 100, Rgba([0, 255, 0, 255]));
        let logo = LogoConfig {
            enabled: true,
            logo_path: None,
            x_ratio: 1.0,
            y_ratio: 1.0,
            width_ratio: 0.25,
        };
        overlay_logo(&mut canvas, &mark, &logo);

        // 200x200 的 LOGO 贴右下角：左上角应为 (600, 400)
        assert_eq!(canvas.get_pixel(600, 400), &Rgba([0, 255, 0, 255]));
        assert_eq!(canvas.get_pixel(799, 599), &Rgba([0, 255, 0, 255]));
        assert_eq!(canvas.get_pixel(599, 400), &Rgba([0, 0, 0, 255]));
    }

    #[test]
    fn overlay_allows_transparent_margins_below_canvas() {
        let mut canvas = solid(800, 600, Rgba([0, 0, 0, 255]));
        // 100x100 的 LOGO，仅中间 100x20 行不透明，上下各 40px 完全透明
        let mut mark = RgbaImage::from_pixel(100, 100, Rgba([0, 0, 0, 0]));
        for y in 40..60 {
            for x in 0..100 {
                mark.put_pixel(x, y, Rgba([255, 0, 0, 255]));
            }
        }
        let logo = LogoConfig {
            enabled: true,
            logo_path: None,
            x_ratio: 0.5,
            y_ratio: 0.95,
            width_ratio: 0.2,
        };
        overlay_logo(&mut canvas, &mark, &logo);

        // 目标尺寸 160x160，可见内容在 LOGO 内占 64..96 行；中心 y=570 -> 整图 top=490，
        // 可见内容落在画布 554..586 行，透明底边溢出画布但可见内容未被裁切。
        assert_eq!(canvas.get_pixel(400, 560), &Rgba([255, 0, 0, 255]));
        assert_eq!(canvas.get_pixel(400, 580), &Rgba([255, 0, 0, 255]));
        assert_eq!(canvas.get_pixel(400, 590), &Rgba([0, 0, 0, 255]));
        // 若按整张图夹紧，透明底边会被顶回画布内，红色会出现在 520 行附近
        assert_eq!(canvas.get_pixel(400, 520), &Rgba([0, 0, 0, 255]));
    }

    #[test]
    fn compose_crops_before_positioning_logo() {
        let root = std::env::temp_dir().join(format!("wewall-crop-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let source = root.join("source.png");
        let mark = root.join("logo.png");
        let output = root.join("output.jpg");
        solid(320, 200, Rgba([0, 0, 0, 255])).save(&source).unwrap();
        solid(40, 20, Rgba([255, 0, 0, 255])).save(&mark).unwrap();
        let logo = LogoConfig {
            logo_path: Some(mark.to_string_lossy().into_owned()),
            y_ratio: 0.8,
            ..LogoConfig::default()
        };
        let result = compose(&source, &output, &logo, Some((1920, 1080))).unwrap();
        assert_eq!((result.width, result.height), (320, 180));
        let rendered = image::open(&output).unwrap().to_rgb8();
        assert!(rendered.get_pixel(272, 144)[0] > 220);
        assert!(rendered.get_pixel(272, 100)[0] < 20);
        for path in [source, mark, output] {
            std::fs::remove_file(path).unwrap();
        }
        std::fs::remove_dir(root).unwrap();
    }
}
