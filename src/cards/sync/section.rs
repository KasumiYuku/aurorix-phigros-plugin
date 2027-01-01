use aurorix_render::skia_safe::Rect;
use aurorix_render::{CanvasKit, Color};

use crate::cards::settlement::{Align, TextAt};
use crate::cards::{panel, sketch};

use super::grid;
use super::model::{Section, SectionKind};
use super::text;
use super::Plan;

pub const ACCENT_PRIMARY: Color = Color::new(0x38, 0xD9, 0xFF, 0xFF);

pub const ACCENT_SECONDARY: Color = Color::new(0xFF, 0xFF, 0xFF, 0xFF);

pub const SECTION_TITLE_INK: Color = Color::WHITE;

pub const COUNT_INK: Color = Color::new(0xE8, 0xF0, 0xFC, 0xDB);


pub const TITLE_SHADOW_INK: Color = Color::new(0x04, 0x05, 0x09, 0x8C);

pub const TITLE_SHADOW_DY: f32 = 1.5;

pub const TITLE_SHADOW_BLUR: f32 = 1.8;

pub fn accent_of(kind: SectionKind) -> Color {
    match kind {
        SectionKind::Delta => ACCENT_PRIMARY,
        SectionKind::History => ACCENT_SECONDARY,
    }
}
fn shadowed(kit: &CanvasKit<'_>, at: TextAt, value: &str, color: Color) {
    let style = sketch::text_style(at.font_key(), at.size, color);
    let width = sketch::text_width(kit, &style, value);
    let left = match at.align {
        Align::Right => at.x - width,
        Align::Center => at.x - width / 2.0,
        Align::Left => at.x,
    };
    let bounds = Rect::from_ltrb(
        left - 2.0,
        at.baseline - at.size,
        left + width + 2.0,
        at.baseline + at.size * 0.4,
    );
    kit.drop_shadow_in(
        bounds,
        TITLE_SHADOW_INK,
        0.0,
        TITLE_SHADOW_DY,
        sketch::blur_sigma(TITLE_SHADOW_BLUR),
        |inner| match at.align {
            Align::Right => sketch::text_right(inner, &style, value, at.x, at.baseline, color),
            Align::Center => sketch::text_center(inner, &style, value, at.x, at.baseline, color),
            Align::Left => sketch::draw_text(inner, &style, value, at.x, at.baseline, color),
        },
    );
}

pub fn empty(kit: &CanvasKit<'_>) {
    panel::band(kit, grid::empty_rect(), panel::GLASS);
    sketch::ph_fill(kit, grid::empty_accent_rect(), ACCENT_PRIMARY);
    shadowed(kit, grid::empty_title_at(), text::EMPTY_TITLE, SECTION_TITLE_INK);
    shadowed(kit, grid::empty_note_at(), text::EMPTY_NOTE, COUNT_INK);
}

pub fn bar(kit: &CanvasKit<'_>, plan: &Plan, index: usize, section: &Section) {
    sketch::ph_fill(
        kit,
        grid::section_accent_rect(plan, index),
        accent_of(section.kind),
    );
    let at = grid::section_title_at(plan, index);
    let title = text::section_title(section);
    let title_style = sketch::text_style(at.font_key(), at.size, SECTION_TITLE_INK);
    let title_w = sketch::text_width(kit, &title_style, &title);
    shadowed(kit, at, &title, SECTION_TITLE_INK);
    let count = text::section_count(section);
    let probe = sketch::text_style(sketch::FONT_BODY, grid::SECTION_COUNT_SZ, COUNT_INK);
    let count_w = sketch::text_width(kit, &probe, &count);
    let count_at = grid::section_count_at(plan, index);
    if let Some(rule) = grid::section_rule_rect(plan, index, at.x + title_w, count_at.x - count_w) {
        panel::fade_rule(kit, rule);
    }
    shadowed(kit, count_at, &count, COUNT_INK);
}
