use aurorix_render::skia_safe::Rect;
use aurorix_render::TextMetrics;

use crate::cards::settlement::TextAt;
use crate::cards::sketch;

pub const CANVAS_W: f32 = 1680.0;
pub const MARGIN_X: f32 = 44.0;
pub const CONTENT_W: f32 = 1592.0;
pub const CONTENT_RIGHT: f32 = 1636.0;
pub const MARGIN_TOP: f32 = 36.0;
pub const MARGIN_BOTTOM: f32 = 36.0;
pub const TOP_BAR_H: f32 = 86.0;
pub const JUDGE_GAP: f32 = 16.0;
pub const JUDGE_H: f32 = 1.5;
pub const SECTION_GAP: f32 = 24.0;
pub const HEAD_GAP: f32 = 24.0;
pub const HEAD_TITLE_SZ: f32 = 36.0;
pub const HEAD_NOTE_SZ: f32 = 16.0;
pub const HEAD_NOTE_GAP: f32 = 13.0;

pub(super) fn px(value: f32) -> f32 {
    value.round()
}

pub(super) fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_xywh(px(x), px(y), px(w).max(0.0), px(h).max(0.0))
}

pub(super) fn text_left(x: f32, baseline: f32, size: f32) -> TextAt {
    TextAt::left(px(x), px(baseline), size).with_font(sketch::FONT_BODY)
}

pub(super) fn text_right(x: f32, baseline: f32, size: f32) -> TextAt {
    TextAt::right(px(x), px(baseline), size).with_font(sketch::FONT_BODY)
}

pub(super) fn text_display(x: f32, baseline: f32, size: f32) -> TextAt {
    TextAt::left(px(x), px(baseline), size).with_font(sketch::FONT_DISPLAY)
}

pub fn top_bar_rect() -> Rect {
    rect(MARGIN_X, MARGIN_TOP, CONTENT_W, TOP_BAR_H)
}

pub fn judge_rect() -> Rect {
    let top = px(top_bar_rect().bottom() + JUDGE_GAP);
    Rect::from_xywh(px(MARGIN_X), top, px(CONTENT_W), JUDGE_H)
}

pub fn head_baselines(title: TextMetrics, note: TextMetrics) -> (f32, f32) {
    let bar = top_bar_rect();
    let title_ink = title.baseline;
    let note_ink = note.baseline;
    let block = title_ink + HEAD_NOTE_GAP + note_ink;
    let top = px(bar.top() + (bar.height() - block) / 2.0);
    let title_baseline = px(top + title_ink);
    (title_baseline, px(title_baseline + HEAD_NOTE_GAP + note_ink))
}

pub fn head_max_w(plate_left: f32) -> f32 {
    px(plate_left - MARGIN_X - HEAD_GAP)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn metrics(height: f32, baseline: f32) -> TextMetrics {
        TextMetrics {
            width: 0.0,
            height,
            baseline,
        }
    }

    fn near(left: f32, right: f32) -> bool {
        (left - right).abs() < 0.01
    }

    #[test]
    fn title_and_subtitle_keep_a_glyph_box_gap() {
        let title = metrics(40.0, 32.0);
        let note = metrics(18.0, 14.0);
        let (title_baseline, note_baseline) = head_baselines(title, note);
        let gap = (note_baseline - note.baseline) - title_baseline;
        assert!((12.0..=14.0).contains(&gap), "字框间距必须在 12–14px, 实际 {gap}");
        let bar = top_bar_rect();
        let top_gap = title_baseline - title.baseline - bar.top();
        let bottom_gap = bar.bottom() - note_baseline;
        assert!(
            (top_gap - bottom_gap).abs() <= 1.0,
            "标题块必须在顶栏里垂直居中: {top_gap} / {bottom_gap}"
        );
        assert!(near(bar.height(), TOP_BAR_H));
        let judge = judge_rect();
        assert!(near(judge.top() - bar.bottom(), JUDGE_GAP));
        assert!(near(judge.height(), JUDGE_H));
    }
}
