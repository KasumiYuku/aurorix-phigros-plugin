use std::path::PathBuf;

use aurorix_phigros_plugin::cards::{self, player::Player, song};
use aurorix_phigros_plugin::domain::catalog::Catalog;
use aurorix_phigros_plugin::model::{Difficulty, Song};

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

fn ranking_of(song: &Song, player: &Player) -> song::SongRanking {
    let mut rows: Vec<song::SongRankRow> = Vec::new();
    let mut total = 0;
    for difficulty in song.all_difficulties() {
        let chart = &song.charts[difficulty.index()];
        if !chart.known() {
            continue;
        }
        for place in 0..3_i32 {
            let rank = place + 1;
            let score = 999_000 - place * 713 - difficulty.index() as i32 * 101;
            let acc = 99.9 - f64::from(place) * 0.11 - difficulty.index() as f64 * 0.01;
            total += 1;
            let self_row = place == 2 && difficulty == Difficulty::Hd;
            rows.push(song::SongRankRow {
                diff: difficulty.name().to_string(),
                rank,
                name: if self_row {
                    player.name.clone()
                } else {
                    format!("Player{}{}", diff_seed(difficulty), rank)
                },
                avatar: String::from("Introduction"),
                score,
                acc,
                dan_level: place % 6,
                dan_progress: 10 + place,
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
    let picked = pick_song(catalog);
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

#[test]
fn layout_matches_the_archive_page() {
    assert_eq!(song::CANVAS_W, 1400.0);
    assert_eq!(song::MARGIN_X, 44.0);
    assert_eq!(song::CONTENT_RIGHT, 1356.0);
    assert_eq!(song::CONTENT_W, 1312.0);
    assert_eq!(song::score_text(998798), "0998798", "分数必须七位补零无单引号");

    let fonts = cards::register_fonts(&assets_root());
    assert!(fonts >= 1, "assets/font 下必须至少注册上一支字体");
    let catalog = Catalog::open(catalog_path()).expect("打开曲库");
    let req = build_request(&catalog);
    assert!(
        req.levels.len() >= 3,
        "真实曲目至少要有三档谱面, 实际 {} 档",
        req.levels.len()
    );
    assert!(!req.aliases.is_empty(), "选中的曲目必须有别名");
    assert!(!req.history.is_empty(), "选中的曲目必须有定数变迁");
    let lines = song::alias_lines(&req);
    assert!(!lines.is_empty());
    assert!(!song::history_tag(&req.history[0]).is_empty());

    let plan = song::layout(&req);
    assert_eq!(plan.head.height(), 44.0, "顶栏必须正好 44px");
    assert_eq!(plan.head.top(), 24.0);
    let cover = plan.cover;
    assert_eq!(cover.left(), song::MARGIN_X);
    assert_eq!(cover.width(), 520.0);
    assert_eq!(cover.height(), 275.0);
    assert!(
        (cover.width() / cover.height() - 1.891).abs() < 0.02,
        "Hero 曲绘必须贴合原生比例"
    );
    let info = plan.info.rect;
    assert_eq!(info.left(), cover.right() + 28.0);
    assert_eq!(info.right(), song::CONTENT_RIGHT);
    assert_eq!(info.height(), cover.height());
    assert_eq!(plan.charts.rows.len(), req.levels.len());
    assert_eq!(plan.info.hist_strip.is_some(), !req.history.is_empty());
    assert!(!lines.is_empty() && plan.alias.is_some(), "有别名时必须有别名带");
    let rank = plan.rank.as_ref().expect("有排行时必须有排行块");
    assert_eq!(rank.cards.len(), 4, "四个难度必须各占一张子卡");
    assert!(rank.cards.iter().all(|card| card.rows.len() <= 4));
    for (index, row) in plan.charts.rows.iter().enumerate() {
        if index > 0 {
            assert_eq!(row.top(), plan.charts.rows[index - 1].bottom());
        }
        assert_eq!(row.height(), 58.0);
    }
    let (width, height) = song::canvas_size(&req);
    assert_eq!(width, 1400);
    assert_eq!(height, song::canvas_height(&req).round() as i32);
    assert!(height > 1200, "带 Hero 与排行网格的页面必须足够高: {height}");
    assert!(height < 1700, "紧凑画布不该再撑到 1723px: {height}");
}
