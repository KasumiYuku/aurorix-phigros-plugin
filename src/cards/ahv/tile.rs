use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use aurorix_render::skia_safe::image::CachingHint;
use aurorix_render::skia_safe::{AlphaType, ColorType, Image, ImageInfo, Paint, Point, Rect};
use aurorix_render::{CanvasKit, Color};

use crate::cards::baked::{self, Fit, Source};
use crate::cards::sync::phi::support::grade_key;
use crate::cards::{memo, panel, sketch};

use super::model::{self, Entry};

pub const RADIUS: f32 = 4.0;

pub const FRAME_W: f32 = 2.0;

pub const COVER_H: f32 = 90.0;

pub const INFO_H: f32 = 48.0;

pub const DIVIDER_H: f32 = 1.0;

pub const TITLE_SIZE: f32 = 14.0;

pub const ACC_SIZE: f32 = 15.0;

pub const DIM_SIZE: f32 = 14.0;

pub const TEXT_PAD: f32 = 8.0;

pub const TITLE_BASE_DROP: f32 = 19.0;

pub const ACC_BASE_DROP: f32 = 38.0;


pub const BADGE_H: f32 = 32.0;

pub const BADGE_INSET: f32 = 6.0;

pub const BADGE_RADIUS: f32 = 52.0;

pub const BADGE_ALPHA_INK: u8 = 8;

pub const AT_FRAME: Color = Color::new(0xD6, 0xD2, 0xFF, 0xFF);

pub const FALLBACK_INK: Color = Color::new(0x12, 0x18, 0x24, 0xFF);

pub const MASK_INK: Color = Color::new(0x06, 0x0A, 0x12, 0xBD);

pub const INFO_INK: Color = Color::new(0x0A, 0x0E, 0x18, 0xEB);

pub const INFO_DIM: Color = Color::new(0x08, 0x0B, 0x12, 0xE6);

pub const DIVIDER_INK: Color = Color::new(0xFF, 0xFF, 0xFF, 0x14);

pub const SCRIM_INK: Color = Color::new(0x04, 0x08, 0x10, 0x94);

pub const SCRIM_CLEAR: Color = Color::new(0x04, 0x08, 0x10, 0x00);

pub const TITLE_INK: Color = Color::WHITE;

pub const TITLE_DIM: Color = Color::new(0xD6, 0xE0, 0xF0, 0x75);

pub const AP_INK: Color = Color::new(0xFF, 0xD8, 0x5E, 0xFF);

pub const FC_INK: Color = Color::new(0x8A, 0xE6, 0xFF, 0xFF);

pub const UNPLAYED_INK: Color = Color::new(0xAA, 0xB8, 0xCE, 0x85);

pub const DIM_ACC_INK: Color = Color::new(0xC4, 0xD2, 0xE4, 0x99);

pub const DIM_FRAME_ALPHA: u8 = 87;

pub const F_BADGE_ALPHA: f32 = 0.58;

pub fn frame_ink(difficulty: &str) -> Color {
    match difficulty {
        "AT" => AT_FRAME,
        other => memo::difficulty_chip(other),
    }
}

pub fn frame_colour(entry: &Entry) -> Color {
    let ink = frame_ink(&entry.difficulty);
    match entry.cleared() {
        true => ink,
        false => Color::new(ink.r, ink.g, ink.b, DIM_FRAME_ALPHA),
    }
}

pub fn frame_rect(tile: Rect) -> Rect {
    Rect::from_ltrb(
        tile.left() + FRAME_W / 2.0,
        tile.top() + FRAME_W / 2.0,
        tile.right() - FRAME_W / 2.0,
        tile.bottom() - FRAME_W / 2.0,
    )
}

pub fn cover_rect(tile: Rect) -> Rect {
    Rect::from_xywh(tile.left(), tile.top(), tile.width(), COVER_H)
}

pub fn divider_rect(tile: Rect) -> Rect {
    Rect::from_xywh(tile.left(), tile.top() + COVER_H, tile.width(), DIVIDER_H)
}

pub fn info_rect(tile: Rect) -> Rect {
    Rect::from_xywh(tile.left(), tile.top() + COVER_H, tile.width(), INFO_H)
}

pub fn badge_anchor(tile: Rect) -> (f32, f32) {
    (tile.right() - BADGE_INSET, tile.top() + BADGE_INSET)
}

pub fn title_left(tile: Rect) -> f32 {
    tile.left() + TEXT_PAD
}

pub fn text_right(tile: Rect) -> f32 {
    tile.right() - TEXT_PAD
}

pub fn text_room(tile: Rect) -> f32 {
    text_right(tile) - title_left(tile)
}

pub fn title_base(tile: Rect) -> f32 {
    (tile.top() + COVER_H + TITLE_BASE_DROP).round()
}

pub fn acc_base(tile: Rect) -> f32 {
    (tile.top() + COVER_H + ACC_BASE_DROP).round()
}

pub fn info_ink(entry: &Entry) -> Color {
    match entry.cleared() {
        true => INFO_INK,
        false => INFO_DIM,
    }
}

pub fn acc_ink(entry: &Entry) -> Color {
    if entry.perfect() {
        return AP_INK;
    }
    match entry.full_combo() {
        true => FC_INK,
        false => TITLE_INK,
    }
}

pub fn right_text(entry: &Entry) -> String {
    match entry.played() {
        true => entry.acc_text(),
        false => String::from(model::UNPLAYED),
    }
}

pub fn right_ink(entry: &Entry) -> Color {
    match (entry.cleared(), entry.played()) {
        (true, _) => acc_ink(entry),
        (false, true) => DIM_ACC_INK,
        (false, false) => UNPLAYED_INK,
    }
}

pub fn right_size(entry: &Entry) -> f32 {
    match entry.cleared() {
        true => ACC_SIZE,
        false => DIM_SIZE,
    }
}

pub fn title_ink(entry: &Entry) -> Color {
    match entry.cleared() {
        true => TITLE_INK,
        false => TITLE_DIM,
    }
}

pub fn place_visible(ink_w: f32, ink_h: f32, target_h: f32, right: f32, top: f32) -> Rect {
    let scale = target_h / ink_h.max(1.0);
    let width = (ink_w * scale).max(1.0);
    Rect::from_xywh((right - width).round(), top.round(), width.round(), target_h.round())
}

pub fn place_visible_left(ink_w: f32, ink_h: f32, target_h: f32, left: f32, top: f32) -> Rect {
    let scale = target_h / ink_h.max(1.0);
    let width = (ink_w * scale).max(1.0);
    Rect::from_xywh(left.round(), top.round(), width.round(), target_h.round())
}

fn ink_table() -> &'static Mutex<HashMap<String, Rect>> {
    static TABLE: OnceLock<Mutex<HashMap<String, Rect>>> = OnceLock::new();
    TABLE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn scan_ink(image: &Image) -> Option<Rect> {
    let (width, height) = (image.width(), image.height());
    if width <= 0 || height <= 0 {
        return None;
    }
    let info = ImageInfo::new((width, height), ColorType::RGBA8888, AlphaType::Premul, None);
    let row = width as usize * 4;
    let mut data = vec![0u8; row * height as usize];
    if !image.read_pixels(&info, &mut data, row, (0, 0), CachingHint::Allow) {
        return None;
    }
    let (mut left, mut top, mut right, mut bottom) = (width, height, -1_i32, -1_i32);
    for y in 0..height {
        let base = y as usize * row;
        for x in 0..width {
            if data[base + x as usize * 4 + 3] > BADGE_ALPHA_INK {
                left = left.min(x);
                top = top.min(y);
                right = right.max(x);
                bottom = bottom.max(y);
            }
        }
    }
    if right < left || bottom < top {
        return None;
    }
    Some(Rect::from_xywh(
        left as f32,
        top as f32,
        (right - left + 1) as f32,
        (bottom - top + 1) as f32,
    ))
}

fn ink_bounds(kit: &CanvasKit<'_>, key: &str) -> Option<(Rect, Image)> {
    if let Some(ink) = ink_table()
        .lock()
        .ok()
        .and_then(|held| held.get(key).copied())
    {
        let texture = memo::texture(kit, key)?;
        return Some((ink, texture.image()?.clone()));
    }
    let texture = memo::texture(kit, key)?;
    let image = texture.image()?.clone();
    let ink = scan_ink(&image).unwrap_or_else(|| {
        Rect::from_xywh(0.0, 0.0, image.width() as f32, image.height() as f32)
    });
    if let Ok(mut held) = ink_table().lock() {
        held.insert(key.to_string(), ink);
    }
    Some((ink, image))
}

fn draw_badge_in(
    kit: &CanvasKit<'_>,
    root: &Path,
    label: &str,
    alpha: f32,
    dest: impl FnOnce(f32, f32) -> Rect,
) -> Option<Rect> {
    let key = grade_key(root, label)?;
    let (ink, image) = ink_bounds(kit, &key)?;
    let placed = dest(ink.width(), ink.height());
    let source = Rect::from_xywh(ink.left(), ink.top(), ink.width(), ink.height());
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    if alpha < 1.0 {
        paint.set_alpha((alpha.clamp(0.0, 1.0) * 255.0) as u8);
    }
    sketch::image_part_paint(kit, &image, source, placed, &paint);
    Some(placed)
}

pub fn draw_badge_at(
    kit: &CanvasKit<'_>,
    root: &Path,
    label: &str,
    alpha: f32,
    right: f32,
    top: f32,
    target_h: f32,
) -> Option<Rect> {
    draw_badge_in(kit, root, label, alpha, |ink_w, ink_h| {
        place_visible(ink_w, ink_h, target_h, right, top)
    })
}

pub fn draw_badge_left_at(
    kit: &CanvasKit<'_>,
    root: &Path,
    label: &str,
    alpha: f32,
    left: f32,
    top: f32,
    target_h: f32,
) -> Option<Rect> {
    draw_badge_in(kit, root, label, alpha, |ink_w, ink_h| {
        place_visible_left(ink_w, ink_h, target_h, left, top)
    })
}

fn cover(kit: &CanvasKit<'_>, root: &Path, tile: Rect, song_id: &str) {
    let area = cover_rect(tile);
    if song_id.is_empty() {
        sketch::ph_fill(kit, area, FALLBACK_INK);
        return;
    }
    let Some(image) = baked::slice(
        kit.context(),
        root,
        Source::Song(song_id),
        area.width().round() as i32,
        area.height().round() as i32,
        Fit::Cover,
    ) else {
        sketch::ph_fill(kit, area, FALLBACK_INK);
        return;
    };
    baked::blit(kit, &image, area);
}

fn badge_scrim(kit: &CanvasKit<'_>, tile: Rect) {
    let area = cover_rect(tile);
    panel::radial_scrim(
        kit,
        area,
        Point::new(area.right(), area.top()),
        BADGE_RADIUS,
        SCRIM_INK,
        SCRIM_CLEAR,
    );
}

fn badge(kit: &CanvasKit<'_>, root: &Path, tile: Rect, entry: &Entry) {
    let (right, top) = badge_anchor(tile);
    if entry.cleared() {
        let Some(label) = model::badge_label(entry.grade()) else {
            return;
        };
        badge_scrim(kit, tile);
        draw_badge_at(kit, root, label, 1.0, right, top, BADGE_H);
        return;
    }
    if entry.played() {
        badge_scrim(kit, tile);
        draw_badge_at(kit, root, "F", F_BADGE_ALPHA, right, top, BADGE_H);
    }
}

fn text(kit: &CanvasKit<'_>, tile: Rect, entry: &Entry) {
    let left = title_left(tile);
    let title_style = sketch::text_style(sketch::FONT_DISPLAY, TITLE_SIZE, title_ink(entry));
    let title = sketch::ellipsize(kit, &title_style, &entry.title, text_room(tile));
    sketch::draw_text(
        kit,
        &title_style,
        &title,
        left,
        title_base(tile),
        title_ink(entry),
    );
    let ink = right_ink(entry);
    let size = right_size(entry);
    let status = right_text(entry);
    let status_style = sketch::text_style(sketch::FONT_DISPLAY, size, ink);
    sketch::draw_text(kit, &status_style, &status, left, acc_base(tile), ink);
}

pub fn draw(kit: &CanvasKit<'_>, root: &Path, tile: Rect, entry: &Entry) {
    if tile.width() <= 0.0 || tile.height() <= 0.0 {
        return;
    }
    sketch::fill_round(kit, tile, RADIUS, FALLBACK_INK);
    sketch::clip_round(kit, tile, RADIUS, || {
        cover(kit, root, tile, &entry.song_id);
        if !entry.cleared() {
            sketch::ph_fill(kit, cover_rect(tile), MASK_INK);
        }
        badge(kit, root, tile, entry);
    });
    sketch::clip_round(kit, tile, RADIUS, || {
        sketch::ph_fill(kit, divider_rect(tile), DIVIDER_INK);
        sketch::ph_fill(kit, info_rect(tile), info_ink(entry));
    });
    text(kit, tile, entry);
    sketch::stroke_round(kit, frame_rect(tile), RADIUS, FRAME_W, frame_colour(entry));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::ahv::layout;
    use crate::cards::score;

    fn tile() -> Rect {
        Rect::from_xywh(42.0, 300.0, layout::TILE_W, layout::TILE_H)
    }

    fn entry(difficulty: &str, score: i32, acc: f64, fc: bool) -> Entry {
        Entry {
            song_id: String::from("song"),
            title: String::from("Spalacotherium"),
            difficulty: difficulty.to_string(),
            constant: 16.0,
            score,
            acc,
            fc,
        }
    }

    fn estimate(text: &str, size: f32) -> f32 {
        text.chars().count() as f32 * size * 0.56
    }

    fn blend_over_white(ink: Color) -> f64 {
        let alpha = f64::from(ink.a) / 255.0;
        let channel = |value: u8| alpha * f64::from(value) + (1.0 - alpha) * 255.0;
        (299.0 * channel(ink.r) + 587.0 * channel(ink.g) + 114.0 * channel(ink.b)) / 1000.0
    }

    #[test]
    fn cover_crop_keeps_one_scale_on_both_axes() {
        let area = cover_rect(tile());
        assert_eq!(area.width(), 140.0);
        assert_eq!(area.height(), 90.0);
        for (width, height) in [(2048.0_f32, 1080.0_f32), (1080.0, 1920.0), (512.0, 512.0)] {
            let source = score::cover_crop(width, height, area);
            let (scale_x, scale_y) = (area.width() / source.width(), area.height() / source.height());
            assert!(
                (scale_x - scale_y).abs() < 1e-4,
                "曲绘必须等比居中裁切: {scale_x} 对 {scale_y}"
            );
            assert!(source.left() >= -1e-3 && source.top() >= -1e-3);
            assert!(source.right() <= width + 1e-3 && source.bottom() <= height + 1e-3);
            assert!(
                ((area.width() / area.height()) - (140.0 / 90.0)).abs() < 1e-4,
                "曲绘区比例必须 140/90"
            );
        }
    }

    #[test]
    fn stacked_info_bar_is_cover_free_and_dark_on_white() {
        let area = tile();
        let info = info_rect(area);
        assert_eq!(info.height(), INFO_H);
        assert_eq!(info.bottom(), area.bottom());
        assert_eq!(info.top(), cover_rect(area).bottom(), "信息条必须与曲绘上下分离");
        let divider = divider_rect(area);
        assert_eq!(divider.top(), info.top());
        assert_eq!(divider.height(), 1.0);
        let title_top = title_base(area) - TITLE_SIZE * layout::ASC;
        let title_bottom = title_base(area) + TITLE_SIZE * layout::DESC;
        let acc_top = acc_base(area) - ACC_SIZE * layout::ASC;
        let acc_bottom = acc_base(area) + ACC_SIZE * layout::DESC;
        assert!(title_top >= info.top() + 6.0, "曲名墨迹必须落在信息条内");
        assert!(title_bottom + 2.0 <= acc_top, "两行文字必须留出净距");
        assert!(acc_bottom <= info.bottom() - 4.0, "准确率不得溢出信息条");
        let cleared = blend_over_white(INFO_INK);
        let dim = blend_over_white(INFO_DIM);
        assert!(
            cleared < 40.0 && dim < 40.0,
            "即使压在纯白曲绘上，信息条底色平均亮度也必须 < 40: {cleared:.1} / {dim:.1}"
        );
        assert_eq!(title_base(area), area.top() + COVER_H + 19.0);
    }

    #[test]
    fn badge_ink_sits_tight_in_the_cover_corner() {
        let area = tile();
        let (right, top) = badge_anchor(area);
        assert_eq!((right, top), (area.right() - 6.0, area.top() + 6.0));
        for (ink_w, ink_h) in [(109.0_f32, 108.0_f32), (88.0, 97.0), (68.0, 82.0)] {
            let dest = place_visible(ink_w, ink_h, BADGE_H, right, top);
            assert!(
                (dest.right() - (area.right() - BADGE_INSET)).abs() <= 1.0,
                "可见墨迹右缘必须贴住右上角 6px: {} 对 {}",
                dest.right(),
                area.right() - BADGE_INSET
            );
            assert!(
                (dest.top() - (area.top() + BADGE_INSET)).abs() <= 1.0,
                "可见墨迹顶缘必须贴住右上角 6px: {} 对 {}",
                dest.top(),
                area.top() + BADGE_INSET
            );
            assert!((dest.height() - BADGE_H).abs() <= 1.0, "可见墨迹高必须 32px");
            assert!(dest.left() >= area.left() && dest.bottom() <= cover_rect(area).bottom());
        }
        assert_eq!(BADGE_RADIUS, 52.0);
        let led = place_visible_left(88.0, 97.0, 22.0, 100.0, 40.0);
        assert!(
            (led.left(), led.top(), led.height()) == (100.0, 40.0, 22.0)
                && (led.width() - 20.0).abs() <= 1.0,
            "行头徽标必须按左缘 22px 等高落位: {led:?}"
        );
        assert_eq!(SCRIM_CLEAR.a, 0, "暗角必须平滑淡隐到完全透明");
    }

    #[test]
    fn title_owns_a_whole_row_and_rarely_collides() {
        let area = tile();
        assert_eq!(text_room(area), 124.0, "第 1 行曲名可用净宽必须 124px");
        let long = "祈 -我ら神祖と共に歩む者なり-";
        let fitted = sketch::truncate_width(long, text_room(area), |value| {
            estimate(value, TITLE_SIZE)
        });
        assert!(
            fitted.ends_with('…') && estimate(&fitted, TITLE_SIZE) <= text_room(area) + 1.0,
            "超长曲名必须优雅截断: {fitted}"
        );
        for item in [
            entry("IN", 1_000_000, 100.0, true),
            entry("IN", 640_000, 64.2, false),
            entry("IN", 0, 0.0, false),
        ] {
            let text = right_text(&item);
            assert!(
                estimate(&text, right_size(&item)) <= text_room(area),
                "第 2 行文本必须落在 124px 内: {text}"
            );
        }
    }

    #[test]
    fn frame_colours_separate_all_four_difficulties_on_a_dark_backdrop() {
        let ez = frame_ink("EZ");
        let hd = frame_ink("HD");
        let inn = frame_ink("IN");
        let at = frame_ink("AT");
        assert_eq!(ez, memo::difficulty_chip("EZ"));
        assert_eq!(hd, memo::difficulty_chip("HD"));
        assert_eq!(inn, memo::difficulty_chip("IN"));
        assert_eq!(at, AT_FRAME);
        assert_ne!(at, inn, "AT 边框必须与 IN 蓝明显区分");
        let luma = |ink: Color| {
            (299 * i32::from(ink.r) + 587 * i32::from(ink.g) + 114 * i32::from(ink.b)) / 1000
        };
        assert!(
            luma(at) >= 190,
            "AT 边框在深色 backdrop 上必须具备高辨识度: {}",
            luma(at)
        );
        let cleared = entry("AT", 1_000_000, 100.0, true);
        let pending = entry("AT", 0, 0.0, false);
        assert_eq!(frame_colour(&cleared).a, 255);
        assert_eq!(frame_colour(&pending).a, DIM_FRAME_ALPHA);
        let share = usize::from(DIM_FRAME_ALPHA) * 100 / 255;
        assert!((30..=40).contains(&share), "未完成边框透明度必须约 34%: {share}");
    }
}
