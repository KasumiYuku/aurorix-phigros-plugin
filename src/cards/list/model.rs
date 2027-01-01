use crate::cards::grade_bar::{Tiers, V_SCORE};
use crate::cards::player::Player;
use crate::model::{CLEAR_SCORE, MAX_SCORE};

pub const FLAT_LABEL: &str = "筛选结果";

pub const UNKNOWN_LABEL: &str = "定数未知";

pub const MERGED_LABEL: &str = "LV ";

pub const UNIT: &str = "张";

pub const MAX_BANDS: usize = 12;

pub const BAND_STEP: f64 = 0.1;

pub const BAND_EPSILON: f64 = 1e-9;

pub const NO_ACC: &str = "—";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Grouping {
    #[default]
    Flat,
    Chart,
    Grade,
    Constant,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub song_id: String,
    pub title: String,
    pub difficulty: String,
    pub constant: f64,
    pub has_constant: bool,
    pub score: i32,
    pub acc: f64,
    pub grade: String,
    pub rating: f64,
    pub rank: i32,
    pub push: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Section {
    pub label: String,
    pub items: Vec<Row>,
}

impl Section {
    pub fn count(&self) -> usize {
        self.items.len()
    }

    pub fn note(&self) -> String {
        format!("{} {UNIT}", self.count())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub player: Player,
    pub title: String,
    pub note: String,
    pub backdrop: String,
    pub sections: Vec<Section>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Summary {
    pub total: usize,
    pub ap: i32,
    pub fc: i32,
    pub white_v: i32,
    pub other: i32,
    pub acc_sum: f64,
}

pub fn is_fc(grade: &str) -> bool {
    grade == "FC" || grade == "Fc" || grade == "fc"
}

fn rank_of(table: &[&str], label: &str) -> f64 {
    table
        .iter()
        .position(|item| *item == label)
        .map(|index| index as f64)
        .unwrap_or(-1.0)
}

const CHART_ORDER: [&str; 4] = ["EZ", "HD", "IN", "AT"];

const GRADE_ORDER: [&str; 10] = ["NEW", "F", "C", "B", "A", "S", "V", "FC", "PHI", "Phi"];

fn band_of(row: &Row, grouping: Grouping, merge: bool) -> (String, f64) {
    match grouping {
        Grouping::Chart => (row.difficulty.clone(), rank_of(&CHART_ORDER, &row.difficulty)),
        Grouping::Grade => (row.grade.clone(), rank_of(&GRADE_ORDER, &row.grade)),
        Grouping::Constant if !row.has_constant || row.constant <= 0.0 => {
            (String::from(UNKNOWN_LABEL), -1.0)
        }
        Grouping::Constant if merge => {
            let level = (row.constant + BAND_EPSILON).floor();
            (format!("{MERGED_LABEL}{level:.0}"), level)
        }
        _ => {
            let value = (row.constant / BAND_STEP).round() * BAND_STEP;
            (format!("{value:.1}"), value)
        }
    }
}

pub fn bands(rows: &[Row]) -> usize {
    let mut seen: Vec<i64> = Vec::new();
    for row in rows {
        if !row.has_constant || row.constant <= 0.0 {
            continue;
        }
        let key = (row.constant / BAND_STEP).round() as i64;
        if !seen.contains(&key) {
            seen.push(key);
        }
    }
    seen.len()
}

pub fn group(rows: Vec<Row>, grouping: Grouping) -> Vec<Section> {
    if grouping == Grouping::Flat {
        return vec![Section {
            label: String::from(FLAT_LABEL),
            items: rows,
        }];
    }
    let merge = grouping == Grouping::Constant && bands(&rows) > MAX_BANDS;
    let mut keys: Vec<(String, f64)> = Vec::new();
    let mut buckets: Vec<Vec<Row>> = Vec::new();
    for row in rows {
        let (label, rank) = band_of(&row, grouping, merge);
        match keys.iter().position(|(seen, _)| *seen == label) {
            Some(index) => buckets[index].push(row),
            None => {
                keys.push((label, rank));
                buckets.push(vec![row]);
            }
        }
    }
    let mut order: Vec<usize> = (0..keys.len()).collect();
    order.sort_by(|left, right| {
        keys[*right]
            .1
            .partial_cmp(&keys[*left].1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| keys[*left].0.cmp(&keys[*right].0))
    });
    order
        .into_iter()
        .map(|index| Section {
            label: keys[index].0.clone(),
            items: std::mem::take(&mut buckets[index]),
        })
        .collect()
}

impl Summary {
    pub fn of(sections: &[Section]) -> Self {
        let mut out = Self::default();
        for section in sections {
            for row in &section.items {
                out.total += 1;
                out.acc_sum += row.acc;
                if row.score >= MAX_SCORE {
                    out.ap += 1;
                } else if is_fc(&row.grade) {
                    out.fc += 1;
                } else if row.score >= V_SCORE {
                    out.white_v += 1;
                } else if row.score >= CLEAR_SCORE {
                    out.other += 1;
                }
            }
        }
        out
    }

    pub fn cleared(&self) -> i32 {
        self.ap + self.fc + self.white_v + self.other
    }

    pub fn missing(&self) -> i32 {
        (self.total as i32 - self.cleared()).max(0)
    }

    pub fn percent(&self) -> f64 {
        if self.total == 0 {
            return 0.0;
        }
        f64::from(self.cleared()) * 100.0 / self.total as f64
    }

    pub fn average_acc(&self) -> Option<f64> {
        (self.total > 0).then(|| self.acc_sum / self.total as f64)
    }

    pub fn tiers(&self) -> Tiers {
        Tiers::of([self.ap, self.fc, self.white_v, self.other], self.missing())
    }

    pub fn progress(&self) -> String {
        format!("{}/{}", self.cleared(), self.total)
    }

    pub fn percent_text(&self) -> String {
        format!("{:.1}%", self.percent())
    }

    pub fn acc_text(&self) -> String {
        match self.average_acc() {
            Some(value) => format!("{value:.2}%"),
            None => String::from(NO_ACC),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TITLES: [&str; 10] = [
        "Ain Soph Aur",
        "Aphasia",
        "Break Over",
        "Clock Paradox",
        "Cross Soul",
        "Cthugha",
        "Destruction 3, 2, 1",
        "Distorted Fate",
        "ENERGY SYNERGY MATRIX",
        "FULi AUTO SHOOTER",
    ];

    fn row(index: usize) -> Row {
        let score = match index % 6 {
            0 => 1_000_000,
            1 => 998_600,
            2 => 985_000,
            3 => 962_400,
            4 => 902_100,
            _ => 780_000,
        };
        let grade = match index % 6 {
            0 => String::from("PHI"),
            1 | 2 => String::from("FC"),
            3 | 4 => String::from("V"),
            _ => String::from("A"),
        };
        Row {
            song_id: format!("Song{index}"),
            title: String::from(TITLES[index % TITLES.len()]),
            difficulty: String::from("IN"),
            constant: 15.9 - (index / 9) as f64 * 0.1,
            has_constant: true,
            score,
            acc: 99.12 - index as f64 * 0.1,
            grade,
            rating: 15.8,
            rank: index as i32 + 1,
            push: index.is_multiple_of(3).then_some(99.87),
        }
    }

    fn fixture(count: usize) -> Vec<Row> {
        (0..count).map(row).collect()
    }

    #[test]
    fn sections_keep_every_row_and_balance_the_tiers() {
        let rows = fixture(25);
        let sections = group(rows.clone(), Grouping::Constant);
        let shown: usize = sections.iter().map(Section::count).sum();
        assert_eq!(shown, rows.len(), "分组不得吞掉任何一条");
        assert_eq!(
            sections.iter().map(|item| item.count()).sum::<usize>(),
            sections
                .iter()
                .flat_map(|item| item.items.iter())
                .count(),
            "标题计数必须等于该组实际条目数"
        );
        for section in &sections {
            for item in &section.items {
                let (label, _) = band_of(item, Grouping::Constant, false);
                assert_eq!(label, section.label, "每条记录只能出现在自己的分组里");
            }
            assert_eq!(section.note(), format!("{} 张", section.count()));
        }
        let summary = Summary::of(&sections);
        assert_eq!(summary.total, rows.len());
        assert_eq!(
            summary.cleared(),
            summary.ap + summary.fc + summary.white_v + summary.other
        );
        assert!(summary.missing() >= 0);
        assert_eq!(summary.tiers().total() as usize, summary.total);
        assert!(summary.ap > 0 && summary.fc > 0 && summary.white_v > 0 && summary.other > 0);
        assert!(summary.average_acc().unwrap() > 95.0);
    }

    #[test]
    fn constant_bands_merge_only_past_the_cap() {
        let tight: Vec<Row> = (0..30)
            .map(|index| Row {
                constant: 16.9 - (index / 10) as f64 * 0.1,
                ..row(index)
            })
            .collect();
        let kept = group(tight.clone(), Grouping::Constant);
        assert_eq!(bands(&tight), 3);
        assert_eq!(kept.len(), 3);
        assert!(kept.iter().all(|item| !item.label.starts_with(MERGED_LABEL)));
        assert_eq!(kept[0].label, "16.9");
        let flat: Vec<Row> = (0..20)
            .map(|index| Row {
                constant: 16.9 - index as f64 * 0.1,
                ..row(index)
            })
            .collect();
        let merged = group(flat.clone(), Grouping::Constant);
        assert_eq!(bands(&flat), 20);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].label, "LV 16");
        assert_eq!(merged[1].label, "LV 15");
        assert_eq!(merged.iter().map(Section::count).sum::<usize>(), flat.len());
        assert_eq!(group(flat, Grouping::Flat).len(), 1);
        assert_eq!(group(fixture(4), Grouping::Chart)[0].label, "IN");
    }
}
