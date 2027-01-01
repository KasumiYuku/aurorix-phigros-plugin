use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use aurorix_phigros_plugin::cards::trend::{self, model};
use aurorix_phigros_plugin::cards::{player::Player, register_fonts, sketch};
use aurorix_phigros_plugin::{assets_in, assets_root};
use aurorix_render::skia_safe::image::CachingHint;
use aurorix_render::skia_safe::{AlphaType, ColorType, Data, Image, ImageInfo, Rect};
use aurorix_render::{CanvasKit, RenderContext, RenderFormat, RenderRequest, SkiaBackend};

const OUT_PNG: &str = "/tmp/phigros-verify/trend.png";

const OUT_JPG: &str = "/tmp/phigros-verify/trend.jpg";

const START: i64 = 1_746_835_200;

const DAY: i64 = 86_400;

fn challenge_of(points: &[model::Point]) -> Vec<model::ChallengePoint> {
    let raw = |index: usize| match index {
        0..=8 => 0,
        9..=39 => 118,
        40..=79 => 224,
        80..=119 => 330,
        120..=149 => 345,
        150..=169 => 436,
        _ => 542,
    };
    points
        .iter()
        .enumerate()
        .map(|(index, point)| model::ChallengePoint {
            ts: point.ts,
            rank: model::ChallengeRank::parse(raw(index)),
        })
        .collect()
}
fn request() -> trend::Request {
    let points: Vec<model::Point> = (0..184)
        .map(|index| {
            let jump = match index {
                40..=46 => 0.055,
                96..=101 => 0.042,
                150..=153 => 0.03,
                _ => 0.0,
            };
            let plateau = match index {
                60..=75 | 120..=134 => 0.0,
                _ => 0.0062,
            };
            let dip = match index {
                183 => -0.062,
                _ => 0.0,
            };
            model::Point {
                ts: START + index * DAY * 5 / 3,
                rks: 15.12 + index as f64 * plateau + jump + (index as f64 * 0.62).sin() * 0.075 + dip,
            }
        })
        .collect();
    let mut series = model::Series::of(&points).expect("夹具必须有序列");
    series.set_challenge(challenge_of(&points));
    trend::Request {
        domain: model::domain_of(&series, None),
        created_at: 1_760_486_400,
        player: Player {
            name: String::from("Aurorix"),
            rks: series.last.rks,
            rank: 19,
            rank_level: 5,
            avatar: String::from("Introduction"),
            has_player: true,
        },
        label: String::from("全部记录"),
        backdrop: model::backdrop_song("fixture|trend", &["000AinSophAur.Yumeji.0".to_string()]),
        series,
    }
}

fn render(root: &Path, req: &trend::Request, format: RenderFormat) -> Vec<u8> {
    let assets = Arc::new(assets_in(root));
    let context = RenderContext::new(SkiaBackend::handle(), 64, 256 * 1024 * 1024)
        .with_asset_loader(assets.loader());
    let (width, height) = trend::canvas_size();
    context
        .draw(
            RenderRequest::new(width, height)
                .with_format(format)
                .with_quality(92)
                .with_chroma444(true),
            |canvas, ctx| {
                let kit = CanvasKit::with_chain(canvas, ctx, sketch::font_chain());
                trend::draw(&kit, root, req);
            },
        )
        .expect("渲染失败")
        .to_vec()
}

fn decode(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    let image = Image::from_encoded(Data::new_copy(bytes)).expect("解码头");
    let (width, height) = (image.width() as u32, image.height() as u32);
    let info = ImageInfo::new(
        (width as i32, height as i32),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        None,
    );
    let mut data = vec![0u8; width as usize * height as usize * 4];
    assert!(image.read_pixels(
        &info,
        &mut data,
        width as usize * 4,
        (0, 0),
        CachingHint::Allow
    ));
    (width, height, data)
}

fn variance(data: &[u8]) -> f64 {
    let mut sum = 0.0_f64;
    let mut sq = 0.0_f64;
    let count = (data.len() / 4) as f64;
    for pixel in data.as_chunks::<4>().0 {
        let luma = 0.299 * f64::from(pixel[0]) + 0.587 * f64::from(pixel[1]) + 0.114 * f64::from(pixel[2]);
        sum += luma;
        sq += luma * luma;
    }
    let mean = sum / count;
    sq / count - mean * mean
}

fn count_of(data: &[u8], test: impl Fn(u8, u8, u8) -> bool) -> usize {
    data.as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| test(pixel[0], pixel[1], pixel[2]))
        .count()
}
fn count_in(
    data: &[u8],
    plot: aurorix_render::skia_safe::Rect,
    test: impl Fn(u8, u8, u8) -> bool,
) -> usize {
    let (x0, y0) = (plot.left() as usize, plot.top() as usize);
    let (x1, y1) = (plot.right() as usize, plot.bottom() as usize);
    let mut count = 0;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let i = (y * 1280 + x) * 4;
            if test(data[i], data[i + 1], data[i + 2]) {
                count += 1;
            }
        }
    }
    count
}

#[test]
fn render_trend() {
    fs::create_dir_all("/tmp/phigros-verify").expect("建目录");
    let root = assets_root();
    let fonts = register_fonts(&root);
    assert!(
        fonts >= 1 || aurorix_render::has_font_family(sketch::FONT_BODY),
        "assets/font 下必须至少注册上一支字体"
    );
    let req = request();
    println!(
        "序列 {} 次 / 抽稀 {} 点 / {} 天",
        req.series.total,
        req.series.points.len(),
        req.series.days()
    );
    let start = Instant::now();
    let png = render(&root, &req, RenderFormat::Png);
    let elapsed = start.elapsed();
    fs::write(OUT_PNG, &png).expect("写 PNG");
    let (width, height, data) = decode(&png);
    println!("trend {width}x{height} 冷 {} ms {} 字节", elapsed.as_millis(), png.len());
    assert_eq!((width, height), (1280, 960));
    let plan = trend::layout::page(true);
    let spread = variance(&data);
    assert!(spread > 100.0, "画布不该是一片纯色: {spread}");
    let core = count_of(&data, |r, g, b| i16::from(b) > 235 && i16::from(g) > 240 && i16::from(b) >= i16::from(r) + 12);
    assert!(core > 1_500, "青色亮白主线不见了: {core}");
    let tint = count_of(&data, |r, g, b| i16::from(b) > 110 && i16::from(b) >= i16::from(r) + 26 && g > r);
    assert!(tint > 8_000, "青色光晕与面积渐隐不见了: {tint}");
    let gold = count_of(&data, |r, g, b| r > 230 && g > 190 && b < 130);
    assert!(gold > 8, "峰值辉金点不见了: {gold}");
    let events = model::milestones(&req.series.challenge, &req.domain);
    assert_eq!(events.len(), 6, "六次真实升段: {events:?}");
    let slots = trend::layout::milestone_slots(
        plan.plot,
        &req.domain,
        &events,
        plan.milestone.top(),
    );
    assert_eq!(slots.len(), 6, "六枚里程碑徽章必须全部落位: {slots:?}");
    let mut min_gap = f32::MAX;
    for (position, (index, area)) in slots.iter().enumerate() {
        assert!(area.left() >= plan.plot.left());
        assert!(area.right() <= plan.plot.right() + 0.5);
        assert!(area.top() >= plan.chart_card.top());
        assert!(
            plan.plot.top() - area.bottom() >= 10.0,
            "徽章不得压 16.50 顶线: {}",
            plan.plot.top() - area.bottom()
        );
        let anchor = model::plot_x(plan.plot, &req.domain, events[*index].ts);
        assert!(
            (area.center_x() - anchor).abs() <= trend::layout::BADGE_W / 2.0,
            "徽章必须锚定达成时刻: {} 对 {anchor}",
            area.center_x()
        );
        for (_, other) in &slots[position + 1..] {
            let gap = (area.left() - other.right()).max(other.left() - area.right());
            min_gap = min_gap.min(gap);
        }
    }
    assert!(
        min_gap >= trend::layout::MILESTONE_MIN_GAP,
        "相邻徽章净距必须 >= 10px: {min_gap}"
    );
    assert!(
        slots[0].1.left() > plan.plot.left(),
        "早期未打课题时左侧必须干净留白"
    );
    let band = |test: fn(u8, u8, u8) -> bool| count_in(&data, plan.milestone, test);
    let green = band(|r, g, b| i16::from(g) > i16::from(r) + 25 && i16::from(g) > i16::from(b) + 12);
    let blue = band(|r, g, b| i16::from(b) > i16::from(r) + 30 && i16::from(g) > i16::from(r) + 12);
    let red = band(|r, g, b| i16::from(r) > i16::from(g) + 30 && i16::from(r) > i16::from(b) + 20);
    let gold = band(|r, g, b| i16::from(r) > i16::from(b) + 30 && i16::from(g) > i16::from(b) + 20);
    for (name, count) in [("绿", green), ("蓝", blue), ("红", red), ("金", gold)] {
        assert!(count > 60, "官方课题徽章 {name} 框不见了: {count}");
    }
    let strip = Rect::from_ltrb(
        plan.plot.left(),
        plan.plot.bottom() + 2.0,
        plan.plot.right(),
        plan.x_tick_top - 2.0,
    );
    let leftover = count_in(&data, strip, |r, g, b| {
        i16::from(g) > i16::from(r) + 25 || i16::from(b) > i16::from(r) + 30
    });
    assert!(leftover < 30, "底部课题横轨必须彻底移除: {leftover}");
    println!("徽章 {} 枚 / 最小净距 {min_gap:.1}px", slots.len());
    let start = Instant::now();
    let jpg = render(&root, &req, RenderFormat::Jpeg);
    let hot = start.elapsed();
    println!("trend 热 {} ms {} 字节", hot.as_millis(), jpg.len());
    let window = model::domain_of(
        &req.series,
        Some((req.series.last.ts - 30 * DAY, req.series.last.ts)),
    );
    assert_eq!(window.span(), 30 * DAY, "指定 30d 时域必须严格等于窗口");
    let labels = model::x_labels(&window, model::X_TICKS);
    assert_eq!(labels.len(), model::X_TICKS);
    assert!(labels[0].anchor == model::Anchor::Left);
    let single = model::Series::of(&[model::Point {
        ts: req.series.last.ts,
        rks: req.series.last.rks,
    }])
    .expect("单点夹具");
    let span_labels = model::x_labels(&req.domain, model::X_TICKS);
    assert_eq!(span_labels.len(), model::X_TICKS);
    let expected: Vec<&str> = vec![
        "2025-05-10",
        "07-10",
        "09-09",
        "11-09",
        "2026-01-09",
        "03-11",
    ];
    let printed: Vec<&str> = span_labels.iter().map(|label| label.text.as_str()).collect();
    assert_eq!(
        printed, expected,
        "跨年横轴必须只在首刻度与新年节点带 4 位年份"
    );
    println!(
        "布局 分割线 {:.0} / 标签顶 {:.0} / 数字底 {:.0} / 引导头顶 {:.0} / 卡片顶 {:.0} / 曲线 {:.0}..{:.0} / 里程碑 {:.0}..{:.0} / 刻度 {:.0}..{:.0}",
        plan.divider_y,
        plan.label_base - trend::layout::LABEL_SIZE * trend::layout::ASC,
        plan.stat_value_bottom,
        plan.header_top,
        plan.chart_card.top(),
        plan.plot.top(),
        plan.plot.bottom(),
        plan.milestone.top(),
        plan.milestone.bottom(),
        plan.x_tick_top,
        plan.x_tick_top + trend::layout::TICK_SIZE
    );
    println!("横轴 {:?}", printed);
    let single_req = trend::Request {
        series: single.clone(),
        domain: model::domain_of(&single, None),
        ..req.clone()
    };
    let single_png = render(&root, &single_req, RenderFormat::Png);
    fs::write("/tmp/phigros-verify/trend-single.png", &single_png).expect("写单点 PNG");
    let (sw, sh, single_data) = decode(&single_png);
    assert_eq!((sw, sh), (1280, 960));
    let single_core = count_of(&single_data, |r, g, b| i16::from(b) > 235 && i16::from(g) > 240 && i16::from(b) >= i16::from(r) + 12);
    assert!(single_core > 1_500, "单点必须画出一条青色亮白水平线: {single_core}");
    println!("trend-single {} 字节 / 主线 {single_core} px", single_png.len());
    let flat_points: Vec<model::Point> = (0..3)
        .map(|index| model::Point {
            ts: START + index * DAY,
            rks: 15.2578,
        })
        .collect();
    let flat = model::Series::of(&flat_points).expect("平直序列");
    assert!(flat.flat());
    let flat_req = trend::Request {
        series: flat.clone(),
        domain: model::domain_of(&flat, None),
        ..req.clone()
    };
    let flat_png = render(&root, &flat_req, RenderFormat::Png);
    let flat_path = "/tmp/phigros-verify/trend-flat.png";
    fs::write(flat_path, &flat_png).expect("写平线 PNG");
    let (fw, fh, flat_data) = decode(&flat_png);
    assert_eq!((fw, fh), (1280, 960));
    let flat_ticks = model::nice_ticks(flat.low.rks, flat.high.rks);
    assert!(
        (flat_ticks.low - 15.20).abs() < 1e-9 && (flat_ticks.high - 15.30).abs() < 1e-9,
        "刻度区间必须为 15.20..15.30: {flat_ticks:?}"
    );
    let flat_plan = trend::layout::page(false);
    let scale = model::YScale::of(flat_plan.plot, &flat_ticks);
    let expected = scale.y_of(15.2578);
    let core_row = |y: f32| {
        let strip = Rect::from_ltrb(
            flat_plan.plot.left(),
            y - 4.0,
            flat_plan.plot.right(),
            y + 4.0,
        );
        count_in(&flat_data, strip, |r, g, b| {
            i16::from(b) > 235 && i16::from(g) > 240 && i16::from(b) >= i16::from(r) + 12
        })
    };
    let on_line = core_row(expected);
    let old_center = core_row(flat_plan.plot.center_y().round());
    assert!(
        on_line > 500 && old_center < on_line / 2,
        "平线必须落在 y_of(15.2578)={expected} 而不是画布中心: on={on_line} center={old_center}"
    );
    println!("trend-flat {flat_path} {} 字节 / 主线 {on_line} px", flat_png.len());
    assert!(jpg.starts_with(&[0xFF, 0xD8]));
    fs::write(OUT_JPG, &jpg).expect("写 JPG");
    let mut bare = req.series.clone();
    bare.set_challenge(Vec::new());
    let bare_req = trend::Request {
        series: bare.clone(),
        domain: model::domain_of(&bare, None),
        ..req.clone()
    };
    let bare_png = render(&root, &bare_req, RenderFormat::Png);
    fs::write("/tmp/phigros-verify/trend-plain.png", &bare_png).expect("写无课题 PNG");
    let (bw, bh, bare_data) = decode(&bare_png);
    assert_eq!((bw, bh), (1280, 960));
    assert!(!bare.has_challenge());
    let bare_core = count_of(&bare_data, |r, g, b| i16::from(b) > 235 && i16::from(g) > 240 && i16::from(b) >= i16::from(r) + 12);
    assert!(bare_core > 1_500, "无课题降级图主线不见了: {bare_core}");
    let bare_plain = trend::layout::page(false);
    assert!(
        model::milestones(&bare.challenge, &bare_req.domain).is_empty(),
        "无课题时不得有任何里程碑"
    );
    assert_eq!(
        bare_plain.plot.top(),
        bare_plain.chart_card.top() + trend::layout::PAD_TOP,
        "无课题时必须无缝回收顶部留白"
    );
    println!("trend-plain {} 字节 / 主线 {bare_core} px", bare_png.len());
    let plain = trend::layout::page(false);
    assert!(plan.plot.left() > plan.chart_card.left());
    assert_eq!(
        plan.plot.right(),
        plan.chart_card.right() - trend::layout::PAD_RIGHT,
        "曲线必须拿回完整右侧宽度"
    );
    assert_eq!(plan.plot.right(), plain.plot.right());
    assert!((plan.milestone.height() - trend::layout::MILESTONE_H).abs() <= 1e-6);
    assert!(plan.milestone.bottom() < plan.plot.top());
    assert!(plan.milestone.top() >= plan.chart_card.top());
    assert!(
        plain.plot.height() > plan.plot.height(),
        "无课题时曲线区必须更高"
    );
    assert!(plan.chart_card.bottom() < plan.foot_base);
    for (path, bytes) in [("/tmp/phigros-verify/trend.png", png.len()), (OUT_JPG, jpg.len())] {
        assert!(fs::metadata(path).map(|meta| meta.len() as usize).unwrap_or(0) == bytes);
    }
}
