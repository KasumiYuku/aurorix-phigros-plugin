use crate::cards::player::Player;
use crate::model::{CLEAR_SCORE, MAX_SCORE};

pub const TIERS: usize = 7;

pub const TIER_SPRITES: [&str; TIERS] = ["PHI", "FC", "V", "S", "A", "B", "C"];

pub const TIER_LABELS: [&str; TIERS] = ["AP", "FC", "V", "S", "A", "B", "C"];

pub const LABELS: [&str; 4] = ["EZ", "HD", "IN", "AT"];

pub const DASH: &str = "—";

pub const UNPLAYED: &str = "未游玩";

pub const SEP: &str = " · ";

pub const COUNT_SEP: &str = " / ";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChapterDetailCell {
    pub constant: f64,
    pub grade: String,
    pub score: i32,
    pub acc: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChapterDetailSong {
    pub song_id: String,
    pub title: String,
    pub sub: String,
    pub cells: Vec<ChapterDetailCell>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChapterDetailRequest {
    pub title: String,
    pub label: String,
    pub player: Player,
    pub backdrop: String,
    pub banner: String,
    pub songs: Vec<ChapterDetailSong>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LevelStat {
    pub diff: String,
    pub total: usize,
    pub played: usize,
    pub acc: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Summary {
    pub total_charts: usize,
    pub played: usize,
    pub cleared: usize,
    pub avg_acc: f64,
    pub avg_score: f64,
    pub tiers: [usize; TIERS],
    pub levels: [LevelStat; 4],
}

pub fn tier_of(grade: &str, score: i32) -> Option<usize> {
    if score >= MAX_SCORE {
        return Some(0);
    }
    match grade {
        "PHI" | "Phi" => Some(0),
        "FC" | "Fc" => Some(1),
        "V" => Some(2),
        "S" => Some(3),
        "A" => Some(4),
        "B" => Some(5),
        "C" => Some(6),
        _ => None,
    }
}

pub fn score_text(score: i32) -> String {
    format!("{:07}", score.clamp(0, MAX_SCORE))
}

pub fn acc_text(value: f64) -> String {
    if value <= 0.0 {
        return String::from(DASH);
    }
    format!("{value:.2}%")
}

pub fn percent_text(part: usize, total: usize) -> String {
    if total == 0 {
        return String::from(DASH);
    }
    format!("{:.1}%", part as f64 / total as f64 * 100.0)
}

pub fn count_text(part: usize, total: usize) -> String {
    format!("{part}{COUNT_SEP}{total}")
}

pub fn stat_text(constant: f64, acc: f64) -> String {
    format!("{constant:.1}{SEP}{}", acc_text(acc))
}

pub fn constant_text(constant: f64) -> String {
    format!("{constant:.1}")
}

impl Summary {
    pub fn of(req: &ChapterDetailRequest) -> Self {
        let mut out = Self {
            levels: std::array::from_fn(|index| LevelStat {
                diff: String::from(LABELS[index]),
                ..LevelStat::default()
            }),
            ..Summary::default()
        };
        let mut acc_sum = 0.0_f64;
        let mut score_sum = 0_u64;
        for song in &req.songs {
            for (slot, cell) in song.cells.iter().enumerate().take(out.levels.len()) {
                if cell.constant <= 0.0 {
                    continue;
                }
                out.total_charts += 1;
                out.levels[slot].total += 1;
                if cell.score <= 0 {
                    continue;
                }
                out.played += 1;
                out.levels[slot].played += 1;
                out.levels[slot].acc += cell.acc;
                acc_sum += cell.acc;
                score_sum += cell.score.max(0) as u64;
                if cell.score >= CLEAR_SCORE {
                    out.cleared += 1;
                }
                if let Some(tier) = tier_of(&cell.grade, cell.score) {
                    out.tiers[tier] += 1;
                }
            }
        }
        if out.played > 0 {
            out.avg_acc = acc_sum / out.played as f64;
            out.avg_score = score_sum as f64 / out.played as f64;
        }
        for level in out.levels.iter_mut() {
            if level.played > 0 {
                level.acc /= level.played as f64;
            }
        }
        out
    }

    pub fn unplayed(&self) -> usize {
        self.total_charts.saturating_sub(self.played)
    }

    pub fn percent(&self) -> String {
        percent_text(self.cleared, self.total_charts)
    }

    pub fn score_avg_text(&self) -> String {
        if self.played == 0 {
            return String::from(DASH);
        }
        score_text(self.avg_score.round() as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(constant: f64, score: i32, grade: &str, acc: f64) -> ChapterDetailCell {
        ChapterDetailCell {
            constant,
            grade: String::from(grade),
            score,
            acc,
        }
    }

    fn request() -> ChapterDetailRequest {
        ChapterDetailRequest {
            title: String::from("霓虹灯牌"),
            label: String::from("第五章"),
            player: Player::default(),
            backdrop: String::new(),
            banner: String::new(),
            songs: vec![
                ChapterDetailSong {
                    song_id: String::from("a"),
                    title: String::from("A"),
                    sub: String::from("x"),
                    cells: vec![
                        cell(12.0, 1_000_000, "PHI", 100.0),
                        cell(14.0, 999_000, "FC", 99.4),
                        cell(15.0, 965_000, "V", 97.0),
                        cell(16.0, 0, "", 0.0),
                    ],
                },
                ChapterDetailSong {
                    song_id: String::from("b"),
                    title: String::from("B"),
                    sub: String::from("y"),
                    cells: vec![
                        cell(11.0, 940_000, "S", 95.0),
                        cell(13.0, 880_000, "A", 92.0),
                        cell(0.0, 0, "", 0.0),
                        cell(0.0, 0, "", 0.0),
                    ],
                },
            ],
        }
    }

    #[test]
    fn summary_is_the_single_source_of_truth() {
        let req = request();
        let summary = Summary::of(&req);
        assert_eq!(summary.total_charts, 6);
        assert_eq!(summary.played, 5);
        assert_eq!(summary.unplayed(), 1);
        assert_eq!(summary.tiers[0], 1);
        assert_eq!(summary.tiers[1], 1);
        assert_eq!(summary.tiers[2], 1);
        assert_eq!(summary.tiers[3], 1);
        assert_eq!(summary.tiers[4], 1);
        assert_eq!(summary.tiers.iter().sum::<usize>(), summary.played);
        assert_eq!(summary.levels[3].total, 1);
        assert_eq!(summary.levels[3].played, 0);
        let acc = (100.0 + 99.4 + 97.0 + 95.0 + 92.0) / 5.0;
        assert!((summary.avg_acc - acc).abs() < 1e-6);
        assert!((summary.levels[0].acc - (100.0 + 95.0) / 2.0).abs() < 1e-6);
    }

    #[test]
    fn tiers_are_mutually_exclusive_and_scores_are_seven_digits() {
        assert_eq!(tier_of("PHI", 1_000_000), Some(0));
        assert_eq!(tier_of("V", 1_000_000), Some(0));
        assert_eq!(tier_of("FC", 999_999), Some(1));
        assert_eq!(tier_of("V", 999_999), Some(2));
        assert_eq!(tier_of("S", 940_000), Some(3));
        assert_eq!(tier_of("NEW", 0), None);
        assert_eq!(score_text(948_824), "0948824");
        assert_eq!(score_text(1_000_000), "1000000");
        assert!(!score_text(948_824).contains('\''));
        assert_eq!(percent_text(3, 0), DASH);
        assert_eq!(percent_text(1, 3), "33.3%");
    }
}
