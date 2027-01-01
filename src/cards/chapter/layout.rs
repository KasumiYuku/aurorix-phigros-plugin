use aurorix_render::skia_safe::Rect;

use crate::cards::panel;
use crate::cards::player;

pub const CANVAS_W: f32 = 1680.0;

pub const MARGIN: f32 = 42.0;

pub const CONTENT_W: f32 = CANVAS_W - 2.0 * MARGIN;

pub const RIGHT: f32 = CANVAS_W - MARGIN;

pub const HUD_SCALE: f32 = 1.15;

pub const COLS: usize = 5;

pub const CARD_W: f32 = 308.0;

pub const CARD_H: f32 = 164.0;

pub const COL_GAP: f32 = 14.0;

pub const ROW_GAP: f32 = 14.0;

pub const CARD_PAD: f32 = 12.0;

pub const CARD_RADIUS: f32 = 4.0;

pub const CARD_BAR_H: f32 = 5.5;

pub const NAME_DROP: f32 = 58.0;

pub const BAR_DROP: f32 = 46.0;

pub const STAT_DROP: f32 = 21.0;

pub const STAT_SPRITE: f32 = 20.0;

pub const STAT_GAP: f32 = 4.0;

pub const STAT_COUNT_W: f32 = 34.0;

pub const STAT_LABEL_W: f32 = 28.0;

pub const STAT_LABEL_GAP: f32 = 4.0;

pub const HONOR: f32 = 24.0;

pub const HONOR_INSET: f32 = 10.0;

pub const SCRIM_FROM: f32 = 0.22;

pub const DIVIDER_DROP: f32 = 24.0;

pub const TITLE_CAP: f32 = 0.72;

pub const TITLE_DESC: f32 = 8.0;

pub const TITLE_GAP: f32 = 20.0;

pub const SUB_LINE: f32 = 18.0;

pub const SUB_ASC: f32 = 13.0;

pub const SUB_DESC: f32 = 4.0;

pub const ANCHOR_W: f32 = 36.0;

pub const ANCHOR_H: f32 = 2.5;

pub const SUMMARY_DROP: f32 = 20.0;

pub const LABEL_BASE_DROP: f32 = 16.0;

pub const VALUE_BASE_DROP: f32 = 56.0;

pub const NUMBERS_BOTTOM_DROP: f32 = 64.0;

pub const BAR_TOP_DROP: f32 = 82.0;

pub const BAR_H: f32 = 8.0;

pub const SECTION_DROP: f32 = 24.0;

pub const GUIDE_H: f32 = 26.0;

pub const GRID_DROP: f32 = 16.0;

pub const FOOT_GAP: f32 = 40.0;

pub const FOOT_TAIL: f32 = 22.0;

pub const ALIGN_LEFT: u8 = 0;

pub const ALIGN_CENTER: u8 = 1;

pub const ALIGN_RIGHT: u8 = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Head {
    pub title_base: f32,
    pub sub_base: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StatCell {
    pub sprite: Rect,
    pub text: Rect,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CardParts {
    pub card: Rect,
    pub name: Rect,
    pub bar: Rect,
    pub stats: [StatCell; 4],
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Page {
    pub hud: Rect,
    pub divider: Rect,
    pub summary: Rect,
    pub total_bar: Rect,
    pub section: Rect,
    pub grid: Rect,
    pub foot_base: f32,
    pub height: f32,
}

pub fn hud_bounds() -> Rect {
    let scale = HUD_SCALE;
    let sx = (CANVAS_W - player::CALIB_WIDTH * scale).round();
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

pub fn rows(count: usize) -> i32 {
    if count == 0 {
        return 1;
    }
    (count as i32 + COLS as i32 - 1) / COLS as i32
}

pub fn grid_height(count: usize) -> f32 {
    let rows = rows(count).max(1) as f32;
    rows * CARD_H + (rows - 1.0) * ROW_GAP
}

pub fn card_at(page: &Page, index: usize) -> Rect {
    let col = (index % COLS) as f32;
    let row = (index / COLS) as f32;
    Rect::from_xywh(
        MARGIN + col * (CARD_W + COL_GAP),
        page.grid.top() + row * (CARD_H + ROW_GAP),
        CARD_W,
        CARD_H,
    )
}

pub fn card_rect(index: usize, count: usize) -> Rect {
    if index >= count.max(1) {
        return Rect::from_xywh(0.0, 0.0, 0.0, 0.0);
    }
    card_at(&Page::new(count), index)
}

pub fn name_base(card: Rect) -> f32 {
    (card.bottom() - NAME_DROP).round()
}

pub fn honor_rect(card: Rect) -> Rect {
    Rect::from_xywh(
        (card.right() - HONOR_INSET - HONOR).round(),
        (card.top() + HONOR_INSET).round(),
        HONOR,
        HONOR,
    )
}

pub fn card_parts(card: Rect) -> CardParts {
    let inner_left = (card.left() + CARD_PAD).round();
    let inner_right = (card.right() - CARD_PAD).round();
    let span = inner_right - inner_left;
    let bar = Rect::from_xywh(
        inner_left,
        (card.bottom() - BAR_DROP).round(),
        span,
        CARD_BAR_H,
    );
    let center_y = (card.bottom() - STAT_DROP).round();
    let widths = [
        STAT_SPRITE + STAT_GAP + STAT_COUNT_W,
        STAT_SPRITE + STAT_GAP + STAT_COUNT_W,
        STAT_SPRITE + STAT_GAP + STAT_COUNT_W,
        STAT_LABEL_W + STAT_LABEL_GAP + STAT_COUNT_W,
    ];
    let mut stats = [StatCell::default(); 4];
    for (index, cell) in stats.iter_mut().enumerate() {
        let width = widths[index];
        let x = (inner_left + (span - width) * index as f32 / 3.0).round();
        let icon_w = if index == 3 {
            STAT_LABEL_W
        } else {
            STAT_SPRITE
        };
        let gap = if index == 3 { STAT_LABEL_GAP } else { STAT_GAP };
        let top = (center_y - STAT_SPRITE / 2.0).round();
        cell.sprite = Rect::from_xywh(x, top, icon_w, STAT_SPRITE);
        cell.text = Rect::from_xywh((x + icon_w + gap).round(), top, STAT_COUNT_W, STAT_SPRITE);
    }
    CardParts {
        card,
        name: Rect::from_ltrb(inner_left, card.top(), inner_right, card.bottom()),
        bar,
        stats,
    }
}

impl Page {
    pub fn new(count: usize) -> Self {
        let hud = hud_bounds();
        let divider = Rect::from_xywh(
            MARGIN,
            (hud.bottom() + DIVIDER_DROP).round(),
            CONTENT_W,
            1.0,
        );
        let summary = Rect::from_xywh(
            MARGIN,
            (divider.top() + SUMMARY_DROP).round(),
            CONTENT_W,
            NUMBERS_BOTTOM_DROP,
        );
        let total_bar = Rect::from_xywh(
            MARGIN,
            (summary.top() + BAR_TOP_DROP).round(),
            CONTENT_W,
            BAR_H,
        );
        let section = Rect::from_xywh(
            MARGIN,
            (total_bar.bottom() + SECTION_DROP).round(),
            CONTENT_W,
            GUIDE_H,
        );
        let grid = Rect::from_xywh(
            MARGIN,
            section.bottom() + GRID_DROP,
            CONTENT_W,
            grid_height(count),
        );
        let content_foot = grid.bottom() + FOOT_GAP;
        let height = panel::finalize_height(CANVAS_W, content_foot + FOOT_TAIL).round();
        Self {
            hud,
            divider,
            summary,
            total_bar,
            section,
            grid,
            foot_base: (height - FOOT_TAIL).round(),
            height,
        }
    }

    pub fn numbers_bottom(&self) -> f32 {
        self.summary.top() + NUMBERS_BOTTOM_DROP
    }

    pub fn head(&self, title_size: f32) -> Head {
        let cap = (title_size * TITLE_CAP).round();
        let height = cap + TITLE_GAP + SUB_LINE;
        let top = (self.hud.center_y() - height / 2.0).round();
        Head {
            title_base: top + cap,
            sub_base: top + cap + TITLE_GAP + SUB_ASC,
        }
    }

    pub fn title_base(&self, size: f32) -> f32 {
        self.head(size).title_base
    }

    pub fn summary_anchor(&self, index: usize) -> (f32, u8) {
        match index {
            0 => (MARGIN.round(), ALIGN_LEFT),
            4 => (RIGHT.round(), ALIGN_RIGHT),
            _ => (
                (MARGIN + CONTENT_W * index as f32 / 4.0).round(),
                ALIGN_CENTER,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> Page {
        Page::new(35)
    }

    #[test]
    fn header_stack_keeps_its_breathing_room() {
        let page = page();
        assert!(
            page.divider.top() >= page.hud.bottom() + 22.0,
            "HUD 与判定线必须留 >=22px"
        );
        assert!(
            page.total_bar.top() >= page.numbers_bottom() + 16.0,
            "摘要数字与总进度条必须留 >=16px"
        );
        assert!(
            page.section.top() >= page.total_bar.bottom() + 22.0,
            "总进度条与引导头必须留 >=22px"
        );
        assert!(page.summary.top() > page.divider.bottom());
        assert!(page.grid.top() > page.section.bottom());
        assert_eq!(page.total_bar.width(), CONTENT_W);
        let head = page.head(48.0);
        let gap = (head.sub_base - SUB_ASC) - (head.title_base + TITLE_DESC);
        assert!(gap >= 12.0, "主副标题净距必须 >=12px，实际 {gap}");
        let block_center =
            ((head.title_base - 48.0 * TITLE_CAP) + (head.sub_base + SUB_DESC)) / 2.0;
        assert!(
            (block_center - page.hud.center_y()).abs() <= 4.0,
            "标题块中心必须对齐 HUD 中线"
        );
        let (left, _) = page.summary_anchor(0);
        let (right, align) = page.summary_anchor(4);
        assert_eq!((left, right, align), (MARGIN, RIGHT, ALIGN_RIGHT));
    }

    #[test]
    fn grid_is_five_columns_and_scale_is_one() {
        let page = page();
        assert_eq!(COLS, 5);
        assert_eq!(rows(35), 7);
        assert_eq!(grid_height(35), 7.0 * CARD_H + 6.0 * ROW_GAP);
        let ratio = CARD_W / CARD_H;
        assert!(
            (1.82..=1.94).contains(&ratio),
            "卡片比例必须贴近曲绘，实际 {ratio}"
        );
        for index in 0..35 {
            let card = card_at(&page, index);
            assert_eq!((card.width(), card.height()), (CARD_W, CARD_H));
            assert!(card.left() >= MARGIN && card.right() <= RIGHT);
            assert!(card.top() >= page.grid.top() && card.bottom() <= page.grid.bottom() + 1.0);
        }
        assert_eq!(card_at(&page, 30).left(), MARGIN);
        assert_eq!(card_at(&page, 34).left(), card_at(&page, 4).left());
        assert_eq!(
            crate::cards::device_scale(CANVAS_W as i32, page.height.round() as i32),
            1.0
        );
        assert!((1.0..=1.10).contains(&(CANVAS_W / page.height)));
    }

    #[test]
    fn cover_fills_the_card_and_inner_slots_never_collide() {
        let page = page();
        let card = card_at(&page, 7);
        let parts = card_parts(card);
        assert_eq!(parts.name.left(), card.left() + CARD_PAD);
        assert_eq!(parts.name.right(), card.right() - CARD_PAD);
        let progress = Rect::from_xywh(
            (card.right() - CARD_PAD - 90.0).round(),
            name_base(card) - 18.0,
            90.0,
            22.0,
        );
        assert!(
            progress.left() > parts.name.left(),
            "章节名与进度数字不得重叠"
        );
        assert!(parts.bar.top() > name_base(card));
        for cell in &parts.stats {
            assert!(!cell.sprite.intersects(cell.text), "精灵与数字不得相交");
            assert!(cell.text.right() <= card.right() - CARD_PAD + 1.0);
            assert!(cell.sprite.left() >= card.left() + CARD_PAD - 1.0);
            assert!(cell.sprite.top() > parts.bar.bottom());
        }
        let honor = honor_rect(card);
        assert!(honor.right() <= card.right() && honor.top() >= card.top());
        assert!(!honor.intersects(parts.bar));
        assert_eq!(
            crate::cards::panel::footer_edges(MARGIN, CANVAS_W),
            (42.0, 1638.0)
        );
        assert!(page.foot_base >= page.grid.bottom() + FOOT_GAP, "页脚不得压住章节网格");
        assert_eq!(page.foot_base, (page.height - FOOT_TAIL).round());
    }

    #[test]
    fn sparse_chapter_keeps_four_by_three_floor_and_dense_chapter_grows() {
        let sparse = Page::new(1);
        assert_eq!(sparse.height, panel::min_height_4_3(CANVAS_W).round());
        assert_eq!(sparse.foot_base, (sparse.height - FOOT_TAIL).round());
        let dense = Page::new(35);
        assert!(dense.height > panel::min_height_4_3(CANVAS_W));
        assert!(dense.foot_base > dense.grid.bottom());
    }
}
