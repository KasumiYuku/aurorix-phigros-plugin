use aurorix_render::skia_safe::Rect;

use crate::cards::panel;
use crate::cards::player;

use super::model::Group;

pub const CANVAS_W: f32 = 1680.0;

pub const MARGIN: f32 = 42.0;

pub const CONTENT_RIGHT: f32 = CANVAS_W - MARGIN;

pub const COLS: usize = 4;

pub const COL_GAP: f32 = 14.0;

pub const ROW_GAP: f32 = 12.0;

pub const TILE_H: f32 = 96.0;

pub const TILE_W: f32 = (CONTENT_RIGHT - MARGIN - (COLS - 1) as f32 * COL_GAP) / COLS as f32;

pub const HUD_SCALE: f32 = 0.79;

pub const HUD_VISUAL_TOP: f32 = 21.0;

pub const ASC: f32 = 0.78;

pub const DESC: f32 = 0.22;

pub const MID: f32 = 0.36;

pub const TITLE_SIZE: f32 = 42.0;

pub const TITLE_EN_SIZE: f32 = 15.0;

pub const TITLE_EN_GAP: f32 = 12.0;

pub const SUB_SIZE: f32 = 17.0;

pub const SUB_GAP: f32 = 12.0;

pub const DIVIDER_DROP: f32 = 20.0;

pub const ANCHOR_W: f32 = 36.0;

pub const ANCHOR_H: f32 = 2.5;

pub const STAT_TOP_DROP: f32 = 26.0;

pub const LABEL_SIZE: f32 = 15.0;

pub const VALUE_SIZE: f32 = 30.0;

pub const VALUE_GAP: f32 = 6.0;

pub const HEAD_BREATH: f32 = 26.0;

pub const HEAD_SIZE: f32 = 22.0;

pub const HEAD_TO_GRID: f32 = 12.0;

pub const SECTION_GAP: f32 = 22.0;

pub const FOOT_SIZE: f32 = 18.0;

pub const FOOT_GAP: f32 = 26.0;

pub const FOOT_TAIL: f32 = 20.0;

pub const LABEL_COUNT: usize = 4;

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
    let center = visual_top + HEAD_SIZE * (ASC - MID);
    Rect::from_xywh(
        MARGIN,
        (center - HEAD_SIZE / 2.0).round(),
        CONTENT_RIGHT - MARGIN,
        HEAD_SIZE,
    )
}

pub fn head_visual_top(row: Rect) -> f32 {
    (row.center_y() + HEAD_SIZE * MID).round() - HEAD_SIZE * ASC
}

pub fn stat_anchors() -> [f32; LABEL_COUNT] {
    let span = CONTENT_RIGHT - MARGIN;
    [
        MARGIN,
        MARGIN + span / 3.0,
        MARGIN + span * 2.0 / 3.0,
        CONTENT_RIGHT,
    ]
}

pub fn page(groups: &[Group]) -> Page {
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
    let first_head_top = (value_base + HEAD_BREATH).round();
    let mut blocks: Vec<Block> = Vec::with_capacity(groups.len());
    let mut next_top = first_head_top;
    for group in groups {
        let head = head_row(next_top);
        let grid_top = (head.bottom() + HEAD_TO_GRID).round();
        let rows = rows_of(group.cards.len());
        let block = Block {
            head,
            grid_top,
            cards: group.cards.len(),
            rows,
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
    use crate::cards::device_scale;
    use crate::cards::panel;
    use crate::cards::suggest::model::{Card, Request, SuggestKind};
    use crate::cards::suggest::tile;

    fn card(index: usize, kind: SuggestKind) -> Card {
        Card {
            song_id: format!("song{index}"),
            title: format!("Song {index}"),
            diff: String::from("IN"),
            constant: 15.8,
            gain: 0.01 + index as f64 * 0.0005,
            kind,
        }
    }

    fn request(counts: &[usize]) -> Request {
        let mut cards: Vec<Card> = Vec::new();
        let mut index = 0usize;
        for (slot, count) in counts.iter().enumerate() {
            for _ in 0..*count {
                let kind = match slot {
                    0 => SuggestKind::phi_push(99.4, true).expect("打满"),
                    1 => SuggestKind::acc_push(98.4, 98.5).expect("提准"),
                    _ => SuggestKind::entry(98.62, false, Some(99.1)).expect("进榜"),
                };
                cards.push(card(index, kind));
                index += 1;
            }
        }
        Request {
            cards,
            cutoff: 15.1042,
            phi_floor: 15.02,
            ..Request::default()
        }
    }

    #[test]
    fn canvas_is_full_scale_at_1680() {
        assert_eq!(CANVAS_W, 1680.0);
        assert_eq!(MARGIN, 42.0);
        assert!((TILE_W - 388.5).abs() < 1e-3, "4 列卡片宽必须 388.5: {TILE_W}");
        assert_eq!(COLS, 4);
        assert_eq!((CONTENT_RIGHT - MARGIN), 1596.0);
        let req = request(&[4, 8, 8]);
        let page = page(&req.groups());
        assert_eq!(
            device_scale(CANVAS_W as i32, page.height as i32),
            1.0,
            "1680 逻辑宽必须保持 device_scale 1.0"
        );
        for size in [
            TITLE_SIZE,
            TITLE_EN_SIZE,
            SUB_SIZE,
            LABEL_SIZE,
            VALUE_SIZE,
            HEAD_SIZE,
            FOOT_SIZE,
            tile::TITLE_SIZE,
            tile::DIFF_SIZE,
            tile::ACTION_SIZE,
            tile::SIDE_SIZE,
            tile::GAIN_SIZE,
            tile::PATH_SIZE,
        ] {
            assert!(size >= 14.0, "最小有效字号必须 >= 14px，实际 {size}");
        }
    }

    #[test]
    fn header_block_is_centred_on_the_hud() {
        let req = request(&[4]);
        let page = page(&req.groups());
        assert_eq!(page.hud.top(), HUD_VISUAL_TOP, "HUD 真实顶缘必须锁在 21px");
        assert!(
            page.hud.top() <= 24.0,
            "HUD 可见顶缘不得超过 24px: {}",
            page.hud.top()
        );
        let height = page.hud.height();
        assert!(
            (84.0..=90.0).contains(&height),
            "HUD 可见高必须收敛到 84..90px: {height}"
        );
        let centre = (page.title_top + page.sub_bottom) / 2.0;
        assert!(
            (centre - page.hud.center_y()).abs() <= 0.5,
            "标题块必须与 HUD 视觉中心同中线: {centre} 对 {}",
            page.hud.center_y()
        );
        let gap = (page.sub_base - SUB_SIZE * ASC) - (page.title_base + TITLE_SIZE * DESC);
        assert!((gap - SUB_GAP).abs() <= 0.5, "副标题净距必须 12px: {gap}");
        assert!(
            (page.divider_y - (page.hud.bottom() + DIVIDER_DROP)).abs() <= 0.5,
            "分割线必须等于 HUD 底缘 + 22"
        );
    }

    #[test]
    fn open_summary_band_keeps_symmetric_breathing() {
        let req = request(&[8]);
        let page = page(&req.groups());
        let label_top = page.label_base - LABEL_SIZE * ASC;
        let above = label_top - page.divider_y;
        assert!((above - 26.0).abs() <= 1.0, "统计区上净距必须 26px: {above}");
        let below = head_visual_top(page.blocks[0].head) - page.value_base;
        assert!(
            (below - 26.0).abs() <= 1.0,
            "引导头墨迹顶到数字底必须 26px: {below}"
        );
        assert!(
            (above - below).abs() <= 1.0,
            "摘要带上下净距必须对称: {above} 对 {below}"
        );
        let anchors = stat_anchors();
        assert_eq!(anchors[0], MARGIN);
        assert_eq!(anchors[LABEL_COUNT - 1], CONTENT_RIGHT);
        let steps: Vec<f32> = anchors.windows(2).map(|pair| pair[1] - pair[0]).collect();
        assert!(
            steps.iter().all(|step| (step - 532.0).abs() < 1e-3),
            "4 列必须等距铺满 1596px: {steps:?}"
        );
    }

    #[test]
    fn tiles_fill_four_columns_without_overlap() {
        let req = request(&[5, 8]);
        let groups = req.groups();
        let page = page(&groups);
        assert_eq!(page.blocks.len(), 2);
        for (index, block) in page.blocks.iter().enumerate() {
            assert_eq!(block.cards, groups[index].cards.len());
            assert_eq!(block.rows, rows_of(block.cards));
            let last_row = block.cards - 1;
            let last = tile_rect(&page, index, last_row);
            assert!(
                last.right() <= CONTENT_RIGHT + 0.5,
                "末张卡片不得越出右缘: {:?}",
                last
            );
            for k in 0..block.cards {
                let area = tile_rect(&page, index, k);
                assert!((area.width() - TILE_W).abs() < 1e-3);
                assert!((area.height() - TILE_H).abs() < 1e-3);
                assert!(area.left() >= MARGIN);
                assert!(area.right() <= CONTENT_RIGHT + 0.5);
                for other in (k + 1)..block.cards {
                    let next = tile_rect(&page, index, other);
                    let apart = area.right() <= next.left() || area.bottom() <= next.top();
                    assert!(apart, "卡片必须零重叠: {area:?} / {next:?}");
                }
            }
            let tail = tile_rect(&page, index, block.cards - 1);
            let first_of_row = tile_rect(&page, index, last_row - last_row % COLS);
            assert!(
                (first_of_row.left() - MARGIN).abs() < 1e-3,
                "末行必须左对齐首列"
            );
            assert!(tail.bottom() <= next_block_top(&page, index) + 0.5);
        }
        for pair in page.blocks.windows(2) {
            let top = head_visual_top(pair[1].head);
            assert!(
                top >= pair[0].bottom() + SECTION_GAP - 1.0,
                "分组之间必须留足 22px: {} 对 {}",
                top,
                pair[0].bottom()
            );
        }
        assert!(page.foot_base > page.blocks[page.blocks.len() - 1].bottom());
        let (left, right) = panel::footer_edges(MARGIN, CANVAS_W);
        assert_eq!((left, right), (42.0, 1638.0));
        assert_eq!(page.height.round() - page.foot_base, FOOT_TAIL);
    }

    fn next_block_top(page: &Page, index: usize) -> f32 {
        match page.blocks.get(index + 1) {
            Some(next) => next.head.top(),
            None => page.height,
        }
    }

    #[test]
    fn empty_request_still_lays_out_a_header_and_footer() {
        let page = page(&[]);
        assert!(page.blocks.is_empty());
        assert!(page.height >= page.first_head_top + FOOT_GAP + FOOT_SIZE);
        assert!(page.foot_base < page.height);
        assert_eq!(page.height, panel::min_height_4_3(CANVAS_W).round());
        assert_eq!(page.foot_base, (page.height - FOOT_TAIL).round());
    }
}
