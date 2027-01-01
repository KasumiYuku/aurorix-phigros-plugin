use aurorix_render::skia_safe::{paint, Paint, PathBuilder, Rect};
use aurorix_render::{CanvasKit, Color, GradientStop, LinearGradient};
use chrono::Datelike;

use super::layout::{self, Page};
use super::model::{self, bounds, peak, recent_delta, CurvePoint, OverviewRequest};
use super::{body, card, panel, sketch, COOL, FADE_INK, GLOW, VEIN, WHITE};

pub const TITLE: &str = "RKS 走势";

pub const TICK_SIZE: f32 = 13.0;

pub const DATE_SIZE: f32 = 13.0;

pub const GUTTER: f32 = 48.0;

pub const PAD_TOP: f32 = 10.0;

pub const PAD_BOTTOM: f32 = 10.0;

pub const PAD_RIGHT: f32 = 8.0;

pub const TICK_GAP: f32 = 8.0;

pub const TICK_BOX_W: f32 = 40.0;

pub const TICK_BOX_H: f32 = 14.0;

pub const DATE_BOX_W: f32 = 76.0;

pub const MIN_GAP: f32 = 4.0;

pub const LINE_W: f32 = 2.2;

pub const DOT_R: f32 = 2.5;

pub const GLOW_R: f32 = 6.0;

pub const EMPTY_SIZE: f32 = 14.0;

pub const EMPTY_TEXT: &str = "暂无足够历史采样，后续同步后自动生成走势";

pub fn highest(req: &OverviewRequest) -> f64 {
    peak(&req.curve).max(req.player.rks)
}

pub const RECENT_DAYS: i64 = 7;

pub fn note(req: &OverviewRequest) -> String {
    let max = highest(req);
    match recent_delta(&req.curve, RECENT_DAYS) {
        Some(delta) => format!(
            "最高 {max:.4}  ·  近 {RECENT_DAYS} 天 {}",
            model::delta_text(delta)
        ),
        None => format!("最高 {max:.4}  ·  近 {RECENT_DAYS} 天 —"),
    }
}

pub fn span_text(points: &[CurvePoint]) -> (String, String) {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return (String::new(), String::new());
    };
    let with_year = chrono::DateTime::from_timestamp(first.at, 0)
        .zip(chrono::DateTime::from_timestamp(last.at, 0))
        .map(|(left, right)| left.year() != right.year())
        .unwrap_or(false);
    (
        model::date_text(first.at, with_year),
        model::date_text(last.at, with_year),
    )
}

pub fn band(card_area: Rect) -> Rect {
    Rect::from_ltrb(
        card_area.left() + layout::CARD_PAD,
        card_area.top() + layout::CARD_PAD + layout::TITLE_H + layout::TREND_GAP,
        card_area.right() - layout::CARD_PAD,
        card_area.bottom() - layout::CARD_PAD - layout::TREND_DATES_H,
    )
}

pub fn dates_band(card_area: Rect) -> Rect {
    Rect::from_ltrb(
        card_area.left() + layout::CARD_PAD,
        card_area.bottom() - layout::CARD_PAD - layout::TREND_DATES_H,
        card_area.right() - layout::CARD_PAD,
        card_area.bottom() - layout::CARD_PAD,
    )
}

pub fn drawing_area(card_area: Rect) -> Rect {
    let band = band(card_area);
    Rect::from_ltrb(
        (band.left() + GUTTER).round(),
        (band.top() + PAD_TOP).round(),
        (band.right() - PAD_RIGHT).round(),
        (band.bottom() - PAD_BOTTOM).round(),
    )
}

pub fn tick_box(card_area: Rect, y: f32) -> Rect {
    let band = band(card_area);
    let right = (band.left() + GUTTER - TICK_GAP).round();
    Rect::from_xywh(right - TICK_BOX_W, y - 11.0, TICK_BOX_W, TICK_BOX_H)
}

pub fn date_box(card_area: Rect, right_edge: bool) -> Rect {
    let band = dates_band(card_area);
    let x = if right_edge {
        band.right() - DATE_BOX_W
    } else {
        band.left()
    };
    Rect::from_xywh(x, (band.center_y() - 7.0).round(), DATE_BOX_W, TICK_BOX_H)
}

pub fn axis_boxes(card_area: Rect) -> [Rect; 3] {
    let area = drawing_area(card_area);
    [
        tick_box(card_area, area.top()),
        date_box(card_area, false),
        date_box(card_area, true),
    ]
}

pub fn y_of(area: Rect, value: f64, lo: f64, hi: f64) -> f32 {
    if hi <= lo {
        return area.bottom().round();
    }
    (area.bottom() - ((value - lo) / (hi - lo)) as f32 * area.height()).round()
}

pub fn sample(points: &[CurvePoint], area: Rect) -> Vec<(f32, f64)> {
    let mut out: Vec<(f32, f64)> = Vec::with_capacity(points.len());
    if points.is_empty() {
        return out;
    }
    let first = points[0].at;
    let span = points[points.len() - 1].at - first;
    let last = points.len() - 1;
    for (index, point) in points.iter().enumerate() {
        let x = if span > 0 {
            area.left() + (point.at - first) as f32 / span as f32 * area.width()
        } else {
            area.left() + index as f32 / last as f32 * area.width()
        };
        let x = x.round();
        match out.last_mut() {
            Some(previous) if x - previous.0 < MIN_GAP => {
                if index == last {
                    previous.0 = x;
                    previous.1 = point.rks;
                }
                continue;
            }
            _ => {}
        }
        out.push((x, point.rks));
    }
    out
}

pub fn draw(kit: &CanvasKit<'_>, req: &OverviewRequest, page: &Page) {
    let area = page.trend_card;
    card(kit, area, 4.0);
    panel::inline_header(kit, page.trend_head, TITLE, &note(req));
    let plot = drawing_area(area);
    let points = sample(&req.curve, plot);
    if points.len() < 2 {
        sketch::text_center(
            kit,
            &body(EMPTY_SIZE, COOL),
            EMPTY_TEXT,
            plot.center_x(),
            (plot.center_y() + EMPTY_SIZE * super::MID).round(),
            COOL,
        );
        return;
    }
    let (lo, hi) = bounds(&req.curve);
    guides(kit, area, plot, lo, hi);
    shade(kit, &points, plot, lo, hi);
    polyline(kit, &points, plot, lo, hi);
    latest(kit, &points, plot, lo, hi);
    dates(kit, req, area);
}

fn guides(kit: &CanvasKit<'_>, card_area: Rect, plot: Rect, lo: f64, hi: f64) {
    let style = body(TICK_SIZE, COOL);
    for value in [hi, (lo + hi) / 2.0, lo] {
        let y = y_of(plot, value, lo, hi);
        let line = Rect::from_xywh(plot.left(), y, plot.width(), 1.0);
        sketch::ph_fill(kit, line, VEIN);
        let box_of = tick_box(card_area, y);
        sketch::text_right(
            kit,
            &style,
            &format!("{value:.2}"),
            box_of.right(),
            (y + TICK_SIZE * super::MID).round(),
            COOL,
        );
    }
}

fn shade(kit: &CanvasKit<'_>, points: &[(f32, f64)], plot: Rect, lo: f64, hi: f64) {
    let mut builder = PathBuilder::new();
    let first = points[0].0;
    let last = points[points.len() - 1].0;
    builder.move_to((first, plot.bottom()));
    for (x, value) in points {
        builder.line_to((*x, y_of(plot, *value, lo, hi)));
    }
    builder.line_to((last, plot.bottom()));
    builder.close();
    let path = builder.detach();
    let fade = Color::new(FADE_INK.r, FADE_INK.g, FADE_INK.b, 0);
    let Ok(shader) = LinearGradient::vertical([
        GradientStop::new(0.0, FADE_INK),
        GradientStop::new(1.0, fade),
    ])
    .shader(plot)
    else {
        return;
    };
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_shader(shader);
    kit.canvas().draw_path(&path, &paint);
}

fn polyline(kit: &CanvasKit<'_>, points: &[(f32, f64)], plot: Rect, lo: f64, hi: f64) {
    let mut builder = PathBuilder::new();
    for (index, (x, value)) in points.iter().enumerate() {
        let y = y_of(plot, *value, lo, hi);
        if index == 0 {
            builder.move_to((*x, y));
        } else {
            builder.line_to((*x, y));
        }
    }
    let path = builder.detach();
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_style(paint::Style::Stroke);
    paint.set_stroke_width(LINE_W);
    paint.set_color(WHITE.to_skia());
    kit.canvas().draw_path(&path, &paint);
}

fn latest(kit: &CanvasKit<'_>, points: &[(f32, f64)], plot: Rect, lo: f64, hi: f64) {
    let (x, value) = points[points.len() - 1];
    let center = (x, y_of(plot, value, lo, hi));
    kit.circle(center, GLOW_R, GLOW);
    kit.circle(center, DOT_R, WHITE);
}

fn dates(kit: &CanvasKit<'_>, req: &OverviewRequest, card_area: Rect) {
    if req.curve.len() < 2 {
        return;
    }
    let band = dates_band(card_area);
    let (first, last) = span_text(&req.curve);
    let style = body(DATE_SIZE, COOL);
    let base = (band.center_y() + DATE_SIZE * super::MID).round();
    sketch::draw_text(kit, &style, &first, band.left(), base, COOL);
    sketch::text_right(kit, &style, &last, band.right(), base, COOL);
}
