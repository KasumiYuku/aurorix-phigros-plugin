use std::path::Path;

use aurorix_render::skia_safe::Rect;
use aurorix_render::{CanvasKit, Color};

use crate::cards::player;

use super::layout::{self, Page, CONTENT_RIGHT, HERO_GAP, RKS_W};
use super::model::{OverviewRequest, DASH};
use super::{
    avatar, body, dan_badge, display, panel, sketch, DAN_W, DIM, FADE, HEAD_INK, MID, MUTE, SUB,
    WHITE,
};

pub const HEAD_TITLE: f32 = 30.0;

pub const HEAD_ENG: f32 = 14.0;

pub const HEAD_SERVER: f32 = 15.0;

pub const HEAD_GAP: f32 = 12.0;

pub const NAME_SIZE: f32 = 38.0;

pub const DAN_GAP: f32 = 14.0;

pub const BIO_SIZE: f32 = 16.0;

pub const BIO_GAP: f32 = 10.0;

pub const BIO_LEAD: f32 = 13.0;

pub const BIO_PITCH: f32 = 20.0;

pub const BIO_LINES: usize = 2;

pub const RKS_LABEL: f32 = 14.0;

pub const RKS_VALUE: f32 = 48.0;

pub const RKS_NOTE: f32 = 15.0;

pub const RKS_LABEL_DROP: f32 = -28.0;

pub const RKS_VALUE_DROP: f32 = 12.0;

pub const RKS_NOTE_DROP: f32 = 40.0;

pub const STAT_LABEL: f32 = 14.0;

pub const STAT_VALUE: f32 = 26.0;

pub const STAT_LABEL_BASE: f32 = 16.0;

pub const STAT_VALUE_BASE: f32 = 44.0;

pub const AVATAR_RADIUS: f32 = 4.0;

pub const EMPTY_NAME: &str = "未命名玩家";

pub fn head_baseline(area: Rect) -> f32 {
    (area.center_y() + HEAD_TITLE * MID).round()
}

pub fn hero_parts(hero: Rect) -> (Rect, Rect) {
    let face = Rect::from_xywh(hero.left(), hero.top(), layout::AVATAR, layout::AVATAR);
    let text = Rect::from_ltrb(
        face.right() + HERO_GAP,
        hero.top(),
        CONTENT_RIGHT - RKS_W,
        hero.bottom(),
    );
    (face, text)
}

pub fn draw(kit: &CanvasKit<'_>, root: &Path, req: &OverviewRequest, page: &Page) {
    head(kit, req, page);
    hero(kit, root, req, page);
    rule(kit, page);
    stats(kit, req, page);
}

fn head(kit: &CanvasKit<'_>, req: &OverviewRequest, page: &Page) {
    let area = page.head;
    let base = head_baseline(area);
    let width = panel::soft_text(
        kit,
        &display(HEAD_TITLE, WHITE),
        "玩家档案",
        panel::Text::left(area.left(), base, HEAD_TITLE, WHITE),
    );
    panel::soft_text(
        kit,
        &body(HEAD_ENG, DIM),
        "PLAYER ARCHIVE",
        panel::Text::left(
            (area.left() + width + HEAD_GAP).round(),
            base,
            HEAD_ENG,
            DIM,
        ),
    );
    let server = req.server.trim();
    if server.is_empty() || req.archive.songs_total <= 0 {
        return;
    }
    let note = format!(
        "{server} · 已收录曲目 {}/{}",
        req.archive.songs_unlocked, req.archive.songs_total
    );
    panel::soft_text(
        kit,
        &body(HEAD_SERVER, HEAD_INK),
        &note,
        panel::Text::right(
            CONTENT_RIGHT,
            (area.center_y() + HEAD_SERVER * MID).round(),
            HEAD_SERVER,
            HEAD_INK,
        ),
    );
}

fn hero(kit: &CanvasKit<'_>, root: &Path, req: &OverviewRequest, page: &Page) {
    let (face, text) = hero_parts(page.hero);
    let contact = Rect::from_xywh(
        face.left() - 2.0,
        face.top() + 3.0,
        face.width() + 4.0,
        face.height() + 4.0,
    );
    sketch::fill_round(kit, contact, AVATAR_RADIUS + 2.0, super::SHADOW);
    avatar(kit, root, face, &req.player.avatar, AVATAR_RADIUS);
    sketch::stroke_round(kit, face, AVATAR_RADIUS, 1.0, super::EDGE_STRONG);
    let ink = body(BIO_SIZE, FADE);
    let intro = req.self_intro.trim();
    let lines = if intro.is_empty() {
        Vec::new()
    } else {
        super::wrap(kit, &ink, intro, text.width(), BIO_LINES)
    };
    let ascent = NAME_SIZE * MID * 2.0;
    let lead = BIO_GAP + BIO_LEAD + lines.len().saturating_sub(1) as f32 * BIO_PITCH;
    let center = face.center_y();
    let name_base = if lines.is_empty() {
        (center + ascent / 2.0).round()
    } else {
        (center - (lead - ascent) / 2.0).round()
    };
    let style = display(NAME_SIZE, WHITE);
    let raw = req.player.name.trim();
    let name = if raw.is_empty() { EMPTY_NAME } else { raw };
    let room = text.width() - DAN_W - DAN_GAP;
    let name = sketch::ellipsize(kit, &style, name, room.max(0.0));
    let width = sketch::draw_text(kit, &style, &name, text.left(), name_base, WHITE);
    if req.player.has_player {
        let x = text.left() + width.round() + DAN_GAP + DAN_W / 2.0;
        dan_badge(
            kit,
            root,
            x.round(),
            (name_base - ascent / 2.0).round(),
            req.player.rank,
            req.player.rank_level,
        );
    }
    for (index, line) in lines.iter().enumerate() {
        let y = (name_base + BIO_GAP + BIO_LEAD + index as f32 * BIO_PITCH).round();
        sketch::draw_text(kit, &ink, line, text.left(), y, FADE);
    }
    rks(kit, req, page);
}

fn rks(kit: &CanvasKit<'_>, req: &OverviewRequest, page: &Page) {
    let right = CONTENT_RIGHT;
    let center = page.hero.center_y();
    panel::soft_text(
        kit,
        &body(RKS_LABEL, MUTE),
        "RKS",
        panel::Text::right(right, (center + RKS_LABEL_DROP).round(), RKS_LABEL, MUTE),
    );
    let value = if req.player.rks > 0.0 {
        player::four_decimals(req.player.rks)
    } else {
        DASH.to_string()
    };
    panel::soft_text(
        kit,
        &display(RKS_VALUE, WHITE),
        &value,
        panel::Text::right(right, (center + RKS_VALUE_DROP).round(), RKS_VALUE, WHITE),
    );
    sketch::text_right(
        kit,
        &body(RKS_NOTE, SUB),
        &format!("计算 RKS {:.4}", req.rks.computed),
        right,
        (center + RKS_NOTE_DROP).round(),
        SUB,
    );
}

fn rule(kit: &CanvasKit<'_>, page: &Page) {
    let head = Color::new(0xFF, 0xFF, 0xFF, 0x66);
    let tail = Color::new(0xFF, 0xFF, 0xFF, 0x0F);
    panel::fade_line(kit, page.rule, head, tail);
    let anchor = Rect::from_xywh(
        page.rule.left(),
        (page.rule.center_y() - layout::ANCHOR_H / 2.0).round(),
        layout::ANCHOR_W,
        layout::ANCHOR_H,
    );
    sketch::ph_fill(kit, anchor, WHITE);
}

pub fn stat_cells(req: &OverviewRequest) -> [(String, &'static str); layout::STATS_COLS] {
    [
        (format!("{:.4}", req.rks.p3), "P3 均分"),
        (format!("{:.4}", req.rks.b27), "B27 均分"),
        (format!("{:.4}", req.rks.floor), "B27 进榜线"),
        (format!("{:.2}%", req.rks.avg_acc), "平均准度"),
        (req.data_text.clone(), "DATA"),
    ]
}

pub fn stat_widths(
    kit: &CanvasKit<'_>,
    cells: &[(String, &'static str); layout::STATS_COLS],
) -> [f32; layout::STATS_COLS] {
    let label = body(STAT_LABEL, MUTE);
    let value = display(STAT_VALUE, WHITE);
    std::array::from_fn(|index| {
        let (text, tag) = &cells[index];
        sketch::text_width(kit, &label, tag).max(sketch::text_width(kit, &value, text))
    })
}

pub fn stat_boxes(area: Rect, widths: [f32; layout::STATS_COLS]) -> [Rect; layout::STATS_COLS] {
    let gap = (area.width() - widths.iter().sum::<f32>()) / (layout::STATS_COLS - 1) as f32;
    let mut out = [Rect::from_xywh(0.0, 0.0, 0.0, 0.0); layout::STATS_COLS];
    let mut x = area.left();
    for (index, width) in widths.iter().copied().enumerate() {
        if index + 1 == layout::STATS_COLS {
            x = area.right() - width;
        }
        out[index] = Rect::from_ltrb(x, area.top(), x + width, area.bottom());
        if index + 1 < layout::STATS_COLS {
            x += width + gap;
        }
    }
    out
}

fn stats(kit: &CanvasKit<'_>, req: &OverviewRequest, page: &Page) {
    let cells = stat_cells(req);
    let width = stat_widths(kit, &cells);
    let boxes = stat_boxes(page.stats, width);
    let last = cells.len() - 1;
    let label = body(STAT_LABEL, MUTE);
    let value = display(STAT_VALUE, WHITE);
    for (index, cell) in boxes.iter().enumerate() {
        let (text, tag) = &cells[index];
        let label_base = (cell.top() + STAT_LABEL_BASE).round();
        let value_base = (cell.top() + STAT_VALUE_BASE).round();
        if index == last {
            sketch::text_right(kit, &label, tag, cell.right(), label_base, MUTE);
            sketch::text_right(kit, &value, text, cell.right(), value_base, WHITE);
            continue;
        }
        if index == 0 {
            sketch::draw_text(kit, &label, tag, cell.left(), label_base, MUTE);
            sketch::draw_text(kit, &value, text, cell.left(), value_base, WHITE);
            continue;
        }
        sketch::text_center(kit, &label, tag, cell.center_x(), label_base, MUTE);
        sketch::text_center(kit, &value, text, cell.center_x(), value_base, WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stat_boxes_keep_four_gaps_pixel_equal() {
        let area = Rect::from_ltrb(62.0, 200.0, 1338.0, 248.0);
        let widths = [90.0, 80.0, 110.0, 70.0, 60.0];
        let boxes = stat_boxes(area, widths);
        assert_eq!(boxes[0].left(), area.left());
        assert_eq!(boxes[4].right(), area.right());
        let gaps: Vec<f32> = boxes
            .windows(2)
            .map(|pair| pair[1].left() - pair[0].right())
            .collect();
        let expected = (area.width() - widths.iter().sum::<f32>()) / 4.0;
        assert!(gaps.iter().all(|gap| (*gap - expected).abs() <= 0.5));
        assert!(gaps.windows(2).all(|pair| (pair[0] - pair[1]).abs() <= 0.5));
    }
}
