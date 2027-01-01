use aurorix_render::skia_safe::Rect;

use crate::cards::panel;
use crate::cards::player;

use super::model::Row;
use super::tile;

pub const CANVAS_W: f32 = 1440.0;

pub const MARGIN: f32 = 42.0;

pub const CONTENT_RIGHT: f32 = CANVAS_W - MARGIN;

pub const COLS: usize = 9;

pub const COL_GAP: f32 = 12.0;

pub const ROW_GAP: f32 = 12.0;

pub const TILE_W: f32 = (CONTENT_RIGHT - MARGIN - (COLS - 1) as f32 * COL_GAP) / COLS as f32;

pub const TILE_H: f32 = tile::COVER_H + tile::INFO_H;

pub const HUD_SCALE: f32 = 0.76;

pub const HUD_VISUAL_TOP: f32 = 21.0;

pub const ASC: f32 = 0.78;

pub const DESC: f32 = 0.22;

pub const MID: f32 = 0.36;

pub const TITLE_SIZE: f32 = 38.0;

pub const TITLE_EN_SIZE: f32 = 14.0;

pub const TITLE_EN_GAP: f32 = 12.0;

pub const SUB_SIZE: f32 = 15.5;

pub const SUB_GAP: f32 = 12.0;

pub const DIVIDER_DROP: f32 = 20.0;

pub const ANCHOR_W: f32 = 36.0;

pub const ANCHOR_H: f32 = 2.5;

pub const STAT_TOP_DROP: f32 = 26.0;

pub const LABEL_SIZE: f32 = 15.0;

pub const VALUE_SIZE: f32 = 28.0;

pub const VALUE_GAP: f32 = 6.0;

pub const SECTION_HEAD_SIZE: f32 = 22.0;

pub const SECTION_TOP_DROP: f32 = 26.0;

pub const SECTION_INK: f32 = 0.5 + MID - ASC;

pub const SECTION_BREATH: f32 = 26.0;

pub const HEAD_SIZE: f32 = 24.0;

pub const HEAD_ROW: f32 = 28.0;

pub const HEAD_INSET: f32 = (HEAD_ROW - HEAD_SIZE) / 2.0;

pub const HEAD_BADGE_H: f32 = 22.0;

pub const HEAD_BADGE_GAP: f32 = 10.0;

pub const HEAD_META_SIZE: f32 = 14.5;

pub const HEAD_LINE_GAP: f32 = 14.0;

pub const HEAD_TO_GRID: f32 = 12.0;

pub const SECTION_GAP: f32 = 24.0;

pub const FOOT_SIZE: f32 = 16.0;

pub const FOOT_GAP: f32 = 26.0;

pub const FOOT_TAIL: f32 = 20.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Block {
    pub head: Rect,
    pub grid_top: f32,
    pub cards: usize,
    pub rows: usize,
}

impl Block {
    pub fn bottom(&self) -> f32 {
        if self.rows == 0 {
            return self.grid_top;
        }
        self.grid_top
            + self.rows as f32 * TILE_H
            + (self.rows.saturating_sub(1)) as f32 * ROW_GAP
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub hud: Rect,
    pub divider: Rect,
    pub divider_y: f32,
    pub title_base: f32,
    pub title_top: f32,
    pub sub_base: f32,
    pub sub_bottom: f32,
    pub stat_label_top: f32,
    pub label_base: f32,
    pub value_base: f32,
    pub stat_value_bottom: f32,
    pub legend_head: Rect,
    pub legend_base: f32,
    pub first_head_top: f32,
    pub blocks: Vec<Block>,
    pub foot_base: f32,
    pub height: f32,
}

fn hud_at(scale: f32, top: f32) -> Rect {
    let sx = (CANVAS_W - player::CALIB_WIDTH * scale).round();
    let mut left = f32::MAX;
    let mut top_edge = f32::MAX;
    let mut right = f32::MIN;
    let mut bottom = f32::MIN;
    for part in [
        player::panel_rect(0.0),
        player::pill_rect(),
        player::avatar_window(),
    ] {
        let shifted = player::shift_rect(part, scale, sx, top);
        left = left.min(shifted.left());
        top_edge = top_edge.min(shifted.top());
        right = right.max(shifted.right());
        bottom = bottom.max(shifted.bottom());
    }
    Rect::from_ltrb(left, top_edge, right, bottom)
}

pub fn hud_top(scale: f32) -> f32 {
    (HUD_VISUAL_TOP - hud_at(scale, 0.0).top()).round()
}

pub fn hud_bounds(scale: f32) -> Rect {
    hud_at(scale, hud_top(scale))
}

pub fn rows_of(count: usize) -> usize {
    count.div_ceil(COLS.max(1))
}

pub fn head_row(visual_top: f32) -> Rect {
    Rect::from_xywh(
        MARGIN,
        visual_top - HEAD_INSET,
        CONTENT_RIGHT - MARGIN,
        HEAD_ROW,
    )
}

pub fn head_visual_top(row: Rect) -> f32 {
    row.top() + HEAD_INSET
}

pub fn row_baseline(center_y: f32, size: f32) -> f32 {
    (center_y + size * (ASC - DESC) / 2.0).round()
}

pub fn section_baseline(row: Rect, size: f32) -> f32 {
    super::panel::header_baseline(row, size)
}

pub fn stat_anchors() -> [f32; 4] {
    let span = CONTENT_RIGHT - MARGIN;
    [
        MARGIN,
        MARGIN + span / 3.0,
        MARGIN + span * 2.0 / 3.0,
        CONTENT_RIGHT,
    ]
}

pub fn page(rows: &[Row]) -> Page {
    let hud = hud_bounds(HUD_SCALE);
    let block = TITLE_SIZE + SUB_GAP + SUB_SIZE;
    let title_top = hud.center_y() - block / 2.0;
    let title_base = (title_top + TITLE_SIZE * ASC).round();
    let sub_base = (title_base + TITLE_SIZE * DESC + SUB_GAP + SUB_SIZE * ASC).round();
    let sub_bottom = title_top + block;
    let divider_y = (hud.bottom() + DIVIDER_DROP).round();
    let divider = Rect::from_xywh(MARGIN, divider_y, CONTENT_RIGHT - MARGIN, 1.0);
    let stat_label_top = (divider_y + STAT_TOP_DROP).round();
    let label_base = (stat_label_top + LABEL_SIZE * ASC).round();
    let value_base = (label_base + LABEL_SIZE * DESC + VALUE_GAP + VALUE_SIZE * ASC).round();
    let stat_value_bottom = (value_base + VALUE_SIZE * DESC).round();
    let legend_top = (stat_value_bottom + SECTION_TOP_DROP - SECTION_HEAD_SIZE * SECTION_INK).round();
    let legend_head = Rect::from_xywh(
        MARGIN,
        legend_top,
        CONTENT_RIGHT - MARGIN,
        SECTION_HEAD_SIZE,
    );
    let legend_base = section_baseline(legend_head, SECTION_HEAD_SIZE);
    let first_head_top = (legend_head.bottom() + SECTION_BREATH).round();
    let mut blocks: Vec<Block> = Vec::with_capacity(rows.len());
    let mut next_top = first_head_top;
    for row in rows {
        let head = head_row(next_top);
        let grid_top = (head.bottom() + HEAD_TO_GRID).round();
        let rows_count = rows_of(row.entries.len());
        let block = Block {
            head,
            grid_top,
            cards: row.entries.len(),
            rows: rows_count,
        };
        next_top = block.bottom() + SECTION_GAP;
        blocks.push(block);
    }
    let bottom = match blocks.last() {
        Some(block) => block.bottom(),
        None => first_head_top,
    };
    let content_h = (bottom + FOOT_GAP + FOOT_SIZE + FOOT_TAIL).round();
    let height = panel::finalize_height(CANVAS_W, content_h).round();
    let foot_base = (height - FOOT_TAIL).round();
    Page {
        hud,
        divider,
        divider_y,
        title_base,
        title_top,
        sub_base,
        sub_bottom,
        stat_label_top,
        label_base,
        value_base,
        stat_value_bottom,
        legend_head,
        legend_base,
        first_head_top,
        blocks,
        foot_base,
        height,
    }
}

pub fn tile_rect(page: &Page, block: usize, index: usize) -> Rect {
    let Some(item) = page.blocks.get(block) else {
        return Rect::from_xywh(0.0, 0.0, 0.0, 0.0);
    };
    let col = (index % COLS) as f32;
    let row = (index / COLS) as f32;
    Rect::from_xywh(
        MARGIN + col * (TILE_W + COL_GAP),
        item.grid_top + row * (TILE_H + ROW_GAP),
        TILE_W,
        TILE_H,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::ahv::model::{arrange, Entry};
    use crate::cards::ahv::tile;
    use crate::cards::{device_scale, panel};

    fn entry(index: usize, difficulty: &str, constant: f64) -> Entry {
        Entry {
            song_id: format!("song{index}"),
            title: format!("Song {index}"),
            difficulty: difficulty.to_string(),
            constant,
            score: 0,
            acc: 0.0,
            fc: false,
        }
    }

    fn rows(counts: &[usize]) -> Vec<Row> {
        let mut entries: Vec<Entry> = Vec::new();
        let mut index = 0usize;
        for (slot, count) in counts.iter().enumerate() {
            for _ in 0..*count {
                let constant = 15.9 + slot as f64 * 0.1;
                entries.push(entry(index, "IN", constant));
                index += 1;
            }
        }
        arrange(entries, 0)
    }

    #[test]
    fn canvas_is_full_scale_at_1440_with_nine_integer_columns() {
        assert_eq!(CANVAS_W, 1440.0);
        assert_eq!(MARGIN, 42.0);
        assert_eq!(COLS, 9);
        assert_eq!(CONTENT_RIGHT - MARGIN, 1356.0);
        assert!((TILE_W - 140.0).abs() < 1e-4, "9 列卡片宽必须 140: {TILE_W}");
        assert_eq!(TILE_H, 138.0);
        assert_eq!(
            COLS as f32 * TILE_W + (COLS - 1) as f32 * COL_GAP,
            1356.0,
            "9*140 + 8*12 必须严丝合缝铺满 1356px"
        );
        let layout = page(&rows(&[10, 9]));
        assert_eq!(
            device_scale(CANVAS_W as i32, layout.height as i32),
            1.0,
            "1440 逻辑宽必须保持 device_scale 1.0"
        );
        for size in [
            TITLE_SIZE,
            TITLE_EN_SIZE,
            SUB_SIZE,
            LABEL_SIZE,
            VALUE_SIZE,
            SECTION_HEAD_SIZE,
            HEAD_SIZE,
            HEAD_META_SIZE,
            FOOT_SIZE,
            tile::TITLE_SIZE,
            tile::ACC_SIZE,
            tile::DIM_SIZE,
        ] {
            assert!(size >= 14.0, "最小有效字号必须 >= 14px，实际 {size}");
        }
    }

    #[test]
    fn header_block_is_centred_on_the_hud() {
        let layout = page(&rows(&[10]));
        assert_eq!(layout.hud.top(), HUD_VISUAL_TOP, "HUD 真实顶缘必须锁在 21px");
        assert!(
            layout.hud.top() <= 24.0,
            "HUD 可见顶缘不得超过 24px: {}",
            layout.hud.top()
        );
        let height = layout.hud.height();
        assert!(
            (80.0..=88.0).contains(&height),
            "HUD 可见高必须收敛到 80..88px: {height}"
        );
        let centre = (layout.title_top + layout.sub_bottom) / 2.0;
        assert!(
            (centre - layout.hud.center_y()).abs() <= 0.5,
            "标题块必须与 HUD 视觉中心同中线: {centre} 对 {}",
            layout.hud.center_y()
        );
        let gap = (layout.sub_base - SUB_SIZE * ASC) - (layout.title_base + TITLE_SIZE * DESC);
        assert!((gap - SUB_GAP).abs() <= 0.5, "副标题净距必须 12px: {gap}");
        assert!(
            (layout.divider_y - (layout.hud.bottom() + DIVIDER_DROP)).abs() <= 0.5,
            "分割线必须等于 HUD 底缘 + 20"
        );
    }

    #[test]
    fn summary_band_keeps_symmetric_breathing_into_the_section_head() {
        let layout = page(&rows(&[10]));
        let label_top = layout.label_base - LABEL_SIZE * ASC;
        let above = label_top - layout.divider_y;
        assert!((above - 26.0).abs() <= 1.0, "统计区上净距必须 26px: {above}");
        let head_ink_top = layout.legend_base - SECTION_HEAD_SIZE * ASC;
        let below = head_ink_top - layout.stat_value_bottom;
        assert!(
            (below - 26.0).abs() <= 1.0,
            "摘要带下净距必须 26px: {below}"
        );
        assert!(
            (above - below).abs() <= 1.0,
            "摘要带上下净距必须对称: {above} 对 {below}"
        );
        let lead = head_visual_top(layout.blocks[0].head) - layout.legend_head.bottom();
        assert!(
            (lead - SECTION_BREATH).abs() <= 1.0,
            "引导头到首组定数必须留足 26px: {lead}"
        );
        let anchors = stat_anchors();
        assert_eq!(anchors[0], MARGIN);
        assert_eq!(anchors[3], CONTENT_RIGHT);
        let steps: Vec<f32> = anchors.windows(2).map(|pair| pair[1] - pair[0]).collect();
        assert!(
            steps.iter().all(|step| (step - 452.0).abs() < 1e-3),
            "4 列必须等距铺满 1356px: {steps:?}"
        );
    }

    #[test]
    fn section_head_rule_stops_before_the_difficulty_legend() {
        let layout = page(&rows(&[10]));
        let slot = 260.0;
        let rule = panel::header_rule(
            layout.legend_head,
            layout.legend_head.left() + 140.0,
            layout.legend_head.right() - slot,
        )
        .expect("引导头必须留出渐隐线");
        assert!(
            rule.right() <= layout.legend_head.right() - slot - 12.0,
            "渐隐线右端必须离图例 >= 12px: {} 对 {}",
            rule.right(),
            layout.legend_head.right() - slot
        );
        assert_eq!(
            panel::footer_edges(MARGIN, CANVAS_W),
            (42.0, 1398.0),
            "页脚必须贴住 1440 画布左右 42px"
        );
    }

    #[test]
    fn tiles_fill_nine_columns_without_overlap() {
        let counts = [10, 9, 18];
        let source = rows(&counts);
        let layout = page(&source);
        assert_eq!(layout.blocks.len(), 3);
        for (index, block) in layout.blocks.iter().enumerate() {
            assert_eq!(block.cards, counts[index]);
            assert_eq!(block.rows, rows_of(block.cards));
            for k in 0..block.cards {
                let area = tile_rect(&layout, index, k);
                assert!((area.width() - TILE_W).abs() < 1e-3);
                assert!((area.height() - TILE_H).abs() < 1e-3);
                assert!(area.left() >= MARGIN);
                assert!(area.right() <= CONTENT_RIGHT + 0.5);
                for other in (k + 1)..block.cards {
                    let next = tile_rect(&layout, index, other);
                    let apart = area.right() <= next.left() || area.bottom() <= next.top();
                    assert!(apart, "卡片必须零重叠: {area:?} / {next:?}");
                }
            }
            let last = tile_rect(&layout, index, block.cards - 1);
            assert!(last.bottom() <= next_block_top(&layout, index) + 0.5);
        }
        for pair in layout.blocks.windows(2) {
            let top = head_visual_top(pair[1].head);
            assert!(
                top >= pair[0].bottom() + SECTION_GAP - 1.0,
                "分组之间必须留足 24px: {} 对 {}",
                top,
                pair[0].bottom()
            );
        }
        assert_eq!(layout.height.round() - layout.foot_base, FOOT_TAIL);
    }

    fn next_block_top(layout: &Page, index: usize) -> f32 {
        match layout.blocks.get(index + 1) {
            Some(next) => head_visual_top(next.head),
            None => layout.height,
        }
    }

    #[test]
    fn empty_table_still_lays_out_a_header_and_footer() {
        let layout = page(&[]);
        assert!(layout.blocks.is_empty());
        assert!(layout.height >= layout.first_head_top + FOOT_GAP + FOOT_SIZE);
        assert!(layout.foot_base < layout.height);
        assert_eq!(layout.height, panel::min_height_4_3(CANVAS_W).round());
        let dense = page(&rows(&[60]));
        assert!(
            dense.height > panel::min_height_4_3(CANVAS_W),
            "60 条密集定数表必须自然超过 4:3 下限"
        );
    }
}
