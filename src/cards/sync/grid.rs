use aurorix_render::skia_safe::Rect;

use crate::cards::panel;
use crate::cards::settlement::TextAt;
use crate::cards::sketch;

use super::layout::{
    px, rect, text_display, text_left, text_right, CANVAS_W, CONTENT_RIGHT, CONTENT_W,
    MARGIN_BOTTOM, MARGIN_X, SECTION_GAP,
};
use super::Plan;

pub const SECTION_H: f32 = 30.0;
pub const SECTION_CARD_GAP: f32 = 14.0;
pub const SECTION_TITLE_SZ: f32 = 18.0;
pub const SECTION_TITLE_PAD: f32 = 10.0;
pub const SECTION_TITLE_BASE: f32 = 21.0;
pub const SECTION_ACCENT_W: f32 = 3.0;
pub const SECTION_ACCENT_H: f32 = 16.0;
pub const SECTION_RULE_GAP: f32 = 14.0;
pub const SECTION_COUNT_SZ: f32 = 14.0;
pub const SECTION_COUNT_BASE: f32 = 21.0;
pub const EMPTY_H: f32 = 84.0;
pub const EMPTY_PAD: f32 = 22.0;
pub const EMPTY_ACCENT_W: f32 = 3.0;
pub const EMPTY_ACCENT_H: f32 = 16.0;
pub const EMPTY_ACCENT_GAP: f32 = 12.0;
pub const EMPTY_TITLE_SZ: f32 = 20.0;
pub const EMPTY_NOTE_SZ: f32 = 15.0;
pub const EMPTY_TITLE_BASE: f32 = 36.0;
pub const EMPTY_NOTE_GAP: f32 = 24.0;
pub const FOOT_GAP: f32 = 20.0;
pub const SY_COLS: usize = 5;
pub const SY_PER_GROUP: usize = 10;
pub const SY_CARD_RATIO: f32 = 1.75;
pub const SY_CARD_GAP: f32 = 14.0;
pub const SY_ROW_GAP: f32 = 16.0;
pub const SY_CARD_PAD: f32 = 12.0;
pub const SY_TITLE_SZ: f32 = 12.0;
pub const SY_META_SZ: f32 = 11.0;
pub const SY_SCORE_SZ: f32 = 15.0;
pub const SY_BADGE_SZ: f32 = 15.0;
pub const SY_BADGE_PAD: f32 = 10.0;
pub const SY_BADGE_H: f32 = 26.0;
pub const SY_BADGE_BASE: f32 = 18.0;
pub const SY_GRADE_PLATE_W: f32 = 46.0;
pub const SY_GRADE_PLATE_H: f32 = 40.0;
pub const SY_GRADE_PAD: f32 = 9.0;
pub const SY_GRADE_CUT: f32 = 14.0;
pub const SY_STRIP_W: f32 = 3.0;
pub const SY_TITLE_GAP: f32 = 8.0;

pub fn sections_top() -> f32 {
    px(super::layout::judge_rect().bottom() + SECTION_GAP)
}

pub fn section_top(plan: &Plan, index: usize) -> f32 {
    let mut y = sections_top();
    for shown in plan.shown.iter().take(index) {
        y = px(y + SECTION_H + SECTION_CARD_GAP + grid_h(*shown) + SECTION_GAP);
    }
    y
}

pub fn section_bar_rect(plan: &Plan, index: usize) -> Rect {
    rect(MARGIN_X, section_top(plan, index), CONTENT_W, SECTION_H)
}

pub fn section_accent_rect(plan: &Plan, index: usize) -> Rect {
    let bar = section_bar_rect(plan, index);
    rect(
        bar.left(),
        bar.top() + (SECTION_H - SECTION_ACCENT_H) / 2.0,
        SECTION_ACCENT_W,
        SECTION_ACCENT_H,
    )
}

pub fn section_title_at(plan: &Plan, index: usize) -> TextAt {
    let bar = section_bar_rect(plan, index);
    text_display(
        bar.left() + SECTION_ACCENT_W + SECTION_TITLE_PAD,
        bar.top() + SECTION_TITLE_BASE,
        SECTION_TITLE_SZ,
    )
}

pub fn section_rule_rect(plan: &Plan, index: usize, title_right: f32, count_left: f32) -> Option<Rect> {
    let bar = section_bar_rect(plan, index);
    let left = px(title_right + SECTION_RULE_GAP);
    let right = px(count_left - SECTION_RULE_GAP);
    if right - left < 8.0 {
        return None;
    }
    Some(rect(left, bar.center_y(), right - left, 1.0))
}

pub fn section_count_at(plan: &Plan, index: usize) -> TextAt {
    let bar = section_bar_rect(plan, index);
    text_right(
        CONTENT_RIGHT,
        bar.top() + SECTION_COUNT_BASE,
        SECTION_COUNT_SZ,
    )
}

pub fn rows_shown(items: usize) -> usize {
    items.min(SY_PER_GROUP)
}

pub fn card_w() -> f32 {
    px((CONTENT_W - (SY_COLS as f32 - 1.0) * SY_CARD_GAP) / SY_COLS as f32)
}

pub fn card_h() -> f32 {
    px(card_w() / SY_CARD_RATIO)
}

pub fn grid_h(count: usize) -> f32 {
    if count == 0 {
        return 0.0;
    }
    let lines = count.div_ceil(SY_COLS);
    lines as f32 * card_h() + (lines as f32 - 1.0) * SY_ROW_GAP
}

pub fn card_at(plan: &Plan, group: usize, index: usize) -> Rect {
    let (w, h) = (card_w(), card_h());
    let col = index % SY_COLS;
    let row = index / SY_COLS;
    rect(
        MARGIN_X + col as f32 * (w + SY_CARD_GAP),
        section_top(plan, group) + SECTION_H + SECTION_CARD_GAP + row as f32 * (h + SY_ROW_GAP),
        w,
        h,
    )
}

pub fn empty_rect() -> Rect {
    rect(MARGIN_X, sections_top(), CONTENT_W, EMPTY_H)
}

pub fn empty_accent_rect() -> Rect {
    let area = empty_rect();
    let center = area.top() + EMPTY_TITLE_BASE - EMPTY_TITLE_SZ * 0.36;
    rect(
        area.left() + EMPTY_PAD,
        center - EMPTY_ACCENT_H / 2.0,
        EMPTY_ACCENT_W,
        EMPTY_ACCENT_H,
    )
}

pub fn empty_title_at() -> TextAt {
    let area = empty_rect();
    text_display(
        area.left() + EMPTY_PAD + EMPTY_ACCENT_W + EMPTY_ACCENT_GAP,
        area.top() + EMPTY_TITLE_BASE,
        EMPTY_TITLE_SZ,
    )
}

pub fn empty_note_at() -> TextAt {
    let area = empty_rect();
    text_left(
        area.left() + EMPTY_PAD + EMPTY_ACCENT_W + EMPTY_ACCENT_GAP,
        area.top() + EMPTY_TITLE_BASE + EMPTY_NOTE_GAP,
        EMPTY_NOTE_SZ,
    )
}

pub fn footer_baseline(height: f32) -> f32 {
    px(height - MARGIN_BOTTOM)
}

pub fn canvas_h(plan: &Plan) -> f32 {
    let content_h = if plan.shown.is_empty() {
        px(sections_top() + EMPTY_H + FOOT_GAP + panel::FOOT_SIZE + MARGIN_BOTTOM)
    } else {
        let mut height = sections_top();
        for shown in &plan.shown {
            height = px(height + SECTION_H + SECTION_CARD_GAP + grid_h(*shown) + SECTION_GAP);
        }
        px(height - SECTION_GAP + MARGIN_BOTTOM)
    };
    panel::finalize_height(CANVAS_W, content_h)
}

pub fn card_badge_plate(card: Rect, text_w: f32) -> Rect {
    rect(
        card.left(),
        card.top(),
        (text_w + 2.0 * SY_BADGE_PAD).min(card.width()),
        SY_BADGE_H,
    )
}

pub fn card_badge_at(area: Rect) -> TextAt {
    text_display(area.left() + SY_BADGE_PAD, area.top() + SY_BADGE_BASE, SY_BADGE_SZ)
}

pub fn card_grade_plate(card: Rect) -> Rect {
    rect(
        card.right() - SY_GRADE_PLATE_W,
        card.top(),
        SY_GRADE_PLATE_W,
        SY_GRADE_PLATE_H,
    )
}

pub fn card_grade_slot(area: Rect) -> Rect {
    rect(
        area.left() + SY_GRADE_PAD,
        area.top() + SY_GRADE_PAD,
        area.width() - 2.0 * SY_GRADE_PAD,
        area.height() - 2.0 * SY_GRADE_PAD,
    )
}

pub fn card_strip(card: Rect) -> Rect {
    rect(
        card.left() + 1.0,
        card.top() + 1.0,
        SY_STRIP_W,
        card.height() - 2.0,
    )
}

pub fn card_name_at(card: Rect) -> TextAt {
    text_display(
        card.left() + SY_CARD_PAD,
        card.bottom() - SY_CARD_PAD - 15.0,
        SY_TITLE_SZ,
    )
}

pub fn card_meta_at(card: Rect) -> TextAt {
    text_left(card.left() + SY_CARD_PAD, card.bottom() - SY_CARD_PAD, SY_META_SZ)
}

pub fn card_score_at(card: Rect) -> TextAt {
    TextAt::right(
        px(card.right() - SY_CARD_PAD),
        px(card.bottom() - SY_CARD_PAD - 15.0),
        SY_SCORE_SZ,
    )
    .with_font(sketch::FONT_DISPLAY)
}

pub fn card_tail_at(card: Rect) -> TextAt {
    TextAt::right(
        px(card.right() - SY_CARD_PAD),
        px(card.bottom() - SY_CARD_PAD),
        SY_META_SZ,
    )
    .with_font(sketch::FONT_BODY)
}

pub fn card_title_room(card: Rect, score_w: f32) -> f32 {
    let at = card_name_at(card);
    (card_score_at(card).x - score_w - SY_TITLE_GAP - at.x).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(left: f32, right: f32) -> bool {
        (left - right).abs() < 0.01
    }

    #[test]
    fn card_keeps_the_declared_aspect_ratio() {
        assert!(near(card_w(), 307.0));
        assert!(near(card_h(), 175.0));
        assert!((card_w() / card_h() - SY_CARD_RATIO).abs() < 0.01);
        assert!(
            card_w() * SY_COLS as f32 + SY_CARD_GAP * (SY_COLS as f32 - 1.0) <= CONTENT_W + 0.01
        );
        let card = Rect::from_xywh(MARGIN_X, 200.0, card_w(), card_h());
        let plate = card_grade_plate(card);
        assert!(near(plate.right(), card.right()));
        assert!(near(card_grade_slot(plate).left() - plate.left(), SY_GRADE_PAD));
    }

    #[test]
    fn empty_scene_reserves_the_panel_and_footer() {
        let plan = Plan { shown: Vec::new() };
        let height = canvas_h(&plan);
        assert_eq!(height, panel::min_height_4_3(CANVAS_W));
        let panel_rect = empty_rect();
        assert_eq!(panel_rect.top(), sections_top());
        let baseline = footer_baseline(height);
        assert!(baseline > panel_rect.bottom());
        assert!(
            (baseline - (height - MARGIN_BOTTOM)).abs() < 0.01,
            "页脚基线必须贴住最终画布底部"
        );
        let dense = canvas_h(&Plan {
            shown: vec![10, 10, 10, 10, 10, 10],
        });
        assert!(dense > panel::min_height_4_3(CANVAS_W), "密集同步画布必须自然增长");
    }

    #[test]
    fn section_header_is_compact_and_stacked() {
        assert!(std::hint::black_box(SECTION_H) <= 32.0);
        assert!(std::hint::black_box(SECTION_GAP) > std::hint::black_box(SY_ROW_GAP));
        let plan = Plan { shown: vec![10] };
        let first = card_at(&plan, 0, 0);
        let second = card_at(&plan, 0, 5);
        assert!(near(second.top() - first.bottom(), SY_ROW_GAP));
        let bar = section_bar_rect(&plan, 0);
        assert!(near(bar.height(), SECTION_H));
        assert!(near(first.top() - bar.bottom(), SECTION_CARD_GAP));
        let accent = section_accent_rect(&plan, 0);
        assert!(near(accent.width(), 3.0));
        assert!(near(accent.height(), 16.0));
        assert!(near(accent.center_y(), bar.center_y()));
        let plan_two = Plan {
            shown: vec![10, 1],
        };
        let group_one = section_top(&plan_two, 1);
        let bottom = card_at(&plan_two, 0, 9).bottom();
        assert!(near(group_one - bottom, SECTION_GAP));
        assert!(near(section_title_at(&plan_two, 1).baseline, group_one + SECTION_TITLE_BASE));
        assert!(
            (sections_top() - super::super::layout::judge_rect().bottom() - SECTION_GAP).abs() <= 0.5
        );
        let count = section_count_at(&plan, 0);
        assert!(near(count.x, CONTENT_RIGHT));
        assert!(near(count.baseline, bar.top() + SECTION_COUNT_BASE));
    }
}
