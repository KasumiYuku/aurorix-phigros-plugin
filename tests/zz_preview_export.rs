use std::path::Path;

use aurorix_fx::{Effect, Recipe, Stage, STEPS};
use aurorix_phigros_plugin::cards::guess::{canvas_size, draw, GuessRequest, GUESS_QUALITY};
use aurorix_phigros_plugin::cards::{card_request, register_fonts, with_device_scale};
use aurorix_phigros_plugin::{assets_in, assets_root};
use aurorix_render::skia_safe::Rect;
use aurorix_render::{CanvasKit, RenderContext, RenderRequest, SkiaBackend};

const SONG: &str = "000AinSophAur.Yumeji.0";

const SEED: u64 = 2026_0117;

const GRID_SCALE: f32 = 0.6;

const OUT: &str = "/tmp/guess_preview/phigros";

const TEXTURES: [Effect; 4] = [
    Effect::Mosaic,
    Effect::Halftone,
    Effect::Scanlines,
    Effect::PixelSort,
];

const HEROES: [(&str, Effect); 8] = [
    ("tile_shuffle", Effect::TileShuffle),
    ("voronoi", Effect::Voronoi),
    ("spotlight", Effect::Spotlight),
    ("duotone", Effect::Duotone),
    ("neon_edge", Effect::NeonEdge),
    ("prism_echo", Effect::PrismEcho),
    ("polar", Effect::Polar),
    ("glitch", Effect::Glitch),
];

fn rows() -> Vec<(&'static str, Recipe)> {
    let all = aurorix_fx::variants();
    let mut out = Vec::new();
    for (index, (name, hero)) in HEROES.iter().enumerate() {
        let candidates: Vec<&Recipe> = all
            .iter()
            .filter(|recipe| recipe.hero == *hero && recipe.complement.is_some())
            .collect();
        let picked = if candidates.is_empty() {
            Recipe {
                hero: *hero,
                complement: None,
                texture: TEXTURES[index % TEXTURES.len()],
            }
        } else {
            candidates[index % candidates.len()].clone()
        };
        out.push((*name, picked));
    }
    out
}

fn nodes(seed: u64) -> [(&'static str, Stage, bool); 5] {
    [
        ("s01", aurorix_fx::stage(seed, 1), false),
        ("s06", aurorix_fx::stage(seed, 6), false),
        ("s10", aurorix_fx::stage(seed, 10), false),
        ("s15", aurorix_fx::stage(seed, 15), false),
        ("reveal", aurorix_fx::reveal(STEPS), true),
    ]
}

fn request(recipe: &Recipe, stage: Stage, r#final: bool) -> GuessRequest {
    GuessRequest {
        song_id: String::from(SONG),
        recipe: recipe.clone(),
        stage,
        seed: SEED,
        code: String::from("SIG-1A2B"),
        r#final,
    }
}

fn context(root: &Path) -> std::sync::Arc<RenderContext> {
    register_fonts(root);
    let assets = std::sync::Arc::new(assets_in(root));
    RenderContext::new(SkiaBackend::handle(), 64, 512 * 1024 * 1024).with_asset_loader(assets.loader())
}

fn paint_card(context: &RenderContext, root: &Path, req: &GuessRequest) -> Vec<u8> {
    let (width, height) = canvas_size(req);
    context
        .draw(
            card_request(width, height).with_quality(GUESS_QUALITY),
            |canvas, kit_context| {
                let kit = CanvasKit::with_chain(
                    canvas,
                    kit_context,
                    aurorix_phigros_plugin::cards::sketch::font_chain(),
                );
                with_device_scale(&kit, width, height, || draw(&kit, root, req));
            },
        )
        .expect("渲染失败")
        .to_vec()
}

#[test]
#[ignore]
fn export_preview() {
    let root = assets_root();
    let kit_root = context(&root);
    std::fs::create_dir_all(OUT).expect("建目录");
    let plan = rows();
    let (card_w, card_h) = canvas_size(&request(
        &plan[0].1,
        aurorix_fx::stage(SEED, 1),
        false,
    ));
    let cell_w = (card_w as f32 * GRID_SCALE).round() as i32;
    let cell_h = (card_h as f32 * GRID_SCALE).round() as i32;
    for (name, recipe) in &plan {
        for (label, stage, r#final) in nodes(SEED) {
            let bytes = paint_card(&kit_root, &root, &request(recipe, stage, r#final));
            std::fs::write(format!("{OUT}/{name}_{label}.jpg"), &bytes).expect("写单图");
        }
    }
    let grid_w = cell_w * 5;
    let grid_h = cell_h * plan.len() as i32;
    let grid = kit_root
        .draw(
            RenderRequest::new(grid_w, grid_h).with_quality(90),
            |canvas, kit_context| {
                canvas.clear(aurorix_render::Color::new(0, 0, 0, 255).to_skia());
                for (row, (_, recipe)) in plan.iter().enumerate() {
                    for (col, (_, stage, r#final)) in nodes(SEED).iter().enumerate() {
                        let req = request(recipe, *stage, *r#final);
                        let (width, height) = canvas_size(&req);
                        canvas.save();
                        canvas.translate((
                            (col as i32 * cell_w) as f32,
                            (row as i32 * cell_h) as f32,
                        ));
                        canvas.scale((GRID_SCALE, GRID_SCALE));
                        canvas.clip_rect(
                            Rect::from_xywh(0.0, 0.0, width as f32, height as f32),
                            None,
                            true,
                        );
                        let kit = CanvasKit::with_chain(
                            canvas,
                            kit_context,
                            aurorix_phigros_plugin::cards::sketch::font_chain(),
                        );
                        with_device_scale(&kit, width, height, || draw(&kit, &root, &req));
                        canvas.restore();
                    }
                }
            },
        )
        .expect("渲染拼图")
        .to_vec();
    std::fs::write("/tmp/guess_preview/phigros_preview_grid.jpg", &grid).expect("写拼图");
}
