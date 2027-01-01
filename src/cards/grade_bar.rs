use aurorix_render::skia_safe::Rect;
use aurorix_render::{CanvasKit, Color};

use super::sketch;

pub const TIERS: usize = 4;

pub const RADIUS: f32 = 2.0;

pub const TRACK_INK: Color = Color::new(0xFF, 0xFF, 0xFF, 0x24);

pub const AP_INK: Color = Color::new(0xFF, 0xD8, 0x5E, 0xFF);

pub const FC_INK: Color = Color::new(0x52, 0xD1, 0xFF, 0xFF);

pub const V_INK: Color = Color::new(0xF2, 0xF6, 0xFC, 0xFF);

pub const OTHER_INK: Color = Color::new(0x7C, 0x92, 0xB0, 0xFF);

pub const INKS: [Color; TIERS] = [AP_INK, FC_INK, V_INK, OTHER_INK];

pub const LABELS: [&str; TIERS] = ["AP", "FC", "V", "通关"];

pub const V_SCORE: i32 = 960_000;

pub const LEGEND_SIDE: f32 = 9.0;

pub const LEGEND_RADIUS: f32 = 1.5;

pub const LEGEND_GAP: f32 = 5.0;

pub const LEGEND_GROUP: f32 = 18.0;

pub const LEGEND_SIZE: f32 = 14.0;

pub const LEGEND_INK: Color = Color::new(0xBE, 0xCE, 0xE4, 0xB8);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tiers {
    pub counts: [i32; TIERS],
    pub miss: i32,
}

impl Tiers {
    pub fn of(counts: [i32; TIERS], miss: i32) -> Self {
        Self {
            counts,
            miss: miss.max(0),
        }
    }

    pub fn clear(&self) -> i32 {
        self.counts.iter().sum()
    }

    pub fn total(&self) -> i32 {
        self.clear() + self.miss
    }
}

pub fn tier_of(score: i32, fc: bool) -> usize {
    if score >= crate::model::MAX_SCORE {
        0
    } else if fc {
        1
    } else if score >= V_SCORE {
        2
    } else {
        3
    }
}

pub fn spans(width: f32, tiers: &Tiers) -> [(f32, f32); TIERS] {
    let mut out = [(0.0, 0.0); TIERS];
    let total = tiers.total();
    if width <= 0.0 || total <= 0 {
        return out;
    }
    let scale = width / total as f32;
    let mut cursor = 0.0_f32;
    for (index, count) in tiers.counts.iter().enumerate() {
        let edge = (cursor + scale * (*count).max(0) as f32).round().min(width);
        out[index] = (cursor, (edge - cursor).max(0.0));
        cursor = edge;
    }
    out
}

pub fn draw_grade_bar(kit: &CanvasKit<'_>, area: Rect, tiers: &Tiers) {
    if area.width() <= 0.0 || area.height() <= 0.0 {
        return;
    }
    sketch::fill_round(kit, area, RADIUS, TRACK_INK);
    if tiers.clear() <= 0 {
        return;
    }
    sketch::clip_round(kit, area, RADIUS, || {
        for (index, (offset, width)) in spans(area.width(), tiers).iter().enumerate() {
            if *width <= 0.0 {
                continue;
            }
            let piece = Rect::from_xywh(area.left() + offset, area.top(), *width, area.height());
            sketch::ph_fill(kit, piece, INKS[index]);
        }
    });
}

pub fn legend_items_sized(
    kit: &CanvasKit<'_>,
    right: f32,
    center_y: f32,
    side: f32,
    size: f32,
) -> [(Rect, f32); TIERS] {
    let style = sketch::text_style(sketch::FONT_BODY, size, LEGEND_INK);
    let mut out = [(Rect::from_xywh(0.0, 0.0, 0.0, 0.0), 0.0); TIERS];
    let mut edge = right.round();
    for index in (0..TIERS).rev() {
        let width = sketch::text_width(kit, &style, LABELS[index]).round();
        let text_left = (edge - width).round();
        let box_right = (text_left - LEGEND_GAP).round();
        out[index] = (
            Rect::from_xywh(
                box_right - side,
                (center_y - side / 2.0).round(),
                side,
                side,
            ),
            text_left,
        );
        edge = (box_right - side - LEGEND_GROUP).round();
    }
    out
}

pub fn legend_items(kit: &CanvasKit<'_>, right: f32, center_y: f32) -> [(Rect, f32); TIERS] {
    legend_items_sized(kit, right, center_y, LEGEND_SIDE, LEGEND_SIZE)
}

pub fn draw_grade_legend_sized(
    kit: &CanvasKit<'_>,
    right: f32,
    center_y: f32,
    side: f32,
    size: f32,
    ink: Color,
) -> f32 {
    let style = sketch::text_style(sketch::FONT_BODY, size, ink);
    let base = (center_y + size * 0.36).round();
    let items = legend_items_sized(kit, right, center_y, side, size);
    for (index, (block, text_left)) in items.iter().enumerate() {
        sketch::ph_fill(kit, *block, INKS[index]);
        sketch::draw_text(kit, &style, LABELS[index], *text_left, base, ink);
    }
    items[0].0.left()
}

pub fn draw_grade_legend(kit: &CanvasKit<'_>, right: f32, center_y: f32) -> f32 {
    draw_grade_legend_sized(kit, right, center_y, LEGEND_SIDE, LEGEND_SIZE, LEGEND_INK)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_are_seamless_and_fill_the_track() {
        let tiers = Tiers::of([3, 5, 7, 10], 12);
        let spans = spans(1000.0, &tiers);
        assert_eq!(spans[0], (0.0, 81.0));
        for pair in spans.windows(2) {
            assert_eq!(pair[0].0 + pair[0].1, pair[1].0, "四档必须零间隙拼接");
        }
        let last = spans[TIERS - 1];
        let filled = last.0 + last.1;
        assert!((filled - 1000.0 * tiers.clear() as f32 / tiers.total() as f32).abs() <= 1.0);
    }

    #[test]
    fn tiers_split_ap_fc_white_v_and_clear() {
        assert_eq!(tier_of(1_000_000, true), 0);
        assert_eq!(tier_of(1_000_000, false), 0);
        assert_eq!(tier_of(990_000, true), 1);
        assert_eq!(tier_of(965_000, false), 2);
        assert_eq!(tier_of(960_000, false), 2);
        assert_eq!(tier_of(940_000, false), 3);
    }
}
