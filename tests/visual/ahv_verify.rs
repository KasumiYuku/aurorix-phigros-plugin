use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use aurorix_phigros_plugin::cards::ahv::{self, layout, model, tile};
use aurorix_phigros_plugin::cards::{
    baked, card_request, device_scale, panel, player::Player, register_fonts, sketch,
};
use aurorix_phigros_plugin::{assets_in, assets_root};
use aurorix_render::skia_safe::image::CachingHint;
use aurorix_render::skia_safe::{surfaces, AlphaType, ColorType, Data, Image, ImageInfo, Rect};
use aurorix_render::{
    encode_surface, CanvasKit, EncodeOptions, RenderContext, RenderFormat, SkiaBackend,
};

const OUT_PNG: &str = "/tmp/phigros-verify/ahv.png";

const OUT_JPG: &str = "/tmp/phigros-verify/ahv.jpg";

const OUT_FRAMES: &str = "/tmp/phigros-verify/ahv-frames.jpg";

const CREATED: i64 = 1_760_486_400;

struct Chart {
    song_id: &'static str,
    title: &'static str,
    difficulty: &'static str,
    constant: f64,
    score: i32,
    acc: f64,
    fc: bool,
}

fn entry(chart: &Chart) -> model::Entry {
    model::Entry {
        song_id: chart.song_id.to_string(),
        title: chart.title.to_string(),
        difficulty: chart.difficulty.to_string(),
        constant: chart.constant,
        score: chart.score,
        acc: chart.acc,
        fc: chart.fc,
    }
}

fn charts() -> Vec<Chart> {
    vec![
        Chart {
            song_id: "TECHNOPOLIS2085.PRASTIKDANCEFLOOR.0",
            title: "TECHNOPOLIS 2085",
            difficulty: "AT",
            constant: 15.9,
            score: 975_000,
            acc: 97.5,
            fc: false,
        },
        Chart {
            song_id: "BANGINGSTRIKE.DewPleiades.0",
            title: "BANGING STRIKE",
            difficulty: "IN",
            constant: 15.9,
            score: 1_000_000,
            acc: 100.0,
            fc: true,
        },
        Chart {
            song_id: "KMoeVIP.ZxNX.0",
            title: "K.Moe (VIP)",
            difficulty: "IN",
            constant: 15.9,
            score: 990_000,
            acc: 99.0,
            fc: true,
        },
        Chart {
            song_id: "Palescreen.WyvernPfeatMadol.0",
            title: "Palescreen",
            difficulty: "IN",
            constant: 15.9,
            score: 960_000,
            acc: 96.0,
            fc: false,
        },
        Chart {
            song_id: "ReEndofaDream.umavsモリモリあつし.0",
            title: "Re：End of a Dream",
            difficulty: "IN",
            constant: 15.9,
            score: 950_000,
            acc: 95.0,
            fc: false,
        },
        Chart {
            song_id: "csqn.Aoi.0",
            title: "c.s.q.n.",
            difficulty: "IN",
            constant: 15.9,
            score: 965_000,
            acc: 96.5,
            fc: false,
        },
        Chart {
            song_id: "ぱぴぷぴぷぴぱ.ころねぽちWith立秋.0",
            title: "ぱぴぷぴぷぴぱ",
            difficulty: "IN",
            constant: 15.9,
            score: 955_000,
            acc: 95.5,
            fc: false,
        },
        Chart {
            song_id: "明鏡烈火.MUEvsRekuMochizuki.0",
            title: "明鏡烈火",
            difficulty: "IN",
            constant: 15.9,
            score: 945_000,
            acc: 94.5,
            fc: false,
        },
        Chart {
            song_id: "望影の方舟Six.SeURa.0",
            title: "望影の方舟Six",
            difficulty: "IN",
            constant: 15.9,
            score: 1_000_000,
            acc: 100.0,
            fc: true,
        },
        Chart {
            song_id: "白と黒のバケモノ.テヅカ.0",
            title: "白と黒のバケモノ",
            difficulty: "IN",
            constant: 15.9,
            score: 935_000,
            acc: 93.5,
            fc: false,
        },
        Chart {
            song_id: "Aleph0.LeaF.0",
            title: "Aleph-0",
            difficulty: "IN",
            constant: 16.0,
            score: 1_000_000,
            acc: 100.0,
            fc: true,
        },
        Chart {
            song_id: "Chronostasis.黒皇帝.0",
            title: "Chronostasis",
            difficulty: "IN",
            constant: 16.0,
            score: 998_000,
            acc: 99.8,
            fc: true,
        },
        Chart {
            song_id: "Cthugha.USAO.0",
            title: "Cthugha",
            difficulty: "IN",
            constant: 16.0,
            score: 0,
            acc: 0.0,
            fc: false,
        },
        Chart {
            song_id: "GOODRAGE.EBIMAYO.0",
            title: "GOODRAGE",
            difficulty: "IN",
            constant: 16.0,
            score: 960_000,
            acc: 96.0,
            fc: false,
        },
        Chart {
            song_id: "PRAGMATISMRESURRECTION.Laur.0",
            title: "PRAGMATISM -RESURRECTION-",
            difficulty: "IN",
            constant: 16.0,
            score: 0,
            acc: 0.0,
            fc: false,
        },
        Chart {
            song_id: "slips.rintarosoma.0",
            title: "sølips",
            difficulty: "IN",
            constant: 16.0,
            score: 0,
            acc: 0.0,
            fc: false,
        },
        Chart {
            song_id: "玩具狂奏曲終焉.きくお.0",
            title: "玩具狂奏曲 -終焉-",
            difficulty: "IN",
            constant: 16.0,
            score: 940_000,
            acc: 94.0,
            fc: false,
        },
        Chart {
            song_id: "Cthugha.USAO.0",
            title: "Cthugha",
            difficulty: "AT",
            constant: 16.1,
            score: 0,
            acc: 0.0,
            fc: false,
        },
        Chart {
            song_id: "DerSchneid.Ωμεγα.0",
            title: "Der Schneid",
            difficulty: "IN",
            constant: 16.1,
            score: 990_000,
            acc: 99.0,
            fc: false,
        },
        Chart {
            song_id: "Igallta.SeURa.0",
            title: "Igallta",
            difficulty: "IN",
            constant: 16.1,
            score: 640_000,
            acc: 64.2,
            fc: false,
        },
        Chart {
            song_id: "Lyrith迷宮リリス.ユメミド.0",
            title: "Lyrith -迷宮リリス-",
            difficulty: "IN",
            constant: 16.1,
            score: 0,
            acc: 0.0,
            fc: false,
        },
        Chart {
            song_id: "NOx.Juggernaut.0",
            title: "NO x",
            difficulty: "IN",
            constant: 16.1,
            score: 995_000,
            acc: 99.5,
            fc: true,
        },
        Chart {
            song_id: "NonMelodicRagezMUGEdit.Normal1zer.0",
            title: "Non-Melodic Ragez (MUG Edit)",
            difficulty: "IN",
            constant: 16.1,
            score: 0,
            acc: 0.0,
            fc: false,
        },
        Chart {
            song_id: "RESSiSTANCE.ぐるたみん.0",
            title: "RESSiSTANCE",
            difficulty: "IN",
            constant: 16.1,
            score: 980_000,
            acc: 98.0,
            fc: false,
        },
        Chart {
            song_id: "Rrharil.TeamGrimoire.0",
            title: "Rrhar'il",
            difficulty: "IN",
            constant: 16.1,
            score: 0,
            acc: 0.0,
            fc: false,
        },
        Chart {
            song_id: "WhatdoyouwantmorethanaHappyending.Apo11oHALOprogramft安月名莉子大瀬良あい.0",
            title: "What do you want more than a Happy ending?",
            difficulty: "IN",
            constant: 16.1,
            score: 690_000,
            acc: 69.0,
            fc: false,
        },
        Chart {
            song_id: "Ametrine.GRYSCLMIssionary.0",
            title: "Ametrine",
            difficulty: "AT",
            constant: 16.2,
            score: 1_000_000,
            acc: 100.0,
            fc: true,
        },
        Chart {
            song_id: "SATELLITE.かめりあ.0",
            title: "S.A.T.E.L.L.I.T.E.",
            difficulty: "AT",
            constant: 16.2,
            score: 1_000_000,
            acc: 100.0,
            fc: true,
        },
        Chart {
            song_id: "Shadow.SumaiLightvs姜米條.0",
            title: "Shadow",
            difficulty: "AT",
            constant: 16.2,
            score: 995_000,
            acc: 99.5,
            fc: true,
        },
        Chart {
            song_id: "Poseidon.1112vsStar.0",
            title: "Ποσειδών",
            difficulty: "AT",
            constant: 16.2,
            score: 995_000,
            acc: 99.5,
            fc: true,
        },
        Chart {
            song_id: "BoundedQuietude.FiniteLimitvsSiLiS.0",
            title: "Bounded Quietude",
            difficulty: "IN",
            constant: 16.2,
            score: 970_000,
            acc: 97.0,
            fc: false,
        },
        Chart {
            song_id: "Incyde.YbeLL.0",
            title: "Incyde",
            difficulty: "IN",
            constant: 16.2,
            score: 970_000,
            acc: 97.0,
            fc: false,
        },
        Chart {
            song_id: "Retribution.nmyKryexe.0",
            title: "Retribution",
            difficulty: "IN",
            constant: 16.2,
            score: 960_000,
            acc: 96.0,
            fc: false,
        },
        Chart {
            song_id: "RetributionCycleofRedemption.ArdolfvsDaily天利.0",
            title: "Retribution ~ Cycle of Redemption ~ ",
            difficulty: "IN",
            constant: 16.2,
            score: 960_000,
            acc: 96.0,
            fc: false,
        },
        Chart {
            song_id: "零號車輛.seatrus.0",
            title: "零號車輛",
            difficulty: "IN",
            constant: 16.2,
            score: 900_000,
            acc: 90.0,
            fc: false,
        },
        Chart {
            song_id: "ERABYECONNEC10N.かめりあ.0",
            title: "+ERABY+E CONNEC+10N",
            difficulty: "IN",
            constant: 16.3,
            score: 998_500,
            acc: 99.85,
            fc: true,
        },
        Chart {
            song_id: "AbsoluTedisoRdeR.AcuteDisarray.0",
            title: "AbsoluTe disoRdeR",
            difficulty: "IN",
            constant: 16.3,
            score: 995_000,
            acc: 99.5,
            fc: true,
        },
        Chart {
            song_id: "Adastraperaspera.RabbitHouse.0",
            title: "Ad astra per aspera",
            difficulty: "IN",
            constant: 16.3,
            score: 992_000,
            acc: 99.2,
            fc: true,
        },
        Chart {
            song_id: "ChronosCollapseLaCampanella.SunsetRay.0",
            title: "Chronos Collapse - La Campanella",
            difficulty: "IN",
            constant: 16.3,
            score: 990_000,
            acc: 99.0,
            fc: true,
        },
        Chart {
            song_id: "DESTRUCTION321.Normal1zervsBrokenNerdz.0",
            title: "DESTRUCTION 3,2,1",
            difficulty: "IN",
            constant: 16.3,
            score: 988_000,
            acc: 98.8,
            fc: true,
        },
        Chart {
            song_id: "DistortedFate.Sakuzyo.0",
            title: "Distorted Fate",
            difficulty: "IN",
            constant: 16.3,
            score: 985_000,
            acc: 98.5,
            fc: true,
        },
        Chart {
            song_id: "FracturedAngel.DJRaisei.0",
            title: "Fractured Angel",
            difficulty: "IN",
            constant: 16.3,
            score: 982_000,
            acc: 98.2,
            fc: true,
        },
        Chart {
            song_id: "QZKagoRequiem.tpazolite.0",
            title: "QZKago Requiem",
            difficulty: "IN",
            constant: 16.3,
            score: 980_000,
            acc: 98.0,
            fc: true,
        },
        Chart {
            song_id: "STARGAZERS.proxime.0",
            title: "STARGAZERS",
            difficulty: "IN",
            constant: 16.3,
            score: 978_000,
            acc: 97.8,
            fc: true,
        },
        Chart {
            song_id: "Antithese.Blacklolita.0",
            title: "Antithese",
            difficulty: "AT",
            constant: 16.4,
            score: 1_000_000,
            acc: 100.0,
            fc: true,
        },
        Chart {
            song_id: "Ark.kanoryo.0",
            title: "Ark",
            difficulty: "AT",
            constant: 16.4,
            score: 1_000_000,
            acc: 100.0,
            fc: true,
        },
        Chart {
            song_id: "狂喜蘭舞.LeaF.0",
            title: "狂喜蘭舞",
            difficulty: "AT",
            constant: 16.4,
            score: 1_000_000,
            acc: 100.0,
            fc: true,
        },
        Chart {
            song_id: "CROSSSOUL.HyuNfeatSyepias.0",
            title: "CROSS†SOUL",
            difficulty: "IN",
            constant: 16.4,
            score: 1_000_000,
            acc: 100.0,
            fc: true,
        },
        Chart {
            song_id: "KIZUNAResolution.TAG.0",
            title: "KIZUNA Resolution",
            difficulty: "IN",
            constant: 16.4,
            score: 1_000_000,
            acc: 100.0,
            fc: true,
        },
        Chart {
            song_id: "彩.MisoilePunch.0",
            title: "彩",
            difficulty: "IN",
            constant: 16.4,
            score: 1_000_000,
            acc: 100.0,
            fc: true,
        },
        Chart {
            song_id: "祈-我ら神祖と共に歩む者なり-.光吉猛修VS穴山大輔VSKaiVS水野健治VS大国奏音.0",
            title: "祈 -我ら神祖と共に歩む者なり-",
            difficulty: "IN",
            constant: 16.4,
            score: 1_000_000,
            acc: 100.0,
            fc: true,
        },
    ]
}

fn frames() -> Vec<Chart> {
    vec![
        Chart {
            song_id: "DesultorySignals.technoplanet.0",
            title: "Desultory Signals",
            difficulty: "EZ",
            constant: 10.0,
            score: 1_000_000,
            acc: 100.0,
            fc: true,
        },
        Chart {
            song_id: "Archidoxen.Se_IRA.0",
            title: "Archidoxen",
            difficulty: "HD",
            constant: 10.0,
            score: 995_000,
            acc: 99.5,
            fc: true,
        },
        Chart {
            song_id: "GOODTEK.EBIMAYO.0",
            title: "GOODTEK",
            difficulty: "HD",
            constant: 10.0,
            score: 0,
            acc: 0.0,
            fc: false,
        },
        Chart {
            song_id: "雪降り雪が降っている.AiSSw夜輪ft結月ゆかり.0",
            title: "雪降り ~雪が降っている~",
            difficulty: "AT",
            constant: 14.0,
            score: 990_000,
            acc: 99.0,
            fc: false,
        },
        Chart {
            song_id: "KhronostasisKatharsis.Halv.0",
            title: "Khronostasis Katharsis",
            difficulty: "IN",
            constant: 14.0,
            score: 985_000,
            acc: 98.5,
            fc: true,
        },
        Chart {
            song_id: "SpeedUp.DarTokki.0",
            title: "Speed Up!",
            difficulty: "IN",
            constant: 14.0,
            score: 0,
            acc: 0.0,
            fc: false,
        },
    ]
}


fn request(charts: &[Chart], head: &str, matched: usize) -> ahv::Request {
    ahv::Request {
        player: Player {
            name: String::from("Aurorix"),
            rks: 15.4821,
            rank: 19,
            rank_level: 5,
            avatar: String::from("Introduction"),
            has_player: true,
        },
        head: head.to_string(),
        matched,
        backdrop: String::from(charts[0].song_id),
        created_at: CREATED,
        rows: model::arrange(charts.iter().map(entry).collect(), 0),
    }
}

fn context_for(root: &Path) -> Arc<RenderContext> {
    static SHARED: OnceLock<Arc<RenderContext>> = OnceLock::new();
    Arc::clone(SHARED.get_or_init(|| {
        let assets = Arc::new(assets_in(root));
        RenderContext::new(SkiaBackend::handle(), 64, 256 * 1024 * 1024)
            .with_asset_loader(assets.loader())
    }))
}

fn cover_guard() -> MutexGuard<'static, ()> {
    static GUARD: Mutex<()> = Mutex::new(());
    GUARD.lock().unwrap_or_else(|error| error.into_inner())
}

fn encode_with(
    context: &Arc<RenderContext>,
    root: &Path,
    req: &ahv::Request,
    format: RenderFormat,
) -> Vec<u8> {
    let (width, height) = ahv::canvas_size(req);
    context
        .draw(card_request(width, height).with_format(format), |canvas, ctx| {
            let kit = CanvasKit::with_chain(canvas, ctx, sketch::font_chain());
            ahv::draw(&kit, root, req);
        })
        .expect("渲染失败")
        .to_vec()
}

fn paint_only(context: &Arc<RenderContext>, root: &Path, req: &ahv::Request) -> Duration {
    let (width, height) = ahv::canvas_size(req);
    let mut surface = surfaces::raster_n32_premul((width, height)).expect("栅格画布");
    let start = Instant::now();
    let kit = CanvasKit::with_chain(surface.canvas(), context, sketch::font_chain());
    ahv::draw(&kit, root, req);
    start.elapsed()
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

fn count_in(data: &[u8], width: usize, area: Rect, test: impl Fn(u8, u8, u8) -> bool) -> usize {
    let x0 = area.left().max(0.0) as usize;
    let y0 = area.top().max(0.0) as usize;
    let x1 = (area.right().ceil() as usize).min(width);
    let y1 = area.bottom().ceil() as usize;
    let mut count = 0;
    for y in y0..y1 {
        for x in x0..x1 {
            let i = (y * width + x) * 4;
            if test(data[i], data[i + 1], data[i + 2]) {
                count += 1;
            }
        }
    }
    count
}

fn luma_above(data: &[u8], width: usize, area: Rect, threshold: i32) -> usize {
    count_in(data, width, area, |r, g, b| {
        (299 * i32::from(r) + 587 * i32::from(g) + 114 * i32::from(b)) / 1000 > threshold
    })
}

fn mean_luma(data: &[u8], width: usize, area: Rect) -> f64 {
    let x0 = area.left().max(0.0) as usize;
    let y0 = area.top().max(0.0) as usize;
    let x1 = (area.right().ceil() as usize).min(width);
    let y1 = area.bottom().ceil() as usize;
    let mut sum = 0.0_f64;
    let mut count = 0usize;
    for y in y0..y1 {
        for x in x0..x1 {
            let i = (y * width + x) * 4;
            let luma = (299.0 * f64::from(data[i])
                + 587.0 * f64::from(data[i + 1])
                + 114.0 * f64::from(data[i + 2]))
                / 1000.0;
            sum += luma;
            count += 1;
        }
    }
    sum / count.max(1) as f64
}

fn bar_gap(area: Rect) -> Rect {
    let top = (tile::title_base(area) + tile::TITLE_SIZE * layout::DESC).round() + 2.0;
    let bottom = (tile::acc_base(area) - tile::ACC_SIZE * layout::ASC).round() - 1.0;
    Rect::from_ltrb(area.left() + 4.0, top, area.right() - 4.0, bottom)
}

fn ink_box(data: &[u8], width: usize, area: Rect, threshold: i32) -> Option<(f32, f32, f32, f32)> {
    let x0 = area.left().max(0.0) as usize;
    let y0 = area.top().max(0.0) as usize;
    let x1 = (area.right().ceil() as usize).min(width);
    let y1 = area.bottom().ceil() as usize;
    let mut left = f32::MAX;
    let mut top = f32::MAX;
    let mut right = f32::MIN;
    let mut bottom = f32::MIN;
    for y in y0..y1 {
        for x in x0..x1 {
            let i = (y * width + x) * 4;
            let luma = (299 * i32::from(data[i])
                + 587 * i32::from(data[i + 1])
                + 114 * i32::from(data[i + 2]))
                / 1000;
            if luma > threshold {
                left = left.min(x as f32);
                top = top.min(y as f32);
                right = right.max(x as f32 + 1.0);
                bottom = bottom.max(y as f32 + 1.0);
            }
        }
    }
    (right >= left).then_some((left, top, right, bottom))
}

fn check_layout(req: &ahv::Request, page: &layout::Page) {
    assert_eq!(layout::CANVAS_W, 1440.0, "逻辑宽必须 1440");
    assert_eq!(layout::MARGIN, 42.0);
    assert_eq!(layout::CONTENT_RIGHT, 1398.0);
    assert_eq!(layout::COLS, 9, "紧凑网格必须 9 列");
    assert!(
        (layout::TILE_W - 140.0).abs() < 1e-3,
        "单卡宽度必须 140px: {}",
        layout::TILE_W
    );
    assert!(
        (layout::TILE_H - 138.0).abs() < 1e-3,
        "单卡总高必须 138px: {}",
        layout::TILE_H
    );
    assert_eq!(
        9.0 * layout::TILE_W + 8.0 * layout::COL_GAP,
        1356.0,
        "9*140 + 8*12 必须严丝合缝铺满 1356px"
    );
    assert_eq!(
        device_scale(layout::CANVAS_W as i32, page.height as i32),
        1.0,
        "1440 逻辑宽必须保持 device_scale 1.0"
    );
    assert_eq!(page.hud.top(), layout::HUD_VISUAL_TOP);
    assert!(page.hud.top() <= 24.0, "HUD 顶缘不得超过 24px");
    assert!(
        page.hud.height() <= 88.0 && page.hud.height() >= 80.0,
        "HUD 真实可见高必须 80..88px: {}",
        page.hud.height()
    );
    assert!(
        layout::CANVAS_W - page.hud.right() < 24.0,
        "HUD 必须贴死右缘: 右界 {} 对 {}",
        page.hud.right(),
        layout::CANVAS_W
    );
    let centre = (page.title_top + page.sub_bottom) / 2.0;
    assert!(
        (centre - page.hud.center_y()).abs() <= 0.5,
        "标题块必须与 HUD 视觉中心同中线"
    );
    let gap = (page.sub_base - layout::SUB_SIZE * layout::ASC)
        - (page.title_base + layout::TITLE_SIZE * layout::DESC);
    assert!(
        (gap - layout::SUB_GAP).abs() <= 0.5,
        "副标题净距必须 12px: {gap}"
    );
    assert!(
        (page.divider_y - (page.hud.bottom() + layout::DIVIDER_DROP)).abs() <= 0.5,
        "分割线必须等于 HUD 底缘 + 20"
    );
    let label_top = page.label_base - layout::LABEL_SIZE * layout::ASC;
    let above = label_top - page.divider_y;
    let head_ink_top = page.legend_base - layout::SECTION_HEAD_SIZE * layout::ASC;
    let below = head_ink_top - page.stat_value_bottom;
    assert!((above - 26.0).abs() <= 1.0, "摘要上净距必须 26px: {above}");
    assert!(
        (below - 26.0).abs() <= 1.0,
        "摘要下净距必须 26px: {below}"
    );
    assert!(
        (above - below).abs() <= 1.0,
        "摘要带上下净距必须对称: {above} 对 {below}"
    );
    let lead = layout::head_visual_top(page.blocks[0].head) - page.legend_head.bottom();
    assert!(
        (lead - layout::SECTION_BREATH).abs() <= 1.0,
        "定数分布引导头到首组定数必须 26px: {lead}"
    );
    assert_eq!(
        panel::footer_edges(layout::MARGIN, layout::CANVAS_W),
        (42.0, 1398.0),
        "页脚必须贴住 1440 画布左右 42px"
    );
    let sizes = [
        layout::TITLE_SIZE,
        layout::TITLE_EN_SIZE,
        layout::SUB_SIZE,
        layout::LABEL_SIZE,
        layout::VALUE_SIZE,
        layout::SECTION_HEAD_SIZE,
        layout::HEAD_SIZE,
        layout::HEAD_META_SIZE,
        layout::FOOT_SIZE,
        ahv::LEGEND_SIZE,
        tile::TITLE_SIZE,
        tile::ACC_SIZE,
        tile::DIM_SIZE,
    ];
    let min = sizes.iter().copied().fold(f32::MAX, f32::min);
    assert!(min >= 14.0, "最小有效字号必须 >= 14px: {min}");
    for (index, block) in page.blocks.iter().enumerate() {
        assert_eq!(block.cards, req.rows[index].entries.len());
        assert!(block.cards <= layout::COLS * block.rows);
        for k in 0..block.cards {
            let area = layout::tile_rect(page, index, k);
            assert!(area.left() >= layout::MARGIN - 1e-3);
            assert!(area.right() <= layout::CONTENT_RIGHT + 0.5);
            assert!((area.width() - layout::TILE_W).abs() < 1e-3);
            assert!((area.height() - layout::TILE_H).abs() < 1e-3);
            assert_eq!(area.left(), area.left().round(), "卡片左缘必须整数像素");
            assert_eq!(area.top(), area.top().round(), "卡片顶缘必须整数像素");
            let info = tile::info_rect(area);
            assert_eq!(
                info.top(),
                tile::cover_rect(area).bottom(),
                "信息条必须与曲绘上下分离"
            );
            assert_eq!(info.bottom(), area.bottom());
            assert_eq!(info.height(), tile::INFO_H);
            assert_eq!(tile::cover_rect(area).height(), tile::COVER_H);
            let (right, top) = tile::badge_anchor(area);
            assert_eq!(
                (right, top),
                (
                    area.right() - tile::BADGE_INSET,
                    area.top() + tile::BADGE_INSET
                )
            );
        }
    }
    println!(
        "最小字号 {:.1}px / 画布 {:.0}x{:.0} / HUD {:.0}..{:.0} (高 {:.0}) / 卡 {:.1}x{:.0}",
        min,
        layout::CANVAS_W,
        page.height,
        page.hud.top(),
        page.hud.bottom(),
        page.hud.height(),
        layout::TILE_W,
        layout::TILE_H
    );
}

fn check_model(req: &ahv::Request) {
    let summary = req.summary();
    let total: usize = req.rows.iter().map(|row| row.entries.len()).sum();
    assert_eq!(summary.total, total, "摘要总数必须等于渲染谱面数");
    let cleared = req
        .rows
        .iter()
        .flat_map(|row| row.entries.iter())
        .filter(|entry| entry.score >= 700_000)
        .count();
    assert_eq!(summary.cleared, cleared);
    assert!(summary.ap <= summary.fc);
    assert!(summary.fc <= summary.cleared);
    assert!(summary.cleared <= summary.total);
    let badges: Vec<Option<aurorix_phigros_plugin::model::Grade>> =
        req.rows.iter().map(model::Row::badge).collect();
    assert_eq!(
        req.rows
            .iter()
            .map(model::Row::label)
            .collect::<Vec<String>>(),
        vec!["15.9", "16.0", "16.1", "16.2", "16.3", "16.4"],
        "分组必须按 0.1 定数升序"
    );
    assert_eq!(
        badges,
        vec![
            None,
            None,
            None,
            None,
            Some(aurorix_phigros_plugin::model::Grade::Fc),
            Some(aurorix_phigros_plugin::model::Grade::Phi),
        ],
        "行头仅保留高光毕业标：全 AP 挂 φ、全 FC 挂蓝 V，白 V / S / A / B / C 与未通关一律不挂"
    );
    assert_eq!(req.rows[5].meta(), "已通 7/7 · AP 7");
    assert_eq!(req.rows[4].meta(), "已通 9/9 · FC 9");
    assert_eq!(req.rows[1].meta(), "已通 4/7 · AP 1");
    assert_eq!(req.rows[2].meta(), "已通 3/9 · FC 1");
}

fn check_badge_anchors(context: &Arc<RenderContext>, root: &Path) {
    let source = vec![
        Chart {
            song_id: "probe-missing-fc.0",
            title: "FC 探针",
            difficulty: "IN",
            constant: 16.4,
            score: 995_000,
            acc: 99.5,
            fc: true,
        },
        Chart {
            song_id: "probe-missing-phi.0",
            title: "φ 探针",
            difficulty: "AT",
            constant: 16.4,
            score: 1_000_000,
            acc: 100.0,
            fc: true,
        },
    ];
    let req = ahv::Request {
        backdrop: String::new(),
        ..request(&source, "", source.len())
    };
    let png = encode_with(context, root, &req, RenderFormat::Png);
    let (width, height, data) = decode(&png);
    assert_eq!(
        (width as i32, height as i32),
        ahv::canvas_size(&req),
        "探针尺寸必须等于画布尺寸"
    );
    let page = layout::page(&req.rows);
    let w = width as usize;
    for (k, item) in req.rows[0].entries.iter().enumerate() {
        let area = layout::tile_rect(&page, 0, k);
        let cover = tile::cover_rect(area);
        let inner = Rect::from_ltrb(
            cover.left() + 4.0,
            cover.top() + 4.0,
            cover.right() - 4.0,
            cover.bottom() - 4.0,
        );
        let (left, top, right, bottom) =
            ink_box(&data, w, inner, 30).expect("评级墨迹必须落在右上角");
        let (anchor_right, anchor_top) = tile::badge_anchor(area);
        assert!(
            (right - anchor_right).abs() <= 1.5,
            "{} 评级墨迹右缘必须贴住曲绘右上角内缩 6px: {right} 对 {anchor_right}",
            item.title
        );
        assert!(
            (top - anchor_top).abs() <= 1.5,
            "{} 评级墨迹顶缘必须贴住曲绘右上角内缩 6px: {top} 对 {anchor_top}",
            item.title
        );
        assert!(
            (bottom - top - tile::BADGE_H).abs() <= 1.5,
            "{} 评级墨迹可见高必须 32px: {}",
            item.title,
            bottom - top
        );
        println!(
            "探针 {} 墨迹 box = ({:.0}, {:.0}) ~ ({:.0}, {:.0}) 尺寸 {:.0}x{:.0}",
            item.title,
            left,
            top,
            right,
            bottom,
            right - left,
            bottom - top
        );
    }
}

#[test]
fn render_ahv() {
    fs::create_dir_all("/tmp/phigros-verify").expect("建目录");
    let root = assets_root();
    let fonts = register_fonts(&root);
    assert!(
        fonts >= 1 || aurorix_render::has_font_family(sketch::FONT_BODY),
        "assets/font 下必须至少注册上一支字体"
    );
    let source = charts();
    let req = request(&source, "定数 15.9-16.4 · IN/AT", source.len());
    assert_eq!(source.len(), 51, "夹具必须覆盖 15.9-16.4 的全库谱面");
    check_model(&req);
    let page = layout::page(&req.rows);
    check_layout(&req, &page);
    assert_eq!(req.subtitle(), "定数 15.9-16.4 · IN/AT · 共 51 谱");
    let context = context_for(&root);
    check_badge_anchors(&context, &root);
    let _guard = cover_guard();
    let start = Instant::now();
    let png = encode_with(&context, &root, &req, RenderFormat::Png);
    let cold = start.elapsed();
    fs::write(OUT_PNG, &png).expect("写 PNG");
    let (width, height, data) = decode(&png);
    assert_eq!(
        (width as i32, height as i32),
        ahv::canvas_size(&req),
        "PNG 尺寸必须等于画布尺寸"
    );
    let w = width as usize;
    let mut worst_bar = 0.0_f64;
    for (index, row) in req.rows.iter().enumerate() {
        for (k, item) in row.entries.iter().enumerate() {
            let area = layout::tile_rect(&page, index, k);
            let luma = mean_luma(&data, w, bar_gap(area));
            worst_bar = worst_bar.max(luma);
            assert!(
                luma < 40.0,
                "{} 信息条必须是不受曲绘干扰的独立深色底 (亮度 < 40): {luma:.1}",
                item.title
            );
        }
    }
    let cover_patch = |area: Rect| {
        let cover = tile::cover_rect(area);
        Rect::from_ltrb(
            cover.left() + 10.0,
            cover.top() + 16.0,
            cover.right() - 46.0,
            cover.bottom() - 6.0,
        )
    };
    let bright = layout::tile_rect(&page, 5, 0);
    let dark = layout::tile_rect(&page, 1, 4);
    let bright_luma = mean_luma(&data, w, cover_patch(bright));
    let dark_luma = mean_luma(&data, w, cover_patch(dark));
    assert!(
        bright_luma > dark_luma + 20.0,
        "已完成卡与未完成卡必须存在显著亮度差: {bright_luma:.1} 对 {dark_luma:.1}"
    );
    let legend = page.legend_head;
    let legend_band = Rect::from_ltrb(
        legend.left(),
        legend.top() - 4.0,
        legend.right(),
        legend.bottom() + 4.0,
    );
    let legend_ez = count_in(&data, w, legend_band, |r, g, b| {
        i16::from(g) > 180 && i16::from(r) > 120 && i16::from(b) < 130
    });
    let legend_hd = count_in(&data, w, legend_band, |r, g, b| {
        i16::from(g) > 180 && i16::from(b) > 120 && i16::from(r) < 120
    });
    let legend_in = count_in(&data, w, legend_band, |r, g, b| {
        i16::from(b) > 170 && i16::from(b) > i16::from(r) + 40 && i16::from(g) > i16::from(r) + 20
    });
    let legend_at = count_in(&data, w, legend_band, |r, g, b| {
        i16::from(r) > 190
            && i16::from(g) > 185
            && i16::from(b) > 230
            && i16::from(b) > i16::from(r) + 10
    });
    assert!(
        legend_ez > 45 && legend_hd > 45 && legend_in > 45 && legend_at > 45,
        "定数分布引导头右侧必须完整挂住四色图例: {legend_ez}/{legend_hd}/{legend_in}/{legend_at}"
    );
    let page_area = Rect::from_xywh(0.0, 0.0, layout::CANVAS_W, page.height);
    let gold = count_in(&data, w, page_area, |r, g, b| {
        i16::from(r) > 200 && i16::from(g) > 170 && i16::from(b) < 140
    });
    assert!(gold > 600, "辉金 AP 准确率 / φ 精灵不见了: {gold}");
    let ice = count_in(&data, w, page_area, |r, g, b| {
        i16::from(b) > 200 && i16::from(g) > 200 && i16::from(r) < 190
    });
    assert!(ice > 400, "冰青 FC 准确率不见了: {ice}");
    let lavender = count_in(&data, w, page_area, |r, g, b| {
        i16::from(r) > 190
            && i16::from(g) > 185
            && i16::from(b) > 230
            && i16::from(b) > i16::from(r) + 10
    });
    assert!(lavender > 800, "AT 高对比边框不见了: {lavender}");
    let in_blue = count_in(&data, w, page_area, |r, g, b| {
        i16::from(b) > 170 && i16::from(b) > i16::from(r) + 40 && i16::from(g) > i16::from(r) + 20
    });
    assert!(in_blue > 800, "IN 难度蓝框不见了: {in_blue}");
    let band = Rect::from_ltrb(
        layout::MARGIN,
        page.stat_label_top,
        layout::CONTENT_RIGHT,
        page.stat_value_bottom,
    );
    let values = luma_above(&data, w, band, 200);
    assert!(values > 1_200, "开放摘要带主值必须清晰可见: {values}");
    println!(
        "ahv 51 谱 {}x{} = {:.2} MP / 信息条最差亮度 {:.1} / 亮度 {:.1} 对 {:.1} / 图例 {}/{}/{}/{}\n",
        width,
        height,
        f64::from(width) * f64::from(height) / 1_000_000.0,
        worst_bar,
        bright_luma,
        dark_luma,
        legend_ez,
        legend_hd,
        legend_in,
        legend_at
    );
    let start = Instant::now();
    let jpg = encode_with(&context, &root, &req, RenderFormat::Jpeg);
    let hot = start.elapsed();
    assert!(jpg.starts_with(&[0xFF, 0xD8]));
    fs::write(OUT_JPG, &jpg).expect("写 JPG");
    let paint = paint_only(&context, &root, &req);
    let encode_ms = hot.saturating_sub(paint);
    println!(
        "ahv 51 谱 冷 {} ms / 热 {} ms (paint {} ms + encode {} ms) / JPG {} 字节 / PNG {} 字节 / 共享切片预算 {}",
        cold.as_millis(),
        hot.as_millis(),
        paint.as_millis(),
        encode_ms.as_millis(),
        jpg.len(),
        png.len(),
        baked::baked_budget()
    );
    assert!(
        cold.as_millis() < 15_000,
        "冷态渲染不得退化: {} ms",
        cold.as_millis()
    );
    assert!(
        hot.as_millis() < 1_200,
        "热态渲染不得退化: {} ms",
        hot.as_millis()
    );
    let frames_source = frames();
    let frames_req = request(&frames_source, "定数 10.0 / 14.0 · 全难度", frames_source.len());
    let frames_jpg = encode_with(&context, &root, &frames_req, RenderFormat::Jpeg);
    fs::write(OUT_FRAMES, &frames_jpg).expect("写边框对照图");
    let (fw, fh, fdata) = decode(&frames_jpg);
    let frames_page = layout::page(&frames_req.rows);
    assert_eq!(
        device_scale(layout::CANVAS_W as i32, frames_page.height as i32),
        1.0
    );
    let frame_area = Rect::from_xywh(0.0, 0.0, layout::CANVAS_W, frames_page.height);
    let fw = fw as usize;
    assert_eq!(fw, 1440, "画布宽必须 1440");
    assert!(fh > 300);
    let ez = count_in(&fdata, fw, frame_area, |r, g, b| {
        i16::from(g) > 180 && i16::from(r) > 120 && i16::from(b) < 130
    });
    let hd = count_in(&fdata, fw, frame_area, |r, g, b| {
        i16::from(g) > 180 && i16::from(b) > 120 && i16::from(r) < 120
    });
    let frame_in = count_in(&fdata, fw, frame_area, |r, g, b| {
        i16::from(b) > 170 && i16::from(b) > i16::from(r) + 40 && i16::from(g) > i16::from(r) + 20
    });
    let frame_at = count_in(&fdata, fw, frame_area, |r, g, b| {
        i16::from(r) > 190
            && i16::from(g) > 185
            && i16::from(b) > 230
            && i16::from(b) > i16::from(r) + 10
    });
    assert!(ez > 200, "EZ 难度绿框不见了: {ez}");
    assert!(hd > 200, "HD 难度青绿框不见了: {hd}");
    assert!(frame_in > 200, "IN 难度蓝框不见了: {frame_in}");
    assert!(frame_at > 200, "AT 难度高亮框不见了: {frame_at}");
    println!(
        "ahv 难度框 EZ {ez} px / HD {hd} px / IN {frame_in} px / AT {frame_at} px -> {OUT_FRAMES}"
    );
}

const OUT_350: &str = "/tmp/phigros-verify/ahv-350.jpg";

#[test]
fn bench_ahv_350_charts() {
    fs::create_dir_all("/tmp/phigros-verify").expect("建目录");
    let _guard = cover_guard();
    let root = assets_root();
    register_fonts(&root);
    let source = charts();
    let mut wide: Vec<Chart> = Vec::with_capacity(350);
    for index in 0..350usize {
        let base = &source[index % source.len()];
        wide.push(Chart {
            song_id: base.song_id,
            title: base.title,
            difficulty: base.difficulty,
            constant: 15.9 + (index / source.len()) as f64 * 0.1,
            score: base.score,
            acc: base.acc,
            fc: base.fc,
        });
    }
    let req = request(&wide, "定数 15.9-16.5 · 全难度", wide.len());
    assert_eq!(req.shown(), 350, "满载必须 350 谱");
    let page = layout::page(&req.rows);
    let (width, height) = ahv::canvas_size(&req);
    assert_eq!(
        device_scale(width, height),
        1.0,
        "350 谱满载必须保持 device_scale 1.0"
    );
    assert!(page.blocks.len() >= 6, "350 谱必须铺出多组定数");
    let context = context_for(&root);
    let warm = {
        let start = Instant::now();
        let ids: Vec<String> = wide.iter().map(|chart| chart.song_id.to_string()).collect();
        warm_stamps(&context, &root, &ids);
        start.elapsed()
    };
    let mut surface = surfaces::raster_n32_premul((width, height)).expect("栅格画布");
    let paint = {
        let start = Instant::now();
        let kit = CanvasKit::with_chain(surface.canvas(), context.as_ref(), sketch::font_chain());
        ahv::draw(&kit, &root, &req);
        start.elapsed()
    };
    let start = Instant::now();
    let jpg = encode_surface(
        &mut surface,
        RenderFormat::Jpeg,
        &EncodeOptions::new(90).with_chroma444(true),
    )
    .expect("350 谱 JPEG 编码失败")
    .to_vec();
    let encode = start.elapsed();
    assert!(jpg.starts_with(&[0xFF, 0xD8]));
    fs::write(OUT_350, &jpg).expect("写 350 谱 JPG");
    let total = paint + encode;
    println!(
        "ahv 350 谱 {}x{} = {:.2} MP / 预热 {} ms / 热 paint {} ms + encode {} ms = {} ms / JPG {} 字节 / 共享切片预算 {} -> {OUT_350}",
        width,
        height,
        f64::from(width) * f64::from(height) / 1_000_000.0,
        warm.as_millis(),
        paint.as_millis(),
        encode.as_millis(),
        total.as_millis(),
        jpg.len(),
        baked::baked_budget()
    );
    assert!(
        warm.as_millis() < 30_000,
        "350 谱预热不得退化: {} ms",
        warm.as_millis()
    );
    assert!(
        total.as_millis() < 10_000,
        "350 谱热态不得退化: {} ms",
        total.as_millis()
    );
}

fn warm_stamps(context: &Arc<RenderContext>, root: &Path, ids: &[String]) {
    let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
    let jobs: Vec<baked::Job> = ids
        .iter()
        .filter_map(|id| baked::Job::song(id, 140, 90, baked::Fit::Cover))
        .collect();
    runtime.block_on(baked::warm(
        Arc::clone(context),
        root.to_path_buf(),
        jobs,
    ));
}
