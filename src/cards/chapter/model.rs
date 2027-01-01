use crate::cards::grade_bar;
use crate::cards::player::Player;

pub const TIER_COUNT: usize = 4;

pub const LABEL_AP: &str = "理论值 AP";

pub const LABEL_FC: &str = "全连 FC";

pub const LABEL_V: &str = "V 评级";

pub const LABEL_FULL: &str = "满通章节";

pub const LABEL_PROGRESS: &str = "通关进度";

pub const SEP: &str = " / ";

pub const DASH: &str = "—";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChapterStat {
    pub name: String,
    pub label: String,
    pub banner: String,
    pub total: i32,
    pub played: i32,
    pub ap: i32,
    pub fc: i32,
    pub white_v: i32,
    pub other: i32,
}

impl ChapterStat {
    pub fn cleared(&self) -> i32 {
        self.ap.max(0) + self.fc.max(0) + self.white_v.max(0) + self.other.max(0)
    }

    pub fn miss(&self) -> i32 {
        (self.total - self.cleared()).max(0)
    }

    pub fn tiers(&self) -> grade_bar::Tiers {
        grade_bar::Tiers::of(
            [
                self.ap.max(0),
                self.fc.max(0),
                self.white_v.max(0),
                self.other.max(0),
            ],
            self.miss(),
        )
    }

    pub fn full(&self) -> bool {
        self.total > 0 && self.cleared() >= self.total
    }

    pub fn all_ap(&self) -> bool {
        self.total > 0 && self.ap >= self.total
    }

    pub fn all_fc(&self) -> bool {
        self.total > 0 && self.ap + self.fc >= self.total
    }

    pub fn ratio(&self) -> f64 {
        if self.total <= 0 {
            return 0.0;
        }
        (f64::from(self.cleared()) / f64::from(self.total)).clamp(0.0, 1.0)
    }
}

#[derive(Clone, Debug, Default)]
pub struct ChapterRequest {
    pub chapters: Vec<ChapterStat>,
    pub backdrop: String,
    pub player: Player,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub chapters: i32,
    pub total: i32,
    pub played: i32,
    pub ap: i32,
    pub fc: i32,
    pub white_v: i32,
    pub other: i32,
    pub full: i32,
}

impl Summary {
    pub fn of(req: &ChapterRequest) -> Self {
        let mut out = Self {
            chapters: req.chapters.len() as i32,
            ..Summary::default()
        };
        for chapter in &req.chapters {
            out.total += chapter.total.max(0);
            out.played += chapter.played.max(0);
            out.ap += chapter.ap.max(0);
            out.fc += chapter.fc.max(0);
            out.white_v += chapter.white_v.max(0);
            out.other += chapter.other.max(0);
            if chapter.full() {
                out.full += 1;
            }
        }
        out
    }

    pub fn cleared(&self) -> i32 {
        self.ap + self.fc + self.white_v + self.other
    }

    pub fn tiers(&self) -> grade_bar::Tiers {
        grade_bar::Tiers::of(
            [self.ap, self.fc, self.white_v, self.other],
            (self.total - self.cleared()).max(0),
        )
    }

    pub fn percent(&self) -> String {
        if self.total <= 0 {
            return String::from(DASH);
        }
        format!("{:.1}%", self.cleared() as f64 / self.total as f64 * 100.0)
    }

    pub fn count_text(&self) -> String {
        format!("{}{}{}", self.cleared(), SEP, self.total)
    }

    pub fn full_text(&self) -> String {
        format!("{}{}{}", self.full, SEP, self.chapters)
    }

    pub fn note(&self) -> String {
        format!("共 {} 章 · 收录 {} 张谱面", self.chapters, self.total)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stat(total: i32, played: i32, ap: i32, fc: i32, white_v: i32, other: i32) -> ChapterStat {
        ChapterStat {
            name: String::from("霓虹灯牌"),
            label: String::from("第五章"),
            banner: String::from("Chapter 5 霓虹灯牌"),
            total,
            played,
            ap,
            fc,
            white_v,
            other,
        }
    }

    #[test]
    fn cleared_is_always_the_sum_of_the_four_tiers() {
        let chapters = vec![
            stat(24, 24, 24, 0, 0, 0),
            stat(24, 24, 0, 24, 0, 0),
            stat(24, 20, 1, 4, 10, 5),
            stat(20, 6, 0, 0, 2, 3),
            stat(24, 0, 0, 0, 0, 0),
        ];
        let req = ChapterRequest {
            chapters: chapters.clone(),
            ..ChapterRequest::default()
        };
        for chapter in &chapters {
            assert_eq!(
                chapter.cleared(),
                chapter.ap + chapter.fc + chapter.white_v + chapter.other
            );
            assert!(chapter.cleared() <= chapter.played, "通关数不得超过已玩数");
            assert!(chapter.played <= chapter.total, "已玩数不得超过谱面总数");
            assert_eq!(chapter.tiers().total(), chapter.total);
        }
        let summary = Summary::of(&req);
        assert_eq!(
            summary.cleared(),
            chapters.iter().map(|c| c.cleared()).sum::<i32>()
        );
        assert_eq!(summary.total, 116);
        assert_eq!(summary.played, 74);
        assert!(summary.cleared() <= summary.played && summary.played <= summary.total);
        assert_eq!(summary.full, 2);
        assert_eq!(summary.tiers().total(), summary.total);
        assert_eq!(summary.percent(), "62.9%");
        assert_eq!(summary.full_text(), "2 / 5");
    }

    #[test]
    fn honors_flip_on_complete_chapters() {
        let ap = stat(24, 24, 24, 0, 0, 0);
        let fc = stat(24, 24, 0, 24, 0, 0);
        let full = stat(24, 24, 1, 3, 12, 8);
        assert!(ap.all_ap() && ap.full() && ap.all_fc());
        assert!(!fc.all_ap() && fc.all_fc() && fc.full());
        assert!(!full.all_ap() && !full.all_fc() && full.full());
        assert_eq!(ap.tiers().miss, 0);
        assert_eq!(full.miss(), 0);
    }
}
