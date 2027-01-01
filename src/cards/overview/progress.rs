use aurorix_render::skia_safe::Rect;
use aurorix_render::{CanvasKit, Color};

use super::layout::{MATRIX_BAR_RADIUS, MATRIX_COLS, MATRIX_ROWS};
use super::model::{MatrixRow, TOTAL_LABEL};
use super::{body, display, sketch, GOLD, ICE, MID, PALE, WHITE};
use crate::cards::memo;

pub const COUNT_SIZE: f32 = 20.0;

pub const CHIP_W: f32 = 54.0;

pub const CHIP_H: f32 = 26.0;

pub const CHIP_RADIUS: f32 = 3.0;

pub const CHIP_TEXT: f32 = 14.0;

pub const CHIP_INK: Color = Color::new(0x08, 0x0C, 0x12, 0xFF);

pub const LABEL_SIZE: f32 = 16.0;

pub const CLEAR_SIZE: f32 = 19.0;

pub const TOTAL_SIZE: f32 = 15.0;

pub const TOTAL_INK: Color = Color::new(0xBE, 0xCE, 0xE4, 0xAD);

pub const HAIRLINE_H: f32 = 1.0;

pub const SEGMENT_COUNT: usize = 3;

pub const SEGMENT_INK: [Color; SEGMENT_COUNT] = [GOLD, ICE, PALE];

impl MatrixRow {
    pub fn normal(&self) -> i32 {
        (self.clear - self.ap - self.fc).max(0)
    }

    pub fn share(&self, value: i32) -> f32 {
        if self.total <= 0 {
            return 0.0;
        }
        (value as f32 / self.total as f32).clamp(0.0, 1.0)
    }
}

pub fn ink_base(center_y: f32, size: f32) -> f32 {
    (center_y + size * MID).round()
}

pub fn count_base(row: Rect) -> f32 {
    ink_base(row.center_y(), COUNT_SIZE)
}

pub fn clear_base(row: Rect) -> f32 {
    ink_base(row.center_y(), CLEAR_SIZE)
}

pub fn chip_rect(col: Rect, row: Rect) -> Rect {
    Rect::from_xywh(
        col.left(),
        (row.center_y() - CHIP_H / 2.0).round(),
        CHIP_W,
        CHIP_H,
    )
}

pub fn row(
    kit: &CanvasKit<'_>,
    item: &MatrixRow,
    cols: &[Rect; MATRIX_COLS],
    area: Rect,
    bar: Rect,
) {
    label(kit, item, cols[0], area);
    clear(kit, item, cols[MATRIX_COLS - 1], area);
    bars(kit, bar, item);
}

pub fn spans(bar: Rect, item: &MatrixRow) -> [(f32, f32); SEGMENT_COUNT] {
    let ap = (bar.width() * item.share(item.ap)).round();
    let fc = (bar.width() * item.share(item.fc)).round();
    let clear = (bar.width() * item.share(item.clear)).round();
    [
        (0.0, ap),
        (ap, fc),
        (ap + fc, (clear - ap - fc).max(0.0)),
    ]
}

fn label(kit: &CanvasKit<'_>, item: &MatrixRow, col: Rect, area: Rect) {
    if item.label != TOTAL_LABEL {
        let chip = chip_rect(col, area);
        sketch::fill_round(kit, chip, CHIP_RADIUS, memo::difficulty_chip(item.label));
        sketch::text_center(
            kit,
            &display(CHIP_TEXT, CHIP_INK),
            item.label,
            chip.center_x(),
            ink_base(chip.center_y(), CHIP_TEXT),
            CHIP_INK,
        );
        return;
    }
    sketch::draw_text(
        kit,
        &display(LABEL_SIZE, WHITE),
        TOTAL_LABEL,
        col.left(),
        ink_base(area.center_y(), LABEL_SIZE),
        WHITE,
    );
}

fn clear(kit: &CanvasKit<'_>, item: &MatrixRow, col: Rect, area: Rect) {
    let base = clear_base(area);
    let style = body(TOTAL_SIZE, TOTAL_INK);
    let total = format!(" / {}", item.total);
    sketch::text_right(kit, &style, &total, col.right(), base, TOTAL_INK);
    let width = sketch::text_width(kit, &style, &total).round();
    sketch::text_right(
        kit,
        &display(CLEAR_SIZE, WHITE),
        &item.clear.to_string(),
        (col.right() - width).round(),
        base,
        WHITE,
    );
}

pub fn bars(kit: &CanvasKit<'_>, bar: Rect, item: &MatrixRow) {
    sketch::clip_round(kit, bar, MATRIX_BAR_RADIUS, || {
        sketch::ph_fill(kit, bar, super::TRACK);
        for (index, (offset, width)) in spans(bar, item).iter().enumerate() {
            if *width <= 0.0 {
                continue;
            }
            let piece = Rect::from_xywh(bar.left() + offset, bar.top(), *width, bar.height());
            sketch::ph_fill(kit, piece, SEGMENT_INK[index]);
        }
    });
}

pub fn total_of(bar: Rect, item: &MatrixRow) -> f32 {
    bar.width() * item.share(item.clear)
}

pub fn shade(kit: &CanvasKit<'_>, area: Rect, index: usize) {
    if index + 1 == MATRIX_ROWS {
        sketch::fill_round(kit, area, 3.0, super::TOTAL_FILL);
        let edge = Rect::from_xywh(area.left(), area.top(), area.width(), 1.0);
        sketch::ph_fill(kit, edge, super::TOTAL_EDGE);
        return;
    }
    let line = Rect::from_xywh(
        area.left(),
        area.bottom() - HAIRLINE_H,
        area.width(),
        HAIRLINE_H,
    );
    sketch::ph_fill(kit, line, super::HAIRLINE);
}
