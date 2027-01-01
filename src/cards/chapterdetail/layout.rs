use aurorix_render::skia_safe::Rect;

use crate::cards::panel;
use crate::cards::player;

pub const CANVAS_W: f32 = 1400.0;

pub const MARGIN: f32 = 44.0;

pub const CONTENT_W: f32 = CANVAS_W - 2.0 * MARGIN;

pub const X0: f32 = 60.0;

pub const RIGHT: f32 = 1340.0;

pub const HUD_SCALE: f32 = CANVAS_W / player::CALIB_WIDTH;

pub const HERO_GAP: f32 = 28.0;

pub const HERO_H: f32 = 254.0;

pub const COVER_W: f32 = 480.0;

pub const INFO_GAP: f32 = 24.0;

pub const TABLE_GAP: f32 = 32.0;

pub const GUIDE_H: f32 = 26.0;

pub const HEAD_ROW_GAP: f32 = 8.0;

pub const HEAD_ROW_H: f32 = 32.0;

pub const ROWS_GAP: f32 = 4.0;

pub const ROW_H: f32 = 68.0;

pub const TOTAL_GAP: f32 = 10.0;

pub const TOTAL_H: f32 = 52.0;

pub const FOOT_GAP: f32 = 40.0;

pub const FOOT_TAIL: f32 = 22.0;

pub const SONG_W: f32 = 440.0;

pub const DIFF_W: f32 = 210.0;

pub const DIFF_COLS: usize = 4;

pub const THUMB_W: f32 = 72.0;

pub const THUMB_H: f32 = 44.0;

pub const THUMB_GAP: f32 = 14.0;

pub const CELL_BLOCK: f32 = 158.0;

pub const CELL_TEXT_W: f32 = 114.0;

pub const CELL_GAP: f32 = 10.0;

pub const CELL_SPRITE: f32 = 32.0;

pub const SPRITE: f32 = 24.0;

pub const SLOT_GAP: f32 = 8.0;

pub const COUNT_W: f32 = 40.0;

pub const STRIP_H: f32 = 30.0;

pub const BAR_H: f32 = 5.0;

pub const BAR_GAP: f32 = 10.0;

pub const TIER_SLOTS: usize = 7;

pub const CHIP_W: f32 = 54.0;

pub const CHIP_H: f32 = 24.0;

pub const EYEBROW_BASE: f32 = 15.0;

pub const NAME_BASE: f32 = 62.0;

pub const RULE_DROP: f32 = 98.0;

pub const KPI_TOP: f32 = 115.0;

pub const KPI_LABEL_BASE: f32 = 14.0;

pub const KPI_VALUE_BASE: f32 = 48.0;

pub const STRIP_DROP: f32 = 45.0;

pub const ALIGN_LEFT: u8 = 0;

pub const ALIGN_CENTER: u8 = 1;

pub const ALIGN_RIGHT: u8 = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TierSlot {
    pub slot: Rect,
    pub sprite: Rect,
    pub count: Rect,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CellParts {
    pub text: Rect,
    pub sprite: Rect,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Page {
    pub head: Rect,
    pub hud: Rect,
    pub hero: Rect,
    pub cover: Rect,
    pub info: Rect,
    pub table_guide: Rect,
    pub table_head: Rect,
    pub rows: Rect,
    pub total: Rect,
    pub foot_base: f32,
    pub height: f32,
}

pub fn hud_bounds() -> Rect {
    let scale = HUD_SCALE;
    let sx = (CANVAS_W - player::CALIB_WIDTH * scale).round();
    let mut out = Rect::from_xywh(0.0, 0.0, 0.0, 0.0);
    for part in [
        player::panel_rect(0.0),
        player::pill_rect(),
        player::avatar_window(),
    ] {
        let shifted = player::shift_rect(part, scale, sx, 0.0);
        let left = if out.width() <= 0.0 {
            shifted.left()
        } else {
            out.left().min(shifted.left())
        };
        let top = if out.height() <= 0.0 {
            shifted.top()
        } else {
            out.top().min(shifted.top())
        };
        let right = if out.width() <= 0.0 {
            shifted.right()
        } else {
            out.right().max(shifted.right())
        };
        let bottom = if out.height() <= 0.0 {
            shifted.bottom()
        } else {
            out.bottom().max(shifted.bottom())
        };
        out = Rect::from_ltrb(left, top, right, bottom);
    }
    out
}

pub fn row_boxes(left: f32, width: f32, right: f32, left_w: f32, right_w: f32) -> (Rect, Rect) {
    let lw = left_w.max(0.0).min(width.max(0.0));
    let rw = right_w.max(0.0).min(width.max(0.0));
    let first = Rect::from_xywh(left.round(), 0.0, lw.round(), 1.0);
    let second = Rect::from_xywh((right - rw).round(), 0.0, rw.round(), 1.0);
    (first, second)
}

impl Page {
    pub fn new(songs: usize) -> Self {
        let hud = hud_bounds();
        let head = Rect::from_xywh(0.0, 0.0, CANVAS_W, hud.bottom());
        let hero = Rect::from_xywh(MARGIN, hud.bottom() + HERO_GAP, CONTENT_W, HERO_H);
        let cover = Rect::from_xywh(hero.left(), hero.top(), COVER_W, HERO_H);
        let info = Rect::from_xywh(
            cover.right() + INFO_GAP,
            hero.top(),
            CONTENT_W - COVER_W - INFO_GAP,
            HERO_H,
        );
        let table_guide = Rect::from_xywh(MARGIN, hero.bottom() + TABLE_GAP, CONTENT_W, GUIDE_H);
        let table_head = Rect::from_xywh(
            MARGIN,
            table_guide.bottom() + HEAD_ROW_GAP,
            CONTENT_W,
            HEAD_ROW_H,
        );
        let rows = Rect::from_xywh(
            MARGIN,
            table_head.bottom() + ROWS_GAP,
            CONTENT_W,
            songs.max(1) as f32 * ROW_H,
        );
        let total = Rect::from_xywh(X0, rows.bottom() + TOTAL_GAP, RIGHT - X0, TOTAL_H);
        let content_foot = total.bottom() + FOOT_GAP;
        let height = panel::finalize_height(CANVAS_W, content_foot + FOOT_TAIL).round();
        Self {
            head,
            hud,
            hero,
            cover,
            info,
            table_guide,
            table_head,
            rows,
            total,
            foot_base: (height - FOOT_TAIL).round(),
            height,
        }
    }

    pub fn head_baseline(&self, size: f32) -> f32 {
        (self.hud.center_y() + size * 0.36).round()
    }

    pub fn eyebrow_base(&self) -> f32 {
        (self.info.top() + EYEBROW_BASE).round()
    }

    pub fn name_base(&self) -> f32 {
        (self.info.top() + NAME_BASE).round()
    }

    pub fn rule(&self) -> Rect {
        Rect::from_xywh(
            self.info.left(),
            (self.info.top() + RULE_DROP).round(),
            self.info.width(),
            1.0,
        )
    }

    pub fn anchor(&self) -> Rect {
        Rect::from_xywh(
            self.info.left(),
            (self.rule().top() - 1.25).round(),
            36.0,
            2.5,
        )
    }

    pub fn kpi_cols(&self) -> [Rect; 3] {
        let width = (self.info.width() / 3.0).floor();
        let mut out = [Rect::from_xywh(0.0, 0.0, 0.0, 0.0); 3];
        for (index, slot) in out.iter_mut().enumerate() {
            *slot = Rect::from_xywh(
                self.info.left() + width * index as f32,
                (self.info.top() + KPI_TOP).round(),
                width,
                48.0,
            );
        }
        out
    }

    pub fn kpi_anchor(&self, index: usize) -> (f32, u8) {
        match index {
            0 => (self.info.left().round(), ALIGN_LEFT),
            1 => (self.info.center_x().round(), ALIGN_CENTER),
            _ => (self.info.right().round(), ALIGN_RIGHT),
        }
    }

    pub fn kpi_label_base(&self, col: Rect) -> f32 {
        (col.top() + KPI_LABEL_BASE).round()
    }

    pub fn kpi_value_base(&self, col: Rect) -> f32 {
        (col.top() + KPI_VALUE_BASE).round()
    }

    pub fn strip(&self) -> Rect {
        Rect::from_xywh(
            self.info.left(),
            (self.info.bottom() - STRIP_DROP).round(),
            self.info.width(),
            STRIP_H,
        )
    }

    pub fn bar(&self) -> Rect {
        Rect::from_xywh(
            self.info.left(),
            (self.info.bottom() - BAR_H).round(),
            self.info.width(),
            BAR_H,
        )
    }

    pub fn tier_slots(&self) -> [TierSlot; TIER_SLOTS] {
        let strip = self.strip();
        let group = SPRITE + SLOT_GAP + COUNT_W;
        let span = (strip.width() - group).max(0.0);
        let step = span / (TIER_SLOTS - 1) as f32;
        let center_y = strip.center_y();
        let top = (center_y - SPRITE / 2.0).round();
        let mut out = [TierSlot::default(); TIER_SLOTS];
        for (index, slot) in out.iter_mut().enumerate() {
            let left = (strip.left() + step * index as f32).round();
            let sprite = Rect::from_xywh(left, top, SPRITE, SPRITE);
            *slot = TierSlot {
                slot: Rect::from_xywh(left, strip.top(), group, strip.height()),
                sprite,
                count: Rect::from_xywh((left + SPRITE + SLOT_GAP).round(), top, COUNT_W, SPRITE),
            };
        }
        out
    }
}

pub fn diff_cols() -> [(f32, f32); DIFF_COLS] {
    let mut out = [(0.0, 0.0); DIFF_COLS];
    for (index, slot) in out.iter_mut().enumerate() {
        let left = X0 + SONG_W + DIFF_W * index as f32;
        *slot = (left, left + DIFF_W);
    }
    out
}

pub fn col_cx(index: usize) -> f32 {
    let cols = diff_cols();
    let (left, right) = cols[index.min(cols.len() - 1)];
    ((left + right) / 2.0).round()
}

pub fn song_col() -> (f32, f32) {
    (X0, X0 + SONG_W)
}

pub fn rows_area(page: &Page, row: usize) -> Rect {
    Rect::from_xywh(
        page.rows.left(),
        (page.rows.top() + ROW_H * row as f32).round(),
        page.rows.width(),
        ROW_H,
    )
}

pub fn thumb_rect(row_top: f32) -> Rect {
    Rect::from_xywh(
        X0,
        (row_top + (ROW_H - THUMB_H) / 2.0).round(),
        THUMB_W,
        THUMB_H,
    )
}

pub fn song_text_x() -> f32 {
    X0 + THUMB_W + THUMB_GAP
}

pub fn chip_rect(page: &Page, index: usize) -> Rect {
    Rect::from_xywh(
        (col_cx(index) - CHIP_W / 2.0).round(),
        (page.table_head.center_y() - CHIP_H / 2.0).round(),
        CHIP_W,
        CHIP_H,
    )
}

pub fn header_label_base(page: &Page, size: f32) -> f32 {
    (page.table_head.center_y() + size * 0.36).round()
}

pub fn cell_area(page: &Page, index: usize, row: usize) -> Rect {
    let cols = diff_cols();
    let (left, right) = cols[index.min(cols.len() - 1)];
    Rect::from_xywh(
        left.round(),
        (page.rows.top() + ROW_H * row as f32).round(),
        (right - left).round(),
        ROW_H,
    )
}

pub fn cell_parts(page: &Page, index: usize, row: usize) -> CellParts {
    let area = cell_area(page, index, row);
    let left = (area.center_x() - CELL_BLOCK / 2.0).round();
    CellParts {
        text: Rect::from_xywh(left, area.top(), CELL_TEXT_W, ROW_H),
        sprite: Rect::from_xywh(
            (left + CELL_TEXT_W + CELL_GAP).round(),
            (area.center_y() - CELL_SPRITE / 2.0).round(),
            CELL_SPRITE,
            CELL_SPRITE,
        ),
    }
}

pub fn row_rule(page: &Page, row: usize) -> Rect {
    Rect::from_xywh(
        X0,
        (page.rows.top() + ROW_H * (row + 1) as f32).round(),
        RIGHT - X0,
        1.0,
    )
}

pub fn total_area(page: &Page, index: usize) -> Rect {
    let cols = diff_cols();
    let (left, right) = cols[index.min(cols.len() - 1)];
    Rect::from_xywh(
        left.round(),
        page.total.top(),
        (right - left).round(),
        page.total.height(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> Page {
        Page::new(12)
    }

    fn inside(outer: Rect, inner: Rect) -> bool {
        inner.left() >= outer.left()
            && inner.right() <= outer.right()
            && inner.top() >= outer.top()
            && inner.bottom() <= outer.bottom()
    }

    #[test]
    fn hud_never_touches_the_hero() {
        let page = page();
        let gap = page.hero.top() - page.hud.bottom();
        assert!(
            gap >= 24.0,
            "HUD 底边到 Hero 顶边必须留足呼吸空间，实际 {gap}"
        );
        assert!(!page.hud.intersects(page.hero), "HUD 不得压住 Hero");
        assert_eq!(page.head.bottom(), page.hud.bottom());
        assert!(page.hud.bottom() > 0.0 && page.hud.top() >= 0.0);
        let base = page.head_baseline(32.0);
        assert!(base > page.hud.top() && base < page.hud.bottom());
    }

    #[test]
    fn tier_strip_spans_both_edges_without_collisions() {
        let page = page();
        let slots = page.tier_slots();
        let strip = page.strip();
        let bar = page.bar();
        assert!((slots[0].sprite.left() - bar.left()).abs() <= 1.0);
        assert!((slots[TIER_SLOTS - 1].count.right() - bar.right()).abs() <= 1.0);
        for slot in &slots {
            assert!(!slot.sprite.intersects(slot.count), "精灵与计数不得相交");
            assert!(inside(strip, slot.sprite) || slot.sprite.left() >= strip.left());
            assert!(inside(strip, slot.count) || slot.count.right() <= strip.right());
        }
        assert_eq!(page.bar().top() - strip.bottom(), BAR_GAP);
    }

    #[test]
    fn hero_rows_and_kpis_never_collide() {
        let page = page();
        assert_eq!(page.cover.bottom(), page.info.bottom());
        let cols = page.kpi_cols();
        for pair in cols.windows(2) {
            assert!(!pair[0].intersects(pair[1]));
        }
        assert!(page.strip().top() > cols[0].bottom());
        let anchors = [page.kpi_anchor(0), page.kpi_anchor(1), page.kpi_anchor(2)];
        assert_eq!(anchors[0], (page.info.left().round(), ALIGN_LEFT));
        assert_eq!(anchors[2], (page.info.right().round(), ALIGN_RIGHT));
        assert_eq!(anchors[1].1, ALIGN_CENTER);
        let (left, right) = row_boxes(
            page.info.left(),
            page.info.width(),
            page.info.right(),
            132.0,
            246.0,
        );
        assert!(!left.intersects(right));
        assert_eq!(left.left(), page.info.left());
        assert_eq!(right.right(), page.info.right());
    }

    #[test]
    fn table_cells_and_columns_share_one_geometry() {
        let page = page();
        let cols = diff_cols();
        assert_eq!(cols[0].0, X0 + SONG_W);
        assert_eq!(cols[DIFF_COLS - 1].1, RIGHT);
        for index in 0..DIFF_COLS {
            let parts = cell_parts(&page, index, 3);
            assert!(!parts.text.intersects(parts.sprite), "分数与精灵不得相交");
            assert!(inside(cell_area(&page, index, 3), parts.text));
            assert!(inside(cell_area(&page, index, 3), parts.sprite));
            assert!((parts.sprite.right() - col_cx(index)).abs() <= CELL_BLOCK / 2.0);
            assert_eq!(chip_rect(&page, index).center_x(), col_cx(index));
            assert_eq!(cell_area(&page, index, 3).center_x(), col_cx(index));
            assert_eq!(total_area(&page, index).center_x(), col_cx(index));
        }
        assert_eq!(song_text_x(), X0 + THUMB_W + THUMB_GAP);
        assert!(song_text_x() + 300.0 < song_col().1, "曲名区必须留在首列内");
        assert!((thumb_rect(page.rows.top()).left() - X0).abs() < 1e-3);
        assert_eq!(
            crate::cards::panel::footer_edges(MARGIN, CANVAS_W),
            (44.0, 1356.0)
        );
        assert_eq!(
            crate::cards::device_scale(CANVAS_W as i32, page.height.round() as i32),
            1.0
        );
        let sparse = Page::new(1);
        assert_eq!(sparse.height, panel::min_height_4_3(CANVAS_W).round());
        assert_eq!(sparse.foot_base, (sparse.height - FOOT_TAIL).round());
    }
}
