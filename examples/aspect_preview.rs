use std::path::Path;

use aurorix_phigros_plugin::cards::{
    ahv, card_request, chapter, list, player, register_fonts, sketch, suggest, table,
    with_device_scale,
};
use aurorix_phigros_plugin::{assets_in, assets_root};
use aurorix_render::{
    CanvasKit, RenderContext, RenderFormat, SkiaBackend,
};

const BACKDROP: &str = "000AinSophAur.Yumeji.0";

fn player() -> player::Player {
    player::Player {
        has_player: true,
        name: String::from("Okamikko"),
        avatar: String::from("avatar_1"),
        rank: 3,
        rank_level: 4,
        rks: 16.1234,
    }
}

fn list_request() -> list::Request {
    let rows = vec![list::Row {
        song_id: String::from(BACKDROP),
        title: String::from("Ain Soph Aur"),
        difficulty: String::from("IN"),
        constant: 15.9,
        has_constant: true,
        score: 1_000_000,
        acc: 100.0,
        grade: String::from("V"),
        rating: 15.9,
        rank: 1,
        push: None,
    }];
    list::Request {
        player: player(),
        title: String::from("定数表 · 稀疏预览"),
        note: String::from("1 条"),
        backdrop: String::from(BACKDROP),
        sections: list::model::group(rows, list::Grouping::Flat),
    }
}

fn table_request() -> table::TableRequest {
    table::TableRequest {
        mode: table::TableMode::Charts,
        title: String::from(table::TABLE_TITLE),
        subtitle: String::from("稀疏预览"),
        player: player(),
        backdrop: String::from(BACKDROP),
        matched: 1,
        total: 1,
        bands: vec![table::TableBand {
            label: String::from("15.9"),
            charts: vec![table::TableChart {
                song_id: String::from(BACKDROP),
                title: String::from("Ain Soph Aur"),
                composer: String::from("Yumeji"),
                difficulty: aurorix_phigros_plugin::model::Difficulty::In,
                constant: 15.9,
                known: true,
            }],
        }],
        songs: Vec::new(),
        note: String::from("1 条"),
    }
}

fn ahv_request() -> ahv::Request {
    ahv::Request {
        player: player(),
        head: String::from("全部定数"),
        matched: 2,
        backdrop: String::from(BACKDROP),
        created_at: 0,
        rows: vec![ahv::Row {
            constant: 15.9,
            entries: vec![
                ahv::Entry {
                    song_id: String::from(BACKDROP),
                    title: String::from("Ain Soph Aur"),
                    difficulty: String::from("IN"),
                    constant: 15.9,
                    score: 1_000_000,
                    acc: 100.0,
                    fc: true,
                },
                ahv::Entry {
                    song_id: String::from("000AinSophAur.Yumeji.0"),
                    title: String::from("Ain Soph Aur"),
                    difficulty: String::from("AT"),
                    constant: 15.9,
                    score: 998_000,
                    acc: 99.4,
                    fc: false,
                },
            ],
        }],
    }
}

fn suggest_request() -> suggest::Request {
    let card = |diff: &str, kind: suggest::SuggestKind| suggest::Card {
        song_id: String::from(BACKDROP),
        title: String::from("Ain Soph Aur"),
        diff: String::from(diff),
        constant: 15.9,
        gain: 0.12,
        kind,
    };
    suggest::Request {
        player: player(),
        backdrop: String::from(BACKDROP),
        filter: String::from("全部"),
        cards: vec![
            card(
                "IN",
                suggest::SuggestKind::AccPush {
                    current_acc: 99.1,
                    target_acc: 99.5,
                    gap: 0.4,
                },
            ),
            card(
                "AT",
                suggest::SuggestKind::UnplayedEntry {
                    required_acc: 98.6,
                    via_phi: false,
                    peer_acc: None,
                },
            ),
        ],
        cutoff: 15.1,
        phi_floor: 15.0,
        note: String::from("2 条"),
        created_at: 0,
    }
}

fn chapter_request() -> chapter::ChapterRequest {
    chapter::ChapterRequest {
        chapters: vec![chapter::ChapterStat {
            name: String::from("Chapter 1"),
            label: String::from("Legacy"),
            banner: String::new(),
            total: 12,
            played: 3,
            ap: 1,
            fc: 1,
            white_v: 1,
            other: 0,
        }],
        backdrop: String::from(BACKDROP),
        player: player(),
    }
}

fn context(root: &Path) -> std::sync::Arc<RenderContext> {
    register_fonts(root);
    let assets = std::sync::Arc::new(assets_in(root));
    RenderContext::new(SkiaBackend::handle(), 64, 512 * 1024 * 1024)
        .with_asset_loader(assets.loader())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [variant] = args.as_slice() else {
        eprintln!("用法：cargo run --example aspect_preview -- <list|table|ahv|suggest|chapter>");
        return;
    };
    let root = assets_root();
    let context = context(&root);
    let out_dir = std::env::var("ASPECT_PREVIEW_DIR")
        .unwrap_or_else(|_| String::from("/tmp/aspect_4_3_preview"));
    if let Err(error) = std::fs::create_dir_all(&out_dir) {
        eprintln!("创建输出目录失败: {error}");
        return;
    }
    let (width, height) = match variant.as_str() {
        "list" => list::canvas_size(&list_request()),
        "table" => table::canvas_size(&table_request()),
        "ahv" => ahv::canvas_size(&ahv_request()),
        "suggest" => suggest::canvas_size(&suggest_request()),
        "chapter" => chapter::canvas_size(&chapter_request()),
        _ => {
            eprintln!("未知变体: {variant}");
            return;
        }
    };
    let bytes = context
        .draw(
            card_request(width, height).with_format(RenderFormat::Png),
            |canvas, kit_context| {
                let kit =
                    CanvasKit::with_chain(canvas, kit_context, sketch::font_chain());
                with_device_scale(&kit, width, height, || match variant.as_str() {
                    "list" => list::draw(&kit, &root, &list_request()),
                    "table" => table::draw(&kit, &root, &table_request()),
                    "ahv" => ahv::draw(&kit, &root, &ahv_request()),
                    "suggest" => suggest::draw(&kit, &root, &suggest_request()),
                    "chapter" => chapter::draw(&kit, &root, &chapter_request()),
                    _ => {}
                });
            },
        )
        .expect("渲染失败");
    let path = format!("{out_dir}/phigros-{variant}.png");
    if let Err(error) = std::fs::write(&path, bytes.as_ref()) {
        eprintln!("写入 {path} 失败: {error}");
        return;
    }
    println!(
        "phigros-{variant}: {width}x{height} ratio={:.3} bytes={} -> {path}",
        width as f64 / height as f64,
        bytes.len()
    );
}
