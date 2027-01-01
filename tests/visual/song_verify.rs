use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use aurorix_phigros_plugin::cards::{self, player::Player, sketch, song};
use aurorix_phigros_plugin::domain::catalog::Catalog;
use aurorix_phigros_plugin::model::{Difficulty, Song};
use aurorix_render::skia_safe::image::CachingHint;
use aurorix_render::skia_safe::{AlphaType, ColorType, Data, Image, ImageInfo};
use aurorix_render::{CanvasKit, RenderContext, SkiaBackend};

const OUT_DIR: &str = "/tmp/phigros-verify";

const OUT_FILE: &str = "/tmp/phigros-verify/04-song.png";

const MIN_ALIASES: usize = 20;

fn assets_root() -> PathBuf {
    aurorix_phigros_plugin::assets_root()
}

fn catalog_path() -> PathBuf {
    let root = assets_root();
    let mut candidates = vec![root.join("data").join("phi.db")];
    let real = root.canonicalize().unwrap_or_else(|_| root.clone());
    candidates.push(real.join("data").join("phi.db"));
    if let Some(parent) = real.parent() {
        candidates.push(parent.join("data").join("phi.db"));
    }
    candidates
        .into_iter()
        .find(|path| path.is_file())
        .expect("找不到 assets/data/phi.db")
}

fn decode_png(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let image = Image::from_encoded(Data::new_copy(bytes))?;
    let width = image.width() as u32;
    let height = image.height() as u32;
    if width == 0 || height == 0 {
        return None;
    }
    let info = ImageInfo::new(
        (width as i32, height as i32),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        None,
    );
    let mut data = vec![0u8; width as usize * height as usize * 4];
    if !image.read_pixels(
        &info,
        &mut data,
        width as usize * 4,
        (0, 0),
        CachingHint::Allow,
    ) {
        return None;
    }
    Some((width, height, data))
}

fn pixel_at(data: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let at = (y * width + x) as usize * 4;
    [data[at], data[at + 1], data[at + 2], data[at + 3]]
}

fn luma(pixel: [u8; 4]) -> u8 {
    ((u32::from(pixel[0]) * 3 + u32::from(pixel[1]) * 6 + u32::from(pixel[2])) / 10) as u8
}

fn history_rows(song: &Song) -> usize {
    song.all_difficulties()
        .iter()
        .map(|difficulty| song.charts[difficulty.index()].history.len())
        .sum()
}

fn pick_song(catalog: &Catalog) -> &Song {
    catalog
        .songs()
        .iter()
        .find(|song| {
            song.difficulties().len() >= 3
                && history_rows(song) >= 1
                && song.aliases.len() >= MIN_ALIASES
        })
        .expect("曲库里没有\"多档 + 有定数变迁 + 别名够多\"的曲子")
}

fn version_label(change: &aurorix_phigros_plugin::model::ConstChange) -> String {
    let label = change.version_label.trim();
    if !label.is_empty() {
        return label.to_string();
    }
    if change.version > 0 {
        return format!("v{}", change.version);
    }
    String::new()
}

fn levels_of(song: &Song) -> Vec<song::SongLevel> {
    let mut levels: Vec<song::SongLevel> = Vec::new();
    for difficulty in song.all_difficulties() {
        let chart = &song.charts[difficulty.index()];
        levels.push(song::SongLevel {
            diff: difficulty.name().to_string(),
            constant: chart.constant,
            known: chart.known(),
            const_text: String::new(),
            notes: chart.notes,
            charter: chart.charter.clone(),
        });
    }
    for extra in &song.extra {
        levels.push(song::SongLevel {
            diff: extra.display(),
            constant: 0.0,
            known: true,
            const_text: extra.label.clone(),
            notes: extra.notes,
            charter: extra.charter.clone(),
        });
    }
    levels
}

fn history_of(song: &Song) -> Vec<song::SongConstChange> {
    let mut history: Vec<song::SongConstChange> = Vec::new();
    for difficulty in song.all_difficulties() {
        for change in &song.charts[difficulty.index()].history {
            history.push(song::SongConstChange {
                diff: difficulty.name().to_string(),
                version: version_label(change),
                from: change.from,
                to: change.to,
            });
        }
    }
    history
}

const PLAYER_AVATARS: [&str; 8] = [
    "Introduction",
    "Glaciaxion",
    "Alkaid",
    "Burn",
    "Dash",
    "Doppelganger1",
    "Aphasia",
    "Cereris1",
];

fn ranking_of(song: &Song, player: &Player) -> song::SongRanking {
    let mut rows: Vec<song::SongRankRow> = Vec::new();
    let mut total = 0;
    for difficulty in song.difficulties() {
        let chart = &song.charts[difficulty.index()];
        if !chart.known() {
            continue;
        }
        for place in 0..4_i32 {
            let rank = place + 1;
            let score = 999_000 - place * 713 - difficulty.index() as i32 * 101;
            let acc = 99.9 - f64::from(place) * 0.11 - difficulty.index() as f64 * 0.01;
            total += 1;
            let self_row = place == 2 && difficulty == Difficulty::Hd;
            let long_row = place == 1 && difficulty == Difficulty::At;
            let avatar = PLAYER_AVATARS[(difficulty.index() + place as usize) % PLAYER_AVATARS.len()];
            rows.push(song::SongRankRow {
                diff: difficulty.name().to_string(),
                rank,
                name: if self_row {
                    player.name.clone()
                } else if long_row {
                    String::from("这是一个超长到必须省略号的玩家昵称ABCDEFGHIJKLMNOPQRSTUVWXYZ")
                } else {
                    format!("Player{}{}", diff_seed(difficulty), rank)
                },
                avatar: String::from(avatar),
                score,
                acc,
                dan_level: (place + difficulty.index() as i32) % 6,
                dan_progress: 10 + place * 7,
                self_row,
            });
            if self_row {
                total += 1;
            }
        }
    }
    let own = song::SongRankRow {
        diff: String::from("IN"),
        rank: 24,
        name: player.name.clone(),
        avatar: player.avatar.clone(),
        score: 967_431,
        acc: 96.71,
        dan_level: 4,
        dan_progress: 7,
        self_row: true,
    };
    total += 1;
    rows.push(own);
    song::SongRanking { total, rows }
}

fn diff_seed(difficulty: Difficulty) -> &'static str {
    match difficulty {
        Difficulty::Ez => "Ez",
        Difficulty::Hd => "Hd",
        Difficulty::In => "In",
        Difficulty::At => "At",
        Difficulty::Legacy => "Lg",
        Difficulty::Sp => "Sp",
    }
}

fn build_request(catalog: &Catalog) -> song::SongRequest {
    build_request_of(catalog, pick_song(catalog))
}

fn build_request_of(catalog: &Catalog, picked: &Song) -> song::SongRequest {
    let player = Player {
        has_player: true,
        name: String::from("Aurorix"),
        avatar: String::from("Introduction"),
        rank: 99,
        rank_level: 5,
        rks: 16.4231,
    };
    song::SongRequest {
        song_id: picked.id.clone(),
        title: picked.title.clone(),
        composer: picked.composer.clone(),
        illustrator: picked.illustrator.clone(),
        chapter: catalog.chapter_display(&picked.chapter),
        length: picked.length.clone(),
        bpm: picked.bpm_text.clone(),
        version: picked.version_label.clone(),
        aliases: picked.aliases.clone(),
        variant_of: picked.variant_of.clone(),
        sp: picked.sp.clone(),
        ranking: ranking_of(picked, &player),
        history: history_of(picked),
        levels: levels_of(picked),
    }
}

fn render_as(
    req: &song::SongRequest,
    format: aurorix_render::RenderFormat,
) -> Vec<u8> {
    let root = assets_root();
    cards::register_fonts(&root);
    let assets = Arc::new(aurorix_phigros_plugin::assets_in(&root));
    let context = RenderContext::new(SkiaBackend::handle(), 64, 256 * 1024 * 1024)
        .with_asset_loader(assets.loader());
    let (width, height) = song::canvas_size(req);
    let request = aurorix_render::RenderRequest::new(width, height).with_format(format);
    context
        .draw(request, |canvas, ctx| {
            let kit = CanvasKit::with_chain(canvas, ctx, sketch::font_chain());
            song::draw(&kit, &root, req);
        })
        .expect("渲染失败")
        .to_vec()
}

fn render(req: &song::SongRequest) -> Vec<u8> {
    render_as(req, aurorix_render::RenderFormat::Png)
}

fn bench_render(req: &song::SongRequest, rounds: usize) -> (f64, f64, f64, f64, f64, f64) {
    let root = assets_root();
    cards::register_fonts(&root);
    let assets = Arc::new(aurorix_phigros_plugin::assets_in(&root));
    let context = RenderContext::new(SkiaBackend::handle(), 64, 512 * 1024 * 1024)
        .with_asset_loader(assets.loader());
    let (width, height) = song::canvas_size(req);
    let mut frames: Vec<f64> = Vec::with_capacity(rounds);
    let mut draws: Vec<f64> = Vec::with_capacity(rounds);
    let mut encodes: Vec<f64> = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let owned_root = root.clone();
        let owned = req.clone();
        let request = aurorix_render::RenderRequest::new(width, height)
            .with_format(aurorix_render::RenderFormat::Png);
        let start = Instant::now();
        let mut draw_ms = 0.0_f64;
        let bytes = context
            .draw(request, |canvas, ctx| {
                let kit = CanvasKit::with_chain(canvas, ctx, sketch::font_chain());
                let inner = Instant::now();
                song::draw(&kit, &owned_root, &owned);
                draw_ms = inner.elapsed().as_secs_f64() * 1000.0;
            })
            .expect("渲染失败")
            .to_vec();
        assert!(bytes.len() > 1024);
        let total = start.elapsed().as_secs_f64() * 1000.0;
        frames.push(total);
        draws.push(draw_ms);
        encodes.push(total - draw_ms);
    }
    let cold = frames[0];
    let mut hot: Vec<f64> = frames[1..].to_vec();
    let mut hot_draw: Vec<f64> = draws[1..].to_vec();
    let mut hot_encode: Vec<f64> = encodes[1..].to_vec();
    hot.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    hot_draw.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    hot_encode.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    (
        cold,
        hot[hot.len() / 2],
        hot[0],
        draws[0],
        hot_draw[hot_draw.len() / 2],
        hot_encode[hot_encode.len() / 2],
    )
}

#[test]
fn render_song_budget() {
    fs::create_dir_all(OUT_DIR).expect("建出图目录");
    cards::register_fonts(&assets_root());
    let catalog = Catalog::open(catalog_path()).expect("打开曲库");
    let request = build_request(&catalog);
    let layout_start = Instant::now();
    let plan = song::layout(&request);
    let layout_ms = layout_start.elapsed().as_secs_f64() * 1000.0;
    let (cold, hot, hot_min, cold_draw, hot_draw, hot_encode) = bench_render(&request, 6);
    let jacket = cold_draw - hot_draw;
    let (width, height) = song::canvas_size(&request);
    println!(
        "曲目图鉴 {width}x{height} px | 冷 {cold:.0}ms | 热 中位 {hot:.0}ms / 最低 {hot_min:.0}ms | 累加高 {}",
        plan.height.round()
    );
    println!(
        "分阶段: jacket/hero 冷态解码+缩放 {jacket:.0}ms | 版面 {layout_ms:.2}ms | 绘制 中位 {hot_draw:.0}ms | 编码 中位 {hot_encode:.0}ms"
    );
    assert!(hot >= 1.0);
    assert!(cold >= hot_min);
}

#[test]
fn render_song() {
    fs::create_dir_all(OUT_DIR).expect("建出图目录");
    let fonts = cards::register_fonts(&assets_root());
    assert!(
        fonts >= 1 || aurorix_render::has_font_family(sketch::FONT_BODY),
        "assets/font 下必须至少注册上一支字体"
    );
    let catalog = Catalog::open(catalog_path()).expect("打开曲库");
    let request = build_request(&catalog);
    let alias_lines = song::alias_lines(&request);
    println!(
        "曲目 {} / {} 档 变迁 {} 行 别名 {} 条折 {} 行 排行 {} 行",
        request.song_id,
        request.levels.len(),
        request.history.len(),
        request.aliases.len(),
        alias_lines.len(),
        request.ranking.rows.len()
    );
    let start = Instant::now();
    let bytes = render(&request);
    let elapsed = start.elapsed();
    fs::write(OUT_FILE, &bytes).expect("写出 PNG");
    let (width, height, data) = decode_png(&bytes).expect("解码头");
    println!(
        "{OUT_FILE} {width}x{height} 渲染耗时 {} ms ({} 字节)",
        elapsed.as_millis(),
        bytes.len()
    );
    assert_eq!(width, 1400, "画布宽必须与新的 SongW 一致");
    let want = song::canvas_height(&request).round() as u32;
    assert_eq!(height, want, "画布高必须等于这一份数据的页面高度");
    assert!((1200..1700).contains(&height), "四档曲目页高度跑偏: {height}");

    let mut min_luma = 255u8;
    let mut max_luma = 0u8;
    let mut seen: HashSet<u8> = HashSet::new();
    for y in (0..height).step_by(4) {
        for x in (0..width).step_by(4) {
            let value = luma(pixel_at(&data, width, x, y));
            min_luma = min_luma.min(value);
            max_luma = max_luma.max(value);
            seen.insert(value);
        }
    }
    println!("亮度跨度 {} 灰阶 {}", max_luma - min_luma, seen.len());
    assert!(
        max_luma.saturating_sub(min_luma) >= 40,
        "亮度跨度太小, 可能是一张空画布: {}",
        max_luma.saturating_sub(min_luma)
    );
    assert!(seen.len() >= 40, "灰阶太少, 画布基本是平的: {}", seen.len());

    let cover = pixel_at(&data, width, 200, 300);
    let outside = pixel_at(&data, width, 20, 300);
    println!("曲绘 {cover:?} 页边 {outside:?}");
    assert_ne!(cover, outside, "曲绘与页面底不该是同一种颜色");
    assert_eq!(pixel_at(&data, width, 4, 4)[3], 255, "画布必须不透明");

    let mut corner_max = 0u8;
    let mut corner_sum = 0u64;
    let mut corner_count = 0u64;
    let mut y = 24u32;
    while y < 124 && y < height {
        let mut x = 0u32;
        while x + 4 < 40 {
            let value = luma(pixel_at(&data, width, x, y));
            corner_max = corner_max.max(value);
            corner_sum += u64::from(value);
            corner_count += 1;
            x += 3;
        }
        y += 3;
    }
    let corner_mean = corner_sum as f64 / corner_count.max(1) as f64;
    let corner_spread = f64::from(corner_max) - corner_mean;
    println!("页边均值 {corner_mean:.1} 峰值 {corner_max} 起伏 {corner_spread:.1}");
    assert!(
        corner_max < 96,
        "曲目页页边应当是页面底色, 玩家信息条不该再画: 峰值 {corner_max}"
    );
    assert!(
        corner_spread < 40.0,
        "曲目页页边应当是平的页面底色, 玩家信息条还在: 起伏 {corner_spread:.1}"
    );
}

#[test]
fn render_song_rank_layouts() {
    fs::create_dir_all(OUT_DIR).expect("建出图目录");
    let fonts = cards::register_fonts(&assets_root());
    assert!(
        fonts >= 1 || aurorix_render::has_font_family(sketch::FONT_BODY),
        "assets/font 下必须至少注册上一支字体"
    );
    let catalog = Catalog::open(catalog_path()).expect("打开曲库");
    let samples = [
        ("songinfo-3diff.jpg", "ABYSSMOTION192333.ariiolTSAR奏Sou.0", 3usize),
        ("songinfo-4diff.jpg", "ExoplanetaryMirage.かめりあ.0", 4usize),
    ];
    for (file, id, want_groups) in samples {
        let picked = catalog.song(id).expect("样本曲目");
        let request = build_request_of(&catalog, picked);
        let plan = song::layout(&request);
        let rank = plan.rank.as_ref().expect("样本必须有排行块");
        assert_eq!(rank.cards.len(), want_groups, "{id}");
        assert_eq!(rank.cards.len(), picked.difficulties().len(), "{id}");
        let bytes = render_as(&request, aurorix_render::RenderFormat::Jpeg);
        let path = format!("{OUT_DIR}/{file}");
        fs::write(&path, &bytes).expect("写出预览");
        let (width, height, _) = decode_png(&bytes).expect("解码头");
        assert_eq!(width, 1400, "{path}");
        assert_eq!(height, song::canvas_height(&request).round() as u32, "{path}");
        println!("{path} {width}x{height} {} 字节", bytes.len());
    }
}
