use aurorix_render::skia_safe::Rect;

use crate::cards::panel;

pub const CANVAS_W: f32 = 1400.0;
pub const MARGIN_X: f32 = 44.0;
pub const CONTENT_RIGHT: f32 = 1356.0;
pub const CONTENT_W: f32 = CONTENT_RIGHT - MARGIN_X;
pub const TOP_PAD: f32 = 32.0;
pub const HEAD_H: f32 = 34.0;
pub const HEAD_GAP: f32 = 22.0;
pub const HERO_H: f32 = 96.0;
pub const AVATAR: f32 = 96.0;
pub const HERO_GAP: f32 = 22.0;
pub const RKS_W: f32 = 260.0;
pub const RULE_GAP: f32 = 20.0;
pub const RULE_H: f32 = 1.0;
pub const ANCHOR_W: f32 = 36.0;
pub const ANCHOR_H: f32 = 2.5;
pub const STATS_GAP: f32 = 14.0;
pub const STATS_H: f32 = 48.0;
pub const STATS_MARGIN: f32 = 18.0;
pub const STATS_COLS: usize = 5;
pub const BLOCK_GAP: f32 = 24.0;
pub const TITLE_H: f32 = 26.0;
pub const MATRIX_HEAD_H: f32 = 40.0;
pub const MATRIX_ROW_H: f32 = 50.0;
pub const MATRIX_ROWS: usize = 5;
pub const MATRIX_PAD: f32 = 18.0;
pub const MATRIX_COL_W: f32 = 84.0;
pub const MATRIX_TIER_W: f32 = 104.0;
pub const MATRIX_CLEAR_GAP: f32 = 24.0;
pub const MATRIX_CLEAR_W: f32 = 336.0;
pub const MATRIX_BAR_W: f32 = 220.0;
pub const MATRIX_BAR_H: f32 = 8.0;
pub const MATRIX_BAR_RADIUS: f32 = 2.0;
pub const TIER_COLS: usize = 8;
pub const MATRIX_COLS: usize = 10;
pub const CARD_PAD: f32 = 18.0;
pub const CARD_H: f32 = 401.0;
pub const TREND_GAP: f32 = 8.0;
pub const TREND_DATES_H: f32 = 20.0;
pub const LEFT_W: f32 = 696.0;
pub const COL_GAP: f32 = 24.0;
pub const RIGHT_W: f32 = CONTENT_W - LEFT_W - COL_GAP;
pub const RANK_SUM_H: f32 = 38.0;
pub const RANK_SEP_H: f32 = 1.0;
pub const RANK_ROWS: usize = 10;
pub const RANK_TRIM: usize = 9;
pub const FOOT_GAP: f32 = 28.0;
pub const FOOT_H: f32 = 24.0;
pub const BOTTOM_PAD: f32 = 32.0;

pub fn inset(area: Rect, pad: f32) -> Rect {
    Rect::from_ltrb(
        area.left() + pad,
        area.top() + pad,
        area.right() - pad,
        area.bottom() - pad,
    )
}

pub fn split_even<const N: usize>(area: Rect) -> [Rect; N] {
    let mut out = [area; N];
    let left = area.left().round();
    let top = area.top().round();
    let height = area.height().round().max(0.0);
    let width = area.width().round();
    for (index, slot) in out.iter_mut().enumerate() {
        let x0 = left + (width * index as f32 / N as f32).round();
        let x1 = left + (width * (index + 1) as f32 / N as f32).round();
        *slot = Rect::from_xywh(x0, top, (x1 - x0).max(0.0), height);
    }
    out
}

pub fn matrix_columns(area: Rect) -> [Rect; MATRIX_COLS] {
    let mut cols = [area; MATRIX_COLS];
    let top = area.top().round();
    let height = area.height().round().max(0.0);
    let mut x = area.left().round();
    let tiers = 1..MATRIX_COLS - 1;
    for (index, slot) in cols.iter_mut().enumerate() {
        let width = if index == 0 {
            MATRIX_COL_W
        } else if tiers.contains(&index) {
            MATRIX_TIER_W
        } else {
            MATRIX_CLEAR_W
        };
        let left = if index + 1 == MATRIX_COLS {
            area.right() - MATRIX_CLEAR_W
        } else {
            x
        };
        *slot = Rect::from_xywh(left, top, width, height);
        x = left
            + width
            + if index + 2 == MATRIX_COLS {
                MATRIX_CLEAR_GAP
            } else {
                0.0
            };
    }
    cols
}

pub fn stack_rows(area: Rect, rows: usize) -> Vec<Rect> {
    let mut out: Vec<Rect> = Vec::with_capacity(rows);
    if rows == 0 {
        return out;
    }
    let top = area.top().round();
    let left = area.left().round();
    let width = area.width().round();
    let height = area.height().round().max(0.0);
    for index in 0..rows {
        let y0 = top + (height * index as f32 / rows as f32).round();
        let y1 = top + (height * (index + 1) as f32 / rows as f32).round();
        out.push(Rect::from_xywh(left, y0, width, (y1 - y0).max(0.0)));
    }
    out
}

#[derive(Clone, Debug, Default)]
pub struct Page {
    pub head: Rect,
    pub hero: Rect,
    pub rule: Rect,
    pub stats: Rect,
    pub matrix_head: Rect,
    pub matrix_header: Rect,
    pub matrix_rows: [Rect; MATRIX_ROWS],
    pub matrix_cols: [Rect; MATRIX_COLS],
    pub matrix_bars: [Rect; MATRIX_ROWS],
    pub trend_card: Rect,
    pub trend_head: Rect,
    pub rank_card: Option<Rect>,
    pub rank_head: Option<Rect>,
    pub rank_sum: Option<Rect>,
    pub rank_sep: Option<Rect>,
    pub rank_rows: Vec<Rect>,
    pub footer_left: Rect,
    pub footer_right: Rect,
    pub height: f32,
}

fn take(y: &mut f32, height: f32) -> Rect {
    let top = y.round();
    let height = height.round();
    *y = top + height;
    Rect::from_xywh(MARGIN_X, top, CONTENT_W, height)
}

pub fn page(has_rank: bool, rows: usize) -> Page {
    let mut y = TOP_PAD;
    let head = take(&mut y, HEAD_H);
    y += HEAD_GAP;
    let hero = take(&mut y, HERO_H);
    y += RULE_GAP;
    let rule = take(&mut y, RULE_H);
    y += STATS_GAP;
    let stats = Rect::from_xywh(
        MARGIN_X + STATS_MARGIN,
        y,
        CONTENT_W - 2.0 * STATS_MARGIN,
        STATS_H,
    );
    y += STATS_H + BLOCK_GAP;
    let matrix_head = take(&mut y, TITLE_H);
    let matrix_header = take(&mut y, MATRIX_HEAD_H);
    let matrix_rows = [0; MATRIX_ROWS].map(|_| take(&mut y, MATRIX_ROW_H));
    let matrix_cols = matrix_columns(Rect::from_ltrb(
        MARGIN_X + MATRIX_PAD,
        matrix_header.top(),
        CONTENT_RIGHT - MATRIX_PAD,
        matrix_rows[MATRIX_ROWS - 1].bottom(),
    ));
    let clear_left = matrix_cols[MATRIX_COLS - 1].left();
    let matrix_bars = matrix_rows.map(|row| {
        let top = (row.center_y() - MATRIX_BAR_H / 2.0).round();
        Rect::from_xywh(clear_left, top, MATRIX_BAR_W, MATRIX_BAR_H)
    });
    y += BLOCK_GAP;
    let left = if has_rank { LEFT_W } else { CONTENT_W };
    let trend_card = Rect::from_xywh(MARGIN_X, y, left, CARD_H);
    let rank_card =
        has_rank.then(|| Rect::from_xywh(MARGIN_X + LEFT_W + COL_GAP, y, RIGHT_W, CARD_H));
    let inner = inset(trend_card, CARD_PAD);
    let trend_head = Rect::from_xywh(inner.left(), inner.top(), inner.width(), TITLE_H);
    let mut rank_head = None;
    let mut rank_sum = None;
    let mut rank_sep = None;
    let mut rank_rows = Vec::new();
    if let Some(card) = rank_card {
        let inner = inset(card, CARD_PAD);
        let sum_top = (inner.top() + TITLE_H).round();
        let sep_top = (sum_top + RANK_SUM_H).round();
        rank_head = Some(Rect::from_xywh(
            inner.left(),
            inner.top(),
            inner.width(),
            TITLE_H,
        ));
        rank_sum = Some(Rect::from_xywh(
            inner.left(),
            sum_top,
            inner.width(),
            RANK_SUM_H,
        ));
        rank_sep = Some(Rect::from_xywh(
            inner.left(),
            sep_top,
            inner.width(),
            RANK_SEP_H,
        ));
        let list = Rect::from_ltrb(
            inner.left(),
            sep_top + RANK_SEP_H,
            inner.right(),
            inner.bottom(),
        );
        rank_rows = stack_rows(list, rows);
    }
    y += CARD_H;
    let height =
        panel::finalize_height(CANVAS_W, (y + FOOT_GAP + FOOT_H + BOTTOM_PAD).round()).round();
    let foot_top = (height - BOTTOM_PAD - FOOT_H).round();
    let [footer_left, footer_right] =
        split_even(Rect::from_xywh(MARGIN_X, foot_top, CONTENT_W, FOOT_H));
    Page {
        head,
        hero,
        rule,
        stats,
        matrix_head,
        matrix_header,
        matrix_rows,
        matrix_cols,
        matrix_bars,
        trend_card,
        trend_head,
        rank_card,
        rank_head,
        rank_sum,
        rank_sep,
        rank_rows,
        footer_left,
        footer_right,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::overview::{grades, profile, progress};
    use crate::cards::panel;

    #[test]
    fn matrix_rows_share_the_row_center() {
        let plan = page(true, RANK_TRIM + 2);
        for (index, row) in plan.matrix_rows.iter().enumerate() {
            let chip = progress::chip_rect(plan.matrix_cols[0], *row);
            let bar = plan.matrix_bars[index];
            let scale = super::super::MID;
            let drift = [
                chip.center_y() - row.center_y(),
                bar.center_y() - row.center_y(),
                progress::count_base(*row) - progress::COUNT_SIZE * scale - row.center_y(),
                progress::clear_base(*row) - progress::CLEAR_SIZE * scale - row.center_y(),
            ];
            let axis = drift.iter().all(|value| value.abs() <= 1.0);
            assert!(axis, "第 {index} 行胶囊/数字/条/文本未同轴: {drift:?}");
            assert!(
                bar.bottom() <= row.bottom() - 18.0,
                "第 {index} 行进度条贴底"
            );
        }
    }

    #[test]
    fn legend_blocks_are_three_real_colors() {
        let plan = page(true, RANK_TRIM + 2);
        let right = CONTENT_RIGHT;
        let blocks = grades::legend_blocks(right, plan.matrix_head.center_y(), [18.0, 18.0, 32.0]);
        for (index, block) in blocks.iter().enumerate() {
            let side = (block.width(), block.height());
            let dot = (grades::LEGEND_DOT, grades::LEGEND_DOT);
            assert_eq!(side, dot, "第 {index} 个图例必须是实心小方");
            for other in &blocks[index + 1..] {
                assert!(!block.intersects(other), "图例块互相重叠: {block:?}");
            }
        }
        let ink = grades::LEGEND_INK;
        let solid = ink[1].b > ink[1].r + 40 && ink[2].r > 0xE0 && ink[2].b > 0xE0;
        assert!(
            ink[0] == super::super::GOLD && solid,
            "图例必须是金/冰青/纯白三色块: {ink:?}"
        );
    }

    #[test]
    fn header_line_aligns_and_blocks_never_overlap() {
        let plan = page(true, RANK_TRIM + 2);
        let base = profile::head_baseline(plan.head) - profile::HEAD_TITLE * super::super::MID;
        assert!(
            (base - plan.head.center_y()).abs() <= 1.0,
            "顶栏左右必须共用同一条视觉中线: {base}"
        );
        let mut items = vec![
            plan.head,
            plan.hero,
            plan.rule,
            plan.matrix_head,
            plan.matrix_header,
        ];
        items.extend([plan.trend_card, plan.footer_left, plan.footer_right]);
        items.push(plan.stats);
        items.extend(plan.matrix_rows);
        items.extend(plan.rank_head);
        items.extend(plan.rank_sum);
        items.extend(plan.rank_sep);
        items.extend(plan.rank_rows.iter().copied());
        for (index, rect) in items.iter().enumerate() {
            let area = (rect.width(), rect.height());
            assert!(area.0 > 0.0 && area.1 > 0.0, "第 {index} 块面积必须为正");
            for other in &items[index + 1..] {
                assert!(
                    !rect.intersects(other),
                    "第 {index} 块与后序块重叠: {rect:?}"
                );
            }
        }
        let rank = plan.rank_card.expect("有排名时必须出右卡");
        let trend = (plan.trend_card.top(), plan.trend_card.bottom());
        assert_eq!(trend, (rank.top(), rank.bottom()));
        let wide = page(false, 0);
        assert!(wide.rank_card.is_none());
        assert_eq!(wide.trend_card.width(), CONTENT_W);
        assert!(
            wide.height >= panel::min_height_4_3(CANVAS_W),
            "稀疏总览必须守住 4:3 下限"
        );
        assert_eq!(
            wide.footer_left.bottom() + BOTTOM_PAD,
            wide.height,
            "页脚必须贴住最终画布底部"
        );
    }
    #[test]
    fn matrix_header_fade_line_stops_before_the_legend() {
        let plan = page(true, RANK_TRIM + 2);
        let area = plan.matrix_head;
        let blocks = grades::legend_blocks(
            grades::legend_right(area, 320.0),
            grades::legend_center(area),
            [18.0, 18.0, 32.0],
        );
        let legend_left = blocks[0].left();
        let slot = area.right().round() - legend_left;
        let fade_end = area.right().round() - slot - panel::META_GAP;
        assert!(
            fade_end <= legend_left - 10.0,
            "渐隐线必须停在图例左侧: {fade_end} 对 {legend_left}"
        );
        let base = grades::legend_baseline(area);
        let text_mid = base - grades::LEGEND_SIZE * super::super::MID;
        let note_mid = base - panel::META_SIZE * super::super::MID;
        assert!((text_mid - note_mid).abs() <= 1.0, "图例与摘要必须共基线");
        assert!(
            (blocks[0].center_y() - text_mid).abs() <= 1.0,
            "色块与图例文字垂直中心必须一致"
        );
    }
}
