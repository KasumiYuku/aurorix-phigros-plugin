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
    pub frame_zoom: f64,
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

pub fn guess_window(area: Rect, seed: u64, reveal: f64) -> Option<Rect> {
    if !(0.0..1.0).contains(&reveal) || area.width() <= 0.0 || area.height() <= 0.0 {
        return None;
    }
    let (cx, cy) = aurorix_fx::fragment_center(seed);
    let left = (cx - reveal / 2.0).clamp(0.0, 1.0 - reveal);
    let top = (cy - reveal / 2.0).clamp(0.0, 1.0 - reveal);
    let width = f64::from(area.width());
    let height = f64::from(area.height());
    let x0 = area.left() + (left * width).round() as f32;
    let y0 = area.top() + (top * height).round() as f32;
    let x1 = area.left() + ((left + reveal) * width).round() as f32;
    let y1 = area.top() + ((top + reveal) * height).round() as f32;
    if x1 - x0 < gp(GUESS_FRAME_MIN) || y1 - y0 < gp(GUESS_FRAME_MIN) {
        return None;
    }
    Some(Rect::from_ltrb(x0, y0, x1, y1))
}

fn frame(kit: &CanvasKit<'_>, area: Rect, seed: u64, reveal: f64) {
    let Some(window) = guess_window(area, seed, reveal) else {
        return;
    };
    for hole in [
        Rect::from_ltrb(area.left(), area.top(), area.right(), window.top()),
        Rect::from_ltrb(area.left(), window.bottom(), area.right(), area.bottom()),
        Rect::from_ltrb(area.left(), window.top(), window.left(), window.bottom()),
        Rect::from_ltrb(window.right(), window.top(), area.right(), window.bottom()),
    ] {
        if hole.width() > 0.0 && hole.height() > 0.0 {
            sketch::ph_fill(kit, hole, GUESS_FRAME_DIM);
        }
    }
    let line = gp(GUESS_FRAME_LINE).round().max(1.0);
    sketch::ph_fill(
        kit,
        Rect::from_xywh(window.left(), window.top(), window.width(), line),
        GUESS_ACCENT,
    );
    sketch::ph_fill(
        kit,
        Rect::from_xywh(window.left(), window.bottom() - line, window.width(), line),
        GUESS_ACCENT,
    );
    sketch::ph_fill(
        kit,
        Rect::from_xywh(window.left(), window.top(), line, window.height()),
        GUESS_ACCENT,
    );
    sketch::ph_fill(
        kit,
        Rect::from_xywh(window.right() - line, window.top(), line, window.height()),
        GUESS_ACCENT,
    );
    let tick = gp(GUESS_FRAME_TICK).round();
    let thick = gp(GUESS_FRAME_THICK).round();
    let corners = [
        (window.left(), window.top(), 1.0, 1.0),
        (window.right(), window.bottom(), -1.0, -1.0),
        (window.left(), window.bottom(), 1.0, -1.0),
        (window.right(), window.top(), -1.0, 1.0),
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
        frame(kit, area, req.seed, req.frame_zoom);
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
            frame_zoom: 0.26,
            seed: 20260117,
            code: String::from("GX-71F3"),
            r#final: false,
        }
    }

    #[test]
    fn answer_window_tracks_the_last_hint() {
        let area = guess_image_rect();
        let seed = 2026_0117_u64;
        let opening = aurorix_fx::stage(seed, 1).zoom;
        let window = guess_window(area, seed, opening).expect("开局就要有取景框");
        let ratio_x = window.width() / area.width();
        let ratio_y = window.height() / area.height();
        assert!((ratio_x - 0.26).abs() < 0.02, "{ratio_x}");
        assert!((ratio_y - 0.26).abs() < 0.02, "{ratio_y}");
        assert!(window.left() >= area.left() && window.right() <= area.right());
        assert!(window.top() >= area.top() && window.bottom() <= area.bottom());
        assert!(guess_window(area, seed, 1.0).is_none(), "整图不该再画框");
        assert!(guess_window(area, seed, 0.0).is_none());
        let closing = guide_window(seed);
        assert!(closing.width() > window.width());
        assert!(closing.width() < area.width(), "末步也不该铺满整图");
    }

    fn guide_window(seed: u64) -> Rect {
        let area = guess_image_rect();
        let last = aurorix_fx::stage(seed, aurorix_fx::STEPS).zoom;
        guess_window(area, seed, last).expect("末步也要有取景框")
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
        assert!(!req.recipe.key().is_empty());
        assert!(!req.stage.is_clean());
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
        let request = |stage: Stage, r#final: bool| GuessRequest {
            song_id: String::from("000AinSophAur.Yumeji.0"),
            recipe: recipe.clone(),
            frame_zoom: if r#final { stage.zoom } else { 0.0 },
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
