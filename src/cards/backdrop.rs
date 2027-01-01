use std::path::Path;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use aurorix_render::skia_safe::canvas::SrcRectConstraint;
use aurorix_render::skia_safe::{
    color_filters, image_filters, surfaces, AlphaType, ColorType, CubicResampler, Image, ImageInfo,
    Paint, Rect, SamplingOptions, TileMode,
};
use aurorix_render::{CanvasKit, Color, GradientStop, LinearGradient, RadialGradient};

use crate::cards::{illust_key, memo, thumb_key};
use crate::limits::ByteCache;

pub const MICRO_W: i32 = 160;

pub const MICRO_BLUR: f32 = 7.5;

pub const CROP_ZOOM: f32 = 1.18;

pub const SATURATION: f32 = 1.24;

pub const CONTRAST: f32 = 1.00;

pub const TARGET_LUMA: f32 = 0.32;

pub const LUMA_FLOOR: f32 = 0.08;

pub const GAIN_MIN: f32 = 0.38;

pub const GAIN_MAX: f32 = 0.88;

pub const COOL_R: f32 = 1.00;

pub const COOL_G: f32 = 1.00;

pub const COOL_B: f32 = 1.00;

pub const BASE_INK: Color = Color::new(0x0B, 0x0F, 0x1A, 0xFF);

pub const OPTIC_INK: Color = Color::new(0x05, 0x09, 0x12, 0xFF);

pub const VIGNETTE_ALPHA: f32 = 0.16;

pub const VIGNETTE_SPAN: f32 = 0.72;

pub const TOP_SCRIM_H: f32 = 140.0;

pub const TOP_SCRIM_ALPHA: f32 = 0.24;

pub const MICRO_BUDGET: u64 = 16 << 20;

pub const KEY_BUDGET: u64 = 1 << 20;

pub const OPTIC_BUDGET: u64 = 24 << 20;

pub const RENDER_BUDGET: u64 = 64 << 20;

pub const RENDER_MAX_PIXELS: u64 = 8 << 20;

pub const PROXY_WIDTH: i32 = 560;

pub const PROXY_PIXELS: f32 = 4_000_000.0;

pub const IDLE: Duration = Duration::from_secs(30 * 60);

pub fn gain_for(avg_luma: f32) -> f32 {
    (TARGET_LUMA / avg_luma.max(LUMA_FLOOR)).clamp(GAIN_MIN, GAIN_MAX)
}

pub fn grade_matrix(gain: f32) -> [f32; 20] {
    let (lr, lg, lb) = (0.2126_f32, 0.7152, 0.0722);
    let keep = 1.0 - SATURATION;
    let kr = gain * CONTRAST * COOL_R;
    let kg = gain * CONTRAST * COOL_G;
    let kb = gain * CONTRAST * COOL_B;
    [
        (lr * keep + SATURATION) * kr,
        lg * keep * kr,
        lb * keep * kr,
        0.0,
        0.0,
        lr * keep * kg,
        (lg * keep + SATURATION) * kg,
        lb * keep * kg,
        0.0,
        0.0,
        lr * keep * kb,
        lg * keep * kb,
        (lb * keep + SATURATION) * kb,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
        0.0,
    ]
}

pub fn cover_source(image: &Image, dest: Rect) -> Rect {
    let (iw, ih) = (image.width() as f32, image.height() as f32);
    if iw <= 0.0 || ih <= 0.0 || dest.width() <= 0.0 || dest.height() <= 0.0 {
        return Rect::from_xywh(0.0, 0.0, iw.max(1.0), ih.max(1.0));
    }
    let ratio = dest.width() / dest.height();
    let (w, h) = if iw / ih > ratio {
        (ih * ratio, ih)
    } else {
        (iw, iw / ratio)
    };
    let (w, h) = ((w / CROP_ZOOM).min(iw), (h / CROP_ZOOM).min(ih));
    Rect::from_xywh((iw - w) / 2.0, (ih - h) / 2.0, w, h)
}

fn micro_table() -> &'static ByteCache<String, Image> {
    static TABLE: OnceLock<ByteCache<String, Image>> = OnceLock::new();
    TABLE.get_or_init(|| {
        ByteCache::new(MICRO_BUDGET, IDLE, |_: &String, image: &Image| {
            image.width().max(0) as u64 * image.height().max(0) as u64 * 4
        })
    })
}

fn optic_table() -> &'static ByteCache<String, Image> {
    static TABLE: OnceLock<ByteCache<String, Image>> = OnceLock::new();
    TABLE.get_or_init(|| {
        ByteCache::new(OPTIC_BUDGET, IDLE, |_: &String, image: &Image| {
            image.width().max(0) as u64 * image.height().max(0) as u64 * 4
        })
    })
}

fn key_table() -> &'static ByteCache<String, Arc<str>> {
    static TABLE: OnceLock<ByteCache<String, Arc<str>>> = OnceLock::new();
    TABLE.get_or_init(|| {
        ByteCache::new(KEY_BUDGET, IDLE, |key: &String, value: &Arc<str>| {
            key.len() as u64 + value.len() as u64 + 32
        })
    })
}

pub fn key_for(kit: &CanvasKit<'_>, root: &Path, song_id: &str) -> Option<Arc<str>> {
    if song_id.is_empty() {
        return None;
    }
    let table = key_table();
    if let Some(hit) = table.get(song_id) {
        return (!hit.is_empty()).then_some(hit);
    }
    let mut found = String::new();
    for key in [thumb_key(root, song_id), illust_key(root, song_id)] {
        if kit.asset(key.as_str()).is_ok() {
            found = key;
            break;
        }
    }
    let value: Arc<str> = Arc::from(found.as_str());
    table.insert(String::from(song_id), Arc::clone(&value));
    (!value.is_empty()).then_some(value)
}

pub fn draw_for(kit: &CanvasKit<'_>, root: &Path, area: Rect, song_id: &str) {
    let art = key_for(kit, root, song_id).unwrap_or_default();
    draw(kit, area, art.as_ref());
}

fn mitchell() -> SamplingOptions {
    SamplingOptions::from(CubicResampler::mitchell())
}

fn linear() -> SamplingOptions {
    SamplingOptions::new(
        aurorix_render::skia_safe::FilterMode::Linear,
        aurorix_render::skia_safe::MipmapMode::None,
    )
}


fn average_luma(surface: &mut aurorix_render::skia_safe::Surface, width: i32, height: i32) -> f32 {
    let info = ImageInfo::new(
        (width, height),
        ColorType::RGBA8888,
        AlphaType::Premul,
        None,
    );
    let row = width.max(1) as usize * 4;
    let mut buf = vec![0u8; row * height.max(1) as usize];
    if !surface.read_pixels(&info, &mut buf, row, (0, 0)) {
        return TARGET_LUMA;
    }
    let mut sum = 0.0_f64;
    let mut count = 0.0_f64;
    for pixel in buf.as_chunks::<4>().0 {
        sum += 0.2126 * f64::from(pixel[0]) + 0.7152 * f64::from(pixel[1]) + 0.0722 * f64::from(pixel[2]);
        count += 1.0;
    }
    if count <= 0.0 {
        return TARGET_LUMA;
    }
    ((sum / count) / 255.0) as f32
}

fn micro_tile(kit: &CanvasKit<'_>, art: &str, area: Rect) -> Option<Image> {
    let height = ((MICRO_W as f32) * (area.height() / area.width().max(1.0)))
        .round()
        .clamp(8.0, 4096.0) as i32;
    let tag = format!("{art}|{MICRO_W}x{height}");
    let table = micro_table();
    if let Some(hit) = table.get(&tag) {
        return Some(hit);
    }
    let texture = memo::texture(kit, art)?;
    let image = texture.image()?;
    if image.width() <= 0 || image.height() <= 0 {
        return None;
    }
    let dest = Rect::from_xywh(0.0, 0.0, MICRO_W as f32, height as f32);
    let mut surface = surfaces::raster_n32_premul((MICRO_W, height))?;
    let source = cover_source(image, dest);
    let filter = image_filters::blur((MICRO_BLUR, MICRO_BLUR), TileMode::Clamp, None, None)?;
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_image_filter(filter);
    surface.canvas().draw_image_rect_with_sampling_options(
        image,
        Some((&source, SrcRectConstraint::Fast)),
        dest,
        mitchell(),
        &paint,
    );
    let gain = gain_for(average_luma(&mut surface, MICRO_W, height));
    let mut graded = surfaces::raster_n32_premul((MICRO_W, height))?;
    let mut grade = Paint::default();
    grade.set_color_filter(color_filters::matrix_row_major(&grade_matrix(gain), None));
    graded
        .canvas()
        .draw_image(surface.image_snapshot(), (0.0, 0.0), Some(&grade));
    let built = graded.image_snapshot();
    table.insert(tag, built.clone());
    Some(built)
}

fn optic_into(canvas: &aurorix_render::skia_safe::Canvas, local: Rect, ratio: f32) {
    let radius = (local.width().max(local.height()) * VIGNETTE_SPAN).round();
    if radius > 0.0 {
        let vignette = RadialGradient::new([
            GradientStop::new(0.0, OPTIC_INK.with_alpha(0)),
            GradientStop::new(1.0, OPTIC_INK.with_alpha((VIGNETTE_ALPHA * 255.0) as u8)),
        ])
        .with_center((local.center_x(), local.center_y()))
        .with_radius(radius);
        if let Ok(shader) = vignette.shader(local) {
            let mut paint = Paint::default();
            paint.set_anti_alias(true);
            paint.set_shader(shader);
            canvas.draw_rect(local, &paint);
        }
    }
    let band = Rect::from_xywh(
        local.left(),
        local.top(),
        local.width(),
        (TOP_SCRIM_H * ratio).min(local.height()),
    );
    let scrim = LinearGradient::vertical([
        GradientStop::new(0.0, OPTIC_INK.with_alpha((TOP_SCRIM_ALPHA * 255.0) as u8)),
        GradientStop::new(1.0, OPTIC_INK.with_alpha(0)),
    ]);
    if let Ok(shader) = scrim.shader(band) {
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        paint.set_shader(shader);
        canvas.draw_rect(band, &paint);
    }
}

fn optic_at(area: Rect, width: i32, tag: String) -> Option<Image> {
    let ratio = width as f32 / area.width().max(1.0);
    let height = (area.height() * ratio).round().max(1.0) as i32;
    let table = optic_table();
    if let Some(hit) = table.get(&tag) {
        return Some(hit);
    }
    let mut surface = surfaces::raster_n32_premul((width, height))?;
    optic_into(
        surface.canvas(),
        Rect::from_xywh(0.0, 0.0, width as f32, height as f32),
        ratio,
    );
    let built = surface.image_snapshot();
    table.insert(tag, built.clone());
    Some(built)
}

fn optic_tile(area: Rect) -> Option<Image> {
    let width = area.width().round().max(1.0) as i32;
    let height = area.height().round().max(1.0) as i32;
    optic_at(area, width, format!("{width}x{height}"))
}

fn render_table() -> &'static ByteCache<String, Image> {
    static TABLE: OnceLock<ByteCache<String, Image>> = OnceLock::new();
    TABLE.get_or_init(|| {
        ByteCache::new(RENDER_BUDGET, IDLE, |_: &String, image: &Image| {
            image.width().max(0) as u64 * image.height().max(0) as u64 * 4
        })
    })
}

fn render_tile(kit: &CanvasKit<'_>, area: Rect, art: &str) -> Option<Image> {
    let width = area.width().round().max(1.0) as i32;
    let height = area.height().round().max(1.0) as i32;
    let tag = format!("{art}|{width}x{height}");
    let cacheable = (width as u64) * (height as u64) <= RENDER_MAX_PIXELS;
    let table = render_table();
    if cacheable {
        if let Some(hit) = table.get(&tag) {
            return Some(hit);
        }
    }
    let mut surface = surfaces::raster_n32_premul((width, height))?;
    let local = Rect::from_xywh(0.0, 0.0, width as f32, height as f32);
    if !art.is_empty() {
        if let Some(micro) = micro_tile(kit, art, area) {
            let mut paint = Paint::default();
            paint.set_anti_alias(true);
            paint.set_dither(true);
            surface.canvas().draw_image_rect_with_sampling_options(
                &micro,
                None,
                local,
                linear(),
                &paint,
            );
        }
    }
    if let Some(optic) = optic_tile(area) {
        surface.canvas().draw_image(&optic, (0.0, 0.0), None);
    }
    let built = surface.image_snapshot();
    if cacheable {
        table.insert(tag, built.clone());
    }
    Some(built)
}

fn draw_cached(kit: &CanvasKit<'_>, area: Rect, art: &str) {
    kit.fill_rect(area, BASE_INK);
    if area.width() <= 0.0 || area.height() <= 0.0 {
        return;
    }
    if area_pixels(area) > RENDER_MAX_PIXELS {
        draw_huge(kit, area, art);
        return;
    }
    let Some(tile) = render_tile(kit, area, art) else {
        return;
    };
    kit.canvas()
        .draw_image(&tile, (area.left().floor(), area.top().floor()), None);
}

pub fn draw(kit: &CanvasKit<'_>, area: Rect, art: &str) {
    draw_cached(kit, area, art);
}

pub fn area_pixels(area: Rect) -> u64 {
    let width = area.width().max(0.0).round() as u64;
    let height = area.height().max(0.0).round() as u64;
    width * height
}

fn proxy_size(area: Rect) -> (i32, i32) {
    let width = area.width().round().max(1.0) as i32;
    let height = area.height().round().max(1.0) as i32;
    let scale = (PROXY_WIDTH as f32 / width as f32)
        .min((PROXY_PIXELS / (width as f32 * height as f32)).sqrt())
        .min(1.0);
    (
        (width as f32 * scale).round().max(1.0) as i32,
        (height as f32 * scale).round().max(1.0) as i32,
    )
}

fn proxy_tile(kit: &CanvasKit<'_>, area: Rect, art: &str) -> Option<Image> {
    let (width, height) = proxy_size(area);
    let tag = format!("proxy|{art}|{width}x{height}");
    let table = render_table();
    if let Some(hit) = table.get(&tag) {
        return Some(hit);
    }
    let mut surface = surfaces::raster_n32_premul((width, height))?;
    let local = Rect::from_xywh(0.0, 0.0, width as f32, height as f32);
    if !art.is_empty() {
        if let Some(micro) = micro_tile(kit, art, area) {
            let mut paint = Paint::default();
            paint.set_anti_alias(true);
            paint.set_dither(true);
            surface.canvas().draw_image_rect_with_sampling_options(
                &micro,
                None,
                local,
                linear(),
                &paint,
            );
        }
    }
    if let Some(optic) = optic_tile(local) {
        surface.canvas().draw_image(&optic, (0.0, 0.0), None);
    }
    let built = surface.image_snapshot();
    table.insert(tag, built.clone());
    Some(built)
}

fn draw_huge(kit: &CanvasKit<'_>, area: Rect, art: &str) {
    let Some(tile) = proxy_tile(kit, area, art) else {
        return;
    };
    kit.canvas()
        .draw_image_rect_with_sampling_options(&tile, None, area, linear(), &Paint::default());
}


pub fn collect<I, S>(ids: I, ready: impl Fn(&str) -> bool) -> Vec<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut out: Vec<String> = Vec::new();
    for id in ids {
        let id = id.as_ref().trim();
        if id.is_empty() || out.iter().any(|known| known == id) || !ready(id) {
            continue;
        }
        out.push(id.to_string());
    }
    out
}

pub fn fingerprint(parts: &[String]) -> u64 {
    let mut hash: u64 = 0xCBF2_9CE4_8422_2325;
    for part in parts {
        for byte in part.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
        }
        hash ^= 0xFF;
        hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
    }
    hash
}

pub fn mix64(mut value: u64) -> u64 {
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

pub fn pick(fingerprint: u64, candidates: &[String]) -> Option<&str> {
    if candidates.is_empty() {
        return None;
    }
    let index = (mix64(fingerprint) % candidates.len() as u64) as usize;
    candidates.get(index).map(String::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gain_keeps_every_art_in_the_airy_band() {
        assert!((gain_for(0.0) - GAIN_MAX).abs() < 1e-6);
        assert!((gain_for(0.01) - GAIN_MAX).abs() < 1e-6);
        assert!((gain_for(1.0) - GAIN_MIN).abs() < 1e-6);
        let mid = gain_for(0.5);
        assert!((GAIN_MIN..=GAIN_MAX).contains(&mid));
        assert!((mid * 0.5 - TARGET_LUMA).abs() < 1e-5);
    }

    #[test]
    fn grade_matrix_keeps_alpha_and_never_raises_black() {
        let matrix = grade_matrix(0.5);
        assert_eq!(matrix[18], 1.0, "alpha 必须原样透传");
        for index in [4, 9, 14] {
            assert!(matrix[index] <= 0.0, "禁止给 RGB 加正偏移 {index}");
        }
        for row in 0..3 {
            let sum: f32 = matrix[row * 5] + matrix[row * 5 + 1] + matrix[row * 5 + 2];
            assert!(sum > 0.0 && sum < 1.2, "第 {row} 行增益越界: {sum}");
        }
    }

    #[test]
    fn huge_canvases_skip_the_full_size_tile() {
        assert!(area_pixels(Rect::from_xywh(0.0, 0.0, 2160.0, 12480.0)) > RENDER_MAX_PIXELS);
        assert!(area_pixels(Rect::from_xywh(0.0, 0.0, 1680.0, 1646.0)) <= RENDER_MAX_PIXELS);
    }

    #[test]
    fn backdrop_pick_is_stable_and_spreads_across_candidates() {
        let candidates: Vec<String> = ["a", "b", "c", "d", "e"]
            .iter()
            .map(|key| key.to_string())
            .collect();
        assert_eq!(
            pick(42, &candidates),
            pick(42, &candidates),
            "同一指纹必须永远选中同一首"
        );
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..32_u64 {
            let hit = pick(fingerprint(&[format!("seed:{seed}")]), &candidates)
                .expect("候选非空必须能选中");
            seen.insert(hit.to_string());
        }
        assert!(seen.len() >= 3, "不同指纹必须散到候选池各处, 实际 {seen:?}");
    }

    #[test]
    fn backdrop_collect_skips_missing_art_and_empty_stays_none() {
        let ids = ["", " songA ", "songA", "missing"];
        let collected = collect(ids, |id| id == "songA");
        assert_eq!(collected, vec!["songA"], "去重且只留有效曲绘");
        assert_eq!(pick(fingerprint(&[String::from("x")]), &collected), Some("songA"));
        assert_eq!(pick(fingerprint(&[String::from("x")]), &[]), None, "候选为空时必须安全回退");
    }
}
