use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use aurorix_phigros_plugin::cards::{self, overview, player::Player, sketch};
use aurorix_phigros_plugin::domain::overview as board;
use aurorix_phigros_plugin::domain::rks;
use aurorix_phigros_plugin::model::{Difficulty, DifficultyStat, PlayRecord, Scored, MAX_SCORE};
use aurorix_phigros_plugin::repo::{LeaderRow, LeaderWindow, RankedLeaderRow, RksPoint};
use aurorix_render::skia_safe::image::CachingHint;
use aurorix_render::skia_safe::{AlphaType, ColorType, Data, Image, ImageInfo, Rect};
use aurorix_render::{CanvasKit, RenderContext, SkiaBackend};

const OUT_DIR: &str = "/tmp/phigros-verify";

const OUT_FILE: &str = "/tmp/phigros-verify/05-overview.png";

const OUT_ME: &str = "/tmp/phigros-verify/me.png";

const BACKDROP: &str = "Spasmodic.姜米條颶風元力上人.0";

const DAY: i64 = 86_400;

const CURVE_BASE: i64 = 1_735_689_600;

const CURVE_POINTS: usize = 12;

const RKS_START: f64 = 15.58;

const SONGS: i32 = 312;

const DIFFICULTY: [Difficulty; 4] = [
    Difficulty::Ez,
    Difficulty::Hd,
    Difficulty::In,
    Difficulty::At,
];

const DIFF_CONST: [f64; 4] = [11.0, 13.8, 16.4, 16.9];

const PLAN: [[(usize, usize, f64); 8]; 4] = [
    [
        (0, 1, 0.0),
        (1, 6, 10.6),
        (2, 12, 10.2),
        (3, 10, 8.2),
        (4, 5, 6.5),
        (5, 3, 5.0),
        (6, 1, 3.0),
        (7, 0, 0.0),
    ],
    [
        (0, 1, 0.0),
        (1, 8, 13.3),
        (2, 16, 12.8),
        (3, 14, 10.5),
        (4, 7, 8.0),
        (5, 4, 6.5),
        (6, 0, 0.0),
        (7, 2, 0.0),
    ],
    [
        (0, 2, 0.0),
        (1, 12, 16.2448),
        (2, 24, 15.4),
        (3, 18, 12.8),
        (4, 9, 10.5),
        (5, 5, 8.0),
        (6, 1, 5.0),
        (7, 3, 0.0),
    ],
    [
        (0, 2, 0.0),
        (1, 4, 16.6),
        (2, 8, 16.35),
        (3, 2, 13.2),
        (4, 1, 10.5),
        (5, 0, 0.0),
        (6, 1, 5.5),
        (7, 0, 0.0),
    ],
];

const PLAYED: [(usize, usize); 4] = [(38, 40), (52, 60), (74, 90), (18, 30)];

const MONEY: [i32; 5] = [0, 1516, 0, 0, 0];

const GOLD: [u8; 3] = [0xFF, 0xD8, 0x5E];

const ICE: [u8; 3] = [0x52, 0xD1, 0xFF];

const PALE: [u8; 3] = [0xE6, 0xEE, 0xF8];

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

fn pixel_at(data: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let at = (y * width + x) as usize * 4;
    [data[at], data[at + 1], data[at + 2], data[at + 3]]
}

fn luma(pixel: [u8; 4]) -> u8 {
    ((u32::from(pixel[0]) * 3 + u32::from(pixel[1]) * 6 + u32::from(pixel[2])) / 10) as u8
}

fn near(pixel: [u8; 4], want: [u8; 3]) -> bool {
    let diff = |left: u8, right: u8| left.abs_diff(right) <= 10;
    diff(pixel[0], want[0]) && diff(pixel[1], want[1]) && diff(pixel[2], want[2])
}

fn mean_ink(data: &[u8], width: u32, area: Rect) -> [f64; 3] {
    let mut sum = [0_f64; 3];
    let mut count = 0_f64;
    for y in (area.top().max(0.0) as u32)..(area.bottom().max(0.0) as u32) {
        for x in (area.left().max(0.0) as u32)..(area.right().max(0.0) as u32) {
            let pixel = pixel_at(data, width, x, y);
            sum[0] += f64::from(pixel[0]);
            sum[1] += f64::from(pixel[1]);
            sum[2] += f64::from(pixel[2]);
            count += 1.0;
        }
    }
    [sum[0] / count, sum[1] / count, sum[2] / count]
}

fn scored(song: &str, difficulty: Difficulty, constant: f64, bucket: usize, target: f64) -> Scored {
    let (score, acc, fc) = match bucket {
        0 => (MAX_SCORE, 100.0, true),
        7 => (680_000, 68.0, false),
        _ => {
            let acc = rks::required_acc(target, constant).expect("目标 RKS 必须解得出准度");
            (
                ((acc * 10_000.0).round() as i32).min(999_000),
                acc,
                bucket == 1,
            )
        }
    };
    Scored {
        record: PlayRecord {
            song_id: song.to_string(),
            difficulty,
            score,
            acc,
            fc,
        },
        constant,
        known: true,
        rks: rks::single_rks(acc, constant),
        ..Scored::default()
    }
}

fn records() -> Vec<Scored> {
    let mut out: Vec<Scored> = Vec::new();
    for (index, plan) in PLAN.iter().enumerate() {
        let difficulty = DIFFICULTY[index];
        for (bucket, count, target) in plan.iter().copied() {
            for _ in 0..count {
                let song = format!("{}-{}", difficulty.name(), out.len());
                out.push(scored(&song, difficulty, DIFF_CONST[index], bucket, target));
            }
        }
    }
    out
}

fn stats() -> Vec<DifficultyStat> {
    PLAYED
        .into_iter()
        .map(|(played, total)| DifficultyStat { played, total })
        .collect()
}

fn rks_points(end: f64) -> Vec<RksPoint> {
    let step = (end - RKS_START) / (CURVE_POINTS as f64 - 1.0);
    (0..CURVE_POINTS)
        .map(|index| RksPoint {
            observed_at: CURVE_BASE + index as i64 * 7 * DAY,
            rks: RKS_START + index as f64 * step,
            computed: RKS_START + index as f64 * step,
            records: 120 + index as i64 * 7,
            phi: index as i64,
            challenge: index as i64 / 3,
        })
        .collect()
}

fn leader_window(place: i64) -> LeaderWindow {
    let me = LeaderRow {
        user_id: String::from("me"),
        nickname: String::from("Aurorix"),
        avatar: String::from("Introduction"),
        rks: 16.4231,
        challenge: 505,
    };
    let (start, end) = board::window_span(162_477, place, board::RANK_WINDOW);
    let rows = (start..=end)
        .map(|at| {
            let row = if at == place {
                me.clone()
            } else {
                let delta = (place - at) as f64 * 0.01;
                LeaderRow {
                    user_id: format!("u{at}"),
                    nickname: format!("Player {at}"),
                    avatar: String::from("Introduction"),
                    rks: 16.4231 + delta,
                    challenge: (at * 137) % 600,
                }
            };
            RankedLeaderRow {
                place: at as i32,
                row,
            }
        })
        .collect();
    LeaderWindow {
        total: 162_477,
        me_place: place,
        me: Some(me),
        rows,
    }
}

fn build_request() -> overview::OverviewRequest {
    let records = records();
    let matrix = overview::Matrix::of(&records, &stats());
    let archive = overview::Archive::of(&records, &stats(), &matrix, SONGS);
    let rks_board = overview::RksBoard::of(&records);
    overview::OverviewRequest {
        backdrop: String::from(BACKDROP),
        fallback: String::new(),
        player: Player {
            has_player: true,
            name: String::from("Aurorix"),
            avatar: String::from("Introduction"),
            rank: 5,
            rank_level: 5,
            rks: rks_board.computed,
        },
        server: String::from("国服"),
        self_intro: String::from("摸鱼中，偶尔推分。喜欢 15 上下的谱面，ACC 靠慢速背谱磨出来的。"),
        curve: overview::curve_from_points(&rks_points(rks_board.computed)),
        rks: rks_board,
        matrix,
        archive,
        rank: board::window_rows(&leader_window(82_186), false, "全服排名"),
        synced: String::from("2026-03-07 21:30"),
        data_text: overview::data_text(&MONEY),
    }
}

fn render(req: &overview::OverviewRequest) -> Vec<u8> {
    render_as(
        req,
        aurorix_render::RenderFormat::Png,
        aurorix_render::RenderRequest::DEFAULT_QUALITY,
    )
}

fn render_delivered(req: &overview::OverviewRequest) -> Vec<u8> {
    render_as(
        req,
        aurorix_render::RenderFormat::Jpeg,
        aurorix_render::RenderRequest::DEFAULT_QUALITY,
    )
}

fn render_as(
    req: &overview::OverviewRequest,
    format: aurorix_render::RenderFormat,
    quality: u8,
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
    let (width, height) = overview::canvas_size();
    let request = aurorix_render::RenderRequest::new(width, height)
        .with_format(format)
        .with_quality(quality);
    context
        .draw(request, |canvas, ctx| {
            let kit = CanvasKit::with_chain(canvas, ctx, sketch::font_chain());
            overview::draw(&kit, &root, req);
        })
        .expect("渲染失败")
        .to_vec()
}

#[test]
fn render_overview() {
    fs::create_dir_all(OUT_DIR).expect("建出图目录");
    let request = build_request();
    let start = Instant::now();
    let bytes = render(&request);
    let elapsed = start.elapsed();
    fs::write(OUT_FILE, &bytes).expect("写出 PNG");
    fs::write(OUT_ME, &bytes).expect("写出 /p me 预览 PNG");
    let delivered = render_delivered(&request);
    let delivered_path = OUT_FILE.replace(".png", ".jpg");
    fs::write(&delivered_path, &delivered).expect("写出 JPEG");
    fs::write(OUT_ME.replace(".png", ".jpg"), &delivered).expect("写出 /p me JPEG");
    println!("交付图 {delivered_path} {} 字节", delivered.len());
    let (width, height, data) = decode_png(&bytes).expect("解码头");
    println!(
        "{OUT_FILE} {width}x{height} 渲染耗时 {} ms ({} 字节, 曲线 {} 点)",
        elapsed.as_millis(),
        bytes.len(),
        request.curve.len()
    );
    assert_eq!(width, 1400, "画布宽必须等于 1400");
    assert_eq!(height, 1116, "画布高必须等于流式高度");

    let mut min_luma = 255u8;
    let mut max_luma = 0u8;
    let mut seen: std::collections::HashSet<u8> = std::collections::HashSet::new();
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

    let corners = [
        Rect::from_xywh(0.0, 0.0, 24.0, 24.0),
        Rect::from_xywh((width - 24) as f32, 0.0, 24.0, 24.0),
        Rect::from_xywh(0.0, (height - 24) as f32, 24.0, 24.0),
        Rect::from_xywh((width - 24) as f32, (height - 24) as f32, 24.0, 24.0),
    ];
    let mut corner_sum = [0_f64; 3];
    for area in corners {
        let mean = mean_ink(&data, width, area);
        println!(
            "背景角 ({}, {}) 均值 {:.1}/{:.1}/{:.1}",
            area.left(),
            area.top(),
            mean[0],
            mean[1],
            mean[2]
        );
        corner_sum[0] += mean[0];
        corner_sum[1] += mean[1];
        corner_sum[2] += mean[2];
    }
    let corner = [
        corner_sum[0] / 4.0,
        corner_sum[1] / 4.0,
        corner_sum[2] / 4.0,
    ];
    println!(
        "背景四角均值 {:.1}/{:.1}/{:.1}",
        corner[0], corner[1], corner[2]
    );
    assert!(
        corner[0] > 20.0 || corner[1] > 20.0 || corner[2] > 20.0,
        "背景掉进纯黑兜底: {corner:?}"
    );

    let lines = overview::rank::lines(&request.rank);
    let page = overview::layout::page(request.rank.has_data, lines.len());
    let rank_card = page.rank_card.expect("有排名时必须出右卡");
    println!(
        "走势卡 {:.1}~{:.1} 排名卡 {:.1}~{:.1}",
        page.trend_card.top(),
        page.trend_card.bottom(),
        rank_card.top(),
        rank_card.bottom()
    );
    assert_eq!(page.trend_card.top(), rank_card.top(), "两卡 top 必须齐平");
    assert_eq!(
        page.trend_card.bottom(),
        rank_card.bottom(),
        "两卡 bottom 必须齐平"
    );
    println!(
        "排名视觉行 {} 行高 {:.2}",
        lines.len(),
        page.rank_rows[0].height()
    );

    let plot = overview::trend::drawing_area(page.trend_card);
    let mut bright = 0usize;
    for y in (plot.top() as u32)..(plot.bottom() as u32) {
        for x in (plot.left() as u32)..(plot.right() as u32) {
            let pixel = pixel_at(&data, width, x, y);
            if luma(pixel) > 170 && pixel[0].abs_diff(pixel[2]) < 24 {
                bright += 1;
            }
        }
    }
    println!("走势绘图区白色折线像素 {bright}");
    assert!(bright >= 200, "RKS 折线没有画进绘图区: {bright}");

    let (first_date, last_date) = overview::trend::span_text(&request.curve);
    let base = overview::model::recent_base(&request.curve, overview::trend::RECENT_DAYS)
        .expect("近 7 天必须找到基准点");
    let delta = overview::model::recent_delta(&request.curve, overview::trend::RECENT_DAYS)
        .expect("近 7 天必须算出增量");
    println!(
        "走势摘要 {} | 近 7 天增量 {} | 基准点 {} (at {}) | X 轴 {} / {}",
        overview::trend::note(&request),
        overview::model::delta_text(delta),
        overview::model::date_text(base.at, true),
        base.at,
        first_date,
        last_date
    );
    assert!(delta > 0.0, "近 7 天必须是推分而非掉分: {delta}");
    assert!(
        overview::trend::highest(&request) >= request.player.rks,
        "摘要最高分必须不低于当前 RKS"
    );
    assert_eq!(
        (first_date.as_str(), last_date.as_str()),
        ("01-01", "03-19"),
        "同年曲线必须用 MM-DD"
    );

    println!(
        "战力区 {:.1}~{:.1} DATA 列实测文本 {}",
        page.stats.left(),
        page.stats.right(),
        request.data_text
    );
    assert_eq!((page.stats.left(), page.stats.right()), (62.0, 1338.0));
    assert_eq!(request.data_text, "1.48 GB");
    let data_cell = Rect::from_xywh(
        page.stats.right() - 120.0,
        page.stats.top(),
        120.0,
        page.stats.height(),
    );
    let mut data_ink = 0usize;
    for y in (data_cell.top() as u32)..(data_cell.bottom() as u32) {
        for x in (data_cell.left() as u32)..(data_cell.right() as u32) {
            if luma(pixel_at(&data, width, x, y)) > 200 {
                data_ink += 1;
            }
        }
    }
    println!("DATA 列亮像素 {data_ink}");
    assert!(data_ink > 30, "DATA 列没有出字: {data_ink}");

    let header = page.matrix_header;
    let cols = page.matrix_cols;
    println!(
        "矩阵列宽 {:.0}/{:.0}/{:.0}/{:.0}({:.0}~{:.0}) 行高 {:.0}",
        cols[0].width(),
        cols[1].width(),
        cols[8].width(),
        cols[9].width(),
        cols[9].left(),
        cols[9].right(),
        page.matrix_rows[0].height()
    );
    let mut hues = [0usize; 3];
    for tier in 0..3 {
        let col = cols[tier + 1];
        let slot = Rect::from_xywh(
            (col.center_x() - 13.0).round(),
            (header.center_y() - 13.0).round(),
            26.0,
            26.0,
        );
        for y in (slot.top() as u32)..(slot.bottom() as u32) {
            for x in (slot.left() as u32)..(slot.right() as u32) {
                let pixel = pixel_at(&data, width, x, y);
                let warm = u32::from(pixel[0]) > 150 && u32::from(pixel[2]) < 140;
                let cool = u32::from(pixel[2]) > u32::from(pixel[0]) + 40;
                let plain = luma(pixel) > 150 && pixel[0].abs_diff(pixel[1]) < 20;
                if (tier == 0 && warm) || (tier == 1 && cool) || (tier == 2 && plain) {
                    hues[tier] += 1;
                }
            }
        }
    }
    println!(
        "评级精灵像素 φ 金 {} 蓝V 冰青 {} 白V 中性白 {}\n",
        hues[0], hues[1], hues[2]
    );
    assert!(hues[0] > 40, "φ 列没有金色评级精灵: {}", hues[0]);
    assert!(hues[1] > 40, "第 2 列没有冰青 FC 精灵: {}", hues[1]);
    assert!(hues[2] > 40, "第 3 列没有中性白 V 精灵: {}", hues[2]);

    let mut widths: Vec<f32> = Vec::new();
    for index in 0..4 {
        let row = &request.matrix.rows[index];
        let bar = page.matrix_bars[index];
        let spans = overview::progress::spans(bar, row);
        let filled: f32 = spans.iter().map(|(_, width)| *width).sum();
        widths.push(filled);
        let y = bar.center_y() as u32;
        let mut gold = 0usize;
        let mut ice = 0usize;
        let mut pale = 0usize;
        for x in (bar.left() as u32)..(bar.right() as u32) {
            let pixel = pixel_at(&data, width, x, y);
            if near(pixel, GOLD) {
                gold += 1;
            } else if near(pixel, ICE) {
                ice += 1;
            } else if near(pixel, PALE) {
                pale += 1;
            }
        }
        println!(
            "{} 条 {:.1}px (行中心 {:.1} 行底 {:.1} 距底 {:.1}) 金 {} 冰青 {} 纯白 {} 段 {:?}",
            row.label,
            filled,
            page.matrix_rows[index].center_y(),
            page.matrix_rows[index].bottom(),
            page.matrix_rows[index].bottom() - bar.bottom(),
            gold,
            ice,
            pale,
            spans
        );
        assert!(
            gold > 0 && ice > 0 && pale > 0,
            "{} 的三色进度条缺段",
            row.label
        );
    }
    let distinct = widths.iter().enumerate().all(|(index, value)| {
        widths[index + 1..]
            .iter()
            .all(|peer| (peer - value).abs() > 8.0)
    });
    assert!(distinct, "四行进度条长度太接近, 分布不自然: {widths:?}");

    let me_index = lines
        .iter()
        .position(|line| {
            matches!(
                line,
                overview::rank::Line::Row(item) if item.place == request.rank.me.place
            )
        })
        .expect("邻近榜必须包含自身行");
    let last = page.rank_rows[me_index];
    let probe = last.top() + 4.0;
    let bar = pixel_at(&data, width, (rank_card.left() + 11.0) as u32, probe as u32);
    let sheet = pixel_at(
        &data,
        width,
        (rank_card.left() + 200.0) as u32,
        probe as u32,
    );
    let peer = pixel_at(
        &data,
        width,
        (rank_card.left() + 200.0) as u32,
        (page.rank_rows[0].top() + 4.0) as u32,
    );
    println!("自身行锚条 {bar:?} 行底 {sheet:?} 普通行底 {peer:?}");
    assert!(
        near(bar, [0xFF, 0xFF, 0xFF]),
        "自身行左缘的白色锚条没有画出来: {bar:?}"
    );
    assert!(
        luma(sheet) > luma(peer) + 6,
        "自身行的白雾底没有比普通行更亮: {sheet:?} vs {peer:?}"
    );
    assert_eq!(pixel_at(&data, width, 4, 4)[3], 255, "画布必须不透明");
}

#[test]
fn rank_avatar_column_keeps_high_places_clear_of_rank_text() {
    let root = assets_root();
    let fonts = cards::register_fonts(&root);
    assert!(
        fonts >= 1 || aurorix_render::has_font_family(sketch::FONT_BODY),
        "assets/font 下必须至少注册一支字体"
    );
    let assets = Arc::new(aurorix_phigros_plugin::assets_in(&root));
    let context = RenderContext::new(SkiaBackend::handle(), 64, 4 * 1024 * 1024)
        .with_asset_loader(assets.loader());
    let mut surface =
        aurorix_render::skia_safe::surfaces::raster_n32_premul((8, 8)).expect("栅格画布");
    let kit = CanvasKit::with_chain(surface.canvas(), context.as_ref(), sketch::font_chain());
    let page = overview::layout::page(true, board::RANK_WINDOW);
    let request = build_request();
    let cells = overview::profile::stat_cells(&request);
    let widths = overview::profile::stat_widths(&kit, &cells);
    let boxes = overview::profile::stat_boxes(page.stats, widths);
    assert_eq!(boxes[0].left(), 62.0, "首块必须贴齐内容区左边界");
    assert_eq!(boxes[4].right(), 1338.0, "末块必须贴齐内容区右边界");
    let expected_gap = (page.stats.width() - widths.iter().sum::<f32>()) / 4.0;
    let gaps: Vec<f32> = boxes
        .windows(2)
        .map(|pair| pair[1].left() - pair[0].right())
        .collect();
    assert!(
        gaps.iter().all(|gap| (*gap - expected_gap).abs() <= 0.5),
        "真实字体下 4 道空隙必须等于公式 g: {gaps:?} vs {expected_gap}"
    );
    assert!(
        gaps.windows(2).all(|pair| (pair[0] - pair[1]).abs() <= 0.5),
        "真实字体下相邻空隙差值必须 <= 0.5px: {gaps:?}"
    );
    assert!(boxes
        .windows(2)
        .all(|pair| pair[0].right() <= pair[1].left()));
    let card_area = page.rank_card.expect("有排名时必须出右卡");
    let style = sketch::text_style(
        sketch::FONT_DISPLAY,
        overview::rank::PLACE_SIZE,
        aurorix_render::Color::new(0xFF, 0xFF, 0xFF, 0xFF),
    );
    for place in [82_186_i64, 123_456_i64] {
        let board = board::window_rows(&leader_window(place), false, "全服排名");
        let lines = overview::rank::lines(&board);
        assert_eq!(lines.len(), board::RANK_WINDOW);
        let column = overview::rank::rank_col_w(&kit, &lines);
        let (rank_x, avatar_x) = overview::rank::avatar_column(&kit, card_area, &lines);
        assert_eq!((rank_x + column).round(), avatar_x);
        let mut avatar_left: Option<f32> = None;
        for (index, line) in lines.iter().enumerate() {
            let overview::rank::Line::Row(item) = line else {
                panic!("邻近榜不应出现省略行");
            };
            let width = sketch::text_width(&kit, &style, &overview::rank::rank_text(item.place));
            let text_right = rank_x + width;
            assert!(
                text_right < avatar_x - 4.0,
                "#{place} 名次文本右缘 {text_right} 必须与头像 {avatar_x} 保持安全间距"
            );
            let face = overview::rank::avatar_rect(page.rank_rows[index], avatar_x);
            match avatar_left {
                Some(left) => assert_eq!(face.left(), left, "所有排行头像左缘必须严格对齐"),
                None => avatar_left = Some(face.left()),
            }
        }
        assert_eq!(avatar_left, Some(avatar_x), "头像必须从统一 avatar_x 起画");
    }
}
