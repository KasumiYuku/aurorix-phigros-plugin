use std::path::Path;

use aurorix_render::skia_safe::Rect;
use aurorix_render::{CanvasKit, Color};

use super::layout::{Page, MATRIX_COLS, MATRIX_ROWS, TIER_COLS};
use super::model::{
    Matrix, MatrixRow, OverviewRequest, DIFF_LABELS, PHI_SCORE, TIERS, TOTAL_LABEL,
};
use super::progress;
use super::{body, display, panel, sketch, COOL, GOLD, ICE, MID, MUTE, PALE, STEEL, WHITE, ZERO};
use crate::model::{DifficultyStat, Scored, CLEAR_SCORE};

pub const TITLE: &str = "难度与评级";

pub const HEAD_SIZE: f32 = 14.0;

pub const SPRITE: f32 = 26.0;

pub const TIER_NAMES: [&str; TIER_COLS] = ["PHI", "FC", "V", "S", "A", "B", "C", "F"];

pub const TIER_INK: [Color; TIER_COLS] = [GOLD, ICE, WHITE, STEEL, STEEL, STEEL, STEEL, MUTE];

pub const HEAD_DIFF: &str = "难度";

pub const HEAD_CLEAR: &str = "通关进度";

pub const LEGEND_COUNT: usize = 3;

pub const LEGEND_DOT: f32 = 9.0;

pub const LEGEND_RADIUS: f32 = 1.5;

pub const LEGEND_GAP: f32 = 4.0;

pub const LEGEND_GROUP: f32 = 18.0;

pub const LEGEND_SIZE: f32 = panel::META_SIZE;

pub const LEGEND_LABELS: [&str; LEGEND_COUNT] = ["AP", "FC", "通关"];

pub const LEGEND_INK: [Color; LEGEND_COUNT] = [GOLD, ICE, PALE];

pub fn legend_right(area: Rect, note_width: f32) -> f32 {
    (area.right().round() - note_width - LEGEND_GROUP).round()
}

pub fn legend_baseline(area: Rect) -> f32 {
    panel::header_baseline(area, panel::TITLE_SIZE)
}

pub fn legend_center(area: Rect) -> f32 {
    legend_baseline(area) - LEGEND_SIZE * MID
}

pub fn legend_note(matrix: &Matrix) -> String {
    format!(
        "· 已玩 {} · 通关 {}/{}",
        matrix.all.played, matrix.all.clear, matrix.all.total
    )
}

pub fn legend_blocks(
    right: f32,
    center_y: f32,
    widths: [f32; LEGEND_COUNT],
) -> [Rect; LEGEND_COUNT] {
    let mut edge = right.round();
    let mut out = [Rect::from_xywh(0.0, 0.0, 0.0, 0.0); LEGEND_COUNT];
    for index in (0..LEGEND_COUNT).rev() {
        let dot_right = (edge - widths[index].round() - LEGEND_GAP).round();
        out[index] = Rect::from_xywh(
            dot_right - LEGEND_DOT,
            (center_y - LEGEND_DOT / 2.0).round(),
            LEGEND_DOT,
            LEGEND_DOT,
        );
        edge = out[index].left() - LEGEND_GROUP;
    }
    out
}

pub fn draw(kit: &CanvasKit<'_>, root: &Path, req: &OverviewRequest, page: &Page) {
    let note = legend_note(&req.matrix);
    legend(kit, page.matrix_head, &note);
    header(kit, root, page);
    for index in 0..MATRIX_ROWS {
        let area = page.matrix_rows[index];
        let item = if index + 1 == MATRIX_ROWS {
            &req.matrix.all
        } else {
            &req.matrix.rows[index]
        };
        progress::shade(kit, area, index);
        counts(kit, item, &page.matrix_cols, progress::count_base(area));
        progress::row(kit, item, &page.matrix_cols, area, page.matrix_bars[index]);
    }
}

fn legend(kit: &CanvasKit<'_>, area: Rect, note: &str) {
    let style = body(LEGEND_SIZE, COOL);
    let note_width = sketch::text_width(kit, &style, note).round();
    let base = legend_baseline(area);
    let widths = LEGEND_LABELS.map(|label| sketch::text_width(kit, &style, label).round());
    let blocks = legend_blocks(legend_right(area, note_width), legend_center(area), widths);
    let slot = area.right().round() - blocks[0].left();
    panel::inline_header_with_slot(kit, area, TITLE, note, panel::TITLE_SIZE, slot);
    for (index, block) in blocks.iter().enumerate() {
        sketch::fill_round(kit, *block, LEGEND_RADIUS, LEGEND_INK[index]);
        sketch::draw_text(
            kit,
            &style,
            LEGEND_LABELS[index],
            block.right() + LEGEND_GAP,
            base,
            COOL,
        );
    }
}

fn header(kit: &CanvasKit<'_>, root: &Path, page: &Page) {
    let area = page.matrix_header;
    let cols = page.matrix_cols;
    let base = (area.center_y() + HEAD_SIZE * MID).round();
    let style = body(HEAD_SIZE, COOL);
    sketch::draw_text(kit, &style, HEAD_DIFF, cols[0].left(), base, COOL);
    sketch::text_right(
        kit,
        &style,
        HEAD_CLEAR,
        cols[MATRIX_COLS - 1].right(),
        base,
        COOL,
    );
    for (index, name) in TIER_NAMES.iter().enumerate() {
        let col = cols[index + 1];
        let slot = Rect::from_xywh(
            (col.center_x() - SPRITE / 2.0).round(),
            (area.center_y() - SPRITE / 2.0).round(),
            SPRITE,
            SPRITE,
        );
        crate::cards::sync::phi::card::grade_icon(kit, root, name, slot);
    }
}

fn counts(kit: &CanvasKit<'_>, item: &MatrixRow, cols: &[Rect; MATRIX_COLS], base: f32) {
    for tier in 0..TIERS {
        let value = item.counts[tier];
        let ink = if value == 0 { ZERO } else { TIER_INK[tier] };
        sketch::text_center(
            kit,
            &display(progress::COUNT_SIZE, ink),
            &value.to_string(),
            cols[tier + 1].center_x(),
            base,
            ink,
        );
    }
}

pub fn tier(score: i32, fc: bool) -> usize {
    if score >= PHI_SCORE {
        0
    } else if fc {
        1
    } else if score >= 960_000 {
        2
    } else if score >= 920_000 {
        3
    } else if score >= 880_000 {
        4
    } else if score >= 820_000 {
        5
    } else if score >= CLEAR_SCORE {
        6
    } else {
        7
    }
}

impl Matrix {
    pub fn of(scored: &[Scored], stats: &[DifficultyStat]) -> Self {
        let mut rows = [MatrixRow::default(); 4];
        for (index, row) in rows.iter_mut().enumerate() {
            let stat = stats.get(index).copied().unwrap_or_default();
            row.label = DIFF_LABELS[index];
            row.played = stat.played as i32;
            row.total = stat.total as i32;
        }
        for item in scored {
            let index = item.difficulty().index();
            if index >= 4 || item.unrecorded() {
                continue;
            }
            let score = item.score();
            let bucket = tier(score, item.fc());
            let row = &mut rows[index];
            row.counts[bucket] += 1;
            if score >= CLEAR_SCORE {
                row.clear += 1;
                if bucket == 0 {
                    row.ap += 1;
                } else if bucket == 1 {
                    row.fc += 1;
                }
            }
        }
        for row in rows.iter_mut() {
            row.clear = row.clear.min(row.total);
            row.ap = row.ap.min(row.clear);
            row.fc = row.fc.min(row.clear - row.ap);
        }
        let mut all = MatrixRow {
            label: TOTAL_LABEL,
            ..MatrixRow::default()
        };
        for row in rows {
            all.played += row.played;
            all.ap += row.ap;
            all.fc += row.fc;
            all.clear += row.clear;
            all.total += row.total;
            for (slot, value) in all.counts.iter_mut().zip(row.counts.iter()) {
                *slot += *value;
            }
        }
        let f = all.counts[TIERS - 1];
        Self { rows, all, f }
    }

    pub fn sum8(&self) -> i32 {
        self.all.counts.iter().sum()
    }

    pub fn share(&self, count: i32) -> f64 {
        let total = self.sum8();
        if total <= 0 {
            return 0.0;
        }
        f64::from(count) / f64::from(total) * 100.0
    }

    pub fn total_label(&self) -> &'static str {
        self.all.label
    }
}
