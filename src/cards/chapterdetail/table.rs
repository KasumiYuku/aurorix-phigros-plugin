use std::path::Path;

use aurorix_render::skia_safe::Rect;
use aurorix_render::{CanvasKit, Color};

use super::layout::{self, Page};
use super::model::{self, ChapterDetailCell, ChapterDetailRequest, Summary, DASH, UNPLAYED};
use super::{put_at, style, Label, FAINT, MISS, MUTE, RULE_INK, SUB, TOTAL_EDGE, TOTAL_INK, WHITE};
use crate::cards::sync::phi::card::grade_icon;
use crate::cards::baked::{self, Fit, Source};
use crate::cards::{memo, panel, sketch};

pub const GUIDE_TITLE: &str = "曲目成绩";

pub const HEADER_LABEL: &str = "曲名";

pub const HEADER_SIZE: f32 = 14.5;

pub const CHIP_TEXT: f32 = 14.0;

pub const CHIP_RADIUS: f32 = 2.0;

pub const CHIP_INK: Color = Color::new(0x08, 0x0C, 0x12, 0xFF);

pub const TITLE_SIZE: f32 = 18.0;

pub const SUB_SIZE: f32 = 14.0;

pub const SCORE_SIZE: f32 = 21.0;

pub const ACC_SIZE: f32 = 15.0;

pub const CONST_SIZE: f32 = 14.0;

pub const UNPLAYED_SIZE: f32 = 15.0;

pub const DASH_SIZE: f32 = 19.0;

pub const ROW_SCORE_BASE: f32 = 30.0;

pub const ROW_SUB_BASE: f32 = 53.0;

pub const TITLE_BASE: f32 = 30.0;

pub const SUB_BASE: f32 = 53.0;

pub const THUMB_RADIUS: f32 = 3.0;

pub const TOTAL_RADIUS: f32 = 3.0;

pub const TOTAL_PAD: f32 = 10.0;

pub const TOTAL_LABEL_SIZE: f32 = 17.0;

pub const TOTAL_NOTE_SIZE: f32 = 14.0;

pub const TOTAL_VALUE_SIZE: f32 = 18.0;

pub const TOTAL_ACC_SIZE: f32 = 14.5;

pub const TOTAL_VALUE_BASE: f32 = 24.0;

pub const TOTAL_SUB_BASE: f32 = 43.0;

pub const TOTAL_LABEL: &str = "合计";

pub const TOTAL_NOTE: &str = "分难度统计";

pub const ACC_SUFFIX: &str = "均准 ";

pub const EDGE: Color = Color::new(0xFF, 0xFF, 0xFF, 0x29);

pub const FALLBACK: Color = Color::new(0x10, 0x16, 0x22, 0xFF);

pub const UNPLAYED_NOTE: Color = Color::new(0xFF, 0xFF, 0xFF, 0x5C);

pub fn draw(
    kit: &CanvasKit<'_>,
    root: &Path,
    req: &ChapterDetailRequest,
    summary: &Summary,
    page: &Page,
) {
    panel::inline_header(kit, page.table_guide, GUIDE_TITLE, &guide_note(summary));
    head(kit, page);
    rows(kit, root, req, page);
    total(kit, summary, page);
}

pub fn guide_note(summary: &Summary) -> String {
    if summary.unplayed() == 0 {
        return format!(
            "已玩 {}",
            model::count_text(summary.played, summary.total_charts)
        );
    }
    format!(
        "已玩 {}{}未打 {}",
        model::count_text(summary.played, summary.total_charts),
        model::SEP,
        summary.unplayed()
    )
}

fn head(kit: &CanvasKit<'_>, page: &Page) {
    let base = layout::header_label_base(page, HEADER_SIZE);
    put_at(
        kit,
        Label::new(
            HEADER_LABEL,
            layout::X0,
            base,
            HEADER_SIZE,
            MUTE,
            sketch::FONT_BODY,
        )
        .align(layout::ALIGN_LEFT),
    );
    let chip_base = (page.table_head.center_y() + CHIP_TEXT * 0.36).round();
    for index in 0..layout::DIFF_COLS {
        let chip = layout::chip_rect(page, index);
        sketch::fill_round(
            kit,
            chip,
            CHIP_RADIUS,
            memo::difficulty_chip(model::LABELS[index]),
        );
        sketch::text_center(
            kit,
            &style(sketch::FONT_DISPLAY, CHIP_TEXT, CHIP_INK),
            model::LABELS[index],
            chip.center_x(),
            chip_base,
            CHIP_INK,
        );
    }
}

fn thumb(kit: &CanvasKit<'_>, root: &Path, song_id: &str, area: Rect) {
    let image = (!song_id.is_empty())
        .then(|| {
            baked::slice(
                kit.context(),
                root,
                Source::Song(song_id),
                area.width().round() as i32,
                area.height().round() as i32,
                Fit::LegacyCover,
            )
        })
        .flatten();
    sketch::clip_round(kit, area, THUMB_RADIUS, || match image.as_ref() {
        Some(image) => baked::blit(kit, image, area),
        None => sketch::fill_round(kit, area, THUMB_RADIUS, FALLBACK),
    });
    sketch::stroke_round(kit, area, THUMB_RADIUS, 1.0, EDGE);
}

fn rows(kit: &CanvasKit<'_>, root: &Path, req: &ChapterDetailRequest, page: &Page) {
    let room = layout::SONG_W - layout::THUMB_W - layout::THUMB_GAP - 14.0;
    let title_style = style(sketch::FONT_DISPLAY, TITLE_SIZE, WHITE);
    let sub_style = style(sketch::FONT_BODY, SUB_SIZE, MUTE);
    for (row, song) in req.songs.iter().enumerate() {
        let area = layout::rows_area(page, row);
        thumb(kit, root, &song.song_id, layout::thumb_rect(area.top()));
        let title = sketch::ellipsize(kit, &title_style, &song.title, room);
        sketch::draw_text(
            kit,
            &title_style,
            &title,
            layout::song_text_x(),
            (area.top() + TITLE_BASE).round(),
            WHITE,
        );
        if !song.sub.is_empty() {
            let sub = sketch::ellipsize(kit, &sub_style, &song.sub, room);
            sketch::draw_text(
                kit,
                &sub_style,
                &sub,
                layout::song_text_x(),
                (area.top() + SUB_BASE).round(),
                MUTE,
            );
        }
        for index in 0..layout::DIFF_COLS {
            cell(
                kit,
                root,
                song.cells.get(index),
                layout::cell_parts(page, index, row),
            );
        }
        if row + 1 < req.songs.len() {
            sketch::ph_fill(kit, layout::row_rule(page, row), RULE_INK);
        }
    }
}

fn cell(
    kit: &CanvasKit<'_>,
    root: &Path,
    item: Option<&ChapterDetailCell>,
    parts: layout::CellParts,
) {
    let center_x = (parts.text.left() + parts.text.width() / 2.0).round();
    let score_base = (parts.text.top() + ROW_SCORE_BASE).round();
    let sub_base = (parts.text.top() + ROW_SUB_BASE).round();
    let Some(item) = item else {
        put_at(
            kit,
            Label::new(
                DASH,
                center_x,
                score_base,
                DASH_SIZE,
                MISS,
                sketch::FONT_DISPLAY,
            )
            .align(layout::ALIGN_CENTER),
        );
        return;
    };
    if item.constant <= 0.0 {
        put_at(
            kit,
            Label::new(
                DASH,
                center_x,
                score_base,
                DASH_SIZE,
                MISS,
                sketch::FONT_DISPLAY,
            )
            .align(layout::ALIGN_CENTER),
        );
        return;
    }
    if item.score <= 0 {
        put_at(
            kit,
            Label::new(
                UNPLAYED,
                parts.text.left(),
                score_base,
                UNPLAYED_SIZE,
                FAINT,
                sketch::FONT_BODY,
            )
            .align(layout::ALIGN_LEFT),
        );
        put_at(
            kit,
            Label::new(
                &format!(
                    "{}{}{DASH}",
                    model::constant_text(item.constant),
                    model::SEP
                ),
                parts.text.left(),
                sub_base,
                CONST_SIZE,
                UNPLAYED_NOTE,
                sketch::FONT_BODY,
            )
            .align(layout::ALIGN_LEFT),
        );
        return;
    }
    put_at(
        kit,
        Label::new(
            &model::score_text(item.score),
            parts.text.left(),
            score_base,
            SCORE_SIZE,
            WHITE,
            sketch::FONT_DISPLAY,
        )
        .align(layout::ALIGN_LEFT),
    );
    let acc = model::acc_text(item.acc);
    let width = put_at(
        kit,
        Label::new(
            &acc,
            parts.text.left(),
            sub_base,
            ACC_SIZE,
            SUB,
            sketch::FONT_BODY,
        )
        .align(layout::ALIGN_LEFT),
    );
    put_at(
        kit,
        Label::new(
            &format!("{}{}", model::SEP, model::constant_text(item.constant)),
            (parts.text.left() + width).round(),
            sub_base,
            CONST_SIZE,
            MUTE,
            sketch::FONT_BODY,
        )
        .align(layout::ALIGN_LEFT),
    );
    grade_icon(kit, root, grade_label(item), parts.sprite);
}

pub fn grade_label(item: &ChapterDetailCell) -> &str {
    if item.score >= crate::model::MAX_SCORE {
        return "PHI";
    }
    item.grade.as_str()
}

fn total(kit: &CanvasKit<'_>, summary: &Summary, page: &Page) {
    let area = page.total;
    sketch::fill_round(kit, area, TOTAL_RADIUS, TOTAL_INK);
    sketch::ph_fill(
        kit,
        Rect::from_xywh(area.left(), area.top(), area.width(), 1.0),
        TOTAL_EDGE,
    );
    put_at(
        kit,
        Label::new(
            TOTAL_LABEL,
            layout::X0 + TOTAL_PAD,
            (area.top() + TOTAL_VALUE_BASE).round(),
            TOTAL_LABEL_SIZE,
            WHITE,
            sketch::FONT_DISPLAY,
        )
        .align(layout::ALIGN_LEFT),
    );
    put_at(
        kit,
        Label::new(
            TOTAL_NOTE,
            layout::X0 + TOTAL_PAD,
            (area.top() + TOTAL_SUB_BASE).round(),
            TOTAL_NOTE_SIZE,
            MUTE,
            sketch::FONT_BODY,
        )
        .align(layout::ALIGN_LEFT),
    );
    for (index, level) in summary.levels.iter().enumerate().take(layout::DIFF_COLS) {
        let center_x = layout::col_cx(index);
        put_at(
            kit,
            Label::new(
                &model::count_text(level.played, level.total),
                center_x,
                (area.top() + TOTAL_VALUE_BASE).round(),
                TOTAL_VALUE_SIZE,
                WHITE,
                sketch::FONT_DISPLAY,
            )
            .align(layout::ALIGN_CENTER),
        );
        let acc = if level.played > 0 {
            format!("{ACC_SUFFIX}{}", model::acc_text(level.acc))
        } else {
            format!("{ACC_SUFFIX}{DASH}")
        };
        put_at(
            kit,
            Label::new(
                &acc,
                center_x,
                (area.top() + TOTAL_SUB_BASE).round(),
                TOTAL_ACC_SIZE,
                SUB,
                sketch::FONT_BODY,
            )
            .align(layout::ALIGN_CENTER),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grade_label_promotes_one_million_to_phi() {
        let mut cell = ChapterDetailCell {
            constant: 15.7,
            grade: String::from("V"),
            score: 1_000_000,
            acc: 100.0,
        };
        assert_eq!(grade_label(&cell), "PHI");
        cell.score = 999_999;
        assert_eq!(grade_label(&cell), "V");
    }

    #[test]
    fn guide_note_reports_unplayed_only_when_needed() {
        let full = Summary {
            total_charts: 39,
            played: 39,
            ..Summary::default()
        };
        assert_eq!(guide_note(&full), "已玩 39 / 39");
        let partial = Summary {
            total_charts: 39,
            played: 36,
            ..Summary::default()
        };
        assert_eq!(guide_note(&partial), "已玩 36 / 39 · 未打 3");
    }
}
