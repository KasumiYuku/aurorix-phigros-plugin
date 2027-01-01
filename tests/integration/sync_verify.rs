use aurorix_phigros_plugin::cards::{panel, player::Player, sync};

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

fn build_item(bench: &Bench) -> sync::SyncItem {
    let delta = bench.new_score - bench.old_score;
    sync::SyncItem {
        song_id: String::from(bench.song_id),
        title: String::from(bench.title),
        difficulty: String::from(bench.diff),
        constant: bench.constant,
        known: true,
        old_score: bench.old_score,
        new_score: bench.new_score,
        old_acc: bench.old_acc,
        new_acc: bench.new_acc,
        delta,
        rks: bench.rks,
        grade: String::from(bench.grade),
        in_best: bench.in_best,
        rks_delta: bench.rks_delta,
    }
}

fn card(bench: &Bench, badge: sync::CardBadge) -> sync::Card {
    sync::Card {
        item: build_item(bench),
        badge,
    }
}

fn build_request() -> sync::SyncRequest {
    let changed: Vec<sync::Card> = (0..6)
        .map(|_| card(&BENCH[0], sync::CardBadge::New))
        .collect();
    let day: Vec<sync::Card> = BENCH[6..]
        .iter()
        .enumerate()
        .map(|(index, bench)| card(bench, sync::CardBadge::Rank((index + 1) as u8)))
        .collect();
    let scene = sync::SyncScene::Update(sync::UpdateView {
        changed: Some(sync::Section::new(
            sync::SectionKind::Delta,
            Some(timestamp("2026-01-03T21:04:00Z")),
            changed,
            14,
        )),
        days: vec![sync::Section::new(
            sync::SectionKind::History,
            Some(timestamp("2026-01-01T09:12:00Z")),
            day,
            9,
        )],
    });
    let mut summary = sync::summarize(&scene, &[]);
    summary.total = 349;
    sync::SyncRequest {
        player: player(),
        backdrop: String::from(BENCH[0].song_id),
        at: Some(timestamp("2026-01-04T12:30:00Z")),
        save_modified: Some(timestamp("2026-01-03T21:04:00Z")),
        scene,
        summary,
    }
}

fn shape(changed: usize, day: usize) -> sync::SyncRequest {
    let mut request = build_request();
    let changed_cards: Vec<sync::Card> = (0..changed)
        .map(|_| card(&BENCH[0], sync::CardBadge::New))
        .collect();
    let day_cards: Vec<sync::Card> = (0..day)
        .map(|index| card(&BENCH[1], sync::CardBadge::Rank((index + 1) as u8)))
        .collect();
    request.scene = sync::SyncScene::Update(sync::UpdateView {
        changed: Some(sync::Section::new(
            sync::SectionKind::Delta,
            None,
            changed_cards,
            changed as i32,
        )),
        days: vec![sync::Section::new(
            sync::SectionKind::History,
            None,
            day_cards,
            day as i32,
        )],
    });
    request
}

#[test]
fn canvas_size_follows_the_section_plan() {
    let floor = panel::min_height_4_3(1680.0) as i32;
    for request in [
        shape(2, 2),
        shape(10, 10),
        shape(24, 10),
        sync::SyncRequest::default(),
        build_request(),
    ] {
        let (width, height) = sync::canvas_size(&request);
        assert_eq!(
            (width, height),
            (1680, floor),
            "同步画布必须铺满宽度并收口到 4:3 下限"
        );
    }
}
