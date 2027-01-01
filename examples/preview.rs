use std::path::Path;

use aurorix_fx::{Recipe, Stage, STEPS, VARIANTS};
use aurorix_phigros_plugin::cards::guess::{canvas_size, draw, GuessRequest, GUESS_QUALITY};
use aurorix_phigros_plugin::cards::{card_request, register_fonts, with_device_scale};
use aurorix_phigros_plugin::{assets_in, assets_root};
use aurorix_render::{CanvasKit, RenderContext, SkiaBackend};

const SONG: &str = "000AinSophAur.Yumeji.0";

const SEED: u64 = 2026_0117;

const OUT: &str = "/tmp/guess_preview";

const LABELS: [&str; 5] = ["s01", "s06", "s10", "s15", "reveal"];

fn node(label: &str) -> Option<(Stage, bool)> {
    match label {
        "s01" => Some((aurorix_fx::stage(SEED, 1), false)),
        "s06" => Some((aurorix_fx::stage(SEED, 6), false)),
        "s10" => Some((aurorix_fx::stage(SEED, 10), false)),
        "s15" => Some((aurorix_fx::stage(SEED, 15), false)),
        "reveal" => Some((aurorix_fx::reveal(STEPS), true)),
        _ => None,
    }
}

fn request(recipe: &Recipe, stage: Stage, r#final: bool) -> GuessRequest {
    GuessRequest {
        song_id: String::from(SONG),
        recipe: *recipe,
        stage,
        frame_zoom: if r#final { stage.zoom } else { 0.0 },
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

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (key, label) = match args.as_slice() {
        [key] => (key.as_str(), "reveal"),
        [key, label] => (key.as_str(), label.as_str()),
        _ => usage(),
    };
    let Some(recipe) = VARIANTS.iter().find(|variant| variant.key() == key) else {
        usage()
    };
    let Some((stage, r#final)) = node(label) else {
        usage()
    };
    let root = assets_root();
    let context = context(&root);
    let bytes = paint_card(&context, &root, &request(recipe, stage, r#final));
    std::fs::create_dir_all(OUT).expect("建目录");
    let path = format!("{OUT}/phigros_{key}_{label}.jpg");
    std::fs::write(&path, &bytes).expect("写单图");
    println!("{path} {} 字节", bytes.len());
}

fn usage() -> ! {
    println!("用法: cargo run --example preview -- <变体> [阶段]");
    println!(
        "  变体: {}",
        VARIANTS
            .iter()
            .map(|variant| variant.key())
            .collect::<Vec<_>>()
            .join(" ")
    );
    println!("  阶段: {}", LABELS.join(" "));
    std::process::exit(1);
}
