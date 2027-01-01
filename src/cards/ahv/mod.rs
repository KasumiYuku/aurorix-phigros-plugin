use std::path::{Path, PathBuf};
use std::sync::Arc;

use aurorix_render::skia_safe::Rect;
use aurorix_render::{CanvasKit, Color, RenderContext};

use super::panel::Anchor;
use super::{backdrop, baked, panel, player_hud, sketch};

pub mod layout;

pub mod model;

pub mod tile;

pub use model::{Entry, Request, Row, Summary};

pub const TITLE: &str = model::TITLE;

pub const TITLE_EN: &str = model::TITLE_EN;

pub const WHITE: Color = Color::WHITE;

pub const EN_INK: Color = Color::new(0xFF, 0xFF, 0xFF, 0x7A);

pub const LABEL_INK: Color = Color::new(0xC4, 0xD2, 0xE6, 0xCC);

pub const VALUE_INK: Color = Color::new(0xDC, 0xE6, 0xF5, 0xFF);

pub const SUB_INK: Color = Color::new(0xE2, 0xEC, 0xF8, 0xDB);

pub const FOOT_INK: Color = Color::new(0xBE, 0xCE, 0xE4, 0xC7);

pub const RULE_TAIL: Color = Color::new(0xFF, 0xFF, 0xFF, 0x00);

pub const LEGEND_INK: Color = Color::new(0xC4, 0xD2, 0xE6, 0xCC);

pub const LEGEND_SIZE: f32 = 14.0;

pub const LEGEND_SIDE: f32 = 9.0;

pub const LEGEND_GAP: f32 = 6.0;

pub const LEGEND_GROUP: f32 = 20.0;

pub const HEAD_META_INK: Color = Color::new(0xC6, 0xD4, 0xE8, 0xCC);

pub const HEAD_LINE_HEAD: Color = Color::new(0xFF, 0xFF, 0xFF, 0x40);

pub const HEAD_LINE_TAIL: Color = Color::new(0xFF, 0xFF, 0xFF, 0x00);

pub const WARM_MIN: usize = 16;

pub const WARM_PARALLEL: usize = 8;

pub async fn warm(context: Arc<RenderContext>, root: PathBuf, ids: Vec<String>) {
    if ids.len() < WARM_MIN {
        return;
    }
    let width = layout::TILE_W.round() as i32;
    let height = tile::COVER_H.round() as i32;
    let jobs: Vec<baked::Job> = ids
        .iter()
        .filter_map(|song_id| baked::Job::song(song_id, width, height, baked::Fit::Cover))
        .collect();
    baked::warm(context, root, jobs).await;
}

pub fn canvas_size(req: &Request) -> (i32, i32) {
    let page = layout::page(&req.rows);
    (layout::CANVAS_W as i32, page.height.round() as i32)
}

pub fn draw(kit: &CanvasKit<'_>, root: &Path, req: &Request) {
    let page = layout::page(&req.rows);
    let area = Rect::from_xywh(0.0, 0.0, layout::CANVAS_W, page.height);
    let bands = aurorix_render::bands_for(
        layout::CANVAS_W as i32,
        page.height.round() as i32,
        aurorix_render::band_threads(),
    );
    let backdrop_id = pick_backdrop(kit, root, req);
    if aurorix_render::paint_parallel(kit, area, bands, |band_kit, clip| {
        paint(band_kit, root, req, &page, clip, &backdrop_id);
    })
    .is_err()
    {
        paint(kit, root, req, &page, area, &backdrop_id);
    }
}

fn pick_backdrop(kit: &CanvasKit<'_>, root: &Path, req: &Request) -> String {
    let candidates = backdrop::collect(
        req.rows
            .iter()
            .flat_map(|row| row.entries.iter().map(|entry| entry.song_id.as_str())),
        |id| backdrop::key_for(kit, root, id).is_some(),
    );
    let mut parts: Vec<String> = vec![
        req.head.clone(),
        req.matched.to_string(),
        candidates.join("|"),
    ];
    for row in &req.rows {
        for entry in &row.entries {
            parts.push(format!(
                "{}:{}:{}:{:.2}",
                entry.song_id, entry.difficulty, entry.score, entry.acc
            ));
        }
    }
    let fingerprint = backdrop::fingerprint(&parts);
    backdrop::pick(fingerprint, &candidates)
        .map(str::to_string)
        .unwrap_or_else(|| req.backdrop.clone())
}

fn paint(
    kit: &CanvasKit<'_>,
    root: &Path,
    req: &Request,
    page: &layout::Page,
    clip: Rect,
    backdrop_id: &str,
) {
    let canvas = Rect::from_xywh(0.0, 0.0, layout::CANVAS_W, page.height);
    if !clip.intersects(canvas) {
        return;
    }
    backdrop::draw_for(kit, root, canvas, backdrop_id);
    let head_area = Rect::from_ltrb(
        0.0,
        0.0,
        layout::CANVAS_W,
        (page.divider_y + layout::ANCHOR_H).max(0.0),
    );
    if clip.intersects(head_area) {
        header(kit, root, req, page);
    }
    let stat_area = Rect::from_ltrb(
        0.0,
        page.divider_y,
        layout::CANVAS_W,
        page.first_head_top.max(page.divider_y),
    );
    if clip.intersects(stat_area) {
        stats(kit, req, page);
        section_head(kit, page);
    }
    for (index, row) in req.rows.iter().enumerate() {
        let Some(block) = page.blocks.get(index) else {
            continue;
        };
        let area = Rect::from_ltrb(
            0.0,
            block.head.top(),
            layout::CANVAS_W,
            block.bottom() + layout::SECTION_GAP,
        );
        if !clip.intersects(area) {
            continue;
        }
        group_head(kit, root, row, block.head);
        for (k, entry) in row.entries.iter().enumerate() {
            let cell = layout::tile_rect(page, index, k);
            if clip.intersects(cell) {
                tile::draw(kit, root, cell, entry);
            }
        }
    }
    let foot_area = Rect::from_ltrb(
        0.0,
        (page.foot_base - layout::FOOT_SIZE * 2.0).max(0.0),
        layout::CANVAS_W,
        page.height,
    );
    if clip.intersects(foot_area) {
        footer(kit, req, page);
    }
}

fn header(kit: &CanvasKit<'_>, root: &Path, req: &Request, page: &layout::Page) {
    let plate = player_hud::draw(
        kit,
        root,
        &player_hud::Spec::new(
            &req.player,
            layout::CANVAS_W,
            layout::HUD_SCALE,
            layout::hud_top(layout::HUD_SCALE),
        ),
    );
    let limit = (plate - layout::MARGIN - 24.0).max(320.0);
    let title_style = sketch::text_style(sketch::FONT_DISPLAY, layout::TITLE_SIZE, WHITE);
    let title = sketch::ellipsize(kit, &title_style, TITLE, limit);
    let used = sketch::draw_text(
        kit,
        &title_style,
        &title,
        layout::MARGIN,
        page.title_base,
        WHITE,
    );
    let en_style = sketch::text_style(sketch::FONT_BODY, layout::TITLE_EN_SIZE, EN_INK);
    let en_x = (layout::MARGIN + used + layout::TITLE_EN_GAP).round();
    if en_x + sketch::text_width(kit, &en_style, TITLE_EN) < plate - 12.0 {
        sketch::draw_text(kit, &en_style, TITLE_EN, en_x, page.title_base, EN_INK);
    }
    let sub_style = sketch::text_style(sketch::FONT_BODY, layout::SUB_SIZE, SUB_INK);
    let sub = sketch::ellipsize(kit, &sub_style, &req.subtitle(), limit);
    sketch::draw_text(kit, &sub_style, &sub, layout::MARGIN, page.sub_base, SUB_INK);
    panel::fade_line(kit, page.divider, WHITE, RULE_TAIL);
    sketch::ph_fill(
        kit,
        Rect::from_xywh(
            layout::MARGIN,
            (page.divider_y - layout::ANCHOR_H / 2.0).round(),
            layout::ANCHOR_W,
            layout::ANCHOR_H,
        ),
        WHITE,
    );
}

fn cell(
    kit: &CanvasKit<'_>,
    anchor: Anchor,
    x: f32,
    label: &str,
    value: &str,
    page: &layout::Page,
) {
    let label_style = sketch::text_style(sketch::FONT_BODY, layout::LABEL_SIZE, LABEL_INK);
    let value_style = sketch::text_style(sketch::FONT_DISPLAY, layout::VALUE_SIZE, VALUE_INK);
    match anchor {
        Anchor::Left => {
            sketch::draw_text(kit, &label_style, label, x, page.label_base, LABEL_INK);
            sketch::draw_text(kit, &value_style, value, x, page.value_base, VALUE_INK);
        }
        Anchor::Right => {
            sketch::text_right(kit, &label_style, label, x, page.label_base, LABEL_INK);
            sketch::text_right(kit, &value_style, value, x, page.value_base, VALUE_INK);
        }
        Anchor::Center => {
            sketch::text_center(kit, &label_style, label, x, page.label_base, LABEL_INK);
            sketch::text_center(kit, &value_style, value, x, page.value_base, VALUE_INK);
        }
    }
}

fn stats(kit: &CanvasKit<'_>, req: &Request, page: &layout::Page) {
    let summary = req.summary();
    let anchors = layout::stat_anchors();
    let cells = [
        (Anchor::Left, model::LABEL_CLEARED, summary.cleared_text()),
        (Anchor::Center, model::LABEL_FC, summary.fc_text()),
        (Anchor::Center, model::LABEL_AP, summary.ap_text()),
        (Anchor::Right, model::LABEL_ACC, summary.acc_text()),
    ];
    for (index, (anchor, label, value)) in cells.iter().enumerate() {
        cell(kit, *anchor, anchors[index], label, value, page);
    }
}

fn legend_slot(kit: &CanvasKit<'_>) -> f32 {
    let style = sketch::text_style(sketch::FONT_BODY, LEGEND_SIZE, LEGEND_INK);
    let mut total = 0.0_f32;
    for (index, label) in model::LEGEND.iter().enumerate() {
        if index > 0 {
            total += LEGEND_GROUP;
        }
        total += LEGEND_SIDE + LEGEND_GAP + sketch::text_width(kit, &style, label).round();
    }
    total.round()
}

fn section_head(kit: &CanvasKit<'_>, page: &layout::Page) {
    panel::inline_header_with_slot(
        kit,
        page.legend_head,
        model::LABEL_SECTION,
        "",
        layout::SECTION_HEAD_SIZE,
        legend_slot(kit),
    );
    let style = sketch::text_style(sketch::FONT_BODY, LEGEND_SIZE, LEGEND_INK);
    let centre = page.legend_base - LEGEND_SIZE * (layout::ASC - layout::DESC) / 2.0;
    let mut right = layout::CONTENT_RIGHT;
    let mut items: Vec<(Rect, f32, &str)> = Vec::with_capacity(model::LEGEND.len());
    for label in model::LEGEND.iter().rev() {
        let width = sketch::text_width(kit, &style, label).round();
        let text_left = right - width;
        let marker_right = text_left - LEGEND_GAP;
        let marker = Rect::from_xywh(
            marker_right - LEGEND_SIDE,
            (centre - LEGEND_SIDE / 2.0).round(),
            LEGEND_SIDE,
            LEGEND_SIDE,
        );
        items.push((marker, text_left, *label));
        right = marker.left() - LEGEND_GROUP;
    }
    items.reverse();
    for (marker, text_left, label) in items {
        sketch::ph_fill(kit, marker, tile::frame_ink(label));
        sketch::draw_text(kit, &style, label, text_left, page.legend_base, LEGEND_INK);
    }
}

fn group_head(kit: &CanvasKit<'_>, root: &Path, row: &Row, area: Rect) {
    let label = row.label();
    let style = sketch::text_style(sketch::FONT_DISPLAY, layout::HEAD_SIZE, WHITE);
    let base = layout::row_baseline(area.center_y(), layout::HEAD_SIZE);
    let used = sketch::draw_text(kit, &style, &label, layout::MARGIN, base, WHITE);
    let mut ink_right = (layout::MARGIN + used).round();
    if let Some(grade) = row.badge() {
        if let Some(name) = model::badge_label(grade) {
            let left = (ink_right + layout::HEAD_BADGE_GAP).round();
            let top = (area.center_y() - layout::HEAD_BADGE_H / 2.0).round();
            if let Some(dest) =
                tile::draw_badge_left_at(kit, root, name, 1.0, left, top, layout::HEAD_BADGE_H)
            {
                ink_right = dest.right();
            }
        }
    }
    let meta = row.meta();
    let meta_style = sketch::text_style(sketch::FONT_BODY, layout::HEAD_META_SIZE, HEAD_META_INK);
    let meta_width = sketch::text_width(kit, &meta_style, &meta).round();
    let meta_left = layout::CONTENT_RIGHT - meta_width;
    let line_left = ink_right + layout::HEAD_LINE_GAP;
    let line_right = meta_left - layout::HEAD_LINE_GAP;
    if line_right - line_left >= panel::RULE_MIN {
        let y = (area.center_y() - 0.5).round();
        panel::fade_line(
            kit,
            Rect::from_ltrb(line_left, y, line_right, y + 1.0),
            HEAD_LINE_HEAD,
            HEAD_LINE_TAIL,
        );
    }
    sketch::text_right(
        kit,
        &meta_style,
        &meta,
        layout::CONTENT_RIGHT,
        layout::row_baseline(area.center_y(), layout::HEAD_META_SIZE),
        HEAD_META_INK,
    );
}

fn footer(kit: &CanvasKit<'_>, req: &Request, page: &layout::Page) {
    panel::draw_footer_sized(
        kit,
        layout::MARGIN,
        layout::CANVAS_W,
        page.foot_base,
        &req.footer_note(),
        layout::FOOT_SIZE,
        FOOT_INK,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::player::Player;

    fn entry(title: &str, difficulty: &str, constant: f64, score: i32) -> Entry {
        Entry {
            song_id: format!("{title}.{difficulty}.0"),
            title: title.to_string(),
            difficulty: difficulty.to_string(),
            constant,
            score,
            acc: match score {
                0 => 0.0,
                _ => 99.0,
            },
            fc: score >= 1_000_000,
        }
    }

    fn request() -> Request {
        Request {
            player: Player {
                name: String::from("Aurorix"),
                rks: 15.4821,
                rank: 19,
                rank_level: 5,
                avatar: String::from("Introduction"),
                has_player: true,
            },
            head: String::from("定数 16.0-16.1 · IN"),
            matched: 4,
            backdrop: String::from("Cthugha.USAO.0"),
            created_at: 1_760_486_400,
            rows: model::arrange(
                vec![
                    entry("Cthugha", "IN", 16.1, 0),
                    entry("Chronostasis", "IN", 16.0, 1_000_000),
                    entry("GOODRAGE", "IN", 16.0, 990_000),
                ],
                0,
            ),
        }
    }

    #[test]
    fn canvas_follows_rows_and_keeps_the_house_proportions() {
        let req = request();
        let (width, height) = canvas_size(&req);
        assert_eq!(width, 1440);
        let page = layout::page(&req.rows);
        assert_eq!(height, page.height.round() as i32);
        assert_eq!(req.rows.len(), 2);
        assert_eq!(req.shown(), 3);
        assert!(req.truncated(), "matched 大于展示数量时必须标记截断");
        assert_eq!(
            req.subtitle(),
            "定数 16.0-16.1 · IN · 匹配 4 谱 · 展示前 3 谱"
        );
        assert_eq!(
            crate::cards::device_scale(width, height),
            1.0,
            "1440 逻辑宽必须保持 device_scale 1.0"
        );
    }
}
