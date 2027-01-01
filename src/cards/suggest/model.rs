use chrono::{TimeZone, Utc};

use crate::cards::player::Player;
use crate::rank::push::{tier_gap_limit, tier_of_gap};

pub const PHI_ACC: f64 = 100.0;

pub const EPS: f64 = 1e-9;

pub const GROUP_PHI: &str = "打满 φ";

pub const GROUP_ENTRY: &str = "未游玩进榜";

pub const FILTER_ALL: &str = "全部定数";

pub const SUBTITLE_ORDER: &str = "结合全服同水平达成率优选排序";

pub const SUBTITLE_ALL: &str = "全曲库检索";

pub const LABEL_CANDIDATES: &str = "候选谱面";

pub const LABEL_CUTOFF: &str = "B27 进榜线";

pub const LABEL_FLOOR: &str = "P3 底线";

pub const LABEL_MAX_GAIN: &str = "单曲最高收益";

pub const FLOOR_OPEN: &str = "未满编";

pub const SEP: &str = " · ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathTag {
    BoostP3,
    BoardPush,
    NewEntry,
}

impl PathTag {
    pub fn text(self) -> &'static str {
        match self {
            Self::BoostP3 => "可顶 P3",
            Self::BoardPush => "B27 提分",
            Self::NewEntry => "新进 B27",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Mute,
    Arrow,
    Ice,
    Gold,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SuggestKind {
    PhiPush {
        current_acc: f64,
        gap: f64,
        boosts_p3: bool,
    },
    AccPush {
        current_acc: f64,
        target_acc: f64,
        gap: f64,
    },
    UnplayedEntry {
        required_acc: f64,
        via_phi: bool,
        peer_acc: Option<f64>,
    },
}

impl SuggestKind {
    pub fn phi_push(current_acc: f64, boosts_p3: bool) -> Option<Self> {
        if current_acc <= 0.0 || current_acc >= PHI_ACC {
            return None;
        }
        let gap = exact(PHI_ACC - current_acc)?;
        Some(Self::PhiPush {
            current_acc,
            gap,
            boosts_p3,
        })
    }

    pub fn acc_push(current_acc: f64, target_acc: f64) -> Option<Self> {
        if !(0.0..=PHI_ACC).contains(&current_acc) || !(0.0..=PHI_ACC).contains(&target_acc) {
            return None;
        }
        if target_acc <= current_acc {
            return None;
        }
        Some(Self::AccPush {
            current_acc,
            target_acc,
            gap: target_acc - current_acc,
        })
    }

    pub fn entry(required_acc: f64, via_phi: bool, peer_acc: Option<f64>) -> Option<Self> {
        if !(0.0..=PHI_ACC).contains(&required_acc) || required_acc <= 0.0 {
            return None;
        }
        if let Some(peer) = peer_acc {
            if !(0.0..=PHI_ACC).contains(&peer) || peer <= 0.0 {
                return None;
            }
        }
        Some(Self::UnplayedEntry {
            required_acc,
            via_phi,
            peer_acc,
        })
    }

    pub fn gap(&self) -> f64 {
        match self {
            Self::PhiPush { gap, .. } | Self::AccPush { gap, .. } => *gap,
            Self::UnplayedEntry { .. } => 0.0,
        }
    }

    pub fn action(&self) -> Vec<(String, Tone)> {
        match self {
            Self::PhiPush { current_acc, .. } => vec![
                (acc2(*current_acc), Tone::Mute),
                (String::from(" → "), Tone::Arrow),
                (acc2(PHI_ACC), Tone::Gold),
            ],
            Self::AccPush {
                current_acc,
                target_acc,
                ..
            } => vec![
                (acc2(*current_acc), Tone::Mute),
                (String::from(" → "), Tone::Arrow),
                (acc2(*target_acc), Tone::Ice),
            ],
            Self::UnplayedEntry {
                required_acc,
                via_phi,
                ..
            } => match via_phi {
                true => vec![(String::from("需打满 φ"), Tone::Gold)],
                false => vec![(format!("需 {}", acc2(*required_acc)), Tone::Ice)],
            },
        }
    }

    pub fn side(&self) -> Option<String> {
        match self {
            Self::PhiPush { gap, .. } => Some(format!("差 {}", acc2(*gap))),
            Self::AccPush { gap, .. } => Some(format!("+{}", acc2(*gap))),
            Self::UnplayedEntry { peer_acc, .. } => {
                peer_acc.map(|peer| format!("同段均 {}", acc2(peer)))
            }
        }
    }
}

fn exact(value: f64) -> Option<f64> {
    if !value.is_finite() || value <= 0.0 {
        return None;
    }
    Some(value)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub song_id: String,
    pub title: String,
    pub diff: String,
    pub constant: f64,
    pub gain: f64,
    pub kind: SuggestKind,
}

impl Card {
    pub fn path(&self) -> PathTag {
        match self.kind {
            SuggestKind::PhiPush { boosts_p3: true, .. } => PathTag::BoostP3,
            SuggestKind::PhiPush { .. } | SuggestKind::AccPush { .. } => PathTag::BoardPush,
            SuggestKind::UnplayedEntry { .. } => PathTag::NewEntry,
        }
    }

    pub fn tier(&self) -> Option<i32> {
        match self.kind {
            SuggestKind::AccPush { gap, .. } => Some(tier_of_gap(gap)),
            _ => None,
        }
    }

    pub fn unplayed(&self) -> bool {
        matches!(self.kind, SuggestKind::UnplayedEntry { .. })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub label: String,
    pub cards: Vec<Card>,
}

impl Group {
    pub fn meta(&self) -> String {
        format!("{} 首", self.cards.len())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Summary {
    pub candidates: i32,
    pub cutoff: f64,
    pub phi_floor: f64,
    pub max_gain: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Request {
    pub player: Player,
    pub backdrop: String,
    pub filter: String,
    pub cards: Vec<Card>,
    pub cutoff: f64,
    pub phi_floor: f64,
    pub note: String,
    pub created_at: i64,
}

impl Request {
    pub fn summary(&self) -> Summary {
        let max_gain = self
            .cards
            .iter()
            .map(|card| card.gain)
            .fold(0.0_f64, f64::max);
        Summary {
            candidates: self.cards.len() as i32,
            cutoff: self.cutoff,
            phi_floor: self.phi_floor,
            max_gain,
        }
    }

    pub fn groups(&self) -> Vec<Group> {
        let mut out: Vec<Group> = Vec::new();
        let phi: Vec<Card> = self
            .cards
            .iter()
            .filter(|card| matches!(card.kind, SuggestKind::PhiPush { .. }))
            .cloned()
            .collect();
        if !phi.is_empty() {
            out.push(Group {
                label: String::from(GROUP_PHI),
                cards: phi,
            });
        }
        let tiers = tier_bounds();
        for (index, label) in tiers.iter().enumerate() {
            let cards: Vec<Card> = self
                .cards
                .iter()
                .filter(|card| card.tier() == Some(index as i32))
                .cloned()
                .collect();
            if !cards.is_empty() {
                out.push(Group {
                    label: label.clone(),
                    cards,
                });
            }
        }
        let entry: Vec<Card> = self
            .cards
            .iter()
            .filter(|card| card.unplayed())
            .cloned()
            .collect();
        if !entry.is_empty() {
            out.push(Group {
                label: String::from(GROUP_ENTRY),
                cards: entry,
            });
        }
        out
    }

    pub fn subtitle(&self) -> String {
        let head = match self.filter.trim().is_empty() || self.filter == FILTER_ALL {
            true => String::from(SUBTITLE_ALL),
            false => self.filter.clone(),
        };
        format!("{head}{SEP}{SUBTITLE_ORDER}")
    }

    pub fn footer_note(&self) -> String {
        match self.note.trim().is_empty() {
            true => created_text(self.created_at),
            false => self.note.clone(),
        }
    }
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

pub fn tier_bounds() -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(5);
    let mut previous: Option<f64> = None;
    for tier in 0..=5 {
        match tier_gap_limit(tier) {
            Some(limit) => {
                out.push(format!("ACC 差 ≤ {limit:.2}%"));
                previous = Some(limit);
            }
            None => {
                match previous {
                    Some(limit) if out.len() < 5 => {
                        out.push(format!("ACC 差 > {limit:.2}%"));
                    }
                    _ => break,
                }
                break;
            }
        }
    }
    out
}

pub fn acc2(value: f64) -> String {
    format!("{value:.2}%")
}

pub fn gain_text(gain: f64) -> String {
    format!("RKS +{gain:.3}")
}

pub fn gain_short(gain: f64) -> String {
    format!("+{gain:.3}")
}

pub fn cutoff_text(cutoff: f64) -> String {
    format!("{cutoff:.4}")
}

pub fn floor_text(phi_floor: f64) -> String {
    match phi_floor > 0.0 {
        true => format!("{phi_floor:.4}"),
        false => String::from(FLOOR_OPEN),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rank::push::tier_gap_limit;

    fn card(song: &str, gain: f64, kind: SuggestKind) -> Card {
        Card {
            song_id: song.to_string(),
            title: song.to_string(),
            diff: String::from("IN"),
            constant: 15.8,
            gain,
            kind,
        }
    }

    fn fixture() -> Request {
        let mut cards: Vec<Card> = Vec::new();
        cards.push(card(
            "phi",
            0.0121,
            SuggestKind::phi_push(99.4, true).expect("打满候选"),
        ));
        for (index, acc) in [98.4_f64, 98.0, 97.2].iter().enumerate() {
            let target = acc + [0.15, 0.35, 0.85][index];
            cards.push(card(
                &format!("push{index}"),
                0.009 - index as f64 * 0.001,
                SuggestKind::acc_push(*acc, target).expect("提准候选"),
            ));
        }
        cards.push(card(
            "entry",
            0.0131,
            SuggestKind::entry(98.62, false, Some(99.1)).expect("进榜候选"),
        ));
        Request {
            player: Player::default(),
            backdrop: String::from("song"),
            filter: String::from("定数 15.4–16.0 · IN"),
            cards,
            cutoff: 15.1042,
            phi_floor: 15.02,
            note: String::new(),
            created_at: 1_760_486_400,
        }
    }

    #[test]
    fn summary_never_undersells_the_best_card() {
        let req = fixture();
        let summary = req.summary();
        let best = req
            .cards
            .iter()
            .map(|card| card.gain)
            .fold(f64::MIN, f64::max);
        assert!(
            summary.max_gain >= best - EPS,
            "顶栏最高收益 {} 不得小于任何卡片 {}",
            summary.max_gain,
            best
        );
        assert_eq!(summary.max_gain, best);
        assert_eq!(summary.candidates, req.cards.len() as i32);
        assert_eq!(cutoff_text(summary.cutoff), "15.1042");
        assert_eq!(floor_text(summary.phi_floor), "15.0200");
        assert_eq!(floor_text(0.0), FLOOR_OPEN);
    }

    #[test]
    fn every_card_kind_keeps_its_own_arithmetic() {
        let req = fixture();
        for card in &req.cards {
            match card.kind {
                SuggestKind::PhiPush {
                    current_acc, gap, ..
                } => {
                    assert!(
                        (gap - (PHI_ACC - current_acc)).abs() < EPS,
                        "打满缺口必须是 100 - 现状: {gap} 对 {current_acc}"
                    );
                    assert_eq!(card.path().text(), "可顶 P3");
                }
                SuggestKind::AccPush {
                    current_acc,
                    target_acc,
                    gap,
                } => {
                    assert!(target_acc > current_acc, "目标必须高于现状");
                    assert!((gap - (target_acc - current_acc)).abs() < EPS);
                    let tier = card.tier().expect("提准卡片必须有档位");
                    let limit = tier_gap_limit(tier).expect("档位必须有上限");
                    assert!(
                        gap <= limit + EPS,
                        "档位 {} 的上限是 {}，实际 {}",
                        tier,
                        limit,
                        gap
                    );
                    if tier > 0 {
                        let lower = tier_gap_limit(tier - 1).expect("上一档必须有上限");
                        assert!(gap > lower, "档 {} 的缺口 {} 必须超过上一档 {}", tier, gap, lower);
                    }
                }
                SuggestKind::UnplayedEntry {
                    required_acc,
                    peer_acc,
                    ..
                } => {
                    assert!(required_acc > 0.0 && required_acc <= PHI_ACC);
                    assert!(peer_acc.map(|peer| peer > 0.0).unwrap_or(true));
                    assert!(card.kind.side().map(|text| !text.contains('-')).unwrap_or(true));
                }
            }
            assert!(
                SuggestKind::phi_push(100.0, false).is_none()
                    && SuggestKind::phi_push(0.0, false).is_none(),
                "非法现状必须构造失败"
            );
            assert!(
                SuggestKind::acc_push(99.5, 99.5).is_none()
                    && SuggestKind::acc_push(99.5, 99.0).is_none(),
                "目标不高于现状必须构造失败"
            );
            assert!(
                SuggestKind::entry(0.0, false, None).is_none()
                    && SuggestKind::entry(98.0, false, Some(0.0)).is_none(),
                "进榜要求与参考值必须为正"
            );
        }
    }

    #[test]
    fn groups_are_ordered_and_never_empty() {
        let req = fixture();
        let groups = req.groups();
        assert_eq!(groups[0].label, GROUP_PHI);
        assert_eq!(groups[groups.len() - 1].label, GROUP_ENTRY);
        assert!(groups.iter().all(|group| !group.cards.is_empty()));
        let labels: Vec<&str> = groups.iter().map(|group| group.label.as_str()).collect();
        assert_eq!(
            labels,
            vec![
                "打满 φ",
                "ACC 差 ≤ 0.20%",
                "ACC 差 ≤ 0.50%",
                "ACC 差 ≤ 1.00%",
                "未游玩进榜"
            ]
        );
        let bounds = tier_bounds();
        assert_eq!(bounds[0], "ACC 差 ≤ 0.20%");
        assert_eq!(bounds[1], "ACC 差 ≤ 0.50%");
        assert_eq!(bounds[2], "ACC 差 ≤ 1.00%");
        assert_eq!(bounds[3], "ACC 差 ≤ 3.00%");
        assert_eq!(bounds[4], "ACC 差 > 3.00%");
        for group in &groups {
            for card in &group.cards {
                if let Some(tier) = card.tier() {
                    assert_eq!(group.label, bounds[tier as usize]);
                }
            }
        }
    }

    #[test]
    fn subtitle_never_falls_back_to_a_manual() {
        let mut req = fixture();
        assert_eq!(req.subtitle(), "定数 15.4–16.0 · IN · 结合全服同水平达成率优选排序");
        req.filter = String::from(FILTER_ALL);
        assert_eq!(req.subtitle(), "全曲库检索 · 结合全服同水平达成率优选排序");
        req.filter = String::new();
        assert_eq!(req.subtitle(), "全曲库检索 · 结合全服同水平达成率优选排序");
        assert_eq!(gain_text(0.0212), "RKS +0.021");
        assert_eq!(gain_short(0.0212), "+0.021");
        assert_eq!(req.footer_note(), "Created At 2025-10-15 00:00");
        let mut noted = req.clone();
        noted.note = String::from("已略过 36 首低于进榜线谱面（含 7 首可 AP 冲 P3）");
        assert_eq!(noted.footer_note(), noted.note);
    }

    #[test]
    fn action_and_side_never_contradict() {
        let phi = SuggestKind::phi_push(98.12, false).expect("打满");
        let text: String = phi.action().into_iter().map(|(part, _)| part).collect();
        assert_eq!(text, "98.12% → 100.00%");
        assert_eq!(phi.side().as_deref(), Some("差 1.88%"));
        let push = SuggestKind::acc_push(98.12, 98.30).expect("提准");
        let text: String = push.action().into_iter().map(|(part, _)| part).collect();
        assert_eq!(text, "98.12% → 98.30%");
        assert_eq!(push.side().as_deref(), Some("+0.18%"));
        let entry = SuggestKind::entry(98.62, false, Some(99.1)).expect("进榜");
        let text: String = entry.action().into_iter().map(|(part, _)| part).collect();
        assert_eq!(text, "需 98.62%");
        assert_eq!(entry.side().as_deref(), Some("同段均 99.10%"));
        let phi_entry = SuggestKind::entry(100.0, true, None).expect("进榜打满");
        let text: String = phi_entry.action().into_iter().map(|(part, _)| part).collect();
        assert_eq!(text, "需打满 φ");
        assert_eq!(phi_entry.side(), None);
    }
}
