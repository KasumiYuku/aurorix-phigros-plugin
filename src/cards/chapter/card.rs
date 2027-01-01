use std::path::Path;

use aurorix_render::skia_safe::{Point, Rect};
use aurorix_render::{CanvasKit, Color, GradientStop};

use super::layout::{self, CardParts};
use super::model::ChapterStat;
use super::{put_at, GOLD, ICE, SUB, WHITE, ZERO_ALPHA};
use crate::cards::sync::phi::card::grade_icon;
use crate::cards::baked::{self, Fit, Source};
use crate::cards::{grade_bar, panel, sketch};

pub const NAME_SIZE: f32 = 19.0;

pub const PROGRESS_SIZE: f32 = 18.0;

pub const COUNT_SIZE: f32 = 17.0;

pub const LABEL_SIZE: f32 = 14.0;

pub const NAME_GAP: f32 = 10.0;
pub const EYEBROW_SIZE: f32 = 13.0;

pub const EYEBROW_DROP: f32 = 22.0;


pub const SCRIM_TOP: Color = Color::new(0x06, 0x09, 0x10, 0x00);

pub const SCRIM_MID: Color = Color::new(0x06, 0x09, 0x10, 0xBD);

pub const SCRIM_BOTTOM: Color = Color::new(0x06, 0x09, 0x10, 0xEB);

pub const EDGE: Color = Color::new(0xFF, 0xFF, 0xFF, 0x29);

pub const EDGE_AP: Color = Color::new(0xFF, 0xD8, 0x5E, 0xB8);

pub const EDGE_FC: Color = Color::new(0x52, 0xD1, 0xFF, 0xAD);

pub const EDGE_FULL: Color = Color::new(0xFF, 0xFF, 0xFF, 0x61);

pub const FC_TEXT: Color = Color::new(0x66, 0xDC, 0xFF, 0xFF);

pub const SOFT_WHITE: Color = Color::new(0xEB, 0xF2, 0xFA, 0xFF);

pub const OTHER_TEXT: Color = Color::new(0xE4, 0xEC, 0xF8, 0xFF);

pub const OTHER_LABEL: Color = Color::new(0xC8, 0xD6, 0xE8, 0xD6);

pub const FALLBACK: Color = Color::new(0x10, 0x16, 0x22, 0xFF);

pub const TEXT_SHADOW: Color = Color::new(0x04, 0x06, 0x0B, 0x73);

pub const HONOR_INK: Color = Color::new(0x06, 0x09, 0x10, 0x8F);

pub const HONOR_CLEAR: Color = Color::new(0x06, 0x09, 0x10, 0x00);

pub const HONOR_GLOW: f32 = 58.0;

pub const SPRITES: [&str; 3] = ["PHI", "FC", "V"];

pub const OTHER_LABEL_TEXT: &str = "S~C";

pub const SEP: &str = " / ";

pub fn ink_of(value: i32, ink: Color) -> Color {
    if value > 0 {
        ink
    } else {
        Color::new(ink.r, ink.g, ink.b, ZERO_ALPHA)
    }
}

pub fn progress_ink(item: &ChapterStat) -> Color {
    if item.all_ap() {
        GOLD
    } else if item.all_fc() {
        ICE
    } else if item.full() {
        WHITE
    } else {
        SOFT_WHITE
    }
}

pub fn edge(item: &ChapterStat) -> (Color, f32) {
    if item.all_ap() {
        (EDGE_AP, 1.5)
    } else if item.all_fc() {
        (EDGE_FC, 1.5)
    } else if item.full() {
        (EDGE_FULL, 1.2)
    } else {
        (EDGE, 1.0)
    }
}

pub fn honor_sprite(item: &ChapterStat) -> Option<&'static str> {
    if item.all_ap() {
        Some(SPRITES[0])
    } else if item.all_fc() {
        Some(SPRITES[1])
    } else {
        None
    }
}

fn cover(kit: &CanvasKit<'_>, root: &Path, item: &ChapterStat, card: Rect) {
    let image = baked::slice(
        kit.context(),
        root,
        Source::Chapter(&item.banner),
        card.width().round() as i32,
        card.height().round() as i32,
        Fit::TrimCover,
    );
    sketch::clip_round(kit, card, layout::CARD_RADIUS, || match image {
        Some(image) => baked::blit(kit, &image, card),
        None => sketch::ph_fill(kit, card, FALLBACK),
    });
}

fn scrim(kit: &CanvasKit<'_>, card: Rect) {
    let top = (card.top() + card.height() * layout::SCRIM_FROM).round();
    panel::vertical_fade(
        kit,
        Rect::from_ltrb(card.left(), top, card.right(), card.bottom()),
        vec![
            GradientStop::new(0.0, SCRIM_TOP),
            GradientStop::new(0.55, SCRIM_MID),
            GradientStop::new(1.0, SCRIM_BOTTOM),
        ],
    );
}

fn header(kit: &CanvasKit<'_>, item: &ChapterStat, parts: &CardParts) {
    let base = layout::name_base(parts.card);
    let progress = format!("{}{}{}", item.cleared(), SEP, item.total);
    let progress_style = sketch::text_style(sketch::FONT_DISPLAY, PROGRESS_SIZE, WHITE);
    let progress_w = sketch::text_width(kit, &progress_style, &progress).round();
    text_shadowed(
        kit,
        super::Label::new(
            &progress,
            parts.card.right() - layout::CARD_PAD,
            base,
            PROGRESS_SIZE,
            progress_ink(item),
            sketch::FONT_DISPLAY,
        )
        .align(layout::ALIGN_RIGHT),
    );
    let label = item.label.trim();
    if !label.is_empty() {
        let label_style = sketch::text_style(sketch::FONT_BODY, EYEBROW_SIZE, SUB);
        let text = sketch::ellipsize(kit, &label_style, label, parts.name.width());
        sketch::draw_text(
            kit,
            &label_style,
            &text,
            parts.name.left(),
            (base - EYEBROW_DROP).round(),
            SUB,
        );
    }
    let room = (parts.name.width() - progress_w - NAME_GAP).max(20.0);
    let name_style = sketch::text_style(sketch::FONT_DISPLAY, NAME_SIZE, WHITE);
    let name = sketch::ellipsize(kit, &name_style, &item.name, room);
    let shadow_style = sketch::text_style(sketch::FONT_DISPLAY, NAME_SIZE, TEXT_SHADOW);
    sketch::draw_text(
        kit,
        &shadow_style,
        &name,
        parts.name.left(),
        base + 1.0,
        TEXT_SHADOW,
    );
    sketch::draw_text(kit, &name_style, &name, parts.name.left(), base, WHITE);
}

fn honor(kit: &CanvasKit<'_>, root: &Path, item: &ChapterStat, card: Rect) {
    let Some(sprite) = honor_sprite(item) else {
        return;
    };
    let slot = layout::honor_rect(card);
    let center = Point::new(slot.center_x(), slot.center_y());
    panel::radial_scrim(
        kit,
        Rect::from_xywh(
            slot.center_x() - HONOR_GLOW,
            slot.center_y() - HONOR_GLOW,
            HONOR_GLOW * 2.0,
            HONOR_GLOW * 2.0,
        ),
        center,
        HONOR_GLOW,
        HONOR_INK,
        HONOR_CLEAR,
    );
    grade_icon(kit, root, sprite, slot);
}

fn text_shadowed(kit: &CanvasKit<'_>, label: super::Label<'_>) -> f32 {
    let mut under = label;
    under.ink = TEXT_SHADOW;
    under.baseline += 1.0;
    put_at(kit, under);
    put_at(kit, label)
}

fn stats(kit: &CanvasKit<'_>, root: &Path, item: &ChapterStat, parts: &CardParts) {
    let counts = [item.ap, item.fc, item.white_v, item.other];
    let inks = [GOLD, FC_TEXT, WHITE, OTHER_TEXT];
    for (index, cell) in parts.stats.iter().enumerate() {
        let base = (cell.text.center_y() + COUNT_SIZE * 0.36).round();
        if index < SPRITES.len() {
            grade_icon(kit, root, SPRITES[index], cell.sprite);
        } else {
            put_at(
                kit,
                super::Label::new(
                    OTHER_LABEL_TEXT,
                    cell.sprite.left(),
                    (cell.sprite.center_y() + LABEL_SIZE * 0.36).round(),
                    LABEL_SIZE,
                    OTHER_LABEL,
                    sketch::FONT_BODY,
                ),
            );
        }
        put_at(
            kit,
            super::Label::new(
                &counts[index].to_string(),
                cell.text.left(),
                base,
                COUNT_SIZE,
                ink_of(counts[index], inks[index]),
                sketch::FONT_DISPLAY,
            ),
        );
    }
}

pub fn draw(kit: &CanvasKit<'_>, root: &Path, item: &ChapterStat, card: Rect) {
    if card.width() <= 0.0 || card.height() <= 0.0 {
        return;
    }
    let parts = layout::card_parts(card);
    cover(kit, root, item, card);
    scrim(kit, card);
    grade_bar::draw_grade_bar(kit, parts.bar, &item.tiers());
    header(kit, item, &parts);
    stats(kit, root, item, &parts);
    honor(kit, root, item, card);
    let (ink, width) = edge(item);
    sketch::stroke_round(kit, card, layout::CARD_RADIUS, width, ink);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stat(ap: i32, fc: i32, white_v: i32, other: i32, total: i32) -> ChapterStat {
        ChapterStat {
            total,
            played: total,
            ap,
            fc,
            white_v,
            other,
            ..ChapterStat::default()
        }
    }

    #[test]
    fn edge_progress_and_honor_follow_the_state() {
        let ap = stat(24, 0, 0, 0, 24);
        let fc = stat(2, 22, 0, 0, 24);
        let full = stat(1, 3, 12, 8, 24);
        let open = stat(0, 1, 2, 3, 24);
        assert_eq!(edge(&ap).0, EDGE_AP);
        assert_eq!(edge(&fc).0, EDGE_FC);
        assert_eq!(edge(&full).0, EDGE_FULL);
        assert_eq!(edge(&open).0, EDGE);
        assert_eq!(progress_ink(&ap), GOLD);
        assert_eq!(progress_ink(&fc), ICE);
        assert_eq!(progress_ink(&full), WHITE);
        assert_eq!(progress_ink(&open), SOFT_WHITE);
        assert_eq!(honor_sprite(&ap), Some("PHI"));
        assert_eq!(honor_sprite(&fc), Some("FC"));
        assert_eq!(honor_sprite(&full), None);
        assert_eq!(ink_of(0, GOLD).a, ZERO_ALPHA);
        assert_eq!(ink_of(3, GOLD), GOLD);
    }
}
