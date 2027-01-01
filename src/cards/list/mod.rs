use std::path::{Path, PathBuf};
use std::sync::Arc;

use aurorix_render::skia_safe::Rect;
use aurorix_render::{CanvasKit, Color, RenderContext, TextStyle};

use crate::cards::{backdrop, baked, grade_bar, panel, player_hud, sketch};

pub mod layout;
pub mod model;
pub mod tile;

pub use model::{Grouping, Request, Row, Section, Summary};

pub const TITLE_SIZE: f32 = layout::TITLE_SIZE;

pub const SUB_SIZE: f32 = 18.0;

pub const LABEL_SIZE: f32 = 16.0;

pub const VALUE_SIZE: f32 = 32.0;

pub const PCT_SIZE: f32 = 18.0;

pub const PCT_GAP: f32 = 10.0;

pub const GUIDE_TITLE: f32 = 21.0;

pub const COUNT_SIZE: f32 = 16.0;

pub const LEGEND_SIDE: f32 = 10.0;

pub const LEGEND_SIZE: f32 = 16.0;

pub const LEGEND_DROP: f32 = 20.0;

pub const NOTE_GAP: f32 = 18.0;

pub const FOOT_SIZE: f32 = 18.0;

pub const FOOT_INK: Color = Color::new(0xCE, 0xDC, 0xEE, 0xDB);

pub const WHITE: Color = Color::WHITE;

pub const ICE: Color = grade_bar::FC_INK;

pub const GOLD: Color = grade_bar::AP_INK;

pub const MUTE: Color = Color::new(0xBE, 0xCE, 0xE4, 0xC7);

pub const SUB: Color = Color::new(0xE2, 0xEC, 0xF8, 0xD6);

pub const DIVIDER_TAIL: Color = Color::new(0xFF, 0xFF, 0xFF, 0x0F);

pub const LABEL_PROGRESS: &str = "通关进度";

pub const LABEL_ACC: &str = "平均准度";

pub const LABEL_AP: &str = "理论值 AP";

pub const LABEL_FC: &str = "全连 FC";

pub const LABEL_V: &str = "V 评级";

pub const FOOTER: &str = "筛选成绩来自上次同步存档 · /p pull 可更新";

pub const WARM_MIN: usize = 16;

pub const WARM_PARALLEL: usize = 8;

pub fn canvas_size(req: &Request) -> (i32, i32) {
    layout::Page::new(&req.sections).size()
}

pub fn song_ids(sections: &[Section]) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for section in sections {
        for row in &section.items {
            if !row.song_id.is_empty() && !ids.contains(&row.song_id) {
                ids.push(row.song_id.clone());
            }
        }
    }
    ids
}

pub async fn warm(context: Arc<RenderContext>, root: PathBuf, sections: &[Section]) {
    let ids = song_ids(sections);
    if ids.len() < WARM_MIN {
        return;
    }
    let page = layout::Page::new(sections);
    let side = (page.tier.tile_h - 16.0).clamp(40.0, 60.0).round() as i32;
    let target = (side - 2).max(1);
    let jobs: Vec<baked::Job> = ids
        .iter()
        .filter_map(|song_id| baked::Job::song(song_id, target, target, baked::Fit::LegacyCover))
        .collect();
    baked::warm(context, root, jobs).await;
}

pub fn draw(kit: &CanvasKit<'_>, root: &Path, req: &Request) {
    let page = layout::Page::new(&req.sections);
    let summary = Summary::of(&req.sections);
    let (width, height) = page.size();
    let bands = aurorix_render::bands_for(width, height, aurorix_render::band_threads());
    let area = Rect::from_xywh(0.0, 0.0, page.tier.canvas_w, page.height);
    if aurorix_render::paint_parallel(kit, area, bands, |band_kit, clip| {
        paint(band_kit, root, req, &page, &summary, clip);
    })
    .is_err()
    {
        paint(kit, root, req, &page, &summary, area);
    }
}

fn paint(
    kit: &CanvasKit<'_>,
    root: &Path,
    req: &Request,
    page: &layout::Page,
    summary: &Summary,
    clip: Rect,
) {
    scroll_shape(kit, root, req, page);
    let head_area = Rect::from_ltrb(
        0.0,
        (page.head.title_base - layout::TITLE_SIZE).max(0.0),
        page.tier.canvas_w,
        page.divider.bottom(),
    );
    if clip.intersects(head_area) {
        header(kit, root, req, page);
    }
    if clip.intersects(page.summary) || clip.intersects(page.total_bar) {
        stats(kit, summary, page);
    }
    guides(kit, &req.sections, page, clip);
    cards(kit, root, &req.sections, page, clip);
    let foot_area = Rect::from_xywh(
        0.0,
        page.foot_base - FOOT_SIZE * 2.0,
        page.tier.canvas_w,
        page.height - page.foot_base + FOOT_SIZE * 2.0,
    );
    if clip.intersects(foot_area) {
        panel::draw_footer_sized(
            kit,
            page.tier.margin,
            page.tier.canvas_w,
            page.foot_base,
            FOOTER,
            FOOT_SIZE,
            FOOT_INK,
        );
    }
}

fn scroll_shape(kit: &CanvasKit<'_>, root: &Path, req: &Request, page: &layout::Page) {
    let area = Rect::from_xywh(0.0, 0.0, page.tier.canvas_w, page.height);
    backdrop::draw_for(kit, root, area, &req.backdrop);
}

fn at(anchor: panel::Anchor, x: f32, baseline: f32, size: f32, ink: Color) -> panel::Text {
    match anchor {
        panel::Anchor::Left => panel::Text::left(x, baseline, size, ink),
        panel::Anchor::Center => panel::Text::center(x, baseline, size, ink),
        panel::Anchor::Right => panel::Text::right(x, baseline, size, ink),
    }
}

fn put(kit: &CanvasKit<'_>, style: &TextStyle, value: &str, area: panel::Text) -> f32 {
    if value.is_empty() {
        return 0.0;
    }
    panel::soft_text(kit, style, value, area)
}

fn header(kit: &CanvasKit<'_>, root: &Path, req: &Request, page: &layout::Page) {
    let plate = player_hud::draw(
        kit,
        root,
        &player_hud::Spec::new(
            &req.player,
            page.tier.canvas_w,
            page.tier.hud_scale,
            0.0,
        ),
    );
    let limit = (plate - page.tier.margin - 24.0).max(320.0);
    let left = page.tier.margin.round();
    let title_style = sketch::text_style(sketch::FONT_DISPLAY, TITLE_SIZE, WHITE);
    let title = sketch::ellipsize(kit, &title_style, &req.title, limit);
    sketch::draw_text(kit, &title_style, &title, left, page.head.title_base, WHITE);
    let sub_style = sketch::text_style(sketch::FONT_BODY, SUB_SIZE, SUB);
    let sub = sketch::ellipsize(kit, &sub_style, &req.note, limit);
    sketch::draw_text(kit, &sub_style, &sub, left, page.head.sub_base, SUB);
    panel::fade_line(kit, page.divider, WHITE, DIVIDER_TAIL);
    sketch::ph_fill(
        kit,
        Rect::from_xywh(
            page.tier.margin,
            (page.divider.top() - layout::ANCHOR_H / 2.0).round(),
            layout::ANCHOR_W,
            layout::ANCHOR_H,
        ),
        WHITE,
    );
}

fn stats(kit: &CanvasKit<'_>, summary: &Summary, page: &layout::Page) {
    let cells = [
        (LABEL_PROGRESS, summary.progress(), WHITE),
        (LABEL_ACC, summary.acc_text(), WHITE),
        (LABEL_AP, summary.ap.to_string(), GOLD),
        (LABEL_FC, summary.fc.to_string(), ICE),
        (LABEL_V, summary.white_v.to_string(), WHITE),
    ];
    let label_base = (page.summary.top() + layout::LABEL_BASE_DROP).round();
    let value_base = (page.summary.top() + layout::VALUE_BASE_DROP).round();
    let label_style = sketch::text_style(sketch::FONT_BODY, LABEL_SIZE, MUTE);
    for (index, (label, value, ink)) in cells.iter().enumerate() {
        let (x, anchor) = page.summary_anchor(index);
        put(
            kit,
            &label_style,
            label,
            at(anchor, x, label_base, LABEL_SIZE, MUTE),
        );
        let value_style = sketch::text_style(sketch::FONT_DISPLAY, VALUE_SIZE, *ink);
        put(
            kit,
            &value_style,
            value,
            at(anchor, x, value_base, VALUE_SIZE, *ink),
        );
    }
    let (x0, _) = page.summary_anchor(0);
    let progress_style = sketch::text_style(sketch::FONT_DISPLAY, VALUE_SIZE, WHITE);
    let width = sketch::text_width(kit, &progress_style, &summary.progress()).round();
    let pct_style = sketch::text_style(sketch::FONT_BODY, PCT_SIZE, SUB);
    put(
        kit,
        &pct_style,
        &summary.percent_text(),
        at(
            panel::Anchor::Left,
            (x0 + width + PCT_GAP).round(),
            (value_base - 4.0).round(),
            PCT_SIZE,
            SUB,
        ),
    );
    grade_bar::draw_grade_bar(kit, page.total_bar, &summary.tiers());
}

fn guides(kit: &CanvasKit<'_>, sections: &[Section], page: &layout::Page, clip: Rect) {
    let style = sketch::text_style(sketch::FONT_BODY, COUNT_SIZE, MUTE);
    let base_drop = (COUNT_SIZE * 0.36).round();
    for (index, (section, block)) in sections.iter().zip(page.blocks.iter()).enumerate() {
        if !block.head.intersects(clip) {
            continue;
        }
        let center_y = block.head.center_y();
        let right = page.tier.right();
        let note = section.note();
        let note_width = sketch::text_width(kit, &style, &note).round();
        let note_left = (right - note_width).round();
        let row_right = match index {
            0 => {
                let legend_right = (note_left - NOTE_GAP).round();
                let legend_left = grade_bar::legend_items_sized(
                    kit,
                    legend_right,
                    center_y,
                    LEGEND_SIDE,
                    LEGEND_SIZE,
                )[0]
                    .0
                    .left();
                grade_bar::draw_grade_legend_sized(
                    kit,
                    legend_right,
                    center_y,
                    LEGEND_SIDE,
                    LEGEND_SIZE,
                    MUTE,
                );
                (legend_left - LEGEND_DROP).round()
            }
            _ => (note_left - NOTE_GAP).round(),
        };
        let row = Rect::from_xywh(
            page.tier.margin,
            block.head.top().round(),
            (row_right - page.tier.margin).max(200.0),
            block.head.height(),
        );
        panel::inline_header_sized(kit, row, &section.label, "", GUIDE_TITLE);
        sketch::text_right(
            kit,
            &style,
            &note,
            right,
            (center_y + base_drop).round(),
            MUTE,
        );
    }
}

fn cards(
    kit: &CanvasKit<'_>,
    root: &Path,
    sections: &[Section],
    page: &layout::Page,
    clip: Rect,
) {
    for (index, section) in sections.iter().enumerate() {
        for (slot, row) in section.items.iter().enumerate() {
            let area = layout::tile_at(page, index, slot);
            if !area.intersects(clip) {
                continue;
            }
            tile::draw(kit, root, area, row, slot);
        }
    }
}

#[cfg(all(test, feature = "visual-tests"))]
mod tests {
    use std::path::Path as StdPath;
    use std::sync::Arc;

    use aurorix_render::{CanvasKit, RenderContext, SkiaBackend};

    use super::*;
    use crate::cards::{
        card_request, device_scale, register_fonts, render_offloaded, with_device_scale,
    };
    use crate::model::Song;

    const SMALL_OUT: &str = "/tmp/phigros-verify/09-list.jpg";

    const BIG_OUT: &str = "/tmp/phigros-verify/09-list-350.jpg";

    const CHART_NAMES: [&str; 4] = ["EZ", "HD", "IN", "AT"];

    const IN_CHART: usize = 2;

    const STRESS_ROWS: usize = crate::settings::RENDER_ROWS;

    fn library() -> Vec<Song> {
        let db = crate::assets_root().join("../data/phi.db");
        let Ok(catalog) = crate::domain::catalog::Catalog::open(&db) else {
            return Vec::new();
        };
        catalog.songs().to_vec()
    }

    fn band_of(song: &Song) -> Option<f64> {
        let chart = &song.charts[2];
        chart.known().then(|| (chart.constant * 10.0).round() / 10.0)
    }

    fn row_of(song: &Song, difficulty: usize, index: usize) -> Row {
        let chart = &song.charts[difficulty];
        let (score, grade, acc) = match index % 11 {
            0 => (1_000_000, "PHI", 100.0),
            1 => (999_200, "FC", 99.87),
            2 => (991_400, "FC", 99.31),
            3 => (978_300, "V", 98.62),
            4 => (966_100, "V", 97.94),
            5 => (940_500, "S", 96.12),
            6 => (905_800, "A", 94.33),
            7 => (842_600, "B", 91.07),
            8 => (703_400, "C", 84.20),
            _ => (918_500, "A", 89.41),
        };
        Row {
            song_id: song.id.clone(),
            title: song.title.clone(),
            difficulty: String::from(CHART_NAMES[difficulty]),
            constant: chart.constant,
            has_constant: chart.known(),
            score,
            acc,
            grade: String::from(grade),
            rating: chart.constant - 0.18 - index as f64 * 0.01,
            rank: index as i32 + 1,
            push: (index % 4 == 0).then(|| (acc + 3.4).min(100.0)),
        }
    }

    fn player() -> crate::cards::player::Player {
        crate::cards::player::Player {
            has_player: true,
            name: String::from("Okamikko"),
            avatar: String::from("avatar_1"),
            rank: 3,
            rank_level: 4,
            rks: 16.1234,
        }
    }

    fn small_request(songs: &[Song]) -> Request {
        let mut picked: Vec<Row> = Vec::new();
        for band in [15.9_f64, 15.8, 15.7] {
            for song in songs
                .iter()
                .filter(|song| band_of(song) == Some(band))
                .take(9)
            {
                let index = picked.len();
                picked.push(row_of(song, IN_CHART, index));
            }
        }
        Request {
            player: player(),
            title: String::from("定数 15.7-15.9 IN"),
            note: format!("命中 {} 张谱面 · 按定数从高到低", picked.len()),
            backdrop: picked
                .first()
                .map(|row| row.song_id.clone())
                .unwrap_or_default(),
            sections: model::group(picked, Grouping::Constant),
        }
    }

    fn big_request(songs: &[Song]) -> Request {
        let mut rows: Vec<Row> = Vec::with_capacity(STRESS_ROWS);
        for song in songs {
            for difficulty in 0..CHART_NAMES.len() {
                if rows.len() >= STRESS_ROWS {
                    break;
                }
                if !song.charts[difficulty].known() {
                    continue;
                }
                let index = rows.len();
                rows.push(row_of(song, difficulty, index));
            }
        }
        Request {
            player: player(),
            title: String::from("定数 1.0-16.9 全库"),
            note: format!("命中 {} 张谱面 · 按定数从高到低", rows.len()),
            backdrop: rows
                .first()
                .map(|row| row.song_id.clone())
                .unwrap_or_default(),
            sections: model::group(rows, Grouping::Constant),
        }
    }
    async fn export(
        context: &Arc<RenderContext>,
        root: &StdPath,
        req: &Request,
        out: &str,
        label: &str,
    ) -> (i32, i32, usize, u128, usize) {
        let (width, height) = canvas_size(req);
        let (out_width, out_height) = crate::cards::device_size(width, height);
        if height <= 3400 {
            assert_eq!(
                device_scale(width, height),
                1.0,
                "{label} 短图必须保持 device_scale 1.0"
            );
        } else {
            assert!(
                device_scale(width, height) < 1.0,
                "{label} 长图必须触发安全缩放"
            );
            assert!(out_width <= 1540, "{label} 长图输出宽越界: {out_width}");
        }
        let page = layout::Page::new(&req.sections);
        let smallest = tile::SUB_SIZE
            .min(tile::BADGE_SIZE)
            .min(tile::TITLE_SIZE)
            .min(tile::SCORE_SIZE);
        assert!(smallest >= 14.0, "{label} 最小字号不足: {smallest}");
        let rows: usize = req.sections.iter().map(Section::count).sum();
        let mut cold = 0_u128;
        let mut size = 0_usize;
        for pass in 0..2 {
            let request = card_request(width, height);
            let start = std::time::Instant::now();
            let owned_root = root.to_path_buf();
            let owned = req.clone();
            let bytes = render_offloaded(context, request, move |canvas, kit_context| {
                let kit = CanvasKit::with_chain(canvas, kit_context, sketch::font_chain());
                with_device_scale(&kit, width, height, || draw(&kit, &owned_root, &owned));
            })
            .await
            .expect("渲染失败")
            .to_vec();
            let elapsed = start.elapsed().as_millis();
            if pass == 0 {
                if let Some(parent) = StdPath::new(out).parent() {
                    std::fs::create_dir_all(parent).expect("建出图目录");
                }
                std::fs::write(out, &bytes).expect("写出预览图");
                let image = aurorix_render::skia_safe::Image::from_encoded(
                    aurorix_render::skia_safe::Data::new_copy(&bytes),
                )
                .expect("解码头");
                assert_eq!((image.width(), image.height()), (out_width, out_height));
                assert!(bytes.len() > 20_000, "字节数必须大于 20000");
                cold = elapsed;
                size = bytes.len();
                println!(
                    "{label}: {width}x{height} {rows} 条 {} 列 冷 {elapsed} ms {} 字节",
                    page.tier.cols,
                    bytes.len()
                );
            } else {
                println!("{label}: 热 {elapsed} ms");
            }
        }
        (out_width, out_height, rows, cold, size)
    }

    #[cfg(all(test, feature = "visual-tests"))]
    #[tokio::test]
    async fn render_list() {
        let root = crate::assets_root();
        register_fonts(&root);
        let assets = Arc::new(crate::assets_in(&root));
        let context = RenderContext::new(SkiaBackend::handle(), 64, 512 * 1024 * 1024)
            .with_asset_loader(assets.loader());
        let songs = library();
        assert!(songs.len() >= 100, "曲库不足 100 首: {}", songs.len());
        let small = small_request(&songs);
        assert!(small.sections.len() >= 2, "常规版至少要跨两个定数分组");
        assert!(small
            .sections
            .iter()
            .flat_map(|section| section.items.iter())
            .any(|row| row.push.is_some()));
        let (_, _, rows, _, _) = export(&context, &root, &small, SMALL_OUT, "09-list").await;
        assert_eq!(rows, small.sections.iter().map(Section::count).sum::<usize>());
        let big = big_request(&songs);
        assert!(big.sections.iter().all(|section| section.label.starts_with("LV ")));
        let start = std::time::Instant::now();
        warm(Arc::clone(&context), root.clone(), &big.sections).await;
        println!("09-list-350: 预热 {} ms", start.elapsed().as_millis());
        export(&context, &root, &big, BIG_OUT, "09-list-350").await;
    }
}
