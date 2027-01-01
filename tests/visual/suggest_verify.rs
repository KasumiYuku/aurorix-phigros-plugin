use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use aurorix_phigros_plugin::cards::suggest::{self, layout, model, tile};
use aurorix_phigros_plugin::domain::rks::single_rks;
use aurorix_phigros_plugin::model::{Difficulty, PlayRecord, Scored};
use aurorix_phigros_plugin::rank::peer_index::{PeerRow, PeerSnapshot};
use aurorix_phigros_plugin::rank::push;
use aurorix_phigros_plugin::cards::{device_scale, panel, player::Player, register_fonts, sketch};
use aurorix_phigros_plugin::{assets_in, assets_root};
use aurorix_render::skia_safe::image::CachingHint;
use aurorix_render::skia_safe::{AlphaType, ColorType, Data, Image, ImageInfo, Rect};
use aurorix_render::{CanvasKit, RenderContext, RenderFormat, RenderRequest, SkiaBackend};

const OUT_PNG: &str = "/tmp/phigros-verify/13-suggest.png";

const OUT_JPG: &str = "/tmp/phigros-verify/13-suggest.jpg";

const CUTOFF: f64 = 15.1042;

const FLOOR: f64 = 15.9;

const CREATED: i64 = 1_760_486_400;

fn card(
    song_id: &str,
    title: &str,
    diff: &str,
    constant: f64,
    gain: f64,
    kind: model::SuggestKind,
) -> model::Card {
    model::Card {
        song_id: song_id.to_string(),
        title: title.to_string(),
        diff: diff.to_string(),
        constant,
        gain,
        kind,
    }
}

fn phi(
    song_id: &str,
    title: &str,
    diff: &str,
    constant: f64,
    gain: f64,
    acc: f64,
) -> model::Card {
    let kind = model::SuggestKind::phi_push(acc, constant > FLOOR).expect("打满牌必须有合法现状");
    card(song_id, title, diff, constant, gain, kind)
}

fn push(
    song_id: &str,
    title: &str,
    diff: &str,
    constant: f64,
    gain: f64,
    acc: f64,
    target: f64,
) -> model::Card {
    let kind = model::SuggestKind::acc_push(acc, target).expect("提准牌必须目标高于现状");
    card(song_id, title, diff, constant, gain, kind)
}

fn entry(
    song_id: &str,
    title: &str,
    diff: &str,
    constant: f64,
    gain: f64,
    required: f64,
    via_phi: bool,
    peer: Option<f64>,
) -> model::Card {
    let kind = model::SuggestKind::entry(required, via_phi, peer).expect("进榜牌必须合法");
    card(song_id, title, diff, constant, gain, kind)
}

fn request() -> suggest::Request {
    let cards = vec![
        phi(
            "狂喜蘭舞.LeaF.0",
            "狂喜蘭舞",
            "AT",
            16.4,
            0.0212,
            99.12,
        ),
        phi(
            "零號車輛.seatrus.0",
            "零號車輛",
            "AT",
            16.2,
            0.0176,
            99.41,
        ),
        phi(
            "聖夜讃歌.A39沙包P.0",
            "聖夜讃歌",
            "IN",
            15.9,
            0.0151,
            98.87,
        ),
        phi(
            "明鏡烈火.MUEvsRekuMochizuki.0",
            "明鏡烈火",
            "IN",
            15.8,
            0.0134,
            99.53,
        ),
        push(
            "千紫万紅.r0yvsWABI.0",
            "千紫万紅",
            "IN",
            15.7,
            0.0119,
            98.12,
            98.30,
        ),
        push(
            "祈-我ら神祖と共に歩む者なり-.光吉猛修VS穴山大輔VSKaiVS水野健治VS大国奏音.0",
            "祈 -我ら神祖と共に歩む者なり-",
            "IN",
            15.6,
            0.0108,
            97.94,
            98.09,
        ),
        push(
            "青丘.BLACK0.0",
            "青丘",
            "IN",
            15.5,
            0.0097,
            98.42,
            98.55,
        ),
        push(
            "神話.PicaM2U.0",
            "神話",
            "IN",
            15.5,
            0.0086,
            98.63,
            98.70,
        ),
        push(
            "盏茗.茶鸣拾贰律.0",
            "盏茗",
            "IN",
            15.6,
            0.0103,
            97.21,
            97.61,
        ),
        push(
            "青芽.茶鸣拾贰律.0",
            "青芽",
            "IN",
            15.4,
            0.0089,
            96.88,
            97.25,
        ),
        push(
            "瓷岁.茶鸣拾贰律.0",
            "瓷岁",
            "IN",
            15.4,
            0.0081,
            97.02,
            97.36,
        ),
        push(
            "萤火虫の怨.闫东炜.0",
            "萤火虫の怨",
            "IN",
            15.4,
            0.0074,
            97.55,
            97.80,
        ),
        push(
            "云女孩.符白牙SiYFics.0",
            "云女孩",
            "IN",
            15.6,
            0.0092,
            96.42,
            97.30,
        ),
        push(
            "心之所向.姜米條.0",
            "心之所向",
            "IN",
            15.5,
            0.0082,
            96.75,
            97.55,
        ),
        push(
            "華灯爱.闫东炜.0",
            "華灯爱",
            "IN",
            15.4,
            0.0071,
            96.09,
            97.00,
        ),
        entry(
            "AbsoluTedisoRdeR.AcuteDisarray.0",
            "AbsoluTe disoRdeR",
            "IN",
            16.0,
            0.0131,
            98.62,
            false,
            Some(99.10),
        ),
        entry("Aleph0.LeaF.0", "Aleph-0", "IN", 15.9, 0.0124, 98.44, false, Some(98.82)),
        entry("ATHAZA.LeaF.0", "ATHAZA", "IN", 15.8, 0.0117, 99.22, false, Some(99.50)),
        entry(
            "Bitterblossom.imvi.0",
            "Bitterblossom",
            "IN",
            15.7,
            0.0109,
            98.20,
            false,
            None,
        ),
        entry(
            "Antithese.Blacklolita.0",
            "Antithese",
            "IN",
            15.6,
            0.0098,
            97.96,
            false,
            Some(98.61),
        ),
        entry(
            "AfterDawn.S9ryne.0",
            "After Dawn",
            "IN",
            15.4,
            0.0088,
            97.71,
            false,
            Some(98.40),
        ),
    ];
    suggest::Request {
        player: Player {
            name: String::from("Aurorix"),
            rks: 15.4821,
            rank: 19,
            rank_level: 5,
            avatar: String::from("Introduction"),
            has_player: true,
        },
        backdrop: cards[0].song_id.clone(),
        filter: String::from("定数 15.4–16.4"),
        cards,
        cutoff: CUTOFF,
        phi_floor: FLOOR,
        note: String::from("已略过 36 首低于进榜线谱面（含 7 首可 AP 冲 P3）"),
        created_at: CREATED,
    }
}

fn render(root: &Path, req: &suggest::Request, format: RenderFormat) -> Vec<u8> {
    let assets = Arc::new(assets_in(root));
    let context = RenderContext::new(SkiaBackend::handle(), 64, 256 * 1024 * 1024)
        .with_asset_loader(assets.loader());
    let (width, height) = suggest::canvas_size(req);
    context
        .draw(
            RenderRequest::new(width, height)
                .with_format(format)
                .with_quality(92)
                .with_chroma444(true),
            |canvas, ctx| {
                let kit = CanvasKit::with_chain(canvas, ctx, sketch::font_chain());
                suggest::draw(&kit, root, req);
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

fn check_model(req: &suggest::Request) -> Vec<model::Group> {
    let summary = req.summary();
    let best = req
        .cards
        .iter()
        .map(|card| card.gain)
        .fold(f64::MIN, f64::max);
    assert_eq!(
        summary.max_gain, best,
        "顶栏单曲最高收益必须等于全图最高卡片收益"
    );
    assert_eq!(summary.candidates, req.cards.len() as i32);
    for card in &req.cards {
        assert!(
            summary.max_gain >= card.gain,
            "顶栏不得低于任何一张卡: {} 对 {}",
            summary.max_gain,
            card.gain
        );
        match card.kind {
            model::SuggestKind::PhiPush {
                current_acc, gap, boosts_p3,
            } => {
                assert!(
                    (gap - (model::PHI_ACC - current_acc)).abs() < 1e-9,
                    "打满缺口必须等于 100 - 现状"
                );
                assert_eq!(
                    boosts_p3,
                    card.constant > req.phi_floor,
                    "顶 P3 标记必须与 P3 底线一致: {} 对 {}",
                    card.constant,
                    req.phi_floor
                );
            }
            model::SuggestKind::AccPush {
                current_acc,
                target_acc,
                gap,
            } => {
                assert!(target_acc > current_acc, "目标必须高于现状");
                assert!((gap - (target_acc - current_acc)).abs() < 1e-9);
                let tier = card.tier().expect("提准卡片必须有档位");
                let limit =
                    aurorix_phigros_plugin::rank::push::tier_gap_limit(tier).expect("档位必须有上限");
                assert!(gap <= limit + 1e-9, "档 {tier} 上限 {limit}，实际 {gap}");
                if tier > 0 {
                    let lower =
                        aurorix_phigros_plugin::rank::push::tier_gap_limit(tier - 1).expect("上档上限");
                    assert!(gap > lower, "缺口必须落在本档区间");
                }
            }
            model::SuggestKind::UnplayedEntry {
                required_acc,
                via_phi,
                peer_acc,
            } => {
                assert!(required_acc > 0.0 && required_acc <= model::PHI_ACC);
                assert_eq!(via_phi, required_acc >= model::PHI_ACC, "打满进榜必须要求满分");
                if let Some(peer) = peer_acc {
                    assert!(peer > 0.0 && peer <= model::PHI_ACC);
                }
            }
        }
    }
    req.groups()
}

fn check_layout(groups: &[model::Group], page: &layout::Page) {
    assert_eq!(groups.len(), 5, "五个分组必须全部非空: {groups:?}");
    assert_eq!(
        groups
            .iter()
            .map(|group| group.label.as_str())
            .collect::<Vec<&str>>(),
        vec![
            model::GROUP_PHI,
            "ACC 差 ≤ 0.20%",
            "ACC 差 ≤ 0.50%",
            "ACC 差 ≤ 1.00%",
            model::GROUP_ENTRY
        ]
    );
    assert_eq!(layout::CANVAS_W, 1680.0, "逻辑宽必须 1680");
    assert_eq!(
        device_scale(layout::CANVAS_W as i32, page.height as i32),
        1.0,
        "1680 逻辑宽必须保持 device_scale 1.0"
    );
    assert_eq!(page.hud.top(), layout::HUD_VISUAL_TOP);
    assert!(
        page.hud.top() <= 24.0,
        "HUD 可见顶缘不得超过 24px: {}",
        page.hud.top()
    );
    assert!(
        page.hud.height() <= 90.0 && page.hud.height() >= 84.0,
        "HUD 可见高必须收敛到 84..90px: {}",
        page.hud.height()
    );
    let centre = (page.title_top + page.sub_bottom) / 2.0;
    assert!(
        (centre - page.hud.center_y()).abs() <= 0.5,
        "标题块必须与 HUD 居中: {centre} 对 {}",
        page.hud.center_y()
    );
    let label_top = page.label_base - layout::LABEL_SIZE * layout::ASC;
    let above = label_top - page.divider_y;
    let below = layout::head_visual_top(page.blocks[0].head) - page.value_base;
    assert!(above >= 25.0, "统计上净距必须 26px: {above}");
    assert!(below >= 25.0, "统计下净距必须 26px: {below}");
    assert!(
        (above - below).abs() <= 1.0,
        "摘要带上下净距必须对称: {above} 对 {below}"
    );
    assert!(
        tile::TITLE_SAFE >= 12.0,
        "超长曲名与 DIFF CONST 净距不得小于 12px: {}",
        tile::TITLE_SAFE
    );
    assert_eq!(panel::footer_edges(layout::MARGIN, layout::CANVAS_W), (42.0, 1638.0));
    for (index, block) in page.blocks.iter().enumerate() {
        assert_eq!(block.cards, groups[index].cards.len());
        for k in 0..block.cards {
            let area = layout::tile_rect(page, index, k);
            assert!(area.left() >= layout::MARGIN);
            assert!(area.right() <= layout::CONTENT_RIGHT + 0.5);
            assert!((area.width() - layout::TILE_W).abs() < 1e-3);
            assert!((area.height() - layout::TILE_H).abs() < 1e-3);
            let thumb = tile::thumb_rect(area);
            assert_eq!(thumb.width(), thumb.height());
            assert!(thumb.left() >= area.left() + tile::ACCENT_W);
            assert!(thumb.top() >= area.top() && thumb.bottom() <= area.bottom());
            assert!(tile::text_left(area) >= thumb.right() + tile::TEXT_GAP - 0.5);
        }
    }
}

#[test]
fn render_suggest() {
    fs::create_dir_all("/tmp/phigros-verify").expect("建目录");
    let root = assets_root();
    let fonts = register_fonts(&root);
    assert!(
        fonts >= 1 || aurorix_render::has_font_family(sketch::FONT_BODY),
        "assets/font 下必须至少注册上一支字体"
    );
    let req = request();
    let groups = check_model(&req);
    let page = layout::page(&groups);
    check_layout(&groups, &page);
    assert_eq!(req.cards.len(), 21, "夹具总卡数");
    let start = Instant::now();
    let png = render(&root, &req, RenderFormat::Png);
    let cold = start.elapsed();
    fs::write(OUT_PNG, &png).expect("写 PNG");
    let (width, height, data) = decode(&png);
    assert_eq!(
        (width as i32, height as i32),
        suggest::canvas_size(&req),
        "PNG 尺寸必须等于画布尺寸"
    );
    assert!(height > 600 && height < 1400, "画布高度必须贴合内容: {height}");
    let w = width as usize;
    for (index, group) in groups.iter().enumerate() {
        for (k, card) in group.cards.iter().enumerate() {
            let area = layout::tile_rect(&page, index, k);
            let ink = luma_above(&data, w, area, 150);
            assert!(
                ink > 200,
                "{} 卡片文字必须是亮墨: {ink}",
                card.title
            );
            let thumb = tile::thumb_rect(area);
            let lit = luma_above(&data, w, thumb, 42);
            assert!(
                lit > 1_200,
                "{} 的曲绘必须是真实图片而不是黑块: {lit}",
                card.title
            );
        }
    }
    let page_area = Rect::from_xywh(0.0, 0.0, layout::CANVAS_W, page.height);
    let gold = count_in(&data, w, page_area, |r, g, b| {
        i16::from(r) > 200 && i16::from(g) > 170 && i16::from(b) < 140
    });
    assert!(gold > 800, "辉金打满/顶 P3 墨迹不见了: {gold}");
    let ice = count_in(&data, w, page_area, |r, g, b| {
        i16::from(b) > 200 && i16::from(g) > 200 && i16::from(r) < 190
    });
    assert!(ice > 800, "冰青提准墨迹不见了: {ice}");
    let at_red = count_in(&data, w, page_area, |r, g, b| {
        i16::from(r) > 220 && i16::from(g) < 130 && i16::from(b) < 140
    });
    assert!(at_red > 100, "AT 难度色锚条不见了: {at_red}");
    let in_blue = count_in(&data, w, page_area, |r, g, b| {
        i16::from(b) > 190 && i16::from(b) > i16::from(r) + 40 && i16::from(g) > i16::from(r) + 20
    });
    assert!(in_blue > 100, "IN 难度色锚条不见了: {in_blue}");
    let band = Rect::from_ltrb(
        layout::MARGIN,
        page.stat_label_top,
        layout::CONTENT_RIGHT,
        page.stat_value_bottom,
    );
    let values = luma_above(&data, w, band, 200);
    assert!(values > 1_500, "开放摘要带主值必须清晰可见: {values}");
    println!(
        "suggest {}x{} 冷 {} ms {} 字节",
        width,
        height,
        cold.as_millis(),
        png.len()
    );
    println!(
        "布局 HUD {:.0}..{:.0} (高 {:.0}) / 分割线 {:.0} / 标签顶 {:.0} / 数字底 {:.0} / 引导头顶 {:.0} / 卡宽 {:.1} / 行高 {:.0}",
        page.hud.top(),
        page.hud.bottom(),
        page.hud.height(),
        page.divider_y,
        page.stat_label_top,
        page.stat_value_bottom,
        page.first_head_top,
        layout::TILE_W,
        layout::TILE_H
    );
    println!(
        "分组 {} 组 / 卡片 {} 张 / 单曲最高 +{:.3} / 辉金 {gold} px / 冰青 {ice} px",
        groups.len(),
        req.cards.len(),
        req.summary().max_gain
    );
    let start = Instant::now();
    let jpg = render(&root, &req, RenderFormat::Jpeg);
    let hot = start.elapsed();
    assert!(jpg.starts_with(&[0xFF, 0xD8]));
    fs::write(OUT_JPG, &jpg).expect("写 JPG");
    println!("suggest 热 {} ms {} 字节", hot.as_millis(), jpg.len());
    assert!(
        cold.as_millis() < 2_500,
        "冷态渲染必须保持秒级: {} ms",
        cold.as_millis()
    );
    assert!(
        hot.as_millis() < 400,
        "热态渲染必须保持毫秒级: {} ms",
        hot.as_millis()
    );
    for (path, bytes) in [(OUT_PNG, png.len()), (OUT_JPG, jpg.len())] {
        assert_eq!(
            fs::metadata(path).map(|meta| meta.len() as usize).unwrap_or(0),
            bytes,
            "{path} 落盘体积不一致"
        );
    }
    let records: Vec<Scored> = (0..300)
        .map(|index| {
            let constant = 15.6 - (index % 40) as f64 * 0.05;
            let acc = 97.0 + (index % 17) as f64 * 0.05;
            Scored {
                record: PlayRecord {
                    song_id: format!("bench{index}"),
                    difficulty: Difficulty::In,
                    score: 980_000,
                    acc,
                    fc: false,
                },
                title: format!("Bench {index}"),
                constant,
                known: true,
                rks: single_rks(acc, constant),
                ..Scored::default()
            }
        })
        .collect();
    let snapshot = PeerSnapshot::from_rows([PeerRow {
        bucket: 61,
        song_id: String::from("bench0"),
        difficulty: Difficulty::In.index(),
        bin: 24,
        count: 40,
    }]);
    let peers = snapshot.at(15.4);
    let start = Instant::now();
    let mut found = 0usize;
    for _ in 0..20 {
        found += push::push(&records, 0, &peers).candidates.len();
    }
    let each = start.elapsed() / 20;
    println!(
        "推荐管线 300 谱 / {} 候选 / 单次 {} µs / 快照条目 {} 字节",
        found / 20,
        each.as_micros(),
        snapshot.entries()
    );
    assert!(
        each.as_millis() < 200,
        "推荐计算必须保持毫秒级: {} ms",
        each.as_millis()
    );
}
