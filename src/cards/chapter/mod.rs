use std::path::{Path, PathBuf};
use std::sync::Arc;

use aurorix_render::skia_safe::Rect;
use aurorix_render::{CanvasKit, Color, RenderContext};

use crate::cards::baked;
use crate::cards::{backdrop, grade_bar, panel, player_hud, sketch};

pub mod card;
pub mod layout;
pub mod model;

pub use model::{ChapterRequest, ChapterStat, Summary};

pub const CANVAS_W: i32 = 1680;

pub const MARGIN: f32 = layout::MARGIN;

pub const TITLE_SIZE: f32 = 48.0;

pub const SUB_SIZE: f32 = 18.0;

pub const LABEL_SIZE: f32 = 16.0;

pub const VALUE_SIZE: f32 = 32.0;

pub const PCT_SIZE: f32 = 18.0;

pub const PCT_GAP: f32 = 10.0;

pub const TITLE: &str = "章节总览";

pub const GUIDE: &str = "章节列表";

pub const GUIDE_TITLE: f32 = 21.0;

pub const LEGEND_SIDE: f32 = 10.0;

pub const LEGEND_SIZE: f32 = 16.0;

pub const FOOTER: &str = "章节成绩来自上次同步存档 · /p pull 可更新";

pub const FOOT_SIZE: f32 = 18.0;

pub const FOOT_INK: Color = Color::new(0xCE, 0xDC, 0xEE, 0xDB);

pub const WHITE: Color = Color::WHITE;

pub const ICE: Color = Color::new(0x52, 0xD1, 0xFF, 0xFF);

pub const GOLD: Color = Color::new(0xFF, 0xD8, 0x5E, 0xFF);

pub const MUTE: Color = Color::new(0xBE, 0xCE, 0xE4, 0xC7);

pub const SUB: Color = Color::new(0xE2, 0xEC, 0xF8, 0xD6);

pub const PALE: Color = Color::new(0xCD, 0xDC, 0xF0, 0xD1);

pub const ZERO_ALPHA: u8 = 0x52;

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
    let text = sketch::text_style(label.family, label.size, label.ink);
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

pub fn canvas_size(req: &ChapterRequest) -> (i32, i32) {
    let page = layout::Page::new(req.chapters.len());
    (CANVAS_W, page.height.round() as i32)
}

fn header(
    kit: &CanvasKit<'_>,
    root: &Path,
    req: &ChapterRequest,
    summary: &Summary,
    page: &layout::Page,
) -> f32 {
    let plate = player_hud::draw(
        kit,
        root,
        &player_hud::Spec::new(&req.player, layout::CANVAS_W, layout::HUD_SCALE, 0.0),
    );
    let limit = (plate - MARGIN - 24.0).max(320.0);
    let head = page.head(TITLE_SIZE);
    let base = head.title_base;
    let title_style = sketch::text_style(sketch::FONT_DISPLAY, TITLE_SIZE, WHITE);
    let title = sketch::ellipsize(kit, &title_style, TITLE, limit);
    sketch::draw_text(kit, &title_style, &title, MARGIN, base, WHITE);
    let sub_style = sketch::text_style(sketch::FONT_BODY, SUB_SIZE, SUB);
    let sub = sketch::ellipsize(kit, &sub_style, &summary.note(), limit);
    sketch::draw_text(kit, &sub_style, &sub, MARGIN, head.sub_base, SUB);
    panel::fade_line(kit, page.divider, WHITE, Color::new(0xFF, 0xFF, 0xFF, 0x0F));
    sketch::ph_fill(
        kit,
        Rect::from_xywh(
            MARGIN,
            (page.divider.top() - layout::ANCHOR_H / 2.0).round(),
            layout::ANCHOR_W,
            layout::ANCHOR_H,
        ),
        WHITE,
    );
    plate
}

fn summary(kit: &CanvasKit<'_>, summary: &Summary, page: &layout::Page) {
    let cells = [
        (model::LABEL_PROGRESS, summary.count_text(), WHITE),
        (model::LABEL_AP, summary.ap.to_string(), GOLD),
        (model::LABEL_FC, summary.fc.to_string(), ICE),
        (model::LABEL_V, summary.white_v.to_string(), WHITE),
        (model::LABEL_FULL, summary.full_text(), WHITE),
    ];
    for (index, (label, value, ink)) in cells.iter().enumerate() {
        let (x, align) = page.summary_anchor(index);
        put_at(
            kit,
            Label::new(
                label,
                x,
                (page.summary.top() + layout::LABEL_BASE_DROP).round(),
                LABEL_SIZE,
                MUTE,
                sketch::FONT_BODY,
            )
            .align(align),
        );
        put_at(
            kit,
            Label::new(
                value,
                x,
                (page.summary.top() + layout::VALUE_BASE_DROP).round(),
                VALUE_SIZE,
                *ink,
                sketch::FONT_DISPLAY,
            )
            .align(align),
        );
    }
    let (x0, _) = page.summary_anchor(0);
    let percent = summary.percent();
    let width = sketch::text_width(
        kit,
        &sketch::text_style(sketch::FONT_DISPLAY, VALUE_SIZE, WHITE),
        &summary.count_text(),
    )
    .round();
    put_at(
        kit,
        Label::new(
            &percent,
            (x0 + width + PCT_GAP).round(),
            (page.summary.top() + layout::VALUE_BASE_DROP - 4.0).round(),
            PCT_SIZE,
            SUB,
            sketch::FONT_BODY,
        ),
    );
    grade_bar::draw_grade_bar(kit, page.total_bar, &summary.tiers());
}

fn guide(kit: &CanvasKit<'_>, page: &layout::Page) {
    let center_y = page.section.center_y();
    let legend_left =
        grade_bar::legend_items_sized(kit, layout::RIGHT, center_y, LEGEND_SIDE, LEGEND_SIZE)[0]
            .0
            .left();
    let row = Rect::from_xywh(
        MARGIN,
        page.section.top(),
        (legend_left - 20.0 - MARGIN).max(200.0),
        page.section.height(),
    );
    panel::inline_header_sized(kit, row, GUIDE, "", GUIDE_TITLE);
    grade_bar::draw_grade_legend_sized(
        kit,
        layout::RIGHT,
        center_y,
        LEGEND_SIDE,
        LEGEND_SIZE,
        MUTE,
    );
}

fn grid(kit: &CanvasKit<'_>, root: &Path, req: &ChapterRequest, page: &layout::Page) {
    for (index, item) in req.chapters.iter().enumerate() {
        card::draw(kit, root, item, layout::card_at(page, index));
    }
}

fn backdrop(kit: &CanvasKit<'_>, root: &Path, req: &ChapterRequest, page: &layout::Page) {
    let area = Rect::from_xywh(0.0, 0.0, layout::CANVAS_W, page.height);
    backdrop::draw_for(kit, root, area, &req.backdrop);
}

pub async fn warm(context: Arc<RenderContext>, root: PathBuf, banners: Vec<String>) {
    let width = layout::CARD_W.round() as i32;
    let height = layout::CARD_H.round() as i32;
    let jobs: Vec<baked::Job> = banners
        .iter()
        .filter_map(|name| baked::Job::chapter(name, width, height, baked::Fit::TrimCover))
        .collect();
    baked::warm(context, root, jobs).await;
}

pub fn draw(kit: &CanvasKit<'_>, root: &Path, req: &ChapterRequest) {
    let page = layout::Page::new(req.chapters.len());
    let summary = Summary::of(req);
    backdrop(kit, root, req, &page);
    header(kit, root, req, &summary, &page);
    self::summary(kit, &summary, &page);
    guide(kit, &page);
    grid(kit, root, req, &page);
    panel::draw_footer_sized(
        kit,
        MARGIN,
        layout::CANVAS_W,
        page.foot_base,
        FOOTER,
        FOOT_SIZE,
        FOOT_INK,
    );
}

#[cfg(test)]
mod tests {
    use super::model::{ChapterStat, Summary};
    use super::*;

    const PALETTE: [(&str, &str, &str); 6] = [
        ("霓虹灯牌", "第五章", "Chapter 5 霓虹灯牌"),
        ("方舟蜃景", "第六章", "Chapter 6 方舟蜃景"),
        ("时钟链接", "第七章", "Chapter 7 时钟链接"),
        ("凌日潮汐", "第八章", "Chapter 8 凌日潮汐"),
        ("穹顶孤舟", "第九章", "Chapter 9 穹顶孤舟"),
        ("茶鸣拾贰律 精选集", "额外章节", "Chapter EX-茶鸣拾贰律 精选集"),
    ];

    fn chapter(index: usize) -> ChapterStat {
        let (name, label, banner) = PALETTE[index % PALETTE.len()];
        let total = 20 + (index as i32 % 7) * 3;
        let (ap, fc, white_v, other, played) = match index % 11 {
            0 => (total, 0, 0, 0, total),
            1 => (0, total, 0, 0, total),
            2 => (2, 4, total - 9, 3, total),
            3 => (0, 1, 2, 3, 6),
            4 => (0, 0, 0, 0, 0),
            _ => {
                let cleared = total / 2 + index as i32 % 3;
                let ap = cleared / 4;
                let fc = cleared / 4;
                let white_v = cleared / 4;
                let other = cleared - ap - fc - white_v;
                (ap, fc, white_v, other, (cleared + 4).min(total))
            }
        };
        ChapterStat {
            name: String::from(name),
            label: String::from(label),
            banner: String::from(banner),
            played,
            total,
            ap,
            fc,
            white_v,
            other,
        }
    }

    fn request(count: usize) -> ChapterRequest {
        ChapterRequest {
            chapters: (0..count).map(chapter).collect(),
            backdrop: String::from("000AinSophAur.Yumeji.0"),
            player: crate::cards::player::Player {
                has_player: true,
                name: String::from("Okamikko"),
                avatar: String::from("avatar_1"),
                rank: 3,
                rank_level: 4,
                rks: 16.1234,
            },
        }
    }


    #[cfg(all(test, feature = "visual-tests"))]
    fn real_request() -> Option<ChapterRequest> {
        let root = crate::assets_root();
        let db = if root.join("data/phi.db").exists() {
            root.join("data/phi.db")
        } else {
            root.join("../data/phi.db")
        };
        let catalog = crate::domain::catalog::Catalog::open(db).ok()?;
        let chapters: Vec<ChapterStat> = catalog
            .chapters()
            .iter()
            .enumerate()
            .map(|(index, chapter)| {
                let total = 8 + (index as i32 % 5) * 4;
                let played = (4 + index as i32 % 5).min(total);
                let ap = played / 3;
                let fc = played / 3;
                let white_v = played - ap - fc;
                ChapterStat {
                    name: match chapter.display.is_empty() {
                        true => chapter.name.clone(),
                        false => chapter.display.clone(),
                    },
                    label: chapter.label.clone(),
                    banner: chapter.name.clone(),
                    total,
                    played,
                    ap,
                    fc,
                    white_v,
                    other: 0,
                }
            })
            .collect();
        Some(ChapterRequest {
            chapters,
            backdrop: String::from("000AinSophAur.Yumeji.0"),
            player: crate::cards::player::Player {
                has_player: true,
                name: String::from("Okamikko"),
                avatar: String::from("avatar_1"),
                rank: 3,
                rank_level: 4,
                rks: 16.1234,
            },
        })
    }
    #[test]
    fn fixture_keeps_every_chapter_accounting_balanced() {
        let req = request(35);
        let summary = Summary::of(&req);
        for item in &req.chapters {
            assert_eq!(
                item.cleared(),
                item.ap + item.fc + item.white_v + item.other,
                "通关数必须等于四档之和"
            );
            assert!(item.cleared() <= item.played);
            assert!(item.played <= item.total);
        }
        assert_eq!(
            summary.cleared(),
            summary.ap + summary.fc + summary.white_v + summary.other
        );
        assert!(summary.cleared() <= summary.played && summary.played <= summary.total);
        assert!(summary.full > 0 && summary.full < summary.chapters);
        assert!(req.chapters.iter().any(|item| item.all_ap()));
        assert!(req
            .chapters
            .iter()
            .any(|item| item.all_fc() && !item.all_ap()));
        assert!(req.chapters.iter().any(|item| item.played == 0));
    }

    #[cfg(all(test, feature = "visual-tests"))]
    #[tokio::test]
    async fn render_chapter() {
        let root = crate::assets_root();
        crate::cards::register_fonts(&root);
        let assets = std::sync::Arc::new(crate::assets_in(&root));
        let context = aurorix_render::RenderContext::new(
            aurorix_render::SkiaBackend::handle(),
            64,
            512 * 1024 * 1024,
        )
        .with_asset_loader(assets.loader());
        for count in [14_usize, 35_usize] {
            let req = match count == 35 {
                true => real_request().unwrap_or_else(|| request(count)),
                false => request(count),
            };
            let (width, height) = canvas_size(&req);
            let mut cold = 0_u128;
            let mut hot = 0_u128;
            let mut bytes: Vec<u8> = Vec::new();
            for pass in 0..2 {
                let render = crate::cards::card_request(width, height);
                let start = std::time::Instant::now();
                let owned_root = root.clone();
                let owned = req.clone();
                let rendered =
                    crate::cards::render_offloaded(&context, render, move |canvas, ctx| {
                        let kit = aurorix_render::CanvasKit::with_chain(
                            canvas,
                            ctx,
                            sketch::font_chain(),
                        );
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
            let out = if count == 14 {
                "/tmp/phigros-verify/16-chapter.png"
            } else {
                "/tmp/phigros-verify/16-chapter-35.png"
            };
            if let Some(parent) = Path::new(out).parent() {
                std::fs::create_dir_all(parent).expect("建出图目录");
            }
            std::fs::write(out, &bytes).expect("写出 PNG");
            let image = aurorix_render::skia_safe::Image::from_encoded(
                aurorix_render::skia_safe::Data::new_copy(&bytes),
            )
            .expect("解码头");
            println!(
                "chapter {count} 章 冷 {cold} ms / 热 {hot} ms {} 字节 {}x{}",
                bytes.len(),
                image.width(),
                image.height()
            );
            assert_eq!((image.width(), image.height()), (width, height));
            assert!(bytes.len() > 20000, "字节数必须大于 20000");
        }
    }
}
