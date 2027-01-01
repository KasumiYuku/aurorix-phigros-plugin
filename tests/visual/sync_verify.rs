use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use aurorix_phigros_plugin::cards::{self, player::Player, sketch, sync};
use aurorix_phigros_plugin::model::{grade_of, Difficulty, PlayRecord, Scored};
use aurorix_phigros_plugin::repo::ScoreEvent;
use aurorix_render::skia_safe::image::CachingHint;
use aurorix_render::skia_safe::{AlphaType, ColorType, Data, Image, ImageInfo, Rect};
use aurorix_render::{CanvasKit, RenderContext, RenderFormat, RenderRequest, SkiaBackend};

const OUT_DIR: &str = "/tmp/phigros-verify";

const OUT_FILE: &str = "/tmp/phigros-verify/06-sync.png";

const OUT_ADOPT: &str = "/tmp/phigros-verify/06-sync-adopt.png";

const OUT_EMPTY: &str = "/tmp/phigros-verify/06-sync-empty.png";

fn assets_root() -> PathBuf {
    aurorix_phigros_plugin::assets_root()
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

fn variance(data: &[u8]) -> f64 {
    let mut count = 0.0_f64;
    let mut sum = 0.0_f64;
    let mut square = 0.0_f64;
    for pixel in data.as_chunks::<4>().0 {
        let luma = (f64::from(pixel[0]) * 3.0
            + f64::from(pixel[1]) * 5.0
            + f64::from(pixel[2]) * 2.0)
            / 10.0;
        count += 1.0;
        sum += luma;
        square += luma * luma;
    }
    if count <= 0.0 {
        return 0.0;
    }
    (square / count - (sum / count).powi(2)).max(0.0)
}

fn timestamp(text: &str) -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::parse_from_rfc3339(text)
        .expect("时间戳")
        .with_timezone(&chrono::Utc)
}

fn player() -> Player {
    Player {
        has_player: true,
        name: String::from("Aurorix"),
        avatar: String::from("Introduction"),
        rank: 99,
        rank_level: 5,
        rks: 16.4231,
    }
}

struct Bench {
    song_id: &'static str,
    title: &'static str,
    diff: &'static str,
    constant: f64,
    old_score: i32,
    new_score: i32,
    old_acc: f64,
    new_acc: f64,
    rks: f64,
    grade: &'static str,
    in_best: bool,
    rks_delta: f64,
}

const BENCH: [Bench; 15] = [
    Bench {
        song_id: "Spasmodic.姜米條颶風元力上人.0",
        title: "Spasmodic",
        diff: "AT",
        constant: 16.4,
        old_score: 998_233,
        new_score: 1_000_000,
        old_acc: 99.53,
        new_acc: 99.71,
        rks: 16.31,
        grade: "PHI",
        in_best: true,
        rks_delta: 0.0241,
    },
    Bench {
        song_id: "ExoplanetaryMirage.かめりあ.0",
        title: "Exoplanetary Mirage",
        diff: "IN",
        constant: 15.8,
        old_score: 986_204,
        new_score: 994_871,
        old_acc: 98.11,
        new_acc: 99.02,
        rks: 15.74,
        grade: "V",
        in_best: true,
        rks_delta: 0.0312,
    },
    Bench {
        song_id: "Glaciaxion.SunsetRay.0",
        title: "Glaciaxion",
        diff: "IN",
        constant: 14.6,
        old_score: 974_331,
        new_score: 974_331,
        old_acc: 97.42,
        new_acc: 97.42,
        rks: 14.12,
        grade: "S",
        in_best: false,
        rks_delta: 0.0,
    },
    Bench {
        song_id: "Cthugha.USAO.0",
        title: "Cthugha",
        diff: "IN",
        constant: 16.1,
        old_score: 963_880,
        new_score: 999_334,
        old_acc: 96.88,
        new_acc: 99.62,
        rks: 16.02,
        grade: "V",
        in_best: true,
        rks_delta: 0.0584,
    },
    Bench {
        song_id: "Igallta.SeURa.0",
        title: "Igallta",
        diff: "AT",
        constant: 16.3,
        old_score: 955_127,
        new_score: 961_744,
        old_acc: 95.41,
        new_acc: 96.12,
        rks: 15.38,
        grade: "V",
        in_best: false,
        rks_delta: 0.0092,
    },
    Bench {
        song_id: "Rrharil.TeamGrimoire.0",
        title: "Rrhar'il",
        diff: "IN",
        constant: 15.9,
        old_score: 996_001,
        new_score: 998_820,
        old_acc: 99.61,
        new_acc: 99.68,
        rks: 15.88,
        grade: "PHI",
        in_best: true,
        rks_delta: 0.0071,
    },
    Bench {
        song_id: "Aphasia.闫东炜.0",
        title: "Aphasia",
        diff: "AT",
        constant: 15.4,
        old_score: 942_666,
        new_score: 938_512,
        old_acc: 94.28,
        new_acc: 93.87,
        rks: 14.44,
        grade: "S",
        in_best: false,
        rks_delta: -0.0048,
    },
    Bench {
        song_id: "Stasis.Maozon.0",
        title: "Stasis",
        diff: "IN",
        constant: 14.4,
        old_score: 931_412,
        new_score: 941_006,
        old_acc: 93.11,
        new_acc: 94.02,
        rks: 13.72,
        grade: "A",
        in_best: false,
        rks_delta: 0.0117,
    },
    Bench {
        song_id: "DistortedFate.Sakuzyo.0",
        title: "Distorted Fate",
        diff: "HD",
        constant: 12.7,
        old_score: 900_411,
        new_score: 912_338,
        old_acc: 90.04,
        new_acc: 91.22,
        rks: 11.94,
        grade: "A",
        in_best: false,
        rks_delta: 0.0062,
    },
    Bench {
        song_id: "KhronostasisKatharsis.Halv.0",
        title: "Khronostasis Katharsis",
        diff: "EZ",
        constant: 8.3,
        old_score: 862_004,
        new_score: 866_771,
        old_acc: 86.20,
        new_acc: 86.68,
        rks: 8.11,
        grade: "B",
        in_best: false,
        rks_delta: 0.0009,
    },
    Bench {
        song_id: "彩.MisoilePunch.0",
        title: "彩",
        diff: "IN",
        constant: 16.4,
        old_score: 951_204,
        new_score: 968_015,
        old_acc: 95.12,
        new_acc: 96.31,
        rks: 15.42,
        grade: "V",
        in_best: false,
        rks_delta: 0.0121,
    },
    Bench {
        song_id: "狂喜蘭舞.LeaF.0",
        title: "狂喜蘭舞",
        diff: "IN",
        constant: 14.3,
        old_score: 903_882,
        new_score: 917_204,
        old_acc: 90.62,
        new_acc: 92.04,
        rks: 12.66,
        grade: "A",
        in_best: false,
        rks_delta: 0.0084,
    },
    Bench {
        song_id: "望影の方舟Six.SeURa.0",
        title: "望影の方舟Six",
        diff: "IN",
        constant: 15.9,
        old_score: 972_118,
        new_score: 983_640,
        old_acc: 97.18,
        new_acc: 98.24,
        rks: 15.21,
        grade: "V",
        in_best: false,
        rks_delta: 0.0166,
    },
    Bench {
        song_id: "零號車輛.seatrus.0",
        title: "零號車輛",
        diff: "IN",
        constant: 16.2,
        old_score: 966_430,
        new_score: 979_512,
        old_acc: 96.44,
        new_acc: 97.92,
        rks: 15.64,
        grade: "V",
        in_best: false,
        rks_delta: 0.0203,
    },
    Bench {
        song_id: "蝎虎天体Lacertid.CreamvsDaily天利.0",
        title: "蝎虎天体 -Lacertid-",
        diff: "IN",
        constant: 15.5,
        old_score: 958_077,
        new_score: 970_331,
        old_acc: 95.77,
        new_acc: 97.02,
        rks: 14.98,
        grade: "V",
        in_best: false,
        rks_delta: 0.0149,
    },
];

const DAY: i64 = 86_400;

const NOW: i64 = 1_767_456_000;

fn art_exists(root: &Path, song_id: &str) -> bool {
    [
        cards::thumb_key(root, song_id),
        cards::illust_key(root, song_id),
    ]
    .iter()
    .any(|key| root.join(key).is_file())
}

fn scored(bench: &Bench) -> Scored {
    let fc = matches!(bench.grade, "FC" | "PHI");
    Scored {
        record: PlayRecord {
            song_id: String::from(bench.song_id),
            difficulty: Difficulty::parse(bench.diff).unwrap_or_default(),
            score: bench.new_score,
            acc: bench.new_acc,
            fc,
        },
        title: String::from(bench.title),
        constant: bench.constant,
        known: true,
        rks: bench.rks,
        grade: grade_of(bench.new_score, fc),
        ..Scored::default()
    }
}

fn scored_table() -> Vec<Scored> {
    BENCH.iter().map(scored).collect()
}

fn event(bench: &Bench, observed_at: i64, fresh: bool) -> ScoreEvent {
    ScoreEvent {
        observed_at,
        song_id: String::from(bench.song_id),
        difficulty: Difficulty::parse(bench.diff).unwrap_or_default(),
        has_old: !fresh,
        old_score: match fresh {
            true => 0,
            false => bench.old_score,
        },
        old_acc: match fresh {
            true => 0.0,
            false => bench.old_acc,
        },
        old_fc: false,
        new_score: bench.new_score,
        new_acc: bench.new_acc,
        new_fc: matches!(bench.grade, "FC" | "PHI"),
        old_rks: match fresh {
            true => 0.0,
            false => bench.rks - bench.rks_delta,
        },
        new_rks: bench.rks,
    }
}

fn update_events() -> Vec<ScoreEvent> {
    vec![
        event(&BENCH[0], NOW, false),
        event(&BENCH[1], NOW, true),
        event(&BENCH[3], NOW, false),
        event(&BENCH[5], NOW, true),
        event(&BENCH[7], NOW - 3 * DAY, false),
        event(&BENCH[8], NOW - 3 * DAY, false),
        event(&BENCH[9], NOW - 3 * DAY, false),
        event(&BENCH[10], NOW - 9 * DAY, false),
        event(&BENCH[11], NOW - 9 * DAY, false),
        event(&BENCH[12], NOW - 9 * DAY, false),
    ]
}

fn best_set(rows: &[Scored]) -> sync::ChartSet<'_> {
    let marked: Vec<sync::ChartKey<'_>> = rows
        .iter()
        .filter(|row| {
            BENCH
                .iter()
                .any(|bench| bench.in_best && bench.song_id == row.song_id())
        })
        .map(|row| sync::key(row.song_id(), row.difficulty()))
        .collect();
    sync::best_set(marked)
}

fn request_of(scene: sync::SyncScene, rows: &[Scored]) -> sync::SyncRequest {
    let mut summary = sync::summarize(&scene, rows);
    summary.total = rows.len() as i32;
    sync::SyncRequest {
        player: player(),
        backdrop: String::from(BENCH[0].song_id),
        at: Some(timestamp("2026-01-04T12:30:00Z")),
        save_modified: Some(timestamp("2026-01-03T21:04:00Z")),
        scene,
        summary,
    }
}

fn assert_history_is_truthful(view: &sync::UpdateView, root: &Path) {
    let changed = view.changed.as_ref().expect("多天变动必须产出本次同步段");
    assert!(
        changed
            .items
            .iter()
            .all(|card| !matches!(card.badge, sync::CardBadge::Rank(_))),
        "本次同步禁止 RANK 角标"
    );
    assert!(
        view.days.len() >= 2,
        "至少两个历史时间分组, 实际 {}",
        view.days.len()
    );
    for day in &view.days {
        assert_eq!(day.kind, sync::SectionKind::History);
        assert!(
            day.items
                .iter()
                .all(|card| matches!(card.badge, sync::CardBadge::Rank(_))),
            "历史时间分组只出 RANK 角标"
        );
        assert!(
            !sync::section_title(day).contains("历史记录"),
            "分组标题必须是时间戳: {}",
            sync::section_title(day)
        );
        for card in &day.items {
            assert!(
                art_exists(root, &card.item.song_id),
                "历史卡 {} 没有曲绘, 会渲染成黑块",
                card.item.song_id
            );
        }
    }
}

fn update_request(root: &Path) -> sync::SyncRequest {
    let rows = scored_table();
    let view = sync::update_view(
        &rows,
        &update_events(),
        &best_set(&rows),
        Some(timestamp("2026-01-04T12:30:00Z")),
        true,
    );
    assert_history_is_truthful(&view, root);
    request_of(sync::SyncScene::Update(view), &rows)
}

fn adopt_request(root: &Path) -> sync::SyncRequest {
    let rows = scored_table();
    let stamps = [NOW, NOW - 3 * DAY];
    let view = sync::adopt_view(
        &rows,
        &best_set(&rows),
        &stamps,
        Some(timestamp("2026-01-04T12:30:00Z")),
    );
    assert_eq!(view.buckets.len(), 2, "接入场景按存档时间点分桶");
    for bucket in &view.buckets {
        assert_eq!(bucket.kind, sync::SectionKind::History);
        assert!(
            bucket
                .items
                .iter()
                .all(|card| matches!(card.badge, sync::CardBadge::Rank(_) | sync::CardBadge::PhiRank(_))),
            "接入分组只允许 RANK/φ 角标"
        );
        for card in &bucket.items {
            assert!(
                art_exists(root, &card.item.song_id),
                "接入卡 {} 没有曲绘, 会渲染成黑块",
                card.item.song_id
            );
        }
    }
    request_of(sync::SyncScene::Adopt(view), &rows)
}

fn empty_request(_root: &Path) -> sync::SyncRequest {
    let rows = scored_table();
    let view = sync::update_view(
        &rows,
        &[],
        &best_set(&rows),
        Some(timestamp("2026-01-03T21:04:00Z")),
        false,
    );
    assert!(view.changed.is_none(), "无变动必须收起本次同步段");
    assert!(view.days.is_empty(), "零历史账号不得凭空出现历史分组");
    request_of(sync::SyncScene::Update(view), &rows)
}

fn render_case(path: &str, req: &sync::SyncRequest) {
    fs::create_dir_all(OUT_DIR).expect("建出图目录");
    let start = Instant::now();
    let bytes = render(req);
    let elapsed = start.elapsed();
    fs::write(path, &bytes).expect("写出 PNG");
    println!("渲染耗时 {} ms", elapsed.as_millis());
    assert!(PathBuf::from(path).is_file(), "PNG 必须落到 {path}");
    let (width, height, data) = decode_png(&bytes).expect("解码头");
    println!("{path} {width}x{height}");
    assert_eq!(width, 1680, "画布宽必须锁定 1680");
    let (want_w, want_h) = sync::canvas_size(req);
    assert_eq!(want_w, 1680);
    assert_eq!(height, want_h as u32, "画布高必须与 canvas_size 一致");
    let spread = variance(&data);
    println!("像素方差 {spread:.2}");
    assert!(spread > 100.0, "画布不该是一片纯色, 方差 {spread:.2}");
}

fn render(req: &sync::SyncRequest) -> Vec<u8> {
    render_as(req, RenderFormat::Png, 90, false)
}

fn render_as(
    req: &sync::SyncRequest,
    format: RenderFormat,
    quality: u8,
    chroma444: bool,
) -> Vec<u8> {
    let root = assets_root();
    let fonts = cards::register_fonts(&root);
    assert!(
        fonts >= 1 || aurorix_render::has_font_family(sketch::FONT_BODY),
        "assets/font 下必须至少注册上一支字体"
    );
    let assets = Arc::new(aurorix_phigros_plugin::assets_in(&root));
    let context = RenderContext::new(SkiaBackend::handle(), 64, 256 * 1024 * 1024)
        .with_asset_loader(assets.loader());
    let (width, height) = sync::canvas_size(req);
    let request = RenderRequest::new(width, height)
        .with_format(format)
        .with_quality(quality)
        .with_chroma444(chroma444);
    context
        .draw(request, |canvas, ctx| {
            let kit = CanvasKit::with_chain(canvas, ctx, sketch::font_chain());
            sync::draw(&kit, &root, req);
        })
        .expect("渲染失败")
        .to_vec()
}

fn stage_probe(kit: &CanvasKit<'_>, root: &Path, req: &sync::SyncRequest) -> String {
    let mut out = String::new();
    let ids: Vec<&str> = req
        .scene
        .sections()
        .iter()
        .flat_map(|section| section.items.iter())
        .map(|card| card.item.song_id.as_str())
        .collect();
    let started = Instant::now();
    let mut keys: Vec<Arc<str>> = Vec::with_capacity(ids.len());
    for song_id in &ids {
        if let Some(key) = sync::phi::support::art_key(kit, root, song_id) {
            keys.push(key);
        }
    }
    let cold = started.elapsed().as_secs_f64() * 1000.0;
    let started = Instant::now();
    for key in &keys {
        sync::phi::bake::jacket(kit, key, 340);
    }
    let decode = started.elapsed().as_secs_f64() * 1000.0;
    let started = Instant::now();
    for key in &keys {
        sync::phi::bake::jacket(kit, key, 340);
    }
    let decode_hot = started.elapsed().as_secs_f64() * 1000.0;
    out.push_str(&format!(
        "阶段 jacket_decode 冷 {cold:.2} + {decode:.2} / 热 {decode_hot:.2} ms ({} 张)\n",
        keys.len()
    ));
    let (width, height) = sync::canvas_size(req);
    let cold_canvas = Rect::from_xywh(0.0, 0.0, width as f32, height as f32 + 1.0);
    let art = sync::backdrop_art(kit, root, req);
    let mut bg: Vec<f64> = Vec::with_capacity(4);
    for _ in 0..4 {
        let started = Instant::now();
        sync::backdrop(kit, cold_canvas, &art);
        bg.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    out.push_str(&format!(
        "阶段 bg_blur 冷 {:.2} / 未命中(微图已缓存) {:.2} / 热 {:.2} ms (微图 {}px 宽)\n",
        bg[0],
        bg[1],
        bg[3],
        aurorix_phigros_plugin::cards::backdrop::MICRO_W
    ));
    let started = Instant::now();
    sync::header::top_bar(kit, root, req);
    sync::header::judge(kit);
    let head_cold = started.elapsed().as_secs_f64() * 1000.0;
    let started = Instant::now();
    sync::header::top_bar(kit, root, req);
    sync::header::judge(kit);
    let head_hot = started.elapsed().as_secs_f64() * 1000.0;
    out.push_str(&format!(
        "阶段 header 冷 {head_cold:.2} / 热 {head_hot:.2} ms\n"
    ));
    let plan = sync::plan(req);
    let started = Instant::now();
    for (index, group) in req.scene.sections().into_iter().enumerate() {
        sync::section::bar(kit, &plan, index, group);
        for (item_index, entry) in group.items.iter().enumerate() {
            sync::card::card(kit, root, entry, sync::grid::card_at(&plan, index, item_index));
        }
    }
    let cards_cold = started.elapsed().as_secs_f64() * 1000.0;
    let started = Instant::now();
    for (index, group) in req.scene.sections().into_iter().enumerate() {
        sync::section::bar(kit, &plan, index, group);
        for (item_index, entry) in group.items.iter().enumerate() {
            sync::card::card(kit, root, entry, sync::grid::card_at(&plan, index, item_index));
        }
    }
    let cards_hot = started.elapsed().as_secs_f64() * 1000.0;
    out.push_str(&format!(
        "阶段 cards 冷 {cards_cold:.2} / 热 {cards_hot:.2} ms\n"
    ));
    out.push_str(&format!(
        "阶段 glow_shadow 一次烘焙 {:.2} ms (冷-热)\n",
        (cards_cold - cards_hot).max(0.0)
    ));
    out
}

#[test]
fn render_sync() {
    fs::create_dir_all(OUT_DIR).expect("建出图目录");
    let root = assets_root();
    let request = update_request(&root);
    let sections = request.scene.sections();
    println!(
        "分组 {} 组 / 卡片 {} 张",
        sections.len(),
        sections.iter().map(|section| section.items.len()).sum::<usize>()
    );
    for section in &sections {
        let new = section
            .items
            .iter()
            .filter(|card| matches!(card.badge, sync::CardBadge::New))
            .count();
        let up = section
            .items
            .iter()
            .filter(|card| matches!(card.badge, sync::CardBadge::Up(_)))
            .count();
        let rank = section
            .items
            .iter()
            .filter(|card| matches!(card.badge, sync::CardBadge::Rank(_)))
            .count();
        println!(
            "  {:?} · {} · 出卡 {} / total {} · NEW {} · UP {} · RANK {}",
            section.kind,
            sync::section_title(section),
            section.items.len(),
            section.counts.total,
            new,
            up,
            rank
        );
    }
    let start = Instant::now();
    let bytes = render(&request);
    let elapsed = start.elapsed();
    fs::write(OUT_FILE, &bytes).expect("写出 PNG");
    let delivered = render_as(
        &request,
        RenderFormat::Jpeg,
        RenderRequest::DEFAULT_QUALITY,
        true,
    );
    let delivered_path = OUT_FILE.replace(".png", ".jpg");
    fs::write(&delivered_path, &delivered).expect("写出 JPEG");
    println!("交付图 {delivered_path} {} 字节", delivered.len());
    println!(
        "渲染耗时 {} ms ({} 字节)",
        elapsed.as_millis(),
        bytes.len()
    );
    assert!(PathBuf::from(OUT_FILE).is_file(), "PNG 必须落到 {OUT_FILE}");
    let (width, height, data) = decode_png(&bytes).expect("解码头");
    println!("{OUT_FILE} {width}x{height}");
    let (want_w, want_h) = sync::canvas_size(&request);
    assert_eq!(width, want_w as u32, "画布宽必须与 canvas_size 一致");
    assert_eq!(height, want_h as u32, "画布高必须与 canvas_size 一致");
    let (_, empty_h) = sync::canvas_size(&empty_request(&root));
    assert!(
        want_h > empty_h,
        "多天 update 图必须比空态更高: {want_h} vs {empty_h}"
    );
    let spread = variance(&data);
    println!("像素方差 {spread:.2}");
    assert!(spread > 100.0, "画布不该是一片纯色, 方差 {spread:.2}");
}

#[test]
fn render_sync_adopt() {
    let root = assets_root();
    render_case(OUT_ADOPT, &adopt_request(&root));
}

#[test]
fn render_sync_empty() {
    let root = assets_root();
    render_case(OUT_EMPTY, &empty_request(&root));
}

#[test]
fn bench_sync() {
    let root = assets_root();
    cards::register_fonts(&root);
    let assets = Arc::new(aurorix_phigros_plugin::assets_in(&root));
    let context = RenderContext::new(SkiaBackend::handle(), 64, 256 * 1024 * 1024)
        .with_asset_loader(assets.loader());
    let request = update_request(&root);
    let (width, height) = sync::canvas_size(&request);
    println!(
        "device_scale {:.3} ({}x{})",
        cards::device_scale(width, height),
        width,
        height
    );
    let mut samples = Vec::new();
    for round in 0..7 {
        let started = Instant::now();
        let bytes = context
            .draw(
                RenderRequest::new(width, height)
                    .with_format(RenderFormat::Jpeg)
                    .with_quality(RenderRequest::DEFAULT_QUALITY),
                |canvas, ctx| {
                    let kit = CanvasKit::with_chain(canvas, ctx, sketch::font_chain());
                    if round == 0 {
                        print!("{}", stage_probe(&kit, &root, &request));
                    }
                    sync::draw(&kit, &root, &request);
                },
            )
            .expect("渲染失败")
            .to_vec();
        let ms = started.elapsed().as_secs_f64() * 1000.0;
        if round == 0 {
            println!(
                "SYNC 冷启动首帧 {ms:.0} ms / {} 字节 ({width}x{height})",
                bytes.len()
            );
        }
        samples.push(ms);
    }
    samples.remove(0);
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    println!(
        "SYNC 热态 min {:.0} / 中位 {:.0} / max {:.0} ms",
        samples[0],
        samples[samples.len() / 2],
        samples[samples.len() - 1]
    );
    let painted = context
        .draw(
            RenderRequest::new(width, height).with_format(RenderFormat::Png),
            |canvas, ctx| {
                let kit = CanvasKit::with_chain(canvas, ctx, sketch::font_chain());
                sync::draw(&kit, &root, &request);
            },
        )
        .expect("渲染失败");
    let (pixel_w, pixel_h, rgba) = decode_png(&painted).expect("解码头");
    let row = pixel_w as usize * 4;
    for (format, chroma444, label) in [
        (RenderFormat::Png, false, "png"),
        (RenderFormat::Jpeg, false, "jpeg 4:2:0"),
        (RenderFormat::Jpeg, true, "jpeg 4:4:4"),
        (RenderFormat::WebP, false, "webp"),
    ] {
        let options = aurorix_render::EncodeOptions::new(RenderRequest::DEFAULT_QUALITY)
            .with_chroma444(chroma444);
        let mut encode = Vec::new();
        let mut bytes = 0;
        for _ in 0..5 {
            let started = Instant::now();
            let image = aurorix_render::encode_rgba_image(
                format,
                &rgba,
                pixel_w as i32,
                pixel_h as i32,
                row,
                &options,
            )
            .expect("编码失败");
            bytes = image.bytes.len();
            encode.push(started.elapsed().as_secs_f64() * 1000.0);
        }
        encode.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        println!(
            "编码 {label} 中位 {:.1} ms / {bytes} 字节 ({pixel_w}x{pixel_h})",
            encode[encode.len() / 2]
        );
    }
}
