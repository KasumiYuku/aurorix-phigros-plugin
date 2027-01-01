use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use aurorix_render::skia_safe::{paint, surfaces, Image, Paint, PathBuilder, PathEffect, Rect};
use aurorix_render::{CanvasKit, Color, GradientStop, LinearGradient};

use crate::cards::overview;
use crate::cards::sketch;
use crate::cards::trend::layout::{self, Page};
use crate::cards::trend::model::{self, Anchor, ChallengeRank, Domain, Series, Ticks};

pub const BADGE_SCALE: i32 = 2;

static SPRITES: OnceLock<Mutex<HashMap<i64, Image>>> = OnceLock::new();
pub const PANEL_INK: Color = Color::new(0x08, 0x0C, 0x14, 0x47);

pub const EDGE_INK: Color = Color::new(0xFF, 0xFF, 0xFF, 0x14);

pub const GRID_INK: Color = Color::new(0xFF, 0xFF, 0xFF, 0x13);

pub const AXIS_INK: Color = Color::new(0xFF, 0xFF, 0xFF, 0x2E);

pub const TICK_INK: Color = Color::new(0xC6, 0xD4, 0xE8, 0xC7);

pub const GLOW_INK: Color = Color::new(0x58, 0xDC, 0xFF, 0x38);

pub const MID_INK: Color = Color::new(0xAA, 0xF2, 0xFF, 0x5C);

pub const CORE_INK: Color = Color::new(0xEC, 0xFB, 0xFF, 0xFF);

pub const AREA_TOP_INK: Color = Color::new(0x78, 0xEA, 0xFF, 0x33);

pub const AREA_END_INK: Color = Color::new(0x78, 0xEA, 0xFF, 0x00);

pub const HALO_INK: Color = Color::new(0x6E, 0xE8, 0xFF, 0x5C);

pub const CORE_WHITE: Color = Color::new(0xFF, 0xFF, 0xFF, 0xFF);

pub const PEAK_INK: Color = Color::new(0xFF, 0xD8, 0x5E, 0xFF);

pub const PEAK_HALO: Color = Color::new(0xFF, 0xD8, 0x5E, 0x59);

pub const GUIDE_INK: Color = Color::new(0xFF, 0xFF, 0xFF, 0x1F);

pub const GUIDE_DASH: [f32; 2] = [3.0, 4.0];

pub const GUIDE_W: f32 = 1.0;

pub const GUIDE_GAP: f32 = 4.0;

pub const GLOW_W: f32 = 7.0;

pub const MID_W: f32 = 4.0;

pub const CORE_W: f32 = 2.4;

pub const END_HALO: f32 = 7.0;

pub const END_CORE: f32 = 3.0;

pub const PEAK_DOT: f32 = 4.0;

pub fn panel(kit: &CanvasKit<'_>, card: Rect) {
    sketch::fill_round(kit, card, layout::PANEL_RADIUS, PANEL_INK);
    sketch::stroke_round(kit, card, layout::PANEL_RADIUS, 1.0, EDGE_INK);
}

pub fn grid(kit: &CanvasKit<'_>, plot: Rect, ticks: &Ticks) {
    let style = sketch::text_style(sketch::FONT_BODY, layout::TICK_SIZE, TICK_INK);
    let scale = model::YScale::of(plot, ticks);
    for index in 0..ticks.count {
        let value = model::ticks_value(ticks, index);
        let y = scale.y_of(value);
        let ink = match index {
            0 => AXIS_INK,
            _ => GRID_INK,
        };
        sketch::ph_fill(kit, Rect::from_ltrb(plot.left(), y, plot.right(), y + 1.0), ink);
        let text = model::tick_text(value, ticks.step);
        sketch::text_right(
            kit,
            &style,
            &text,
            plot.left() - layout::TICK_GAP,
            y + layout::TICK_SIZE * layout::MID,
            TICK_INK,
        );
    }
}

pub fn time_axis(kit: &CanvasKit<'_>, plan: &Page, domain: &Domain) {
    let style = sketch::text_style(sketch::FONT_BODY, layout::TICK_SIZE, TICK_INK);
    let labels = model::x_labels(domain, model::X_TICKS);
    let centers = layout::x_centers(plan.plot, domain, &labels);
    for (index, label) in labels.iter().enumerate() {
        let width = sketch::text_width(kit, &style, &label.text);
        let x = match label.anchor {
            Anchor::Left => plan.plot.left(),
            Anchor::Right => plan.plot.right() - width,
            Anchor::Center => centers[index] - width / 2.0,
        };
        sketch::draw_text(kit, &style, &label.text, x.round(), plan.x_base, TICK_INK);
    }
}

fn mapped(
    plot: Rect,
    scale: &model::YScale,
    domain: &Domain,
    series: &Series,
) -> Vec<(f32, f32)> {
    series
        .points
        .iter()
        .map(|point| (model::plot_x(plot, domain, point.ts), scale.y_of(point.rks)))
        .collect()
}

fn curve_points(
    plot: Rect,
    ticks: &Ticks,
    domain: &Domain,
    series: &Series,
) -> Vec<(f32, f32)> {
    let scale = model::YScale::of(plot, ticks);
    let flat = series.flat() || series.points.len() < 2;
    if flat {
        let y = scale.y_of(series.last.rks);
        return vec![(plot.left().round(), y), (plot.right().round(), y)];
    }
    mapped(plot, &scale, domain, series)
}

fn end_point(plot: Rect, ticks: &Ticks, domain: &Domain, series: &Series) -> (f32, f32) {
    let scale = model::YScale::of(plot, ticks);
    let x = match series.flat() || series.points.len() < 2 {
        true => plot.right(),
        false => model::plot_x(plot, domain, series.last.ts),
    };
    (x, scale.y_of(series.last.rks))
}

fn stroke_path(points: &[(f32, f32)]) -> aurorix_render::skia_safe::Path {
    let mut builder = PathBuilder::new();
    builder.move_to(points[0]);
    for point in points.iter().skip(1) {
        builder.line_to(*point);
    }
    builder.detach()
}

fn paint_line(kit: &CanvasKit<'_>, path: &aurorix_render::skia_safe::Path) {
    for (width, ink) in [(GLOW_W, GLOW_INK), (MID_W, MID_INK), (CORE_W, CORE_INK)] {
        let mut stroke = Paint::default();
        stroke.set_anti_alias(true);
        stroke.set_style(paint::Style::Stroke);
        stroke.set_stroke_width(width);
        stroke.set_stroke_cap(paint::Cap::Round);
        stroke.set_stroke_join(paint::Join::Round);
        stroke.set_color(ink.to_skia());
        kit.canvas().draw_path(path, &stroke);
    }
}

fn paint_area(kit: &CanvasKit<'_>, plot: Rect, points: &[(f32, f32)]) {
    let first = points[0];
    let last = points[points.len() - 1];
    let mut builder = PathBuilder::new();
    builder.move_to(first);
    for point in points.iter().skip(1) {
        builder.line_to(*point);
    }
    builder.line_to((last.0, plot.bottom()));
    builder.line_to((first.0, plot.bottom()));
    builder.close();
    let area = builder.detach();
    let mut fill = Paint::default();
    fill.set_anti_alias(true);
    match LinearGradient::vertical([
        GradientStop::new(0.0, AREA_TOP_INK),
        GradientStop::new(1.0, AREA_END_INK),
    ])
    .shader(plot)
    {
        Ok(shader) => {
            fill.set_shader(shader);
        }
        Err(_) => {
            fill.set_color(AREA_TOP_INK.to_skia());
        }
    }
    kit.canvas().draw_path(&area, &fill);
}

fn dot(kit: &CanvasKit<'_>, x: f32, y: f32, side: f32, ink: Color) {
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_color(ink.to_skia());
    kit.canvas().draw_circle((x, y), (side / 2.0).max(0.5), &paint);
}

pub fn curve(kit: &CanvasKit<'_>, plot: Rect, ticks: &Ticks, domain: &Domain, series: &Series) {
    let points = curve_points(plot, ticks, domain, series);
    paint_area(kit, plot, &points);
    paint_line(kit, &stroke_path(&points));
}

fn badge_sprite(kit: &CanvasKit<'_>, root: &Path, rank: ChallengeRank) -> Option<Image> {
    let cache = SPRITES.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(image) = cache
        .lock()
        .ok()
        .and_then(|held| held.get(&rank.raw()).cloned())
    {
        return Some(image);
    }
    let size = (
        (layout::BADGE_W * BADGE_SCALE as f32).round() as i32,
        (layout::MILESTONE_H * BADGE_SCALE as f32).round() as i32,
    );
    let mut surface = surfaces::raster_n32_premul(size)?;
    {
        let canvas = surface.canvas();
        canvas.clear(aurorix_render::skia_safe::Color::TRANSPARENT);
        canvas.scale((BADGE_SCALE as f32, BADGE_SCALE as f32));
        let child = CanvasKit::with_chain(canvas, kit.context(), kit.chain().clone());
        overview::dan_badge(
            &child,
            root,
            layout::BADGE_W / 2.0,
            layout::MILESTONE_H / 2.0,
            rank.level as i32,
            rank.tier as i32,
        );
    }
    let image = surface.image_snapshot();
    if let Ok(mut held) = cache.lock() {
        held.insert(rank.raw(), image.clone());
    }
    Some(image)
}

fn badge(kit: &CanvasKit<'_>, root: &Path, area: Rect, rank: ChallengeRank) {
    match badge_sprite(kit, root, rank) {
        Some(image) => sketch::image_fill(kit, &image, area),
        None => overview::dan_badge(
            kit,
            root,
            area.center_x(),
            area.center_y(),
            rank.level as i32,
            rank.tier as i32,
        ),
    }
}

pub fn milestone_guides(
    kit: &CanvasKit<'_>,
    plan: &Page,
    domain: &Domain,
    series: &Series,
) {
    let events = model::milestones(&series.challenge, domain);
    for (_, area) in layout::milestone_slots(plan.plot, domain, &events, plan.milestone.top()) {
        guide(kit, plan.plot, area.center_x(), area.bottom() + GUIDE_GAP);
    }
}

fn guide(kit: &CanvasKit<'_>, plot: Rect, x: f32, from: f32) {
    if from >= plot.bottom() {
        return;
    }
    let Some(effect) = PathEffect::dash(&GUIDE_DASH, 0.0) else {
        return;
    };
    let mut builder = PathBuilder::new();
    builder.move_to((x, from));
    builder.line_to((x, plot.bottom()));
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_style(paint::Style::Stroke);
    paint.set_stroke_width(GUIDE_W);
    paint.set_color(GUIDE_INK.to_skia());
    paint.set_path_effect(effect);
    kit.canvas().draw_path(&builder.detach(), &paint);
}

pub fn milestone_badges(
    kit: &CanvasKit<'_>,
    root: &Path,
    plan: &Page,
    domain: &Domain,
    series: &Series,
) {
    let events = model::milestones(&series.challenge, domain);
    for (index, area) in layout::milestone_slots(plan.plot, domain, &events, plan.milestone.top()) {
        badge(kit, root, area, events[index].rank);
    }
}

pub fn marks(kit: &CanvasKit<'_>, plan: &Page, ticks: &Ticks, domain: &Domain, series: &Series) {
    let (end_x, end_y) = end_point(plan.plot, ticks, domain, series);
    dot(kit, end_x, end_y, END_HALO, HALO_INK);
    dot(kit, end_x, end_y, END_CORE, CORE_WHITE);
    if !series.flat() && series.high.ts != series.last.ts {
        let scale = model::YScale::of(plan.plot, ticks);
        let x = model::plot_x(plan.plot, domain, series.high.ts);
        let y = scale.y_of(series.high.rks);
        dot(kit, x, y, PEAK_DOT * 2.4, PEAK_HALO);
        dot(kit, x, y, PEAK_DOT, PEAK_INK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_curve_fill_and_end_dot_share_one_y_scale() {
        let rks = 15.2578;
        let raw: Vec<model::Point> = (0..3)
            .map(|index| model::Point {
                ts: 1_760_832_000 + index * model::DAY,
                rks,
            })
            .collect();
        let series = Series::of(&raw).expect("三条同值记录");
        let domain = model::domain_of(&series, None);
        let plot = Rect::from_xywh(128.0, 339.0, 1104.0, 485.0);
        let ticks = model::nice_ticks(series.low.rks, series.high.rks);
        assert!(
            (ticks.low - 15.20).abs() < 1e-9 && (ticks.high - 15.30).abs() < 1e-9,
            "刻度区间必须为 15.20..15.30: {ticks:?}"
        );
        let scale = model::YScale::of(plot, &ticks);
        let expected = scale.y_of(rks);
        assert!(
            (expected - plot.center_y().round()).abs() > 1.0,
            "非居中刻度下平线不得落在画布垂直中心: {expected} vs {}",
            plot.center_y()
        );
        let points = curve_points(plot, &ticks, &domain, &series);
        assert_eq!(points.len(), 2, "平线只用左右两个端点");
        assert!(
            points.iter().all(|point| (point.1 - expected).abs() <= 0.5),
            "水平线/面积顶边必须落在 y_of(rks): {points:?} vs {expected}"
        );
        assert_eq!(end_point(plot, &ticks, &domain, &series), (plot.right(), expected));
    }
}
