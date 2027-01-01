use std::path::Path;

use aurorix_render::skia_safe::{paint::Style, Paint, Rect};
use aurorix_render::{CanvasKit, Color, GradientStop, LinearGradient};

use super::model::{Card, CardBadge};
use super::phi::card::{acc_line, entry as phi_entry, PhiRow};
use super::text::badge_text;

pub fn solid_paint(color: Color) -> Paint {
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_color(color.to_skia());
    paint
}

pub fn stroke_paint(color: Color, width: f32) -> Paint {
    let mut paint = solid_paint(color);
    paint.set_style(Style::Stroke);
    paint.set_stroke_width(width.max(0.0));
    paint
}

pub fn fill_gradient(kit: &CanvasKit<'_>, area: Rect, stops: Vec<GradientStop>) {
    let gradient = LinearGradient::vertical(stops);
    let Ok(shader) = gradient.shader(area) else {
        return;
    };
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_shader(shader);
    kit.canvas().draw_rect(area, &paint);
}

pub fn row(entry: &Card) -> PhiRow<'_> {
    let item = &entry.item;
    PhiRow {
        song_id: item.song_id.as_str(),
        title: item.title.as_str(),
        difficulty: item.difficulty.as_str(),
        constant: item.constant,
        has_constant: item.known,
        score: i64::from(item.new_score),
        rating: item.rks,
        grade: item.grade.as_str(),
        acc: item.new_acc,
        badge: badge_text(&entry.badge),
    }
}

fn gain_of(entry: &Card) -> Option<f64> {
    match &entry.badge {
        CardBadge::Up(_) if entry.item.old_score > 0 => {
            Some(entry.item.new_acc - entry.item.old_acc)
        }
        _ => None,
    }
}

pub fn card(kit: &CanvasKit<'_>, root: &Path, entry: &Card, card: Rect) {
    let row = row(entry);
    entry_painter(kit, root, &row, entry, card);
}

fn entry_painter(kit: &CanvasKit<'_>, root: &Path, row: &PhiRow, entry: &Card, card: Rect) -> f32 {
    phi_entry(kit, root, row, card);
    acc_line(kit, row, card, gain_of(entry))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::sync::model::SyncItem;
    use crate::cards::sync::phi::card::glow_of;
    use crate::cards::sync::phi::{GLOW_FC_INK, GLOW_PHI_INK, GLOW_PLAIN_ALPHA};
    use crate::cards::memo;

    fn phi_row(grade: &'static str) -> PhiRow<'static> {
        PhiRow {
            grade,
            ..PhiRow::default()
        }
    }

    #[test]
    fn grade_picks_the_theme_glow() {
        assert_eq!(glow_of(&phi_row("PHI")).ink, GLOW_PHI_INK);
        assert_eq!(glow_of(&phi_row("FC")).ink, GLOW_FC_INK);
        let hue = memo::difficulty_chip("AT");
        let plain = glow_of(&PhiRow {
            grade: "V",
            difficulty: "AT",
            ..PhiRow::default()
        })
        .ink;
        assert_eq!(
            (plain.r, plain.g, plain.b, plain.a),
            (hue.r, hue.g, hue.b, GLOW_PLAIN_ALPHA)
        );
    }

    #[test]
    fn adapter_carries_the_badge_and_the_score() {
        let entry = Card {
            item: SyncItem {
                new_score: 1_000_000,
                new_acc: 99.71,
                old_acc: 99.53,
                old_score: 999_000,
                ..SyncItem::default()
            },
            badge: CardBadge::Up(super::super::model::ScoreDelta {
                score: 1_683,
                acc_milli: 18,
                rks: 0.01,
            }),
        };
        let drawn = row(&entry);
        assert_eq!(drawn.badge, "UP +1683");
        assert_eq!(format!("{:07}", drawn.score), "1000000");
        assert!((gain_of(&entry).unwrap_or_default() - 0.18).abs() < 0.001);
    }
}
