use std::path::{Path, PathBuf};
use std::sync::Arc;

use aurorix_render::{CanvasKit, Color, RenderContext};

use crate::cards::baked::{self, Fit, Job};
use crate::cards::{backdrop, panel, player_hud, sketch};

pub mod hero;
pub mod layout;
pub mod model;
pub mod table;

pub use model::{ChapterDetailCell, ChapterDetailRequest, ChapterDetailSong, Summary};

pub const CANVAS_W: i32 = 1400;

pub const MARGIN: f32 = 44.0;

pub const X0: f32 = 60.0;

pub const RIGHT: f32 = 1340.0;

pub const TITLE_SIZE: f32 = 32.0;

pub const ENG_SIZE: f32 = 14.0;

pub const ENG_GAP: f32 = 12.0;

pub const GUIDE_MATRIX: &str = "曲目成绩";

pub const GUIDE_DETAIL: &str = "章节详情";

pub const GUIDE_ENG: &str = "CHAPTER DETAIL";

pub const FOOTER: &str = "成绩来自上次同步存档 · /p pull 可更新";

pub const WHITE: Color = Color::WHITE;

pub const ICE: Color = Color::new(0x52, 0xD1, 0xFF, 0xFF);

pub const GOLD: Color = Color::new(0xFF, 0xD8, 0x5E, 0xFF);

pub const PALE: Color = Color::new(0xF2, 0xF6, 0xFC, 0xFF);

pub const STEEL: Color = Color::new(0xE4, 0xEC, 0xF6, 0xE8);

pub const DIM: Color = Color::new(0xFF, 0xFF, 0xFF, 0x7A);

pub const MUTE: Color = Color::new(0xBE, 0xCE, 0xE4, 0xC7);

pub const SUB: Color = Color::new(0xD2, 0xE0, 0xF2, 0xD6);

pub const FAINT: Color = Color::new(0xFF, 0xFF, 0xFF, 0x57);

pub const MISS: Color = Color::new(0xFF, 0xFF, 0xFF, 0x29);

pub const RULE_INK: Color = Color::new(0xFF, 0xFF, 0xFF, 0x14);

pub const TOTAL_INK: Color = Color::new(0xFF, 0xFF, 0xFF, 0x0F);

pub const TOTAL_EDGE: Color = Color::new(0xFF, 0xFF, 0xFF, 0x29);

pub const ZERO_ALPHA: u8 = 0x3D;

pub fn canvas_size(req: &ChapterDetailRequest) -> (i32, i32) {
    (
        CANVAS_W,
        layout::Page::new(req.songs.len()).height.round() as i32,
    )
}

pub fn style(family: &str, size: f32, ink: Color) -> aurorix_render::TextStyle {
    sketch::text_style(family, size, ink)
}

#[derive(Clone, Copy)]
pub struct Label<'a> {
    pub value: &'a str,
    pub x: f32,
    pub baseline: f32,
    pub size: f32,
    pub ink: Color,
    pub family: &'static str,
    pub align: u8,
}

impl<'a> Label<'a> {
    pub fn new(
        value: &'a str,
        x: f32,
        baseline: f32,
        size: f32,
        ink: Color,
        family: &'static str,
    ) -> Self {
        Self {
            value,
            x,
            baseline,
            size,
            ink,
            family,
            align: layout::ALIGN_LEFT,
        }
    }

    pub fn align(mut self, align: u8) -> Self {
        self.align = align;
        self
    }
}

pub fn put_at(kit: &CanvasKit<'_>, label: Label<'_>) -> f32 {
    if label.value.is_empty() {
        return 0.0;
    }
    let text = style(label.family, label.size, label.ink);
    let x = label.x.round();
    let baseline = label.baseline.round();
    let width = sketch::text_width(kit, &text, label.value).round();
    match label.align {
        layout::ALIGN_CENTER => {
            sketch::text_center(kit, &text, label.value, x, baseline, label.ink)
        }
        layout::ALIGN_RIGHT => sketch::text_right(kit, &text, label.value, x, baseline, label.ink),
        _ => sketch::draw_text(kit, &text, label.value, x, baseline, label.ink),
    };
    width
}

pub fn measure(kit: &CanvasKit<'_>, value: &str, size: f32, font: &str) -> f32 {
    if value.is_empty() {
        return 0.0;
    }
    let text = style(font, size, WHITE);
    sketch::text_width(kit, &text, value).round()
}

pub fn ink_of(value: usize, ink: Color) -> Color {
    if value > 0 {
        ink
    } else {
        Color::new(ink.r, ink.g, ink.b, ZERO_ALPHA)
    }
}

fn head(kit: &CanvasKit<'_>, root: &Path, req: &ChapterDetailRequest, page: &layout::Page) {
    let plate = player_hud::draw(
        kit,
        root,
        &player_hud::Spec::new(
            &req.player,
            layout::CANVAS_W,
            layout::CANVAS_W / crate::cards::player::CALIB_WIDTH,
            0.0,
        ),
    );
    let limit = (plate - MARGIN - 24.0).max(240.0);
    let base = page.head_baseline(TITLE_SIZE);
    let title_style = style(sketch::FONT_DISPLAY, TITLE_SIZE, WHITE);
    let title = sketch::ellipsize(kit, &title_style, GUIDE_DETAIL, limit);
    let width = sketch::draw_text(kit, &title_style, &title, MARGIN, base, WHITE);
    let eng = style(sketch::FONT_BODY, ENG_SIZE, DIM);
    let room = (limit - width - ENG_GAP).max(0.0);
    if room > 0.0 {
        let value = sketch::ellipsize(kit, &eng, GUIDE_ENG, room);
        sketch::draw_text(
            kit,
            &eng,
            &value,
            (MARGIN + width + ENG_GAP).round(),
            base,
            DIM,
        );
    }
}

fn backdrop(kit: &CanvasKit<'_>, root: &Path, req: &ChapterDetailRequest, page: &layout::Page) {
    let area = aurorix_render::skia_safe::Rect::from_xywh(0.0, 0.0, layout::CANVAS_W, page.height);
    match crate::cards::chapter_key(root, &req.banner) {
        Some(key) => backdrop::draw(kit, area, &key),
        None => backdrop::draw_for(kit, root, area, &req.backdrop),
    }
}

pub async fn warm(
    context: Arc<RenderContext>,
    root: PathBuf,
    banner: String,
    fallback: String,
    ids: Vec<String>,
) {
    let page = layout::Page::new(ids.len().max(1));
    let hero_w = page.cover.width().round() as i32;
    let hero_h = page.cover.height().round() as i32;
    let mut jobs: Vec<Job> = Vec::new();
    if !banner.is_empty() {
        match crate::cards::chapter_key(&root, &banner) {
            Some(_) => {
                if let Some(job) = Job::chapter(&banner, hero_w, hero_h, Fit::LegacyCover) {
                    jobs.push(job);
                }
            }
            None => {
                if let Some(job) = Job::song(&fallback, hero_w, hero_h, Fit::LegacyCover) {
                    jobs.push(job);
                }
            }
        }
    } else if let Some(job) = Job::song(&fallback, hero_w, hero_h, Fit::LegacyCover) {
        jobs.push(job);
    }
    let thumb_w = layout::THUMB_W.round() as i32;
    let thumb_h = layout::THUMB_H.round() as i32;
    for id in &ids {
        if let Some(job) = Job::song(id, thumb_w, thumb_h, Fit::LegacyCover) {
            jobs.push(job);
        }
    }
    baked::warm(context, root, jobs).await;
}

pub fn draw(kit: &CanvasKit<'_>, root: &Path, req: &ChapterDetailRequest) {
    let page = layout::Page::new(req.songs.len());
    let summary = Summary::of(req);
    backdrop(kit, root, req, &page);
    head(kit, root, req, &page);
    hero::draw(kit, root, req, &summary, &page);
    table::draw(kit, root, req, &summary, &page);
    panel::draw_footer(kit, MARGIN, layout::CANVAS_W, page.foot_base, FOOTER);
}

#[cfg(test)]
mod tests {
    use super::model::{ChapterDetailCell, ChapterDetailSong};
    use super::*;
    use crate::cards::player::Player;
    use crate::model::{grade_of, Difficulty, Song};

    fn library() -> Vec<Song> {
        let root = crate::assets_root();
        let Ok(catalog) = crate::domain::catalog::Catalog::open(root.join("../data/phi.db")) else {
            return Vec::new();
        };
        catalog.songs().to_vec()
    }

    fn score_for(index: usize) -> i32 {
        match index % 6 {
            0 => 1_000_000,
            1 => 993_120,
            2 => 972_450,
            3 => 945_610,
            4 => 912_300,
            _ => 862_100,
        }
    }

    fn request() -> ChapterDetailRequest {
        let all = library();
        let difficulties = Difficulty::playable_all().to_vec();
        let mut songs: Vec<ChapterDetailSong> = Vec::new();
        for (index, song) in all.iter().take(12).enumerate() {
            let mut cells: Vec<ChapterDetailCell> = Vec::with_capacity(difficulties.len());
            for (slot, difficulty) in difficulties.iter().enumerate() {
                let Some(chart) = song.chart(*difficulty) else {
                    cells.push(ChapterDetailCell::default());
                    continue;
                };
                let skipped = (index == 9 && slot == 2) || (index == 10 && slot == 3);
                if skipped {
                    cells.push(ChapterDetailCell {
                        constant: chart.constant,
                        ..ChapterDetailCell::default()
                    });
                    continue;
                }
                let score = score_for(index) - slot as i32 * 1_200;
                let acc = 100.0 - f64::from(1_000_000 - score) / 10_000.0;
                let fc = matches!(index % 6, 0 | 1);
                cells.push(ChapterDetailCell {
                    constant: chart.constant,
                    grade: String::from(grade_of(score, fc).name()),
                    score,
                    acc,
                });
            }
            songs.push(ChapterDetailSong {
                song_id: song.id.clone(),
                title: song.title.clone(),
                sub: song.composer.clone(),
                cells,
            });
        }
        ChapterDetailRequest {
            title: String::from("霓虹灯牌"),
            label: String::from("第五章"),
            player: Player {
                has_player: true,
                name: String::from("Okamikko"),
                avatar: String::from("avatar_1"),
                rank: 3,
                rank_level: 4,
                rks: 16.1234,
            },
            backdrop: String::new(),
            banner: String::from("Chapter 5 霓虹灯牌"),
            songs,
        }
    }

    #[cfg(all(test, feature = "visual-tests"))]
    fn real_request(chapter_name: &str) -> Option<ChapterDetailRequest> {
        let root = crate::assets_root();
        let db = if root.join("data/phi.db").exists() {
            root.join("data/phi.db")
        } else {
            root.join("../data/phi.db")
        };
        let catalog = crate::domain::catalog::Catalog::open(db).ok()?;
        let chapter = catalog
            .chapters()
            .iter()
            .find(|item| item.name == chapter_name)?;
        let difficulties = Difficulty::playable_all().to_vec();
        let mut songs: Vec<ChapterDetailSong> = Vec::new();
        for (index, song) in catalog
            .songs()
            .iter()
            .filter(|song| song.counts_for_stats() && song.chapter == chapter.name)
            .enumerate()
        {
            let mut cells = Vec::with_capacity(difficulties.len());
            for (slot, difficulty) in difficulties.iter().enumerate() {
                let Some(chart) = song.chart(*difficulty) else {
                    cells.push(ChapterDetailCell::default());
                    continue;
                };
                let score = score_for(index) - slot as i32 * 1_200;
                let acc = 100.0 - f64::from(1_000_000 - score) / 10_000.0;
                let fc = matches!(index % 6, 0 | 1);
                cells.push(ChapterDetailCell {
                    constant: chart.constant,
                    grade: String::from(grade_of(score, fc).name()),
                    score,
                    acc,
                });
            }
            songs.push(ChapterDetailSong {
                song_id: song.id.clone(),
                title: song.title.clone(),
                sub: song.composer.clone(),
                cells,
            });
        }
        Some(ChapterDetailRequest {
            title: match chapter.display.is_empty() {
                true => chapter.name.clone(),
                false => chapter.display.clone(),
            },
            label: chapter.label.clone(),
            player: Player {
                has_player: true,
                name: String::from("Okamikko"),
                avatar: String::from("avatar_1"),
                rank: 3,
                rank_level: 4,
                rks: 16.1234,
            },
            backdrop: String::new(),
            banner: chapter.name.clone(),
            songs,
        })
    }

    #[test]
    fn fixture_covers_every_grade_state() {
        let req = request();
        assert_eq!(req.songs.len(), 12);
        let summary = Summary::of(&req);
        let charts: usize = req
            .songs
            .iter()
            .map(|song| song.cells.iter().filter(|cell| cell.constant > 0.0).count())
            .sum();
        assert_eq!(summary.total_charts, charts);
        for (tier, count) in summary.tiers.iter().enumerate().take(6) {
            assert!(*count > 0, "夹具必须覆盖第 {tier} 档评级");
        }
        assert!(summary.unplayed() > 0, "夹具必须含未游玩谱面");
        assert_eq!(
            summary.tiers.iter().sum::<usize>() + summary.unplayed(),
            charts
        );
    }

    #[cfg(all(test, feature = "visual-tests"))]
    #[tokio::test]
    async fn render_chapterdetail() {
        let root = crate::assets_root();
        crate::cards::register_fonts(&root);
        let assets = std::sync::Arc::new(crate::assets_in(&root));
        let context = aurorix_render::RenderContext::new(
            aurorix_render::SkiaBackend::handle(),
            64,
            256 * 1024 * 1024,
        )
        .with_asset_loader(assets.loader());
        let mut cases: Vec<(&str, ChapterDetailRequest)> = vec![("neon", request())];
        for (slug, name) in [
            ("vivid", "Chapter EX-vivid/stasis 精选集"),
            ("vault", "Chapter 9 穹顶孤舟"),
            ("legacy", "Chapter Legacy 过去的章节"),
        ] {
            if let Some(req) = real_request(name) {
                cases.push((slug, req));
            }
        }
        for (slug, req) in cases {
            let (width, height) = canvas_size(&req);
            let mut cold = 0_u128;
            let mut hot = 0_u128;
            let mut bytes: Vec<u8> = Vec::new();
            for pass in 0..2 {
                let render = crate::cards::card_request(width, height);
                let start = std::time::Instant::now();
                let owned_root = root.clone();
                let owned = req.clone();
                let rendered = crate::cards::render_offloaded(&context, render, move |canvas, ctx| {
                    let kit = aurorix_render::CanvasKit::with_chain(canvas, ctx, sketch::font_chain());
                    draw(&kit, &owned_root, &owned);
                })
                .await
                .expect("渲染失败")
                .to_vec();
                let elapsed = start.elapsed().as_millis();
                if pass == 0 {
                    cold = elapsed;
                } else {
                    hot = elapsed;
                }
                bytes = rendered;
            }
            let out = match slug {
                "neon" => String::from("/tmp/phigros-verify/15-chapterdetail.png"),
                _ => format!("/tmp/phigros-verify/15-chapterdetail-{slug}.png"),
            };
            if let Some(parent) = Path::new(out.as_str()).parent() {
                std::fs::create_dir_all(parent).expect("建出图目录");
            }
            std::fs::write(out.as_str(), &bytes).expect("写出 PNG");
            let image = aurorix_render::skia_safe::Image::from_encoded(
                aurorix_render::skia_safe::Data::new_copy(&bytes),
            )
            .expect("解码头");
            println!(
                "chapterdetail[{slug}] 冷 {cold} ms / 热 {hot} ms {} 字节 {}x{}",
                bytes.len(),
                image.width(),
                image.height()
            );
            assert_eq!((image.width(), image.height()), (width, height));
            assert!(bytes.len() > 20000, "字节数必须大于 20000");
        }
    }
}
