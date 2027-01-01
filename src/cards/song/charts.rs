use aurorix_render::skia_safe::Rect;
use aurorix_render::{CanvasKit, Color};

use super::layout::{split_row, SongLayout};
use super::{
    const_text, count_or_dash, notes_of, panel, sketch, SongLevel, SongRequest, BODY_INK, COL_CHARTER,
    COL_CONST, COL_DIFF, COL_TOTAL, CONTENT_W, LABEL_INK, MATRIX_EMPTY, MATRIX_TITLE, WHITE_INK,
};
use crate::cards::memo;

pub const NOTE_KINDS: [&str; 4] = ["Tap", "Drag", "Hold", "Flick"];

pub const NOTE_INKS: [Color; 4] = [
    Color::new(0x38, 0xD9, 0xFF, 0xFF),
    Color::new(0xFF, 0xD4, 0x52, 0xFF),
    Color::new(0x7E, 0xB8, 0xFF, 0xFF),
    Color::new(0xFF, 0x5E, 0x7E, 0xFF),
];

pub const INNER_PAD: f32 = 16.0;
pub const CHIP_W: f32 = 54.0;
pub const CHIP_H: f32 = 28.0;
pub const CONST_W: f32 = 96.0;
pub const CHARTER_W: f32 = 360.0;
pub const NOTES_W: f32 = 580.0;
pub const COL_GAP: f32 = 16.0;
pub const TOTAL_W: f32 =
    CONTENT_W - 2.0 * INNER_PAD - CHIP_W - CONST_W - CHARTER_W - NOTES_W - COL_GAP * 4.0;
pub const HEAD_SIZE: f32 = 14.0;
pub const DIFF_SIZE: f32 = 15.0;
pub const CONST_SIZE: f32 = 24.0;
pub const CHARTER_SIZE: f32 = 17.0;
pub const NOTE_SIZE: f32 = 17.0;
pub const TOTAL_SIZE: f32 = 24.0;
pub const ROW_BASE: f32 = 34.0;
pub const BAR_H: f32 = 5.0;
pub const BAR_DROP: f32 = 4.0;
pub const ROW_BAND_INK: Color = Color::new(0xFF, 0xFF, 0xFF, 0x09);
pub const ROW_LINE_INK: Color = Color::new(0xFF, 0xFF, 0xFF, 0x14);
pub const DOT_GAP: f32 = 6.0;
pub const EMPTY_SIZE: f32 = 16.0;
pub const CHIP_LIGHT: f32 = 0.62;
pub const CHIP_DARK_INK: Color = Color::new(0x0B, 0x10, 0x18, 0xFF);

fn luminance(ink: Color) -> f32 {
    (0.2126 * f32::from(ink.r) + 0.7152 * f32::from(ink.g) + 0.0722 * f32::from(ink.b)) / 255.0
}

fn columns(area: Rect) -> [Rect; 5] {
    let inner = Rect::from_ltrb(
        area.left().round() + INNER_PAD,
        area.top(),
        area.right().round() - INNER_PAD,
        area.bottom(),
    );
    split_row(inner, [CHIP_W, CONST_W, CHARTER_W, NOTES_W, TOTAL_W], COL_GAP)
}

fn note_columns(notes: Rect) -> [Rect; 4] {
    let quarter = (notes.width() / 4.0).round();
    split_row(notes, [quarter; 4], 0.0)
}

fn note_segments(area: Rect, counts: [i32; 4]) -> [Option<Rect>; 4] {
    let total: i32 = counts.iter().sum();
    let left = area.left().round();
    let right = area.right().round();
    let top = area.top().round();
    let spray = right - left;
    if total <= 0 || spray <= 0.0 {
        return [None; 4];
    }
    let mut out = [None; 4];
    let mut x = left;
    let mut walked = 0;
    for (index, value) in counts.iter().enumerate() {
        if *value <= 0 {
            continue;
        }
        walked += *value;
        let edge = if walked == total {
            right
        } else {
            left + (spray * walked as f32 / total as f32).round()
        };
        if edge > x {
            out[index] = Some(Rect::from_ltrb(x, top, edge, top + BAR_H));
            x = edge;
        }
    }
    out
}

fn draw_note_bar(kit: &CanvasKit<'_>, area: Rect, counts: [i32; 4]) {
    for (index, segment) in note_segments(area, counts).into_iter().enumerate() {
        if let Some(segment) = segment {
            sketch::ph_fill(kit, segment, NOTE_INKS[index]);
        }
    }
}

fn draw_head(kit: &CanvasKit<'_>, head: Rect) {
    let cols = columns(head);
    let style = sketch::text_style(sketch::FONT_BODY, HEAD_SIZE, LABEL_INK);
    let base = (head.center_y() + HEAD_SIZE * 0.36).round();
    let dot_top = (base - HEAD_SIZE * 0.36 - panel::DOT_SIDE / 2.0).round();
    sketch::draw_text(kit, &style, COL_DIFF, cols[0].left(), base, LABEL_INK);
    sketch::text_right(kit, &style, COL_CONST, cols[1].right(), base, LABEL_INK);
    sketch::draw_text(kit, &style, COL_CHARTER, cols[2].left(), base, LABEL_INK);
    let subs = note_columns(cols[3]);
    for (index, kind) in NOTE_KINDS.iter().enumerate() {
        let width = sketch::text_width(kit, &style, kind).round();
        let block = (panel::DOT_SIDE + DOT_GAP + width).round();
        let left = (subs[index].center_x() - block / 2.0).round();
        panel::legend_dot(kit, left, dot_top, NOTE_INKS[index]);
        sketch::draw_text(
            kit,
            &style,
            kind,
            left + panel::DOT_SIDE + DOT_GAP,
            base,
            NOTE_INKS[index],
        );
    }
    sketch::text_right(kit, &style, COL_TOTAL, cols[4].right(), base, LABEL_INK);
}

fn draw_chip(kit: &CanvasKit<'_>, row: Rect, level: &SongLevel) {
    let chip = Rect::from_xywh(
        row.left(),
        (row.center_y() - CHIP_H / 2.0).round(),
        CHIP_W,
        CHIP_H,
    );
    let accent = memo::difficulty_chip(&level.diff);
    sketch::ph_fill(kit, chip, accent);
    let ink = if luminance(accent) > CHIP_LIGHT {
        CHIP_DARK_INK
    } else {
        Color::WHITE
    };
    let style = sketch::text_style(sketch::FONT_DISPLAY, DIFF_SIZE, ink);
    sketch::text_center(
        kit,
        &style,
        &level.diff,
        chip.center_x(),
        (chip.center_y() + DIFF_SIZE * 0.36).round(),
        ink,
    );
}

fn draw_row(kit: &CanvasKit<'_>, row: Rect, index: usize, level: &SongLevel) {
    if !index.is_multiple_of(2) {
        panel::band(kit, row, ROW_BAND_INK);
    }
    if index > 0 {
        sketch::ph_fill(
            kit,
            Rect::from_ltrb(row.left(), row.top(), row.right(), row.top() + 1.0),
            ROW_LINE_INK,
        );
    }
    let cols = columns(row);
    draw_chip(kit, cols[0], level);
    let base = (row.top() + ROW_BASE).round();
    let const_style = sketch::text_style(sketch::FONT_DISPLAY, CONST_SIZE, WHITE_INK);
    sketch::text_right(
        kit,
        &const_style,
        &const_text(level),
        cols[1].right(),
        base,
        WHITE_INK,
    );
    let charter = super::collapse_lines(&level.charter);
    if !charter.trim().is_empty() {
        let style = sketch::text_style(sketch::FONT_BODY, CHARTER_SIZE, BODY_INK);
        let text = sketch::ellipsize(kit, &style, charter.trim(), CHARTER_W);
        sketch::draw_text(kit, &style, &text, cols[2].left(), base, BODY_INK);
    }
    let counts = notes_of(level);
    let subs = note_columns(cols[3]);
    for (index, value) in counts.iter().enumerate() {
        let style = sketch::text_style(sketch::FONT_DISPLAY, NOTE_SIZE, NOTE_INKS[index]);
        let text = count_or_dash(*value);
        let width = sketch::text_width(kit, &style, &text).round();
        sketch::draw_text(
            kit,
            &style,
            &text,
            (subs[index].center_x() - width / 2.0).round(),
            base,
            NOTE_INKS[index],
        );
    }
    draw_note_bar(
        kit,
        Rect::from_xywh(cols[3].left(), base + BAR_DROP, cols[3].width(), BAR_H),
        counts,
    );
    let total_style = sketch::text_style(sketch::FONT_DISPLAY, TOTAL_SIZE, WHITE_INK);
    sketch::text_right(
        kit,
        &total_style,
        &count_or_dash(level.notes.combo()),
        cols[4].right(),
        base,
        WHITE_INK,
    );
}

pub fn draw(kit: &CanvasKit<'_>, req: &SongRequest, plan: &SongLayout) {
    let charts = &plan.charts;
    panel::inline_header(kit, charts.title, MATRIX_TITLE, "");
    draw_head(kit, charts.head);
    if req.levels.is_empty() {
        let row = charts.rows[0];
        let style = sketch::text_style(sketch::FONT_BODY, EMPTY_SIZE, LABEL_INK);
        sketch::draw_text(
            kit,
            &style,
            MATRIX_EMPTY,
            row.left() + COL_GAP,
            (row.center_y() + EMPTY_SIZE * 0.36).round(),
            LABEL_INK,
        );
        return;
    }
    for (index, (row, level)) in charts.rows.iter().zip(&req.levels).enumerate() {
        draw_row(kit, *row, index, level);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_hug_the_inner_span() {
        let span = CHIP_W + CONST_W + CHARTER_W + NOTES_W + TOTAL_W + COL_GAP * 4.0;
        assert!((span - (CONTENT_W - 2.0 * INNER_PAD)).abs() < 0.01);
        let cols = columns(Rect::from_xywh(44.0, 0.0, CONTENT_W, 58.0));
        assert_eq!(cols[0].left(), 60.0);
        assert_eq!(cols[4].right(), 1340.0);
        assert!(cols[1].left() > cols[0].right());
        assert!(cols[0].height() > CHIP_H);
        let subs = note_columns(cols[3]);
        assert_eq!(subs[0].left(), cols[3].left());
        assert_eq!(subs[3].right(), cols[3].right());
        for pair in subs.windows(2) {
            assert_eq!(pair[0].right(), pair[1].left());
        }
    }

    #[test]
    fn note_bar_is_seamless_and_keeps_the_value_span() {
        let area = Rect::from_xywh(100.0, 40.0, NOTES_W, BAR_H);
        let counts = [321, 123, 64, 57];
        let segments: Vec<Rect> = note_segments(area, counts).into_iter().flatten().collect();
        assert_eq!(segments.len(), 4);
        assert_eq!(segments[0].left(), 100.0);
        assert_eq!(segments[3].right(), 100.0 + NOTES_W);
        for pair in segments.windows(2) {
            assert_eq!(pair[0].right(), pair[1].left(), "四段之间不许留缝");
        }
        for segment in &segments {
            assert_eq!(segment.height(), BAR_H);
            assert_eq!(segment.top(), area.top());
        }
        let total: f32 = counts.iter().sum::<i32>() as f32;
        assert_eq!(segments[0].width(), (NOTES_W * counts[0] as f32 / total).round());
        let empty = note_segments(area, [0, 0, 0, 0]);
        assert!(empty.iter().all(Option::is_none));
    }
}
