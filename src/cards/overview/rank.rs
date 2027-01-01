use std::path::Path;

use aurorix_render::skia_safe::Rect;
use aurorix_render::{CanvasKit, Color};

use crate::cards::player;
use crate::domain::overview::{RankBoard, RankRow};

use super::layout::{self, Page, RANK_TRIM};
use super::model::{self, OverviewRequest, DASH};
use super::{
    avatar, baseline, body, card, display, list_dan_badge, panel, sketch, COOL, GOLD, GRAY, HILITE,
    ICE, LIST_DAN_W, WHITE,
};

pub const TITLE: &str = "全服排名";

pub const SUM_RANK: f32 = 24.0;

pub const SUM_BASE: f32 = 26.0;

pub const SUM_PCT: f32 = 14.0;

pub const SUM_GAP: f32 = 10.0;

pub const TOP_SIZE: f32 = 13.0;

pub const PLACE_SIZE: f32 = 14.0;

pub const AVATAR: f32 = 20.0;

pub const NAME_SIZE: f32 = 14.0;

pub const RKS_SIZE: f32 = 14.0;

pub const ROW_PAD: f32 = 18.0;

pub const BAND_INSET: f32 = 10.0;

pub const BAND_BAR: f32 = 2.5;

pub const BAND_RADIUS: f32 = 3.0;

pub const INDEX_W: f32 = 30.0;

pub const GAP: f32 = 8.0;

pub const PLACE_LEAD: f32 = 9.5;

pub const RANK_SAFE_GAP: f32 = 8.0;

pub const OMIT_SIZE: f32 = 13.0;

pub const SILVER_INK: Color = Color::new(0xD8, 0xE2, 0xF2, 0xFF);

pub const BRONZE_INK: Color = Color::new(0xD8, 0x9B, 0x6A, 0xFF);

pub const EMPTY: [&str; 2] = ["这次没拿到排行榜", "稍后再试"];

pub const OMIT: &str = "···";

pub const STEPS: [Color; 3] = [GOLD, SILVER_INK, BRONZE_INK];

#[derive(Clone, Debug)]
pub enum Line {
    Row(RankRow),
    Omit,
}

pub fn rank_text(place: i32) -> String {
    format!("#{place}")
}

pub fn rank_left(card_area: Rect) -> f32 {
    (card_area.left() + BAND_INSET + BAND_BAR + PLACE_LEAD).round()
}

pub fn rank_col_w(kit: &CanvasKit<'_>, lines: &[Line]) -> f32 {
    let style = display(PLACE_SIZE, WHITE);
    let width = lines
        .iter()
        .filter_map(|line| match line {
            Line::Row(item) => Some(sketch::text_width(kit, &style, &rank_text(item.place))),
            Line::Omit => None,
        })
        .fold(0.0_f32, f32::max);
    width.ceil() + RANK_SAFE_GAP
}

pub fn avatar_rect(row: Rect, avatar_x: f32) -> Rect {
    Rect::from_xywh(
        avatar_x,
        (row.center_y() - AVATAR / 2.0).round(),
        AVATAR,
        AVATAR,
    )
}

pub fn avatar_column(kit: &CanvasKit<'_>, card_area: Rect, lines: &[Line]) -> (f32, f32) {
    let left = rank_left(card_area);
    let column = rank_col_w(kit, lines);
    (left, (left + column).round())
}

pub fn lines(board: &RankBoard) -> Vec<Line> {
    if !board.has_data {
        return Vec::new();
    }
    let mut rows = board.top.clone();
    rows.sort_by_key(|row| row.place);
    let inside = rows.iter().any(|row| row.me);
    if inside {
        return rows
            .into_iter()
            .take(layout::RANK_ROWS)
            .map(Line::Row)
            .collect();
    }
    if board.me.place <= 0 {
        return rows
            .into_iter()
            .take(layout::RANK_ROWS)
            .map(Line::Row)
            .collect();
    }
    let mut out: Vec<Line> = rows.into_iter().take(RANK_TRIM).map(Line::Row).collect();
    out.push(Line::Omit);
    out.push(Line::Row(board.me.clone()));
    out
}

pub fn share(board: &RankBoard) -> String {
    match model::top_pct(board.me.place, board.total) {
        Some(value) => format!("前 {value:.2}%"),
        None if board.me.place == 1 => String::from("榜首"),
        None => DASH.to_string(),
    }
}

pub fn gap(board: &RankBoard) -> Option<f64> {
    if board.me.place <= 1 {
        return None;
    }
    let previous = board
        .top
        .iter()
        .find(|row| row.place == board.me.place - 1)?;
    Some((previous.rks - board.me.rks).max(0.0))
}

pub fn secondary_label(board: &RankBoard) -> Option<String> {
    gap(board).map(|gap| format!("距上一名 {gap:.4}"))
}

pub fn secondary_baseline(area: Rect) -> f32 {
    let base = (area.top() + SUM_BASE).round();
    (base - (SUM_RANK - TOP_SIZE) * super::MID).round()
}

pub fn draw(kit: &CanvasKit<'_>, root: &Path, req: &OverviewRequest, page: &Page, lines: &[Line]) {
    let board = &req.rank;
    let (Some(area), Some(head), Some(sum)) = (page.rank_card, page.rank_head, page.rank_sum)
    else {
        return;
    };
    card(kit, area, 4.0);
    let meta = if board.total > 0 {
        format!("共 {} 人", board.total)
    } else {
        String::new()
    };
    panel::inline_header(kit, head, TITLE, &meta);
    if !board.has_data || lines.is_empty() {
        let style = body(PLACE_SIZE, GRAY);
        let base = (sum.top() + SUM_RANK).round();
        for (index, text) in EMPTY.iter().enumerate() {
            sketch::draw_text(
                kit,
                &style,
                text,
                sum.left(),
                base + index as f32 * 24.0,
                GRAY,
            );
        }
        return;
    }
    summary(kit, board, sum);
    if let Some(sep) = page.rank_sep {
        sketch::ph_fill(kit, sep, super::VEIN);
    }
    list(kit, root, area, page, lines);
}

fn summary(kit: &CanvasKit<'_>, board: &RankBoard, sum: Rect) {
    let place = if board.me.place > 0 {
        format!("#{}", board.me.place)
    } else {
        DASH.to_string()
    };
    let base = (sum.top() + SUM_BASE).round();
    let width = sketch::draw_text(
        kit,
        &display(SUM_RANK, WHITE),
        &place,
        sum.left(),
        base,
        WHITE,
    );
    sketch::draw_text(
        kit,
        &body(SUM_PCT, ICE),
        &share(board),
        sum.left() + width.round() + SUM_GAP,
        (base - (SUM_RANK - SUM_PCT) * super::MID).round(),
        ICE,
    );
    if let Some(tail) = secondary_label(board) {
        sketch::text_right(
            kit,
            &body(TOP_SIZE, COOL),
            &tail,
            sum.right(),
            secondary_baseline(sum),
            COOL,
        );
    }
}

fn list(kit: &CanvasKit<'_>, root: &Path, area: Rect, page: &Page, lines: &[Line]) {
    let (rank_x, avatar_x) = avatar_column(kit, area, lines);
    for (index, row) in page.rank_rows.iter().enumerate() {
        let Some(line) = lines.get(index) else {
            break;
        };
        match line {
            Line::Omit => {
                sketch::text_center(
                    kit,
                    &body(OMIT_SIZE, GRAY),
                    OMIT,
                    row.center_x(),
                    baseline(*row, OMIT_SIZE),
                    GRAY,
                );
            }
            Line::Row(item) => entry(kit, root, area, *row, item, (rank_x, avatar_x)),
        }
    }
}

fn entry(
    kit: &CanvasKit<'_>,
    root: &Path,
    card_area: Rect,
    row: Rect,
    item: &RankRow,
    (rank_x, avatar_x): (f32, f32),
) {
    let me = item.me;
    let band = Rect::from_ltrb(
        card_area.left() + BAND_INSET,
        (row.center_y() - row.height() / 2.0 + 2.0).round(),
        card_area.right() - BAND_INSET,
        (row.center_y() + row.height() / 2.0 - 2.0).round(),
    );
    if me {
        sketch::fill_round(kit, band, BAND_RADIUS, HILITE);
        let bar = Rect::from_xywh(band.left(), band.top(), BAND_BAR, band.height());
        sketch::fill_round(kit, bar, BAND_BAR / 2.0, WHITE);
    }
    let base = baseline(row, PLACE_SIZE);
    let ink = if me {
        WHITE
    } else if item.place >= 1 && item.place <= 3 {
        STEPS[item.place as usize - 1]
    } else {
        GRAY
    };
    sketch::draw_text(
        kit,
        &display(PLACE_SIZE, ink),
        &rank_text(item.place),
        rank_x,
        base,
        ink,
    );
    let face = avatar_rect(row, avatar_x);
    avatar(kit, root, face, item.avatar.as_str(), 3.0);
    list_dan_badge(
        kit,
        root,
        (face.right() + GAP + LIST_DAN_W / 2.0).round(),
        row.center_y().round(),
        item.badge,
        item.badge_level,
    );
    let name_x = (face.right() + GAP + LIST_DAN_W + GAP).round();
    let rks_right = row.right().round();
    let name_ink = if me { WHITE } else { COOL };
    let name = sketch::ellipsize(
        kit,
        &body(NAME_SIZE, name_ink),
        item.nickname.as_str(),
        rks_right - name_x - 70.0,
    );
    sketch::draw_text(
        kit,
        &body(NAME_SIZE, name_ink),
        &name,
        name_x,
        base,
        name_ink,
    );
    sketch::text_right(
        kit,
        &display(RKS_SIZE, WHITE),
        &player::four_decimals(item.rks),
        rks_right,
        base,
        WHITE,
    );
}
