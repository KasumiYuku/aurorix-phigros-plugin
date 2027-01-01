use std::path::Path;

use aurorix_render::skia_safe::Rect;
use aurorix_render::{CanvasKit, Color, TextStyle};

use super::{backdrop, panel, player, sketch};

pub use layout::CANVAS_W;

pub mod grades;
pub mod layout;
pub mod model;
pub mod profile;
pub mod progress;
pub mod rank;
pub mod trend;

pub use model::{
    curve_from_points, Archive, CurvePoint, Matrix, MatrixRow, OverviewRequest, RksBoard,
};

pub(crate) const ICE: Color = Color::new(0x52, 0xD1, 0xFF, 0xFF);

pub(crate) const GOLD: Color = Color::new(0xFF, 0xD8, 0x5E, 0xFF);

pub(crate) const WHITE: Color = Color::new(0xFF, 0xFF, 0xFF, 0xFF);

pub(crate) const PALE: Color = Color::new(0xE6, 0xEE, 0xF8, 0xFF);

pub(crate) const HEAD_INK: Color = Color::new(0xE6, 0xEE, 0xFA, 0xDB);

pub(crate) const STEEL: Color = Color::new(0xDC, 0xE6, 0xF5, 0xFF);

pub(crate) const COOL: Color = Color::new(0xBE, 0xCE, 0xE4, 0xC7);

pub(crate) const FADE: Color = Color::new(0xE2, 0xEC, 0xF8, 0xDB);

pub(crate) const SUB: Color = Color::new(0xCD, 0xDC, 0xF0, 0xD1);

pub(crate) const DIM: Color = Color::new(0xFF, 0xFF, 0xFF, 0x7A);

pub(crate) const MUTE: Color = Color::new(0xBE, 0xCE, 0xE4, 0xC2);

pub(crate) const GRAY: Color = Color::new(0x9A, 0xA6, 0xB8, 0xFF);

pub(crate) const ZERO: Color = Color::new(0xFF, 0xFF, 0xFF, 0x33);

pub(crate) const CARD: Color = Color::new(0x00, 0x00, 0x00, 0x38);

pub(crate) const EDGE: Color = Color::new(0xFF, 0xFF, 0xFF, 0x14);

pub(crate) const HAIRLINE: Color = Color::new(0xFF, 0xFF, 0xFF, 0x14);

pub(crate) const TOTAL_FILL: Color = Color::new(0xFF, 0xFF, 0xFF, 0x0F);

pub(crate) const TOTAL_EDGE: Color = Color::new(0xFF, 0xFF, 0xFF, 0x29);

pub(crate) const HILITE: Color = Color::new(0xFF, 0xFF, 0xFF, 0x1A);

pub(crate) const TRACK: Color = Color::new(0xFF, 0xFF, 0xFF, 0x29);

pub(crate) const VEIN: Color = Color::new(0xFF, 0xFF, 0xFF, 0x2E);

pub(crate) const EDGE_STRONG: Color = Color::new(0xFF, 0xFF, 0xFF, 0x38);

pub(crate) const FADE_INK: Color = Color::new(0xFF, 0xFF, 0xFF, 0x29);

pub(crate) const GLOW: Color = Color::new(0xFF, 0xFF, 0xFF, 0x3D);

pub(crate) const SHADOW: Color = Color::new(0x05, 0x08, 0x0D, 0x73);

pub(crate) const DAN_W: f32 = 61.0;

pub(crate) const DAN_H: f32 = 20.0;

pub(crate) const DAN_TEXT: f32 = 14.0;

pub(crate) const LIST_DAN_SCALE: f32 = 0.5;

pub(crate) const LIST_DAN_W: f32 = player::RANK_BADGE_WIDTH * LIST_DAN_SCALE;

pub(crate) const LIST_DAN_H: f32 = player::RANK_BADGE_HEIGHT * LIST_DAN_SCALE;

pub(crate) const MID: f32 = 0.36;

pub(crate) fn display(size: f32, ink: Color) -> TextStyle {
    sketch::text_style(sketch::FONT_DISPLAY, size, ink)
}

pub(crate) fn body(size: f32, ink: Color) -> TextStyle {
    sketch::text_style(sketch::FONT_BODY, size, ink)
}

pub(crate) fn baseline(area: Rect, size: f32) -> f32 {
    (area.center_y() + size * MID).round()
}

pub(crate) fn card(kit: &CanvasKit<'_>, area: Rect, radius: f32) {
    sketch::fill_round(kit, area, radius, CARD);
    sketch::stroke_round(kit, area, radius, 1.0, EDGE);
}

pub(crate) fn avatar(kit: &CanvasKit<'_>, root: &Path, area: Rect, chosen: &str, radius: f32) {
    let Some(texture) = super::avatar_texture(kit, root, chosen) else {
        return;
    };
    let Some(image) = texture.image() else {
        return;
    };
    sketch::clip_round(kit, area, radius, || {
        sketch::image_cover(kit, image, area);
    });
}

pub(crate) fn dan_badge(
    kit: &CanvasKit<'_>,
    root: &Path,
    center_x: f32,
    center_y: f32,
    progress: i32,
    level: i32,
) {
    let area = Rect::from_xywh(
        (center_x - DAN_W / 2.0).round(),
        (center_y - DAN_H / 2.0).round(),
        DAN_W,
        DAN_H,
    );
    let frame = sketch::ph_rect(area.left(), area.top(), area.width(), area.height());
    player::rank_frame(kit, root, frame, level);
    sketch::text_center(
        kit,
        &display(DAN_TEXT, WHITE),
        &progress.to_string(),
        frame.center_x(),
        (frame.center_y() + DAN_TEXT * MID).round(),
        WHITE,
    );
}

pub(crate) fn list_dan_badge(
    kit: &CanvasKit<'_>,
    root: &Path,
    center_x: f32,
    center_y: f32,
    progress: i32,
    level: i32,
) {
    player::rank_badge_scaled(kit, root, center_x, center_y, progress, level, LIST_DAN_SCALE);
}

pub(crate) fn wrap(
    kit: &CanvasKit<'_>,
    style: &TextStyle,
    value: &str,
    width: f32,
    max_lines: usize,
) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for ch in value.chars() {
        if ch == '\n' || ch == '\r' {
            lines.push(current.clone());
            current.clear();
            continue;
        }
        let mut probe = current.clone();
        probe.push(ch);
        if !current.is_empty() && sketch::text_width(kit, style, &probe).round() > width.round() {
            lines.push(current.clone());
            current.clear();
            current.push(ch);
            continue;
        }
        current.push(ch);
    }
    if !current.is_empty() {
        lines.push(current);
    }
    if lines.len() > max_lines {
        lines.truncate(max_lines);
        if let Some(last) = lines.last_mut() {
            *last = sketch::ellipsize(kit, style, last, width);
        }
    }
    lines
}

pub const DATA_UNITS: [&str; 5] = ["KB", "MB", "GB", "TB", "PB"];

pub fn data_text(money: &[i32; 5]) -> String {
    if money.iter().any(|value| *value < 0) {
        return String::from(model::DASH);
    }
    let mut total = 0.0_f64;
    let mut scale = 1.0_f64;
    for value in money {
        total += f64::from(*value) * scale;
        scale *= 1024.0;
    }
    if total < 1024.0 {
        return format!("{total:.0} KB");
    }
    let mut value = total / 1024.0;
    let last = DATA_UNITS.len() - 1;
    for (index, unit) in DATA_UNITS.iter().enumerate().skip(1) {
        if value < 1024.0 || index == last {
            return format!("{value:.2} {unit}");
        }
        value /= 1024.0;
    }
    format!("{value:.2} {}", DATA_UNITS[last])
}
pub fn canvas_size() -> (i32, i32) {
    let page = layout::page(true, layout::RANK_TRIM + 2);
    (CANVAS_W.round() as i32, page.height.round() as i32)
}

pub fn draw(kit: &CanvasKit<'_>, root: &Path, req: &OverviewRequest) {
    let lines = rank::lines(&req.rank);
    let page = layout::page(req.rank.has_data, lines.len());
    let canvas = Rect::from_xywh(0.0, 0.0, CANVAS_W, page.height);
    backdrop::draw_for(kit, root, canvas, &model::backdrop_id(req));
    profile::draw(kit, root, req, &page);
    grades::draw(kit, root, req, &page);
    trend::draw(kit, req, &page);
    rank::draw(kit, root, req, &page, &lines);
    footer(kit, req, &page);
}

fn footer(kit: &CanvasKit<'_>, req: &OverviewRequest, page: &layout::Page) {
    let style = body(15.0, COOL);
    let synced = model::sync_text(req);
    if !synced.is_empty() {
        let text = format!("{}{}", model::SYNC_PREFIX, synced);
        let base = baseline(page.footer_left, 15.0);
        panel::soft_text(
            kit,
            &style,
            &text,
            panel::Text::left(page.footer_left.left(), base, 15.0, COOL),
        );
    }
    let base = baseline(page.footer_right, 15.0);
    panel::soft_text(
        kit,
        &style,
        model::SIGNATURE,
        panel::Text::right(page.footer_right.right(), base, 15.0, COOL),
    );
}
