use chrono::{TimeZone, Utc};

use crate::cards::player::Player;
use crate::model::{grade_of, Grade, CLEAR_SCORE, MAX_SCORE};

pub const TITLE: &str = "定数完成表";

pub const TITLE_EN: &str = "ACHIEVEMENT";

pub const SEP: &str = " · ";

pub const FILTER_ALL: &str = "全部定数";

pub const EMPTY_ACC: &str = "—";

pub const UNPLAYED: &str = "未游玩";

pub const RENDER_CHARTS: usize = 350;

pub const LABEL_CLEARED: &str = "已通关";

pub const LABEL_FC: &str = "FC 达成";

pub const LABEL_AP: &str = "φ (AP)";

pub const LABEL_ACC: &str = "已打均准";

pub const LABEL_SECTION: &str = "定数分布";

pub const LEGEND: [&str; 4] = ["EZ", "HD", "IN", "AT"];

pub const LABEL_COUNT: usize = 4;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub song_id: String,
    pub title: String,
    pub difficulty: String,
    pub constant: f64,
    pub score: i32,
    pub acc: f64,
    pub fc: bool,
}

impl Entry {
    pub fn played(&self) -> bool {
        self.score > 0
    }

    pub fn cleared(&self) -> bool {
        self.score >= CLEAR_SCORE
    }

    pub fn full_combo(&self) -> bool {
        self.cleared() && (self.fc || self.score >= MAX_SCORE)
    }

    pub fn perfect(&self) -> bool {
        self.score >= MAX_SCORE
    }

    pub fn grade(&self) -> Grade {
        grade_of(self.score, self.full_combo())
    }

    pub fn tenths(&self) -> i64 {
        (self.constant * 10.0).round() as i64
    }

    pub fn acc_text(&self) -> String {
        format!("{:.2}%", self.acc)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub constant: f64,
    pub entries: Vec<Entry>,
}

impl Row {
    pub fn tenths(&self) -> i64 {
        (self.constant * 10.0).round() as i64
    }

    pub fn label(&self) -> String {
        format!("{:.1}", self.constant)
    }

    pub fn total(&self) -> usize {
        self.entries.len()
    }

    pub fn cleared(&self) -> usize {
        self.entries.iter().filter(|entry| entry.cleared()).count()
    }

    pub fn full_combo(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| entry.full_combo())
            .count()
    }

    pub fn perfect(&self) -> usize {
        self.entries.iter().filter(|entry| entry.perfect()).count()
    }

    pub fn badge(&self) -> Option<Grade> {
        if self.entries.is_empty() {
            return None;
        }
        if self.entries.iter().all(Entry::perfect) {
            return Some(Grade::Phi);
        }
        if self.entries.iter().all(Entry::full_combo) {
            return Some(Grade::Fc);
        }
        None
    }

    pub fn meta(&self) -> String {
        let base = format!("已通 {}/{}", self.cleared(), self.total());
        if self.perfect() > 0 {
            format!("{base}{SEP}AP {}", self.perfect())
        } else if self.full_combo() > 0 {
            format!("{base}{SEP}FC {}", self.full_combo())
        } else {
            base
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Summary {
    pub total: usize,
    pub played: usize,
    pub cleared: usize,
    pub fc: usize,
    pub ap: usize,
    pub avg_acc: Option<f64>,
}

impl Summary {
    pub fn of(rows: &[Row]) -> Self {
        let mut out = Summary::default();
        let mut acc = 0.0_f64;
        for entry in rows.iter().flat_map(|row| row.entries.iter()) {
            out.total += 1;
            if entry.played() {
                out.played += 1;
                acc += entry.acc;
            }
            if entry.cleared() {
                out.cleared += 1;
            }
            if entry.full_combo() {
                out.fc += 1;
            }
            if entry.perfect() {
                out.ap += 1;
            }
        }
        out.avg_acc = (out.played > 0).then(|| acc / out.played as f64);
        out
    }

    pub fn cleared_text(&self) -> String {
        format!("{} / {}", self.cleared, self.total)
    }

    pub fn fc_text(&self) -> String {
        format!("{} / {}", self.fc, self.total)
    }

    pub fn ap_text(&self) -> String {
        format!("{} / {}", self.ap, self.total)
    }

    pub fn acc_text(&self) -> String {
        match self.avg_acc {
            Some(value) => format!("{value:.2}%"),
            None => String::from(EMPTY_ACC),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Request {
    pub player: Player,
    pub head: String,
    pub matched: usize,
    pub backdrop: String,
    pub created_at: i64,
    pub rows: Vec<Row>,
}

impl Request {
    pub fn shown(&self) -> usize {
        self.rows.iter().map(Row::total).sum()
    }

    pub fn truncated(&self) -> bool {
        self.matched > self.shown()
    }

    pub fn subtitle(&self) -> String {
        let head = match self.head.trim().is_empty() {
            true => FILTER_ALL,
            false => self.head.trim(),
        };
        let count = match self.truncated() {
            true => format!("匹配 {} 谱 · 展示前 {} 谱", self.matched, self.shown()),
            false => format!("共 {} 谱", self.shown()),
        };
        format!("{head}{SEP}{count}")
    }

    pub fn summary(&self) -> Summary {
        Summary::of(&self.rows)
    }

    pub fn footer_note(&self) -> String {
        created_text(self.created_at)
    }
}

pub fn badge_label(grade: Grade) -> Option<&'static str> {
    match grade {
        Grade::Phi => Some("PHI"),
        Grade::Fc => Some("FC"),
        Grade::V => Some("V"),
        Grade::S => Some("S"),
        Grade::A => Some("A"),
        Grade::B => Some("B"),
        Grade::C => Some("C"),
        Grade::F => Some("F"),
        Grade::New => None,
    }
}

pub fn sort_entries(entries: &mut [Entry]) {
    entries.sort_by(|left, right| {
        left.tenths()
            .cmp(&right.tenths())
            .then_with(|| right.played().cmp(&left.played()))
            .then_with(|| match (left.played(), right.played()) {
                (true, true) => right
                    .score
                    .cmp(&left.score)
                    .then_with(|| right.acc.total_cmp(&left.acc)),
                _ => std::cmp::Ordering::Equal,
            })
            .then_with(|| left.title.to_lowercase().cmp(&right.title.to_lowercase()))
            .then_with(|| left.difficulty.cmp(&right.difficulty))
            .then_with(|| left.song_id.cmp(&right.song_id))
    });
}

pub fn arrange(mut entries: Vec<Entry>, limit: usize) -> Vec<Row> {
    sort_entries(&mut entries);
    if limit > 0 && entries.len() > limit {
        entries.truncate(limit);
    }
    let mut rows: Vec<Row> = Vec::new();
    for entry in entries {
        let tenths = entry.tenths();
        match rows.last_mut() {
            Some(row) if row.tenths() == tenths => row.entries.push(entry),
            _ => rows.push(Row {
                constant: tenths as f64 / 10.0,
                entries: vec![entry],
            }),
        }
    }
    rows
}

pub fn clock_text(ts: i64) -> String {
    match Utc.timestamp_opt(ts, 0).single() {
        Some(at) => at.format("%Y-%m-%d %H:%M").to_string(),
        None => String::new(),
    }
}

pub fn created_text(ts: i64) -> String {
    format!("Created At {}", clock_text(ts))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(title: &str, difficulty: &str, constant: f64, score: i32, acc: f64, fc: bool) -> Entry {
        Entry {
            song_id: format!("{title}.{difficulty}.0"),
            title: title.to_string(),
            difficulty: difficulty.to_string(),
            constant,
            score,
            acc,
            fc,
        }
    }

    fn row(entries: Vec<Entry>) -> Row {
        Row {
            constant: 16.4,
            entries,
        }
    }

    #[test]
    fn row_badge_is_reserved_for_full_ap_or_full_fc_rows() {
        let ap = row(vec![
            entry("A", "AT", 16.4, MAX_SCORE, 100.0, true),
            entry("B", "IN", 16.4, MAX_SCORE, 100.0, false),
        ]);
        assert_eq!(ap.badge(), Some(Grade::Phi), "全 AP 行必须挂金 φ");
        let fc = row(vec![
            entry("A", "IN", 16.4, 1_000_000, 100.0, true),
            entry("B", "IN", 16.4, 985_000, 98.5, true),
        ]);
        assert_eq!(fc.badge(), Some(Grade::Fc), "全 FC 行必须挂蓝 V");
        let white_v = row(vec![
            entry("A", "IN", 16.4, 995_000, 99.5, true),
            entry("B", "IN", 16.4, 965_000, 96.5, false),
        ]);
        assert_eq!(white_v.badge(), None, "白 V / S / A 行不得挂行头评级");
        let s_row = row(vec![
            entry("A", "IN", 16.4, 965_000, 96.5, false),
            entry("B", "IN", 16.4, 930_000, 93.0, false),
        ]);
        assert_eq!(s_row.badge(), None, "S / A / B / C 行不得挂行头评级");
        let unplayed = row(vec![
            entry("A", "IN", 16.4, 990_000, 99.0, false),
            entry("B", "IN", 16.4, 0, 0.0, false),
        ]);
        assert_eq!(unplayed.badge(), None, "含未游玩谱面时行头不得挂评级");
        let failed = row(vec![
            entry("A", "IN", 16.4, 990_000, 99.0, false),
            entry("B", "IN", 16.4, 640_000, 64.0, false),
        ]);
        assert_eq!(failed.badge(), None, "含 F 未通关谱面时行头不得挂评级");
        assert!(Row::default().badge().is_none());
        assert_eq!(badge_label(Grade::Phi), Some("PHI"));
        assert_eq!(badge_label(Grade::Fc), Some("FC"));
        assert_eq!(badge_label(Grade::S), Some("S"));
        assert_eq!(badge_label(Grade::F), Some("F"));
        assert_eq!(badge_label(Grade::New), None);
    }

    #[test]
    fn summary_never_exceeds_its_own_hierarchy() {
        let rows = vec![
            Row {
                constant: 16.4,
                entries: vec![
                    entry("A", "AT", 16.4, MAX_SCORE, 100.0, true),
                    entry("B", "IN", 16.4, 1_000_000, 100.0, true),
                ],
            },
            Row {
                constant: 16.3,
                entries: vec![
                    entry("C", "IN", 16.3, 980_000, 98.0, true),
                    entry("D", "IN", 16.3, 900_000, 90.0, false),
                    entry("E", "IN", 16.3, 640_000, 64.0, false),
                    entry("F", "IN", 16.3, 0, 0.0, false),
                ],
            },
        ];
        let summary = Summary::of(&rows);
        assert_eq!(summary.total, 6);
        assert_eq!(summary.played, 5);
        assert_eq!(summary.cleared, 4);
        assert_eq!(summary.fc, 3);
        assert_eq!(summary.ap, 2);
        assert!(summary.ap <= summary.fc);
        assert!(summary.fc <= summary.cleared);
        assert!(summary.cleared <= summary.total);
        assert_eq!(summary.cleared_text(), "4 / 6");
        assert_eq!(summary.fc_text(), "3 / 6");
        assert_eq!(summary.ap_text(), "2 / 6");
        let expected = (100.0 + 100.0 + 98.0 + 90.0 + 64.0) / 5.0;
        assert!((summary.avg_acc.expect("有已打谱面") - expected).abs() < 1e-9);
        assert_eq!(Summary::default().acc_text(), EMPTY_ACC);
    }

    #[test]
    fn arrange_groups_by_tenth_ascending_and_truncates_from_the_top() {
        let entries = vec![
            entry("High", "IN", 16.2, 0, 0.0, false),
            entry("Low", "IN", 15.9, 0, 0.0, false),
            entry("Mid", "AT", 16.0, 0, 0.0, false),
            entry("Mid", "IN", 16.0, 0, 0.0, false),
        ];
        let rows = arrange(entries.clone(), 0);
        assert_eq!(
            rows.iter().map(Row::label).collect::<Vec<String>>(),
            vec!["15.9", "16.0", "16.2"],
            "分组必须按 0.1 定数升序"
        );
        assert_eq!(rows[1].entries.len(), 2);
        assert_eq!(
            rows[1]
                .entries
                .iter()
                .map(|item| item.difficulty.as_str())
                .collect::<Vec<&str>>(),
            vec!["AT", "IN"],
            "同定数内按曲目 / 难度确定性排序"
        );
        let cut = arrange(entries, 2);
        assert_eq!(cut.len(), 2);
        assert_eq!(cut[0].label(), "15.9");
        assert_eq!(cut[1].label(), "16.0");
        assert_eq!(cut[1].entries.len(), 1);
        assert_eq!(
            RENDER_CHARTS, 350,
            "渲染上限必须与 /p list 的 350 条保持一致"
        );
    }

    #[test]
    fn subtitle_reports_truncation_and_footer_matches_trend() {
        let rows = arrange(vec![entry("A", "IN", 16.0, 0, 0.0, false)], 0);
        let full = Request {
            head: String::from("定数 ≥16"),
            matched: 1,
            created_at: 1_760_486_400,
            rows,
            ..Request::default()
        };
        assert_eq!(full.subtitle(), "定数 ≥16 · 共 1 谱");
        assert!(!full.truncated());
        assert_eq!(full.footer_note(), "Created At 2025-10-15 00:00");
        let cut = Request {
            matched: 420,
            ..full
        };
        assert!(cut.truncated());
        assert_eq!(cut.subtitle(), "定数 ≥16 · 匹配 420 谱 · 展示前 1 谱");
        let bare = Request::default();
        assert_eq!(bare.subtitle(), "全部定数 · 共 0 谱");
    }

    #[test]
    fn entries_rank_played_scores_then_titles_inside_each_constant() {
        let entries = vec![
            entry("zulu", "IN", 16.0, 0, 0.0, false),
            entry("Gamma", "IN", 16.0, 990_000, 96.5, false),
            entry("alpha", "IN", 16.0, 0, 0.0, false),
            entry("Beta", "IN", 16.0, 990_000, 99.0, false),
            entry("Same", "IN", 16.0, MAX_SCORE, 100.0, true),
            entry("Alpha", "IN", 16.0, 640_000, 64.0, false),
            entry("delta", "IN", 16.0, MAX_SCORE, 100.0, true),
            entry("Bravo", "IN", 16.0, 0, 0.0, false),
            entry("Same", "AT", 16.0, MAX_SCORE, 100.0, true),
            entry("Charlie", "IN", 16.0, MAX_SCORE, 100.0, true),
        ];
        let mut sorted = entries.clone();
        sort_entries(&mut sorted);
        let order: Vec<(&str, &str)> = sorted
            .iter()
            .map(|item| (item.title.as_str(), item.difficulty.as_str()))
            .collect();
        assert_eq!(
            order,
            vec![
                ("Charlie", "IN"),
                ("delta", "IN"),
                ("Same", "AT"),
                ("Same", "IN"),
                ("Beta", "IN"),
                ("Gamma", "IN"),
                ("Alpha", "IN"),
                ("alpha", "IN"),
                ("Bravo", "IN"),
                ("zulu", "IN"),
            ],
            "同定数内必须已游玩在前、分数与准确率降序、其余按曲名 A-Z 与难度兜底"
        );
        let mut reversed = entries;
        reversed.reverse();
        sort_entries(&mut reversed);
        assert_eq!(reversed, sorted, "组内排序必须与输入顺序无关");
    }
}
