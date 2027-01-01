use std::path::Path;

use aurorix_render::skia_safe::Rect;
use aurorix_render::{CanvasKit, Color};

use crate::cards::baked::{self, Fit, Source};
use crate::cards::{memo, sketch};

use super::model::{self, Card, PathTag, SuggestKind, Tone};

pub const RADIUS: f32 = 3.5;

pub const EDGE: f32 = 1.0;

pub const ACCENT_W: f32 = 3.5;

pub const THUMB: f32 = 74.0;

pub const THUMB_PAD: f32 = 11.0;

pub const THUMB_RADIUS: f32 = 2.5;

pub const TEXT_GAP: f32 = 12.0;

pub const TEXT_PAD: f32 = 12.0;

pub const TITLE_SAFE: f32 = 14.0;

pub const TITLE_SIZE: f32 = 17.0;

pub const DIFF_SIZE: f32 = 14.0;

pub const ACTION_SIZE: f32 = 14.5;

pub const SIDE_SIZE: f32 = 14.0;

pub const GAIN_SIZE: f32 = 18.0;

pub const PATH_SIZE: f32 = 14.0;

pub const ROW1: f32 = 30.0;

pub const ROW2: f32 = 56.0;

pub const ROW3: f32 = 82.0;

pub const ASC: f32 = 0.78;

pub const DESC: f32 = 0.22;

pub const PLATE: Color = Color::new(0x08, 0x0C, 0x14, 0x75);

pub const EDGE_INK: Color = Color::new(0xFF, 0xFF, 0xFF, 0x17);

pub const TITLE_INK: Color = Color::WHITE;

pub const MUTE_INK: Color = Color::new(0xC4, 0xD2, 0xE6, 0xFF);

pub const ARROW_INK: Color = Color::new(0xBE, 0xCE, 0xE4, 0xA6);

pub const ICE_INK: Color = Color::new(0x8A, 0xE6, 0xFF, 0xFF);

pub const GOLD_INK: Color = Color::new(0xFF, 0xD8, 0x5E, 0xFF);

pub const SIDE_INK: Color = Color::new(0xCE, 0xDC, 0xEE, 0xCC);

pub const GAIN_ICE: Color = Color::new(0xEC, 0xFB, 0xFF, 0xFF);

pub const PATH_INK: Color = Color::new(0xC4, 0xD2, 0xE6, 0xB8);

pub const FALLBACK_INK: Color = Color::new(0x12, 0x18, 0x24, 0xFF);

pub fn tone_ink(tone: Tone) -> Color {
    match tone {
        Tone::Mute => MUTE_INK,
        Tone::Arrow => ARROW_INK,
        Tone::Ice => ICE_INK,
        Tone::Gold => GOLD_INK,
    }
}

pub fn gain_ink(path: PathTag) -> Color {
    match path {
        PathTag::BoostP3 => GOLD_INK,
        _ => GAIN_ICE,
    }
}

pub fn path_ink(path: PathTag) -> Color {
    match path {
        PathTag::BoostP3 => GOLD_INK,
        PathTag::NewEntry => ICE_INK,
        PathTag::BoardPush => PATH_INK,
    }
}

pub fn thumb_rect(tile: Rect) -> Rect {
    Rect::from_xywh(
        tile.left() + THUMB_PAD,
        (tile.center_y() - THUMB / 2.0).round(),
        THUMB,
        THUMB,
    )
}

pub fn text_left(tile: Rect) -> f32 {
    tile.left() + THUMB_PAD + THUMB + TEXT_GAP
}

pub fn text_right(tile: Rect) -> f32 {
    tile.right() - TEXT_PAD
}

pub fn diff_text(card: &Card) -> String {
    format!("{} {:.1}", card.diff, card.constant)
}

pub fn row_text(kind: &SuggestKind) -> (Vec<(String, Tone)>, Option<String>) {
    (kind.action(), kind.side())
}

fn thumb(kit: &CanvasKit<'_>, root: &Path, area: Rect, song_id: &str) {
    if song_id.is_empty() {
        sketch::fill_round(kit, area, THUMB_RADIUS, FALLBACK_INK);
        return;
    }
    let Some(image) = baked::slice(
        kit.context(),
        root,
        Source::Song(song_id),
        area.width().round() as i32,
        area.height().round() as i32,
        Fit::Cover,
    ) else {
        sketch::fill_round(kit, area, THUMB_RADIUS, FALLBACK_INK);
        return;
    };
    sketch::clip_round(kit, area, THUMB_RADIUS, || {
        baked::blit(kit, &image, area);
    });
}

pub fn draw(kit: &CanvasKit<'_>, root: &Path, tile: Rect, card: &Card) {
    if tile.width() <= 0.0 || tile.height() <= 0.0 {
        return;
    }
    sketch::fill_round(kit, tile, RADIUS, PLATE);
    sketch::stroke_round(kit, tile, RADIUS, EDGE, EDGE_INK);
    sketch::ph_fill(
        kit,
        Rect::from_xywh(tile.left(), tile.top(), ACCENT_W, tile.height()),
        memo::difficulty_chip(&card.diff),
    );
    thumb(kit, root, thumb_rect(tile), &card.song_id);
    let left = text_left(tile);
    let right = text_right(tile);
    let diff_style = sketch::text_style(
        sketch::FONT_DISPLAY,
        DIFF_SIZE,
        memo::difficulty_chip(&card.diff),
    );
    let diff = diff_text(card);
    let diff_w = sketch::text_width(kit, &diff_style, &diff).round();
    let row1 = (tile.top() + ROW1).round();
    sketch::text_right(kit, &diff_style, &diff, right, row1, memo::difficulty_chip(&card.diff));
    let title_style = sketch::text_style(sketch::FONT_DISPLAY, TITLE_SIZE, TITLE_INK);
    let title = sketch::ellipsize(
        kit,
        &title_style,
        &card.title,
        (right - diff_w - TITLE_SAFE - left).max(0.0),
    );
    sketch::draw_text(kit, &title_style, &title, left, row1, TITLE_INK);
    let (parts, side) = row_text(&card.kind);
    let row2 = (tile.top() + ROW2).round();
    let mut cursor = left;
    for (text, tone) in &parts {
        let style = sketch::text_style(sketch::FONT_BODY, ACTION_SIZE, tone_ink(*tone));
        cursor = (cursor + sketch::draw_text(kit, &style, text, cursor, row2, tone_ink(*tone))).round();
    }
    let side_style = sketch::text_style(sketch::FONT_BODY, SIDE_SIZE, SIDE_INK);
    let side = side
        .map(|text| sketch::ellipsize(kit, &side_style, &text, (right - cursor - 8.0).max(0.0)))
        .unwrap_or_default();
    if !side.is_empty() {
        sketch::text_right(kit, &side_style, &side, right, row2, SIDE_INK);
    }
    let row3 = (tile.top() + ROW3).round();
    let path = card.path();
    let gain_style = sketch::text_style(sketch::FONT_DISPLAY, GAIN_SIZE, gain_ink(path));
    let gain = model::gain_text(card.gain);
    let gain_w = sketch::draw_text(kit, &gain_style, &gain, left, row3, gain_ink(path));
    let path_style = sketch::text_style(sketch::FONT_BODY, PATH_SIZE, path_ink(path));
    let tag = sketch::ellipsize(
        kit,
        &path_style,
        path.text(),
        (right - left - gain_w - 8.0).max(0.0),
    );
    if !tag.is_empty() {
        sketch::text_right(kit, &path_style, &tag, right, row3, path_ink(path));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::score;
    use crate::cards::suggest::layout;

    fn tile() -> Rect {
        Rect::from_xywh(42.0, 300.0, layout::TILE_W, layout::TILE_H)
    }

    fn card(kind: SuggestKind) -> Card {
        Card {
            song_id: String::from("song"),
            title: String::from("Spasmodic"),
            diff: String::from("IN"),
            constant: 15.7,
            gain: 0.0212,
            kind,
        }
    }

    fn estimate(text: &str, size: f32) -> f32 {
        text.chars().count() as f32 * size * 0.56
    }

    #[test]
    fn three_rows_never_touch() {
        let tile = tile();
        let rows = [
            ((tile.top() + ROW1), TITLE_SIZE),
            ((tile.top() + ROW2), ACTION_SIZE),
            ((tile.top() + ROW3), GAIN_SIZE),
        ];
        for pair in rows.windows(2) {
            let bottom = pair[0].0 + pair[0].1 * DESC;
            let top = pair[1].0 - pair[1].1 * ASC;
            assert!(
                bottom + 4.0 <= top,
                "三行文字必须留出净距: {bottom} 对 {top}"
            );
        }
        assert!(rows[0].0 - rows[0].1 * ASC >= tile.top());
        assert!(rows[2].0 + rows[2].1 * DESC <= tile.bottom());
    }

    #[test]
    fn thumb_is_square_and_inside_the_tile() {
        let tile = tile();
        let area = thumb_rect(tile);
        assert_eq!(area.width(), THUMB);
        assert_eq!(area.height(), THUMB);
        assert!(area.left() >= tile.left() + ACCENT_W);
        assert!(area.top() >= tile.top() && area.bottom() <= tile.bottom());
        assert!(text_left(tile) >= area.right() + TEXT_GAP - 0.5);
        assert_eq!(tile.height() - THUMB, 22.0, "缩略图上下留白必须对称");
    }

    #[test]
    fn cover_crop_keeps_one_scale_on_both_axes() {
        let area = thumb_rect(tile());
        for (width, height) in [(1920.0_f32, 1080.0_f32), (1080.0, 1920.0), (512.0, 512.0)] {
            let source = score::cover_crop(width, height, area);
            let (scale_x, scale_y) = (area.width() / source.width(), area.height() / source.height());
            assert!(
                (scale_x - scale_y).abs() < 1e-4,
                "缩略图必须等比裁切: {scale_x} 对 {scale_y}"
            );
            assert!(source.left() >= -1e-3 && source.top() >= -1e-3);
            assert!(source.right() <= width + 1e-3 && source.bottom() <= height + 1e-3);
        }
    }

    #[test]
    fn text_columns_never_collide() {
        let tile = tile();
        let room = text_right(tile) - text_left(tile);
        assert!(
            (room - layout::TILE_W + THUMB_PAD + THUMB + TEXT_GAP + TEXT_PAD).abs() < 0.5,
            "文本可用宽必须稳定: {room}"
        );
        let kinds = [
            SuggestKind::phi_push(98.12, true).expect("打满"),
            SuggestKind::acc_push(98.12, 99.62).expect("提准"),
            SuggestKind::entry(99.99, false, Some(100.0)).expect("进榜"),
        ];
        for kind in kinds {
            let (parts, side) = row_text(&kind);
            let left_w: f32 = parts.iter().map(|(text, _)| estimate(text, ACTION_SIZE)).sum();
            let side_w = side
                .as_ref()
                .map(|text| estimate(text, SIDE_SIZE))
                .unwrap_or(0.0);
            assert!(
                left_w + 8.0 + side_w <= room,
                "第 2 行左右必须互不重叠: {left_w} + {side_w} 对 {room}"
            );
        }
        let gain = model::gain_text(0.0212);
        let path = PathTag::BoostP3.text();
        assert!(
            estimate(&gain, GAIN_SIZE) + 8.0 + estimate(path, PATH_SIZE) <= room,
            "第 3 行收益与路径标签必须互不重叠"
        );
        let diff = diff_text(&card(SuggestKind::entry(98.0, false, None).expect("进榜")));
        let budget = room - estimate(&diff, DIFF_SIZE) - TITLE_SAFE;
        assert!(
            budget >= 150.0,
            "第 1 行曲名必须保有足够可用宽: {budget} 对 {room}"
        );
    }
}
