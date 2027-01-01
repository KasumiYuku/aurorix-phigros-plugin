use aurorix_render::skia_safe::Rect;

use crate::cards::panel::{self, Anchor};
use crate::cards::player;

use super::model::Section;

pub const BAR_H: f32 = 8.0;

pub const GUIDE_H: f32 = 26.0;

pub const DIVIDER_DROP: f32 = 24.0;

pub const SUMMARY_DROP: f32 = 20.0;

pub const LABEL_BASE_DROP: f32 = 16.0;

pub const VALUE_BASE_DROP: f32 = 56.0;

pub const NUMBERS_BOTTOM: f32 = 64.0;

pub const BAR_TOP_DROP: f32 = 82.0;

pub const SECTION_DROP: f32 = 24.0;

pub const GRID_DROP: f32 = 14.0;

pub const SECTION_GAP: f32 = 22.0;

pub const FOOT_GAP: f32 = 34.0;

pub const FOOT_TAIL: f32 = 22.0;

pub const ANCHOR_W: f32 = 36.0;

pub const ANCHOR_H: f32 = 2.5;

pub const TITLE_SIZE: f32 = 44.0;

pub const TITLE_CAP: f32 = 0.72;

pub const TITLE_DESC: f32 = 8.0;

pub const TITLE_GAP: f32 = 14.0;

pub const SUB_LINE: f32 = 18.0;

pub const SUB_ASC: f32 = 13.0;

pub const SUB_DESC: f32 = 4.0;

pub const SUMMARY_COLS: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tier {
    pub cols: usize,
    pub canvas_w: f32,
    pub margin: f32,
    pub tile_h: f32,
    pub gap_x: f32,
    pub gap_y: f32,
    pub hud_scale: f32,
    pub max_total: usize,
}

pub const TIERS: [Tier; 3] = [
    Tier {
        cols: 5,
        canvas_w: 1680.0,
        margin: 42.0,
        tile_h: 78.0,
        gap_x: 12.0,
        gap_y: 10.0,
        hud_scale: 1.15,
        max_total: 80,
    },
    Tier {
        cols: 6,
        canvas_w: 1800.0,
        margin: 42.0,
        tile_h: 74.0,
        gap_x: 12.0,
        gap_y: 10.0,
        hud_scale: 1.17,
        max_total: 220,
    },
    Tier {
        cols: 7,
        canvas_w: 2040.0,
        margin: 44.0,
        tile_h: 72.0,
        gap_x: 10.0,
        gap_y: 10.0,
        hud_scale: 1.18,
        max_total: usize::MAX,
    },
];

impl Tier {
    pub fn content_w(&self) -> f32 {
        self.canvas_w - 2.0 * self.margin
    }

    pub fn right(&self) -> f32 {
        (self.canvas_w - self.margin).round()
    }

    pub fn step(&self) -> f32 {
        (self.content_w() + self.gap_x) / self.cols as f32
    }

    pub fn tile_w(&self) -> f32 {
        self.step() - self.gap_x
    }

    pub fn aspect(&self) -> f32 {
        self.tile_w() / self.tile_h
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Head {
    pub title_base: f32,
    pub sub_base: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Block {
    pub head: Rect,
    pub grid: Rect,
    pub rows: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub tier: Tier,
    pub hud: Rect,
    pub divider: Rect,
    pub summary: Rect,
    pub total_bar: Rect,
    pub blocks: Vec<Block>,
    pub head: Head,
    pub foot_base: f32,
    pub height: f32,
}

pub fn tier_for(total: usize) -> Tier {
    TIERS
        .iter()
        .copied()
        .find(|tier| total <= tier.max_total)
        .unwrap_or(TIERS[TIERS.len() - 1])
}

pub fn rows_of(count: usize, cols: usize) -> usize {
    count.div_ceil(cols.max(1)).max(1)
}

pub fn hud_bounds(tier: &Tier) -> Rect {
    let scale = tier.hud_scale;
    let sx = (tier.canvas_w - player::CALIB_WIDTH * scale).round();
    let mut left = f32::MAX;
    let mut top = f32::MAX;
    let mut right = f32::MIN;
    let mut bottom = f32::MIN;
    for part in [
        player::panel_rect(0.0),
        player::pill_rect(),
        player::avatar_window(),
    ] {
        let shifted = player::shift_rect(part, scale, sx, 0.0);
        left = left.min(shifted.left());
        top = top.min(shifted.top());
        right = right.max(shifted.right());
        bottom = bottom.max(shifted.bottom());
    }
    Rect::from_ltrb(left, top, right, bottom)
}

pub fn head_of(hud: Rect) -> Head {
    let cap = (TITLE_SIZE * TITLE_CAP).round();
    let height = cap + TITLE_DESC + TITLE_GAP + SUB_LINE;
    let top = (hud.center_y() - height / 2.0).round();
    Head {
        title_base: top + cap,
        sub_base: top + cap + TITLE_DESC + TITLE_GAP + SUB_ASC,
    }
}

pub fn tile_at(page: &Page, block: usize, index: usize) -> Rect {
    let Some(item) = page.blocks.get(block) else {
        return Rect::from_xywh(0.0, 0.0, 0.0, 0.0);
    };
    let col = (index % page.tier.cols) as f32;
    let row = (index / page.tier.cols) as f32;
    Rect::from_xywh(
        page.tier.margin + col * page.tier.step(),
        item.grid.top() + row * (page.tier.tile_h + page.tier.gap_y),
        page.tier.tile_w(),
        page.tier.tile_h,
    )
}

impl Page {
    pub fn new(sections: &[Section]) -> Self {
        let total: usize = sections.iter().map(Section::count).sum();
        let tier = tier_for(total);
        let hud = hud_bounds(&tier);
        let divider = Rect::from_xywh(
            tier.margin,
            (hud.bottom() + DIVIDER_DROP).round(),
            tier.content_w(),
            1.0,
        );
        let summary = Rect::from_xywh(
            tier.margin,
            (divider.top() + SUMMARY_DROP).round(),
            tier.content_w(),
            NUMBERS_BOTTOM,
        );
        let total_bar = Rect::from_xywh(
            tier.margin,
            (summary.top() + BAR_TOP_DROP).round(),
            tier.content_w(),
            BAR_H,
        );
        let mut blocks: Vec<Block> = Vec::with_capacity(sections.len());
        let mut y = total_bar.bottom() + SECTION_DROP;
        for section in sections {
            let head = Rect::from_xywh(tier.margin, y.round(), tier.content_w(), GUIDE_H);
            let rows = rows_of(section.count(), tier.cols);
            let grid = Rect::from_xywh(
                tier.margin,
                (head.bottom() + GRID_DROP).round(),
                tier.content_w(),
                rows as f32 * tier.tile_h + (rows as f32 - 1.0) * tier.gap_y,
            );
            blocks.push(Block { head, grid, rows });
            y = grid.bottom() + SECTION_GAP;
        }
        let last = blocks
            .last()
            .map(|block| block.grid.bottom())
            .unwrap_or(total_bar.bottom());
        let content_foot = (last + FOOT_GAP).round();
        let height =
            panel::finalize_height(tier.canvas_w, content_foot + FOOT_TAIL).round();
        Self {
            tier,
            hud,
            divider,
            summary,
            total_bar,
            blocks,
            head: head_of(hud),
            foot_base: (height - FOOT_TAIL).round(),
            height,
        }
    }

    pub fn numbers_bottom(&self) -> f32 {
        self.summary.top() + NUMBERS_BOTTOM
    }

    pub fn summary_anchor(&self, index: usize) -> (f32, Anchor) {
        match index {
            0 => (self.tier.margin.round(), Anchor::Left),
            last if last + 1 == SUMMARY_COLS => (self.tier.right(), Anchor::Right),
            _ => (
                (self.tier.margin + self.tier.content_w() * index as f32 / 4.0).round(),
                Anchor::Center,
            ),
        }
    }

    pub fn size(&self) -> (i32, i32) {
        (
            self.tier.canvas_w.round() as i32,
            self.height.round() as i32,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::list::model::{group, Grouping, Row};
    use crate::cards::list::tile;

    fn row(index: usize) -> Row {
        Row {
            song_id: format!("Song{index}"),
            title: format!("Song {index}"),
            difficulty: String::from("IN"),
            constant: 16.9 - index as f64 * 0.01,
            has_constant: true,
            score: 1_000_000 - index as i32 * 300,
            acc: 99.5,
            grade: String::from("V"),
            rating: 16.2,
            rank: index as i32 + 1,
            push: None,
        }
    }

    fn sections(count: usize) -> Vec<Section> {
        group((0..count).map(row).collect(), Grouping::Constant)
    }

    #[test]
    fn tiers_follow_the_row_count_and_cap_long_pages() {
        for (count, cols, width) in [
            (4_usize, 5_usize, 1680.0_f32),
            (80, 5, 1680.0),
            (81, 6, 1800.0),
            (200, 6, 1800.0),
            (221, 7, 2040.0),
            (450, 7, 2040.0),
        ] {
            let page = Page::new(&sections(count));
            assert_eq!(page.tier.cols, cols, "{count} 条的列数不对");
            assert_eq!(page.tier.canvas_w, width, "{count} 条的画布宽不对");
            let (width, height) = page.size();
            let scale = crate::cards::device_scale(width, height);
            if height <= 3400 {
                assert_eq!(
                    scale, 1.0,
                    "{count} 条短图必须保持 device_scale 1.0（{width}x{height}）"
                );
            } else {
                assert!(
                    scale < 1.0,
                    "{count} 条长图必须触发安全缩放（{width}x{height}）"
                );
                let (out_w, out_h) = crate::cards::device_size(width, height);
                assert!(out_w <= 1540, "{count} 条长图输出宽越界: {out_w}");
                assert!(out_h <= 6400, "{count} 条长图输出高越界: {out_h}");
            }
            assert!(
                (3.4..=4.4).contains(&page.tier.aspect()),
                "{count} 条小卡长宽比越界，实际 {}",
                page.tier.aspect()
            );
            assert!(
                (page.tier.content_w() - (page.tier.step() * cols as f32 - page.tier.gap_x)).abs()
                    <= 0.5
            );
        }
        assert_eq!(rows_of(0, 7), 1);
        assert_eq!(rows_of(15, 7), 3);
    }

    #[test]
    fn worst_case_still_fits_the_clarity_budget() {
        let worst: Vec<Section> = (0..17)
            .map(|index| Section {
                label: format!("LV {}", 16 - index),
                items: (0..30).map(|slot| row(index * 30 + slot)).collect(),
            })
            .collect();
        let total: usize = worst.iter().map(Section::count).sum();
        assert_eq!(total, 510);
        let page = Page::new(&worst);
        let (width, height) = page.size();
        assert_eq!(width, 2040);
        assert_eq!(page.tier.cols, 7);
        let scale = crate::cards::device_scale(width, height);
        assert!(scale < 1.0, "510 条长图必须触发安全缩放");
        assert!(
            (scale - 1540.0 / 2040.0).abs() < 1e-6,
            "510 条长图按 1540 宽封顶，实际 {scale}"
        );
        let (out_w, out_h) = crate::cards::device_size(width, height);
        assert!(out_w <= 1540, "长图输出宽越界: {out_w}");
        assert!(out_h <= 6400, "长图输出高越界: {out_h}");
        assert!((width as f64 * height as f64) < 18_000_000.0);
        let four_hundred = Page::new(&sections(400));
        let (w400, h400) = four_hundred.size();
        assert!(
            (w400 as f64 * h400 as f64) < 14_000_000.0,
            "400 条总像素必须压到 14MP 以内，实际 {w400}x{h400}"
        );
    }

    #[test]
    fn tiles_stay_inside_their_block_and_never_collide() {
        let page = Page::new(&sections(200));
        let cols = page.tier.cols;
        for (block_index, block) in page.blocks.iter().enumerate() {
            for slot in 0..block.rows * cols {
                let tile = tile_at(&page, block_index, slot);
                assert!((tile.width() - page.tier.tile_w()).abs() <= 0.01);
                assert_eq!(tile.height(), page.tier.tile_h);
                assert!(tile.left() >= page.tier.margin - 0.5);
                assert!(tile.right() <= page.tier.right() + 0.5);
                assert!(tile.top() >= block.grid.top() - 0.5);
                assert!(tile.bottom() <= block.grid.bottom() + 0.5);
                if slot > 0 {
                    let other = tile_at(&page, block_index, slot - 1);
                    assert!(!tile.intersects(other), "相邻小卡不得重叠");
                }
            }
            assert_eq!(tile_at(&page, block_index, 0).left(), page.tier.margin);
            assert!(
                (tile_at(&page, block_index, cols - 1).right() - page.tier.right()).abs() <= 0.5,
                "首行必须撑满整幅内容宽"
            );
        }
    }

    #[test]
    fn tile_slots_never_overlap_at_every_tier() {
        for count in [4_usize, 150, 400] {
            let page = Page::new(&sections(count));
            let tile = tile_at(&page, 0, 0);
            let side = tile::thumb_side(tile);
            let thumb = Rect::from_xywh(
                tile.left() + tile::PAD,
                (tile.center_y() - side / 2.0).round(),
                side,
                side,
            );
            let text_left = thumb.right() + tile::THUMB_GAP;
            assert!(thumb.left() > tile.left());
            assert!(
                text_left + 60.0 < tile.right() - tile::PAD,
                "{count} 条：缩略图右侧可用文字宽度不足"
            );
            assert!(thumb.height() <= tile.height() - 12.0, "缩略图不得溢出小卡");
            assert!(
                tile.top() + tile::SUB_DROP <= tile.bottom() - 2.0,
                "定数/准度行不得溢出小卡"
            );
        }
    }

    #[test]
    fn header_stack_keeps_its_breathing_room() {
        let page = Page::new(&sections(25));
        assert!(
            page.divider.top() >= page.hud.bottom() + 22.0,
            "HUD 与判定线必须留 >=22px"
        );
        assert!(
            page.total_bar.top() >= page.numbers_bottom() + 16.0,
            "摘要数字与总进度条必须留 >=16px"
        );
        let first = page.blocks.first().expect("至少一个分组");
        assert!(
            first.head.top() >= page.total_bar.bottom() + 22.0,
            "总进度条与引导头必须留 >=22px"
        );
        assert!(first.grid.top() > first.head.bottom(), "引导头与小卡区不得重叠");
        let head = page.head;
        let gap = (head.sub_base - SUB_ASC) - (head.title_base + TITLE_DESC);
        assert!(gap >= 14.0, "主副标题净距必须 >=14px，实际 {gap}");
        let centre = (head.title_base - TITLE_SIZE * TITLE_CAP + head.sub_base + SUB_DESC) / 2.0;
        assert!(
            (centre - page.hud.center_y()).abs() < 6.0,
            "标题块中心必须对齐 HUD 中线，实际 {centre} vs {}",
            page.hud.center_y()
        );
        assert_eq!(
            crate::cards::panel::footer_edges(page.tier.margin, page.tier.canvas_w),
            (page.tier.margin, page.tier.canvas_w - page.tier.margin)
        );
        let content_foot = page.blocks.last().unwrap().grid.bottom() + FOOT_GAP;
        assert!(page.foot_base >= content_foot, "页脚不得压住内容");
        assert_eq!(page.foot_base, (page.height - FOOT_TAIL).round());
        assert_eq!(
            page.height,
            panel::finalize_height(page.tier.canvas_w, content_foot + FOOT_TAIL).round()
        );
    }

    #[test]
    fn sparse_list_keeps_four_by_three_floor_and_dense_list_grows() {
        let sparse = Page::new(&sections(1));
        assert_eq!(sparse.height, panel::min_height_4_3(sparse.tier.canvas_w).round());
        assert_eq!(sparse.foot_base, (sparse.height - FOOT_TAIL).round());
        let dense = Page::new(&sections(400));
        assert!(dense.height > panel::min_height_4_3(dense.tier.canvas_w));
        assert!(dense.foot_base > dense.blocks.last().unwrap().grid.bottom());
    }
}
