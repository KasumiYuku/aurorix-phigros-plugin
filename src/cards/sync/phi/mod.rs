use aurorix_render::skia_safe::{BlurStyle, ClipOp, MaskFilter, Paint, PaintStyle, Rect, RRect, Vector};
use aurorix_render::{CanvasKit, Color, GradientStop, LinearGradient, TextStyle};

use crate::cards::sketch;

pub mod bake;
pub mod card;
pub mod support;
pub mod text;

pub const CARD_W: f32 = 340.8;

pub const BASE_CARD_W: f32 = 308.0;

pub const CARD_H: f32 = 158.0;

pub const CARD_RADIUS: f32 = 11.0;

pub const CARD_BIG_EXTRA: f32 = 10.0;

pub const CARD_SMALL_RATIO: f32 = 0.7;

pub const CARD_EDGE_W: f32 = 2.35;

pub const CONTACT_STEPS: i32 = 5;

pub const CONTACT_STEP_W: f32 = 1.2;

pub const CONTACT_DY: f32 = 2.0;

pub const CARD_BAND_H: f32 = 72.0;

pub const CARD_BAND_PLATEAU: f32 = 24.0;

pub const CARD_BAND_MIX: f32 = 0.28;

pub const CARD_TOP_SCRIM_H: f32 = 0.32;

pub const CARD_PAD: f32 = 14.0;

pub const CARD_RIGHT_PAD: f32 = 12.0;

pub const CARD_RANK_BASELINE: f32 = 30.0;

pub const CARD_RANK_SIZE: f32 = 26.0;

pub const CARD_GRADE_MID: f32 = 25.0;

pub const CARD_GRADE_H: f32 = 42.0;

pub const CARD_GRADE_SLOT: f32 = 42.0;

pub const GRADE_SHADOW_DY: f32 = 1.6;

pub const GRADE_SHADOW_BLUR: f32 = 1.6;

pub const CARD_TITLE_DROP: f32 = 37.5;

pub const CARD_SUB_DROP: f32 = 15.0;

pub const CARD_TITLE_GAP: f32 = 34.0;

pub const CARD_SHADOW_OFFSET: f32 = 1.1;

pub const SIZE_TITLE: f32 = 23.0;

pub const SIZE_SCORE: f32 = 29.0;

pub const SIZE_SUB: f32 = 15.0;

pub const SIZE_SUG: f32 = 12.6;

pub const MIN_TEXT: f32 = 14.0;

pub const SUGGEST_GAP: f32 = 12.0;
pub const CARD_SEP: &str = " > ";

pub const CARD_FOCUS_Y: f32 = 0.0;

pub const SCORE_INK: Color = Color::new(0xFF, 0xFF, 0xFF, 0xFF);

pub const LABEL_INK: Color = Color::new(0xB4, 0xBA, 0xC6, 0xFF);

pub const SUGGEST_INK: Color = Color::new(0x8A, 0xDC, 0xE8, 0xD4);

pub const TITLE_INK: Color = Color::new(0xFF, 0xFF, 0xFF, 0xFF);

pub const NOTE_INK: Color = Color::new(0xC6, 0xCC, 0xD8, 0xFF);

pub const COVER_FALLBACK: Color = Color::new(0x22, 0x26, 0x30, 0xFF);

pub const SHADE_INK: Color = Color::new(0x06, 0x07, 0x0B, 0x0E);

pub const BAND_BOTTOM_INK: Color = Color::new(0x06, 0x07, 0x0B, 0xE6);

pub const TOP_SCRIM_INK: Color = Color::new(0x08, 0x0B, 0x12, 0x75);

pub const TOP_SCRIM_CLEAR: Color = Color::new(0x05, 0x06, 0x0A, 0x00);

pub const CONTACT_INK: Color = Color::new(0x04, 0x05, 0x09, 0x2E);

pub const GLOW_PHI_INK: Color = Color::new(0xFF, 0xD8, 0x4D, 0xDC);

pub const GLOW_PHI_CORE_INK: Color = Color::new(0xFF, 0xF3, 0xA8, 0xEB);

pub const GLOW_PHI_SIGMA: f32 = 8.5;

pub const GLOW_PHI_CORE_SIGMA: f32 = 2.8;

pub const GLOW_FC_INK: Color = Color::new(0x38, 0xB8, 0xFF, 0xC8);

pub const GLOW_FC_CORE_INK: Color = Color::new(0x8C, 0xE4, 0xFF, 0xD4);

pub const GLOW_FC_SIGMA: f32 = 7.6;

pub const GLOW_FC_CORE_SIGMA: f32 = 2.5;

pub const GLOW_PLAIN_ALPHA: u8 = 0x8C;

pub const GLOW_PLAIN_SIGMA: f32 = 6.0;

pub const GLOW_CLEAR_INK: Color = Color::new(0x00, 0x00, 0x00, 0x00);

pub const GLOW_PAD_RATIO: f32 = 2.5;

pub const EDGE_ALPHA: u8 = 0xEC;

pub const CARD_GRADE_MARGIN: f32 = 6.0 + GRADE_SHADOW_DY + GRADE_SHADOW_BLUR;

pub const TEXT_SHADOW_INK: Color = Color::new(0x08, 0x08, 0x0C, 0xC4);

pub const GRADE_SHADOW_INK: Color = Color::new(0x05, 0x06, 0x0A, 0xB3);

#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    Left,
    Right,
    Center,
}

pub fn card_scale_of(width: f32) -> f32 {
    (width / BASE_CARD_W).clamp(0.85, 1.45)
}

pub fn card_scale(cell: Rect) -> f32 {
    card_scale_of(cell.width())
}

pub fn area(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::from_xywh(x, y, width.max(0.0), height.max(0.0))
}

pub fn with_alpha(color: Color, alpha: u8) -> Color {
    Color::new(color.r, color.g, color.b, alpha)
}

pub fn display(size: f32, ink: Color) -> TextStyle {
    sized(sketch::FONT_DISPLAY, size, ink)
}

pub fn body(size: f32, ink: Color) -> TextStyle {
    sized(sketch::FONT_BODY, size, ink)
}

fn sized(family: &str, size: f32, ink: Color) -> TextStyle {
    sketch::text_style(family, size.round().max(MIN_TEXT), ink)
}

pub fn line(kit: &CanvasKit<'_>, style: &TextStyle, value: &str, x: f32, baseline: f32, side: Side, ink: Color) {
    match side {
        Side::Left => {
            text::text(kit, style, value, x, baseline, ink);
        }
        Side::Right => {
            sketch::text_right(kit, style, value, x, baseline, ink);
        }
        Side::Center => {
            sketch::text_center(kit, style, value, x, baseline, ink);
        }
    }
}

pub fn width_of(kit: &CanvasKit<'_>, style: &TextStyle, value: &str) -> f32 {
    sketch::text_width(kit, style, value)
}

pub fn shape(rect: Rect, inset: f32) -> RRect {
    let k = card_scale_of(rect.width() - inset * 2.0);
    let radius = CARD_RADIUS * k;
    let big = (radius + CARD_BIG_EXTRA * k - inset).max(0.0);
    let small = (radius * CARD_SMALL_RATIO - inset).max(0.0);
    let inner = Rect::from_ltrb(
        rect.left() + inset,
        rect.top() + inset,
        rect.right() - inset,
        rect.bottom() - inset,
    );
    RRect::new_rect_radii(
        inner,
        &[
            Vector::new(big, big),
            Vector::new(small, small),
            Vector::new(big, big),
            Vector::new(small, small),
        ],
    )
}

pub fn fill_shape(kit: &CanvasKit<'_>, figure: RRect, color: Color) {
    if color.a == 0 {
        return;
    }
    let mut brush = Paint::default();
    brush.set_anti_alias(true);
    brush.set_color(color.to_skia());
    kit.canvas().draw_rrect(figure, &brush);
}

pub fn stroke_shape(kit: &CanvasKit<'_>, figure: RRect, thick: f32, color: Color) {
    if color.a == 0 || thick <= 0.0 {
        return;
    }
    let mut brush = Paint::default();
    brush.set_anti_alias(true);
    brush.set_style(PaintStyle::Stroke);
    brush.set_stroke_width(thick);
    brush.set_color(color.to_skia());
    kit.canvas().draw_rrect(figure, &brush);
}

pub fn clip_shape<R>(kit: &CanvasKit<'_>, figure: RRect, body: impl FnOnce() -> R) -> R {
    let canvas = kit.canvas();
    canvas.save();
    canvas.clip_rrect(figure, ClipOp::Intersect, true);
    let out = body();
    canvas.restore();
    out
}

pub fn fill(kit: &CanvasKit<'_>, rect: Rect, color: Color) {
    kit.fill_rect(rect, color);
}

pub fn gradient_fill(kit: &CanvasKit<'_>, rect: Rect, stops: Vec<GradientStop>) {
    let Ok(shader) = LinearGradient::vertical(stops).shader(rect) else {
        return;
    };
    let mut brush = Paint::default();
    brush.set_anti_alias(true);
    brush.set_shader(shader);
    kit.canvas().draw_rect(rect, &brush);
}

pub fn contact(kit: &CanvasKit<'_>, rect: Rect) {
    let steps = CONTACT_STEPS.max(1);
    let mut k = steps - 1;
    while k >= 0 {
        let delta = k as f32 * CONTACT_STEP_W;
        let alpha =
            (f32::from(CONTACT_INK.a) * (steps - k) as f32 / steps as f32).round() as u8;
        k -= 1;
        if alpha == 0 {
            continue;
        }
        let moved = area(
            rect.left(),
            rect.top() + CONTACT_DY,
            rect.width(),
            rect.height(),
        );
        fill_shape(kit, shape(moved, -delta), with_alpha(CONTACT_INK, alpha));
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glow {
    pub ink: Color,
    pub sigma: f32,
    pub core: Color,
    pub core_sigma: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlowMetrics {
    pub sigma: f32,
    pub core_sigma: f32,
    pub margin: f32,
}

pub fn contact_margin() -> f32 {
    CONTACT_STEPS as f32 * CONTACT_STEP_W + CONTACT_DY
}

pub fn glow_margin(sigma: f32) -> f32 {
    let extent = (sigma * GLOW_PAD_RATIO).ceil();
    extent.max(contact_margin())
}

pub fn glow_metrics(stroke: Glow, width: f32) -> GlowMetrics {
    let k = card_scale_of(width.max(1.0));
    let sigma = if stroke.ink.a == 0 {
        0.0
    } else {
        stroke.sigma * k
    };
    let core_sigma = if stroke.core.a == 0 {
        0.0
    } else {
        stroke.core_sigma * k
    };
    GlowMetrics {
        sigma,
        core_sigma,
        margin: glow_margin(sigma.max(core_sigma)),
    }
}

pub fn glow_tag(stroke: Glow) -> String {
    format!(
        "phi-deco|{:02X}{:02X}{:02X}{:02X}|{:02}|{:02X}{:02X}{:02X}{:02X}|{:02}",
        stroke.ink.r,
        stroke.ink.g,
        stroke.ink.b,
        stroke.ink.a,
        (stroke.sigma * 10.0).round() as i32,
        stroke.core.r,
        stroke.core.g,
        stroke.core.b,
        stroke.core.a,
        (stroke.core_sigma * 10.0).round() as i32
    )
}

pub fn glow(kit: &CanvasKit<'_>, rect: Rect, stroke: Glow) {
    let metrics = glow_metrics(stroke, rect.width());
    let figure = shape(rect, 0.0);
    let canvas = kit.canvas();
    canvas.save();
    canvas.clip_rrect(figure, ClipOp::Difference, true);
    for (ink, sigma) in [
        (stroke.ink, metrics.sigma),
        (stroke.core, metrics.core_sigma),
    ] {
        if ink.a == 0 || sigma <= 0.0 {
            continue;
        }
        let Some(filter) = MaskFilter::blur(BlurStyle::Normal, sigma, false) else {
            continue;
        };
        let mut brush = Paint::default();
        brush.set_anti_alias(true);
        brush.set_color(ink.to_skia());
        brush.set_mask_filter(filter);
        canvas.draw_rrect(figure, &brush);
    }
    canvas.restore();
}

pub fn band(kit: &CanvasKit<'_>, rect: Rect, figure: RRect, ink: Color) {
    let k = card_scale(rect);
    let bottom = rect.bottom();
    let middle = bottom - CARD_BAND_PLATEAU * k;
    let top = bottom - CARD_BAND_H * k;
    if middle <= top {
        return;
    }
    let steps = 16;
    let mut stops = Vec::with_capacity(steps + 1);
    for j in 0..=steps {
        let t = j as f32 / steps as f32;
        let alpha = (f32::from(ink.a) * (1.0 - (1.0 - t).powf(2.8))).round() as u8;
        stops.push(GradientStop::new(t, with_alpha(ink, alpha)));
    }
    let fade = Rect::from_ltrb(rect.left(), top, rect.right(), middle);
    clip_shape(kit, figure, || {
        gradient_fill(kit, fade, stops);
        fill(
            kit,
            Rect::from_ltrb(rect.left(), middle, rect.right(), bottom),
            ink,
        );
    });
}

pub fn focus_source(image: &aurorix_render::skia_safe::Image, rect: Rect, focus: f32) -> Rect {
    let source = (image.width() as f32, image.height() as f32);
    let (left, top, width, height) = cover_box(source, rect, focus);
    Rect::from_xywh(left, top, width, height)
}

pub fn cover_box(source: (f32, f32), rect: Rect, focus: f32) -> (f32, f32, f32, f32) {
    let (source_width, source_height) = source;
    if source_width <= 0.0 || source_height <= 0.0 {
        return (0.0, 0.0, 0.0, 0.0);
    }
    let target_width = rect.width().abs().max(1.0);
    let target_height = rect.height().abs().max(1.0);
    let scale = (source_width / target_width).min(source_height / target_height);
    let width = (target_width * scale).min(source_width).round().max(1.0);
    let height = (target_height * scale)
        .min(source_height)
        .round()
        .max(1.0);
    let left = (source_width - width) / 2.0;
    let free = (source_height - height).max(0.0);
    let top = (free * focus.clamp(0.0, 1.0)).clamp(0.0, free);
    (left.round(), top.round(), width, height)
}

pub fn image_fill(kit: &CanvasKit<'_>, image: &aurorix_render::skia_safe::Image, rect: Rect) {
    let sampling = aurorix_render::sampling_for((image.width() as f32, image.height() as f32), rect);
    kit.image_rect_with_sampling(image, rect, sampling);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card() -> Rect {
        area(0.0, 0.0, CARD_W, CARD_H)
    }

    #[test]
    fn cover_box_keeps_the_card_aspect_instead_of_stretching() {
        let (left, top, width, height) = cover_box((1024.0, 1024.0), card(), 0.38);
        let target = CARD_W / CARD_H;
        assert!(
            ((width / height) - target).abs() < 0.02,
            "取景框必须和卡片同比例, 实际 {width}×{height}"
        );
        assert!(width <= 1024.0 && height <= 1024.0, "取景框不能超出原图");
        assert!(height < 1024.0, "方图只能裁出一条横带, 不能整张塞进卡片");
        assert_eq!(left, 0.0, "横带左右已经占满, 不该留白");
        let expected = (1024.0 - height) * 0.38;
        assert!((top - expected).abs() <= 1.0, "焦点要落在 38% 的位置");
    }

    #[test]
    fn cover_box_crops_the_other_axis_for_tall_cards() {
        let (left, _, width, height) = cover_box((1000.0, 1000.0), area(0.0, 0.0, 200.0, 400.0), 0.5);
        assert!(((width / height) - 0.5).abs() < 0.02, "竖向卡片同理, 实际 {width}×{height}");
        assert!(width < 1000.0 && height <= 1000.0);
        assert!(
            (left - (1000.0 - width) / 2.0).abs() <= 1.0,
            "裁掉的空白要左右平分"
        );
    }

    #[test]
    fn cover_box_up_scales_small_sources_without_breaking_the_ratio() {
        let (_, _, width, height) = cover_box((100.0, 60.0), card(), 0.5);
        assert_eq!(width, 100.0, "横向已经占满, 只能从纵向裁");
        assert!(
            ((width / height) - CARD_W / CARD_H).abs() < 0.05,
            "小图放大也要保住比例, 实际 {width}×{height}"
        );
    }

    #[test]
    fn cover_box_survives_a_missing_image() {
        assert_eq!(cover_box((0.0, 0.0), card(), 0.5), (0.0, 0.0, 0.0, 0.0));
    }
}

#[cfg(test)]
mod focus_tests {
    use super::*;

    #[test]
    fn card_cover_starts_from_the_top_so_heads_survive() {
        let (_, top, _, _) = cover_box(
            (1024.0, 1024.0),
            area(0.0, 0.0, CARD_W, CARD_H),
            CARD_FOCUS_Y,
        );
        assert_eq!(top, 0.0, "很多曲绘的人头在最上面, 取景必须贴着上沿");
    }
}
