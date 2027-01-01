use std::path::Path;

use aurorix_render::skia_safe::Rect;
use aurorix_render::{CanvasKit, Color};

use crate::cards::sync::phi::card::grade_icon;
use crate::cards::baked::{self, Fit, Source};
use crate::cards::{memo, sketch};

use super::model::Row;

pub const RADIUS: f32 = 3.0;

pub const EDGE: f32 = 1.0;

pub const ACCENT_W: f32 = 3.5;

pub const PAD: f32 = 10.0;

pub const THUMB_GAP: f32 = 10.0;

pub const THUMB_RADIUS: f32 = 2.0;

pub const BADGE_SIZE: f32 = 14.0;

pub const BADGE_GAP: f32 = 5.0;

pub const TITLE_SIZE: f32 = 16.0;

pub const SCORE_SIZE: f32 = 18.0;

pub const SUB_SIZE: f32 = 14.0;

pub const GRADE_SIDE: f32 = 26.0;

pub const TOP_DROP: f32 = 25.0;

pub const SCORE_DROP: f32 = 47.0;

pub const SUB_DROP: f32 = 64.0;

pub const PLATE: Color = Color::new(0x08, 0x0C, 0x14, 0x70);

pub const EDGE_INK: Color = Color::new(0xFF, 0xFF, 0xFF, 0x17);

pub const BADGE_INK: Color = Color::new(0xBE, 0xCE, 0xE4, 0xB8);

pub const TITLE_INK: Color = Color::WHITE;

pub const SCORE_INK: Color = Color::WHITE;

pub const SUB_INK: Color = Color::new(0xCE, 0xDC, 0xEE, 0xD6);

pub const ARROW_INK: Color = Color::new(0xBE, 0xCE, 0xE4, 0xA6);

pub const PUSH_INK: Color = Color::new(0x8A, 0xE6, 0xFF, 0xFF);

pub const SEP: &str = " · ";

pub const ARROW: &str = " > ";

pub const BADGE_PREFIX: &str = "#";

pub fn thumb_side(tile: Rect) -> f32 {
    (tile.height() - 16.0).clamp(40.0, 60.0)
}

pub fn badge(index: usize) -> String {
    format!("{BADGE_PREFIX}{}", index + 1)
}

pub fn sub_text(row: &Row) -> String {
    let constant = match row.has_constant && row.constant > 0.0 {
        true => format!("{:.1}", row.constant),
        false => String::from("--"),
    };
    match push_text(row) {
        Some(_) => format!("{constant}{SEP}{}", sketch::two_decimals(row.acc)),
        None => format!("{constant}{SEP}{}%", sketch::two_decimals(row.acc)),
    }
}

pub fn score_text(row: &Row) -> String {
    format!("{:07}", row.score.max(0))
}

pub fn push_text(row: &Row) -> Option<String> {
    let push = row.push?;
    (push > row.acc && push <= 100.0).then(|| format!("{push:.2}"))
}

pub fn draw(kit: &CanvasKit<'_>, root: &Path, tile: Rect, row: &Row, index: usize) {
    if tile.width() <= 0.0 || tile.height() <= 0.0 {
        return;
    }
    sketch::fill_round(kit, tile, RADIUS, PLATE);
    sketch::stroke_round(kit, tile, RADIUS, EDGE, EDGE_INK);
    sketch::ph_fill(
        kit,
        Rect::from_xywh(tile.left(), tile.top(), ACCENT_W, tile.height()),
        memo::difficulty_chip(&row.difficulty),
    );
    let side = thumb_side(tile);
    let thumb_area = Rect::from_xywh(
        tile.left() + PAD,
        (tile.center_y() - side / 2.0).round(),
        side,
        side,
    );
    thumb(kit, root, thumb_area, row);
    let text_left = (thumb_area.right() + THUMB_GAP).round();
    let grade = Rect::from_xywh(
        (tile.right() - PAD - GRADE_SIDE).round(),
        (tile.center_y() - GRADE_SIDE / 2.0 + 6.0).round(),
        GRADE_SIDE,
        GRADE_SIDE,
    );
    let text_right = (grade.left() - PAD).round();
    let top = (tile.top() + TOP_DROP).round();
    let badge_style = sketch::text_style(sketch::FONT_DISPLAY, BADGE_SIZE, BADGE_INK);
    let value = badge(index);
    let badge_width = sketch::draw_text(kit, &badge_style, &value, text_left, top, BADGE_INK);
    let title_style = sketch::text_style(sketch::FONT_DISPLAY, TITLE_SIZE, TITLE_INK);
    let title_left = (text_left + badge_width.round() + BADGE_GAP).round();
    let title = sketch::ellipsize(
        kit,
        &title_style,
        &row.title,
        (text_right - title_left).max(0.0),
    );
    sketch::draw_text(kit, &title_style, &title, title_left, top, TITLE_INK);
    let score_style = sketch::text_style(sketch::FONT_DISPLAY, SCORE_SIZE, SCORE_INK);
    sketch::draw_text(
        kit,
        &score_style,
        &score_text(row),
        text_left,
        (tile.top() + SCORE_DROP).round(),
        SCORE_INK,
    );
    let sub_style = sketch::text_style(sketch::FONT_BODY, SUB_SIZE, SUB_INK);
    let base = (tile.top() + SUB_DROP).round();
    let room = (text_right - text_left).max(0.0);
    let sub = sketch::ellipsize(kit, &sub_style, &sub_text(row), room);
    let used = sketch::draw_text(kit, &sub_style, &sub, text_left, base, SUB_INK);
    if let Some(push) = push_text(row) {
        let arrow_style = sketch::text_style(sketch::FONT_BODY, SUB_SIZE, ARROW_INK);
        let push_style = sketch::text_style(sketch::FONT_BODY, SUB_SIZE, PUSH_INK);
        let arrow = sketch::text_width(kit, &arrow_style, ARROW).round();
        let width = sketch::text_width(kit, &push_style, &push).round();
        let start = (text_left + used.round()).round();
        if start + arrow + width <= text_right {
            sketch::draw_text(kit, &arrow_style, ARROW, start, base, ARROW_INK);
            sketch::draw_text(kit, &push_style, &push, start + arrow, base, PUSH_INK);
        }
    }
    if !row.grade.is_empty() {
        grade_icon(kit, root, &row.grade, grade);
    }
}

fn thumb(kit: &CanvasKit<'_>, root: &Path, area: Rect, row: &Row) {
    let inner = Rect::from_ltrb(
        area.left() + 1.0,
        area.top() + 1.0,
        area.right() - 1.0,
        area.bottom() - 1.0,
    );
    sketch::clip_round(kit, area, THUMB_RADIUS, || {
        let Some(image) = baked::slice(
            kit.context(),
            root,
            Source::Song(&row.song_id),
            inner.width().round() as i32,
            inner.height().round() as i32,
            Fit::LegacyCover,
        ) else {
            return;
        };
        baked::blit(kit, &image, inner);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(acc: f64, push: Option<f64>) -> Row {
        Row {
            song_id: String::from("Song"),
            title: String::from("Title"),
            difficulty: String::from("IN"),
            constant: 16.9,
            has_constant: true,
            score: 912_000,
            acc,
            grade: String::from("V"),
            rating: 15.2,
            rank: 7,
            push,
        }
    }

    #[test]
    fn sub_line_never_shows_a_fake_target() {
        assert_eq!(sub_text(&row(91.07, None)), "16.9 · 91.07%");
        assert_eq!(sub_text(&row(91.07, Some(95.05))), "16.9 · 91.07");
        assert_eq!(push_text(&row(91.07, None)), None);
        assert_eq!(push_text(&row(100.0, Some(100.0))), None);
        assert_eq!(push_text(&row(95.05, Some(95.05))), None);
        assert_eq!(push_text(&row(91.07, Some(101.0))), None);
        assert_eq!(push_text(&row(91.07, Some(95.05))).as_deref(), Some("95.05"));
        assert_eq!(score_text(&row(91.07, None)), "0912000");
        assert_eq!(badge(11), "#12");
    }

    #[test]
    fn bottom_line_keeps_room_for_the_grade_sprite() {
        let worst = format!(
            "{}{}{}{}{}",
            sub_text(&row(91.07, Some(95.05))),
            ARROW,
            push_text(&row(91.07, Some(95.05))).unwrap(),
            "",
            ""
        );
        assert_eq!(worst.chars().count(), 20);
        let estimate = worst.chars().count() as f32 * (SUB_SIZE * 0.52);
        assert!(
            estimate < 148.0,
            "最坏底行估算宽度 {estimate}px 必须小于 7 列小卡可用的 148px"
        );
    }
}
