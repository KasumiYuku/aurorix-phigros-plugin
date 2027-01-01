use std::path::{Path, PathBuf};
use std::sync::Arc;

use aurorix_render::skia_safe::Rect;
use aurorix_render::{CanvasKit, Color, RenderContext};

use super::baked;
use super::panel::Anchor;
use super::{backdrop, panel, player_hud, sketch};

pub mod layout;

pub mod model;

pub mod tile;

pub use model::{Card, Group, Request, Summary, SuggestKind};

pub const TITLE: &str = "推分建议";

pub const TITLE_EN: &str = "PUSH SUGGEST";

pub const WHITE: Color = Color::WHITE;

pub const LABEL_INK: Color = Color::new(0xC4, 0xD2, 0xE6, 0xCC);

pub const VALUE_INK: Color = Color::new(0xDC, 0xE6, 0xF5, 0xFF);

pub const EN_INK: Color = Color::new(0xFF, 0xFF, 0xFF, 0x80);

pub const SUB_INK: Color = Color::new(0xE2, 0xEC, 0xF8, 0xDB);

pub const FOOT_INK: Color = Color::new(0xBE, 0xCE, 0xE4, 0xC7);

pub const RULE_TAIL: Color = Color::new(0xFF, 0xFF, 0xFF, 0x00);

pub async fn warm(context: Arc<RenderContext>, root: PathBuf, ids: Vec<String>) {
    let side = tile::THUMB.round() as i32;
    let jobs: Vec<baked::Job> = ids
        .iter()
        .filter_map(|song_id| baked::Job::song(song_id, side, side, baked::Fit::Cover))
        .collect();
    baked::warm(context, root, jobs).await;
}

pub fn canvas_size(req: &Request) -> (i32, i32) {
    let groups = req.groups();
    let page = layout::page(&groups);
    (layout::CANVAS_W as i32, page.height.round() as i32)
}

pub fn draw(kit: &CanvasKit<'_>, root: &Path, req: &Request) {
    let groups = req.groups();
    let page = layout::page(&groups);
    let area = Rect::from_xywh(0.0, 0.0, layout::CANVAS_W, page.height);
    let bands = aurorix_render::bands_for(
        layout::CANVAS_W as i32,
        page.height.round() as i32,
        aurorix_render::band_threads(),
    );
    if aurorix_render::paint_parallel(kit, area, bands, |band_kit, clip| {
        paint(band_kit, root, req, &page, &groups, clip);
    })
    .is_err()
    {
        paint(kit, root, req, &page, &groups, area);
    }
}

fn paint(
    kit: &CanvasKit<'_>,
    root: &Path,
    req: &Request,
    page: &layout::Page,
    groups: &[Group],
    clip: Rect,
) {
    let canvas = Rect::from_xywh(0.0, 0.0, layout::CANVAS_W, page.height);
    if !clip.intersects(canvas) {
        return;
    }
    backdrop::draw_for(kit, root, canvas, &req.backdrop);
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
    }
    for (index, group) in groups.iter().enumerate() {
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
        panel::inline_header_sized(
            kit,
            block.head,
            &group.label,
            &group.meta(),
            layout::HEAD_SIZE,
        );
        for (k, card) in group.cards.iter().enumerate() {
            let tile = layout::tile_rect(page, index, k);
            if clip.intersects(tile) {
                tile::draw(kit, root, tile, card);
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

fn cell(kit: &CanvasKit<'_>, anchor: Anchor, x: f32, label: &str, value: &str, page: &layout::Page) {
    let label_style = sketch::text_style(sketch::FONT_BODY, layout::LABEL_SIZE, LABEL_INK);
    let value_style = sketch::text_style(sketch::FONT_DISPLAY, layout::VALUE_SIZE, VALUE_INK);
    let (label_x, value_x) = (x, x);
    match anchor {
        Anchor::Left => {
            sketch::draw_text(kit, &label_style, label, label_x, page.label_base, LABEL_INK);
            sketch::draw_text(kit, &value_style, value, value_x, page.value_base, VALUE_INK);
        }
        Anchor::Right => {
            sketch::text_right(kit, &label_style, label, label_x, page.label_base, LABEL_INK);
            sketch::text_right(kit, &value_style, value, value_x, page.value_base, VALUE_INK);
        }
        Anchor::Center => {
            sketch::text_center(kit, &label_style, label, label_x, page.label_base, LABEL_INK);
            sketch::text_center(kit, &value_style, value, value_x, page.value_base, VALUE_INK);
        }
    }
}

fn stats(kit: &CanvasKit<'_>, req: &Request, page: &layout::Page) {
    let summary = req.summary();
    let anchors = layout::stat_anchors();
    let cells = [
        (
            Anchor::Left,
            model::LABEL_CANDIDATES,
            summary.candidates.to_string(),
        ),
        (
            Anchor::Center,
            model::LABEL_CUTOFF,
            model::cutoff_text(summary.cutoff),
        ),
        (
            Anchor::Center,
            model::LABEL_FLOOR,
            model::floor_text(summary.phi_floor),
        ),
        (
            Anchor::Right,
            model::LABEL_MAX_GAIN,
            model::gain_short(summary.max_gain),
        ),
    ];
    for (index, (anchor, label, value)) in cells.iter().enumerate() {
        cell(kit, *anchor, anchors[index], label, value, page);
    }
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
