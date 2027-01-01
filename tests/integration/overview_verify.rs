use aurorix_phigros_plugin::cards::{overview, player::Player};
use aurorix_phigros_plugin::domain::overview as board;
use aurorix_phigros_plugin::domain::rks;
use aurorix_phigros_plugin::model::{Difficulty, DifficultyStat, PlayRecord, Scored, MAX_SCORE};
use aurorix_phigros_plugin::repo::{LeaderRow, LeaderWindow, RankedLeaderRow, RksPoint};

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
        backdrop: String::from("Spasmodic.姜米條颶風元力上人.0"),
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
        rank: board::window_rows(&leader_window(82_186), false, "全服排名"),
        synced: String::from("2026-03-07 21:30"),
        matrix,
        archive,
        data_text: overview::data_text(&MONEY),
    }
}

#[test]
fn layout_keeps_the_archive_metrics() {
    let page = overview::layout::page(true, overview::layout::RANK_TRIM + 2);
    assert_eq!(overview::CANVAS_W, 1400.0);
    assert_eq!(overview::canvas_size(), (1400, 1116));
    assert_eq!(page.height, 1116.0);
    assert_eq!(page.head.left(), 44.0);
    assert_eq!(page.head.width(), 1312.0);
    assert_eq!(page.head.height(), overview::layout::HEAD_H);
    assert_eq!(page.hero.width(), 1312.0);
    let (face, text) = overview::profile::hero_parts(page.hero);
    assert_eq!((face.width(), face.height()), (96.0, 96.0));
    assert_eq!(face.top() - page.head.bottom(), 22.0);
    assert_eq!(text.left(), 162.0);
    assert_eq!(page.stats.left(), 62.0);
    assert_eq!(page.stats.right(), 1338.0);
    assert_eq!(page.stats.width(), 1276.0);
    let widths = [90.0, 80.0, 110.0, 70.0, 60.0];
    let boxes = overview::profile::stat_boxes(page.stats, widths);
    assert_eq!(boxes[0].left(), 62.0);
    assert_eq!(boxes[4].right(), 1338.0);
    let expected_gap = (page.stats.width() - widths.iter().sum::<f32>()) / 4.0;
    let gaps: Vec<f32> = boxes
        .windows(2)
        .map(|pair| pair[1].left() - pair[0].right())
        .collect();
    assert!(
        gaps.iter().all(|gap| (*gap - expected_gap).abs() <= 0.5),
        "4 道空隙必须与公式 g 一致: {gaps:?} vs {expected_gap}"
    );
    assert!(
        gaps.windows(2).all(|pair| (pair[0] - pair[1]).abs() <= 0.5),
        "相邻块空隙彼此差值必须 <= 0.5px: {gaps:?}"
    );
    assert!(
        boxes
            .windows(2)
            .all(|pair| pair[0].right() <= pair[1].left()),
        "统计块不得重叠"
    );
    assert_eq!(page.matrix_rows.len(), 5);
    assert_eq!(page.matrix_header.height(), 40.0);
    assert_eq!(page.matrix_rows[0].height(), 50.0);
    assert_eq!(page.matrix_cols[0].width(), 84.0);
    assert_eq!(page.matrix_cols[1].width(), 104.0);
    assert_eq!(page.matrix_cols[8].width(), 104.0);
    assert_eq!(page.matrix_cols[9].width(), 336.0);
    assert_eq!(page.matrix_cols[9].right(), 1338.0);
    assert_eq!(
        page.matrix_cols[9].left() - page.matrix_cols[8].right(),
        24.0
    );
    assert_eq!(page.matrix_bars[0].width(), 220.0);
    assert_eq!(page.matrix_bars[0].height(), 8.0);
    assert_eq!(
        page.matrix_cols.iter().map(|col| col.width()).sum::<f32>(),
        84.0 + 8.0 * 104.0 + 336.0
    );
    assert_eq!(
        page.matrix_cols[9].right() - page.matrix_cols[0].left(),
        1276.0
    );
    assert_eq!(page.trend_card.width(), 696.0);
    let rank = page.rank_card.expect("有排名时必须出右卡");
    assert_eq!(rank.width(), 592.0);
    assert_eq!(page.trend_card.top(), rank.top());
    assert_eq!(page.trend_card.bottom(), rank.bottom());
    assert_eq!(page.footer_left.left(), 44.0);
    assert_eq!(page.footer_right.right(), 1356.0);
    let wide = overview::layout::page(false, 0);
    assert!(wide.rank_card.is_none());
    assert_eq!(wide.trend_card.width(), 1312.0);
    assert_eq!(wide.height, page.height);
}

#[test]
fn matrix_rows_keep_every_chart_once() {
    let records = records();
    let matrix = overview::Matrix::of(&records, &stats());
    let buckets = matrix.all.counts;
    let sum: i32 = buckets.iter().sum();
    assert_eq!(sum, records.len() as i32, "8 档合计必须覆盖全部已玩谱面");
    assert_eq!(matrix.f, buckets[overview::model::TIERS - 1]);
    assert_eq!(matrix.f, 5, "F 评级必须统计已游玩未通关谱面");
    assert_eq!(matrix.sum8(), sum);
    assert_eq!(matrix.all.total, 220);
    assert_eq!(matrix.all.clear, 177);
    assert_eq!(matrix.all.played, 182);
    for tier in 0..overview::model::TIERS {
        let row_sum: i32 = matrix.rows.iter().map(|row| row.counts[tier]).sum();
        assert_eq!(row_sum, buckets[tier], "第 {tier} 档合计必须等于四难度之和");
        assert!(buckets[tier] > 0, "第 {tier} 档必须有真实谱面");
    }
    for (index, row) in matrix.rows.iter().enumerate() {
        assert_eq!(
            row.counts.iter().sum::<i32>(),
            row.played,
            "第 {index} 行 8 档评级之和必须等于已玩数"
        );
        assert!(row.ap + row.fc <= row.clear);
        assert!(row.clear < row.total);
        assert_eq!(row.clear - row.ap - row.fc, row.normal());
        assert_eq!(
            (row.played, row.total),
            (PLAYED[index].0 as i32, PLAYED[index].1 as i32)
        );
        assert!(row.ap > 0 && row.fc > 0, "每行都要有 AP 与蓝 V 段");
    }
    assert_eq!(matrix.all.label, "合计");
    assert_eq!(
        matrix.rows.iter().map(|row| row.clear).sum::<i32>(),
        matrix.all.clear
    );
    assert_eq!(
        matrix.rows.iter().map(|row| row.total).sum::<i32>(),
        matrix.all.total
    );
}

#[test]
fn rks_board_and_rank_share_stay_in_range() {
    let records = records();
    let rboard = overview::RksBoard::of(&records);
    assert!(
        (rboard.computed - 16.4231).abs() < 0.001,
        "夹具必须自洽于 16.4231: {}",
        rboard.computed
    );
    assert!(rboard.b27 > rboard.floor);
    assert!(rboard.p3 > rboard.b27, "P3 均分必须高于 B27 均分");
    assert!(rboard.avg_acc > 60.0 && rboard.avg_acc <= 100.0);
    assert!(rboard.charts > 27);

    let req = build_request();
    assert_eq!(req.player.rks, rboard.computed);
    assert_eq!(req.rank.total, 162_477);
    assert_eq!(req.rank.me.place, 82_186);
    assert_eq!(req.rank.omitted, 0);
    let secondary = overview::rank::secondary_label(&req.rank).expect("非榜首必须给出距上一名");
    assert_eq!(secondary, "距上一名 0.0100");
    assert!(
        !secondary.contains("邻近排名"),
        "右侧副标不得再渲染邻近排名: {secondary}"
    );
    let page = overview::layout::page(true, board::RANK_WINDOW);
    let sum = page.rank_sum.expect("有排名时必须出摘要区");
    let separator = page.rank_sep.expect("有排名时必须出分割线");
    let ink_bottom = overview::rank::secondary_baseline(sum) + overview::rank::TOP_SIZE * 0.22;
    assert!(
        separator.top() - ink_bottom >= 4.0,
        "距上一名文本必须与分割线保持呼吸间距: bottom={ink_bottom} sep={}",
        separator.top()
    );
    let mut first = req.rank.clone();
    first.me.place = 1;
    assert!(
        overview::rank::secondary_label(&first).is_none(),
        "榜首不应显示冗余差值"
    );
    assert_eq!(req.rank.scope, "全服排名");
    let note = overview::grades::legend_note(&req.matrix);
    assert!(
        note.contains("已玩 182") && note.contains("通关 177/220") && !note.contains("F 5"),
        "摘要不得重复显示 F 计数: {note}"
    );
    assert_eq!(
        overview::grades::TIER_NAMES[overview::model::TIERS - 1],
        "F"
    );
    let span = |place| board::window_span(162_477, place, board::RANK_WINDOW);
    assert_eq!(span(82_186), (82_183, 82_188), "高位数名次必须居中取窗");
    assert_eq!(span(1), (1, 6), "榜首邻近榜必须贴顶不留空行");
    assert_eq!(span(2), (1, 6), "次席邻近榜必须贴顶不留空行");
    assert_eq!(
        span(162_477),
        (162_472, 162_477),
        "末位邻近榜必须贴底不留空行"
    );
    assert_eq!(req.archive.songs_total, SONGS);
    assert!(req.archive.charts_clear < req.archive.charts_total);
    assert_eq!(req.curve.len(), rks_points(0.0).len());
    assert!(overview::trend::highest(&req) >= req.player.rks);
    assert_eq!(req.data_text, "1.48 GB");
    let note = overview::trend::note(&req);
    assert!(
        note.contains("近 7 天"),
        "标题摘要必须给出近 7 天增量: {note}"
    );
    let delta = overview::model::recent_delta(&req.curve, 7).expect("夹具必须能算出近 7 天增量");
    assert!(
        delta > 0.0 && delta < 0.1,
        "近 7 天增量必须是小幅推分: {delta}"
    );
    assert!(
        note.ends_with(&overview::model::delta_text(delta)),
        "{note}"
    );
    assert_eq!(
        overview::trend::span_text(&req.curve),
        (String::from("01-01"), String::from("03-19"))
    );

    let share = overview::model::top_pct(82_186, 162_477).expect("名次有效时必须给出百分比");
    assert!(share > 0.0 && share < 100.0);
    assert!(overview::model::top_pct(1, 162_477).is_none());
    let lines = overview::rank::lines(&req.rank);
    assert_eq!(lines.len(), board::RANK_WINDOW);
    let places: Vec<i32> = lines
        .iter()
        .map(|line| match line {
            overview::rank::Line::Row(item) => item.place,
            overview::rank::Line::Omit => panic!("邻近榜不应出现省略行"),
        })
        .collect();
    assert_eq!(places, [82_183, 82_184, 82_185, 82_186, 82_187, 82_188]);
    let me_row = lines
        .iter()
        .find_map(|line| match line {
            overview::rank::Line::Row(item) if item.place == 82_186 => Some(item),
            _ => None,
        })
        .expect("邻近榜必须包含自身");
    assert!(me_row.me, "自身行必须高亮标记");
}
