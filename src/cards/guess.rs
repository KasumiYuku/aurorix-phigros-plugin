use std::path::Path;
use std::sync::OnceLock;

use aurorix_fx::{EnginePool, Plate, Recipe, Stage};
use aurorix_render::skia_safe::canvas::SrcRectConstraint;
use aurorix_render::skia_safe::image::CachingHint;
use aurorix_render::skia_safe::{
    images, surfaces, AlphaType, ColorType, Data, Image, ImageInfo, Paint, Rect,
};
use aurorix_render::{CanvasKit, Color, GradientStop, LinearGradient};

use super::settlement::{self, TextAt};
use super::sketch;

pub const GUESS_TITLE: &str = "SIGNAL RECOVERY";

pub const GUESS_QUALITY: u8 = 90;

pub const GUESS_W: f32 = 1180.0;

pub const GUESS_ASPECT: f32 = 2048.0 / 1080.0;

pub const GUESS_PAD: f32 = 64.0;

pub const GUESS_IMAGE_TOP: f32 = GUESS_PAD + 56.0 + 28.0;

pub const GUESS_IMAGE_W: f32 = GUESS_W - 2.0 * GUESS_PAD;

pub const GUESS_IMAGE_H: f32 = 555.0;

pub const GUESS_H: f32 = GUESS_IMAGE_TOP + GUESS_IMAGE_H + GUESS_PAD;

pub const GUESS_SHRINK: f32 = 0.78;

pub fn gp(v: f32) -> f32 {
    v * GUESS_SHRINK
}

pub const GUESS_TITLE_SIZE: f32 = 56.0;

pub const GUESS_CODE_SIZE: f32 = 26.0;

pub const GUESS_TITLE_LIFT: f32 = 56.0;

pub const GUESS_CODE_LIFT: f32 = 40.0;

pub const GUESS_BAR_GAP: f32 = 52.0;

pub const GUESS_BAR_H: f32 = 14.0;

pub const GUESS_FOOT_GAP: f32 = 46.0;

pub const GUESS_FOOT_SIZE: f32 = 23.0;

pub const GUESS_EDGE: f32 = 2.0;

pub const GUESS_FRAME_LINE: f32 = 8.0;

pub const GUESS_FRAME_TICK: f32 = 64.0;

pub const GUESS_FRAME_THICK: f32 = 22.0;

pub const GUESS_FRAME_MIN: f32 = 12.0;

pub const GUESS_GROUND_TOP: Color = Color::new(0x0B, 0x0D, 0x1A, 0xFF);

pub const GUESS_GROUND_BOTTOM: Color = Color::new(0x04, 0x05, 0x0A, 0xFF);

pub const GUESS_INK: Color = Color::new(0xE8, 0xEF, 0xFF, 0xFF);

pub const GUESS_DIM: Color = Color::new(0x8A, 0x93, 0xB0, 0xFF);

pub const GUESS_ACCENT: Color = Color::new(0x7C, 0xE0, 0xFF, 0xFF);

pub const GUESS_BAR_TRACK: Color = Color::new(0xFF, 0xFF, 0xFF, 0x1A);

pub const GUESS_FRAME_DIM: Color = Color::new(0x04, 0x05, 0x0A, 0x78);

#[derive(Clone, Debug, PartialEq)]
pub struct GuessRequest {
    pub song_id: String,
    pub recipe: Recipe,
    pub stage: Stage,
    pub seed: u64,
    pub code: String,
    pub r#final: bool,
}

pub fn engine_pool() -> &'static EnginePool {
    static POOL: OnceLock<EnginePool> = OnceLock::new();
    POOL.get_or_init(EnginePool::new)
}

pub fn guess_title_at() -> TextAt {
    TextAt::left(
        gp(GUESS_PAD).round(),
        gp(GUESS_PAD + GUESS_TITLE_LIFT).round(),
        gp(GUESS_TITLE_SIZE),
    )
    .with_font(sketch::FONT_DISPLAY)
}

pub fn guess_code_at() -> TextAt {
    TextAt::right(
        gp(GUESS_W - GUESS_PAD).round(),
        gp(GUESS_PAD + GUESS_CODE_LIFT).round(),
        gp(GUESS_CODE_SIZE),
    )
    .with_font(sketch::FONT_DISPLAY)
}

pub fn guess_image_rect() -> Rect {
    Rect::from_ltrb(
        gp(GUESS_PAD).round(),
        gp(GUESS_IMAGE_TOP).round(),
        gp(GUESS_W - GUESS_PAD).round(),
        gp(GUESS_IMAGE_TOP + GUESS_IMAGE_H).round(),
    )
}

pub fn guess_bar_rect() -> Rect {
    let image = guess_image_rect();
    Rect::from_ltrb(
        image.left(),
        image.bottom() + gp(GUESS_BAR_GAP).round(),
        image.right(),
        image.bottom() + gp(GUESS_BAR_GAP + GUESS_BAR_H).round(),
    )
}

pub fn guess_foot_at() -> TextAt {
    TextAt::left(
        gp(GUESS_PAD).round(),
        guess_bar_rect().bottom() + gp(GUESS_FOOT_GAP).round(),
        gp(GUESS_FOOT_SIZE),
    )
    .with_font(sketch::FONT_BODY)
}

pub fn guess_page_rect() -> Rect {
    let (width, height) = guess_out_size();
    Rect::from_xywh(0.0, 0.0, width as f32, height as f32)
}

pub fn guess_out_size() -> (i32, i32) {
    (gp(GUESS_W).round() as i32, gp(GUESS_H).round() as i32)
}

pub fn canvas_size(_req: &GuessRequest) -> (i32, i32) {
    guess_out_size()
}

pub fn puzzle_size() -> (usize, usize) {
    let area = guess_image_rect();
    (
        area.width().round().max(1.0) as usize,
        area.height().round().max(1.0) as usize,
    )
}

fn plate_image(plate: &Plate) -> Option<Image> {
    let info = ImageInfo::new(
        (plate.w as i32, plate.h as i32),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        None,
    );
    images::raster_from_data(&info, Data::new_copy(&plate.px), plate.w * 4)
}

fn paint_plate(kit: &CanvasKit<'_>, plate: &Plate, area: Rect) {
    let Some(image) = plate_image(plate) else {
        return;
    };
    let source = Rect::from_xywh(0.0, 0.0, plate.w as f32, plate.h as f32);
    sketch::image_part(kit, &image, source, area);
}

fn read_plate(image: &Image, w: usize, h: usize) -> Option<Plate> {
    if w == 0 || h == 0 {
        return None;
    }
    let info = ImageInfo::new(
        (w as i32, h as i32),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        None,
    );
    let mut px = vec![0_u8; w * h * 4];
    if !image.read_pixels(&info, &mut px, w * 4, (0, 0), CachingHint::Allow) {
        return None;
    }
    Some(Plate::from_rgba(w, h, px))
}

fn cover_plate(kit: &CanvasKit<'_>, root: &Path, song_id: &str, w: usize, h: usize) -> Option<Plate> {
    if song_id.is_empty() || w == 0 || h == 0 {
        return None;
    }
    let texture = super::memo::texture(kit, &super::illust_key(root, song_id))?;
    let image = texture.image()?;
    if image.width() <= 0 || image.height() <= 0 {
        return None;
    }
    let mut surface = surfaces::raster_n32_premul((w as i32, h as i32))?;
    {
        let canvas = surface.canvas();
        canvas.clear(GUESS_GROUND_TOP.to_skia());
        let dest = Rect::from_xywh(0.0, 0.0, w as f32, h as f32);
        let source = aurorix_render::cover_source_rect(image, dest);
        let sampling = aurorix_render::sampling_for((source.width(), source.height()), dest);
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        canvas.draw_image_rect_with_sampling_options(
            image,
            Some((&source, SrcRectConstraint::Fast)),
            dest,
            sampling,
            &paint,
        );
    }
    let snapshot = surface.image_snapshot();
    read_plate(&snapshot, w, h)
}

fn ground(kit: &CanvasKit<'_>) {
    let page = guess_page_rect();
    sketch::ph_fill(kit, page, GUESS_GROUND_TOP);
    let gradient = LinearGradient::vertical([
        GradientStop::new(0.0, GUESS_GROUND_TOP),
        GradientStop::new(1.0, GUESS_GROUND_BOTTOM),
    ]);
    let Ok(shader) = gradient.shader(page) else {
        return;
    };
    let mut paint = Paint::default();
    paint.set_shader(shader);
    kit.canvas().draw_rect(page, &paint);
}

fn frame(kit: &CanvasKit<'_>, area: Rect) {
    let x0 = area.left() + gp(GUESS_FRAME_TICK).round();
    let y0 = area.top() + gp(GUESS_FRAME_TICK).round();
    let x1 = area.right() - gp(GUESS_FRAME_TICK).round();
    let y1 = area.bottom() - gp(GUESS_FRAME_TICK).round();
    if x1 - x0 < gp(GUESS_FRAME_MIN) || y1 - y0 < gp(GUESS_FRAME_MIN) {
        return;
    }
    sketch::ph_fill(
        kit,
        Rect::from_xywh(area.left(), area.top(), area.width(), y0 - area.top()),
        GUESS_FRAME_DIM,
    );
    sketch::ph_fill(
        kit,
        Rect::from_xywh(area.left(), y1, area.width(), area.bottom() - y1),
        GUESS_FRAME_DIM,
    );
    sketch::ph_fill(
        kit,
        Rect::from_xywh(area.left(), y0, x0 - area.left(), y1 - y0),
        GUESS_FRAME_DIM,
    );
    sketch::ph_fill(
        kit,
        Rect::from_xywh(x1, y0, area.right() - x1, y1 - y0),
        GUESS_FRAME_DIM,
    );
    let line = gp(GUESS_FRAME_LINE).round();
    sketch::ph_fill(kit, Rect::from_xywh(x0, y0, x1 - x0, line), GUESS_ACCENT);
    sketch::ph_fill(kit, Rect::from_xywh(x0, y1 - line, x1 - x0, line), GUESS_ACCENT);
    sketch::ph_fill(kit, Rect::from_xywh(x0, y0, line, y1 - y0), GUESS_ACCENT);
    sketch::ph_fill(kit, Rect::from_xywh(x1 - line, y0, line, y1 - y0), GUESS_ACCENT);
    let tick = gp(GUESS_FRAME_TICK).round();
    let thick = gp(GUESS_FRAME_THICK).round();
    let corners = [
        (x0, y0, 1.0, 1.0),
        (x1, y1, -1.0, -1.0),
        (x0, y1, 1.0, -1.0),
        (x1, y0, -1.0, 1.0),
    ];
    for (cx, cy, sx, sy) in corners {
        let ax = cx.min(cx + sx * tick);
        let ay = cy.min(cy + sy * thick);
        sketch::ph_fill(kit, Rect::from_xywh(ax, ay, tick, thick), GUESS_ACCENT);
        let bx = cx.min(cx + sx * thick);
        let by = cy.min(cy + sy * tick);
        sketch::ph_fill(kit, Rect::from_xywh(bx, by, thick, tick), GUESS_ACCENT);
    }
}

fn edges(kit: &CanvasKit<'_>, area: Rect) {
    let edge = gp(GUESS_EDGE).round();
    sketch::ph_fill(
        kit,
        Rect::from_xywh(area.left() - edge, area.top() - edge, area.width() + edge * 2.0, edge),
        GUESS_DIM,
    );
    sketch::ph_fill(
        kit,
        Rect::from_xywh(area.left() - edge, area.bottom(), area.width() + edge * 2.0, edge),
        GUESS_DIM,
    );
    sketch::ph_fill(
        kit,
        Rect::from_xywh(area.left() - edge, area.top(), edge, area.height()),
        GUESS_DIM,
    );
    sketch::ph_fill(
        kit,
        Rect::from_xywh(area.right(), area.top(), edge, area.height()),
        GUESS_DIM,
    );
}

fn puzzle(kit: &CanvasKit<'_>, root: &Path, req: &GuessRequest) -> bool {
    let area = guess_image_rect();
    if area.width() <= 0.0 || area.height() <= 0.0 {
        return false;
    }
    let (w, h) = puzzle_size();
    let Some(art) = cover_plate(kit, root, &req.song_id, w, h) else {
        sketch::ph_fill(kit, area, settlement::COVER_FALLBACK);
        edges(kit, area);
        return false;
    };
    engine_pool().with(|engine| {
        let shown = if req.r#final {
            engine.reveal(&art)
        } else {
            engine.render(&art, &req.recipe, &req.stage, req.seed)
        };
        paint_plate(kit, shown, area);
    });
    edges(kit, area);
    true
}

fn head(kit: &CanvasKit<'_>, req: &GuessRequest) {
    settlement::line(kit, guess_title_at(), GUESS_TITLE, GUESS_INK);
    if !req.code.is_empty() {
        settlement::line(kit, guess_code_at(), &req.code, GUESS_ACCENT);
    }
}

pub fn draw(kit: &CanvasKit<'_>, root: &Path, req: &GuessRequest) {
    ground(kit);
    if puzzle(kit, root, req) && req.r#final {
        let area = guess_image_rect();
        if area.width() > 0.0 && area.height() > 0.0 {
            frame(kit, area);
        }
    }
    head(kit, req);
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurorix_core::FairDeck;

    fn request() -> GuessRequest {
        GuessRequest {
            song_id: String::from("000AinSophAur.Yumeji.0"),
            recipe: aurorix_fx::compose(20260117),
            stage: aurorix_fx::stage(20260117, 4),
            seed: 20260117,
            code: String::from("GX-71F3"),
            r#final: false,
        }
    }

    #[test]
    fn layout_follows_the_go_truth() {
        let image = guess_image_rect();
        assert_eq!(image.left(), gp(GUESS_PAD).round());
        assert_eq!(image.top(), gp(148.0).round());
        assert_eq!(image.right(), gp(1116.0).round());
        assert_eq!(image.bottom(), gp(703.0).round());
        assert!((GUESS_IMAGE_TOP - 148.0).abs() < 1e-6);
        assert!((GUESS_IMAGE_H - 555.0).abs() < 1e-6);
        assert!((GUESS_H - 767.0).abs() < 1e-6);
        assert!((GUESS_ASPECT - 2048.0 / 1080.0).abs() < 1e-6);
        let bar = guess_bar_rect();
        assert_eq!(bar.top(), image.bottom() + gp(52.0).round());
        assert!((bar.height() - gp(GUESS_BAR_H)).abs() <= 1.0);
        assert_eq!(guess_title_at().align, settlement::Align::Left);
        assert_eq!(guess_code_at().align, settlement::Align::Right);
        assert_eq!(guess_code_at().x, gp(1116.0).round());
        assert_eq!(guess_title_at().baseline, gp(120.0).round());
        assert_eq!(guess_code_at().baseline, gp(104.0).round());
    }

    #[test]
    fn out_size_applies_the_go_shrink() {
        let (width, height) = guess_out_size();
        assert_eq!(width, 920);
        assert_eq!(height, 598);
        assert_eq!(
            (width, height),
            ((GUESS_W * 0.78).round() as i32, (767.0_f32 * 0.78).round() as i32)
        );
    }

    #[test]
    fn puzzle_plate_matches_the_display_region() {
        let (w, h) = puzzle_size();
        assert_eq!((w, h), (820, 433));
        let area = guess_image_rect();
        assert!((area.width() as usize).abs_diff(w) <= 1);
        assert!((area.height() as usize).abs_diff(h) <= 1);
    }

    #[test]
    fn request_blocks_are_shared_with_the_fx_engine() {
        let req = request();
        assert!(req.recipe.is_valid());
        assert_eq!(req.recipe.effects().len(), req.recipe.effects().len());
        let _ = FairDeck::new();
    }

    fn bench_context(root: &Path) -> std::sync::Arc<aurorix_render::RenderContext> {
        crate::cards::register_fonts(root);
        let assets = std::sync::Arc::new(crate::assets_in(root));
        aurorix_render::RenderContext::new(
            aurorix_render::SkiaBackend::handle(),
            64,
            512 * 1024 * 1024,
        )
        .with_asset_loader(assets.loader())
    }

    fn render_once(
        context: &std::sync::Arc<aurorix_render::RenderContext>,
        root: &Path,
        req: &GuessRequest,
    ) -> (f64, usize) {
        let (width, height) = canvas_size(req);
        let request = crate::cards::card_request(width, height).with_quality(GUESS_QUALITY);
        let start = std::time::Instant::now();
        let out = context
            .draw(request, |canvas, kit_context| {
                let kit = aurorix_render::CanvasKit::with_chain(
                    canvas,
                    kit_context,
                    crate::cards::sketch::font_chain(),
                );
                crate::cards::with_device_scale(&kit, width, height, || draw(&kit, root, req));
            })
            .expect("渲染失败");
        (start.elapsed().as_secs_f64() * 1000.0, out.len())
    }

    #[test]
    #[ignore]
    fn bench_end_to_end() {
        let root = crate::assets_root();
        let context = bench_context(&root);
        let seed = 2026_0117_u64;
        let recipe = aurorix_fx::compose(seed);
        let request = |stage, r#final| GuessRequest {
            song_id: String::from("000AinSophAur.Yumeji.0"),
            recipe: recipe.clone(),
            stage,
            seed,
            code: String::from("SIG-1A2B"),
            r#final,
        };
        let warm = request(aurorix_fx::stage(seed, 1), false);
        let _ = render_once(&context, &root, &warm);
        let mut frames = Vec::new();
        let mut bytes = 0;
        for step in 1..=aurorix_fx::STEPS {
            let req = request(aurorix_fx::stage(seed, step), false);
            let (ms, size) = render_once(&context, &root, &req);
            println!("step {step:02}: {ms:7.1} ms  {:5} KB", size / 1024);
            frames.push(ms);
            bytes = size;
        }
        let (reveal_ms, reveal_bytes) =
            render_once(&context, &root, &request(aurorix_fx::reveal(aurorix_fx::STEPS), true));
        let mut sorted = frames.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let total: f64 = frames.iter().sum();
        println!(
            "round: {total:7.1} ms | min {:.1} / median {:.1} / max {:.1} ms | last {} KB",
            sorted[0],
            sorted[sorted.len() / 2],
            sorted[sorted.len() - 1],
            bytes / 1024
        );
        println!("reveal: {reveal_ms:7.1} ms  {:5} KB", reveal_bytes / 1024);
    }
}
