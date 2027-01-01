use crate::domain::rks;
use crate::model::{Difficulty, Scored, BEST_SIZE, COUNTED_BEST, COUNTED_PHI, MAX_SCORE};
use crate::rank::feasibility;
use crate::rank::level::{level_of, Level};
use crate::rank::peer_index::{PeerQuery, PeerView};

pub const PUSH_MAX_GAP: f64 = 5.0;

pub const PUSH_MIN_GAIN: f64 = 0.0005;

const PUSH_TIER_LIMITS: [f64; 4] = [0.2, 0.5, 1.0, 3.0];

pub fn tier_gap_limit(tier: i32) -> Option<f64> {
    usize::try_from(tier)
        .ok()
        .and_then(|index| PUSH_TIER_LIMITS.get(index).copied())
}

pub fn tier_of_gap(gap: f64) -> i32 {
    let mut tier = 0;
    for limit in PUSH_TIER_LIMITS {
        if gap <= limit {
            break;
        }
        tier += 1;
    }
    tier
}

#[derive(Clone, Debug, PartialEq)]
pub struct PushCandidate {
    pub index: usize,
    pub song_id: String,
    pub title: String,
    pub difficulty: Difficulty,
    pub constant: f64,
    pub score: i32,
    pub acc: f64,
    pub rks: f64,
    pub target_acc: f64,
    pub gap: f64,
    pub gain: f64,
    pub via_phi: bool,
    pub band: i32,
    pub peer_median: f64,
    pub peer_users: i32,
    pub rate: f64,
    pub reach_rate: f64,
    pub ev: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PushBoard {
    pub candidates: Vec<PushCandidate>,
    pub cutoff: f64,
    pub rks: f64,
    pub step: f64,
    pub out_of_reach: i32,
    pub out_of_reach_phi: i32,
}

pub fn push(scored: &[Scored], limit: usize, peers: &dyn PeerQuery) -> PushBoard {
    let base = rks::rks(scored);
    let rule = rks::PushRule::of(scored, rks::round_up(base));
    let step = rule.step;
    let cutoff = rule.cutoff;
    let level = level_of(scored);
    let phi_floor = rule.phi_floor;
    let ledger = Ledger::of(scored);
    let mut candidates: Vec<PushCandidate> = Vec::new();
    let mut out_of_reach = 0;
    let mut out_of_reach_phi = 0;
    for (index, item) in scored.iter().enumerate() {
        if item.unrecorded() || !item.counted() {
            continue;
        }
        if item.record.score >= MAX_SCORE {
            continue;
        }
        let view = peers.view(item.song_id(), item.difficulty());
        let expected = level.acc_at(item.constant);
        let need = rule.push_acc(item.rks, item.constant, item.acc());
        if item.constant < cutoff {
            let podium = item.constant > phi_floor
                && matches!(need, Some(acc) if acc >= 100.0)
                && feasibility::phi_feasible(view.as_ref(), item.acc(), expected);
            if !podium {
                out_of_reach += 1;
                if item.constant > phi_floor {
                    out_of_reach_phi += 1;
                }
                continue;
            }
        }
        let Some((reach, via_phi)) = reach_of(item, &level, view.as_ref(), need) else {
            continue;
        };
        let gap = reach - item.acc();
        if gap <= 0.0 || gap > PUSH_MAX_GAP {
            continue;
        }
        let prob = match via_phi {
            true => {
                if !feasibility::phi_feasible(view.as_ref(), item.acc(), expected) {
                    continue;
                }
                feasibility::ap_prob(view.as_ref(), expected, Some(item.acc()))
            }
            false => {
                let prob = feasibility::reach_prob(view.as_ref(), reach, expected);
                if !feasibility::reachable(prob, feasibility::MIN_REACH) {
                    continue;
                }
                prob
            }
        };
        let gain = ledger.gain(index, reach) - base;
        if gain < PUSH_MIN_GAIN {
            continue;
        }
        let bonus = feasibility::upside(view.as_ref(), item.acc());
        let mut candidate = PushCandidate {
            index,
            song_id: item.song_id().to_string(),
            title: item.title.clone(),
            difficulty: item.difficulty(),
            constant: item.constant,
            score: item.record.score,
            acc: item.acc(),
            rks: item.rks,
            target_acc: reach,
            gap,
            gain,
            via_phi,
            band: item.constant.trunc() as i32,
            peer_median: 0.0,
            peer_users: 0,
            rate: 0.0,
            reach_rate: prob,
            ev: feasibility::expected(gain, prob, gap, bonus),
        };
        if let Some(view) = view.as_ref() {
            candidate.peer_median = view.median;
            candidate.peer_users = view.users as i32;
            candidate.rate = view.rate(reach);
        }
        candidates.push(candidate);
    }
    candidates.sort_by(|left, right| {
        right
            .ev
            .partial_cmp(&left.ev)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                right
                    .gain
                    .partial_cmp(&left.gain)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| {
                left.gap
                    .partial_cmp(&right.gap)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| {
                right
                    .constant
                    .partial_cmp(&left.constant)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| left.song_id.cmp(&right.song_id))
    });
    if limit > 0 && candidates.len() > limit {
        candidates.truncate(limit);
    }
    PushBoard {
        candidates,
        cutoff,
        rks: base,
        step,
        out_of_reach,
        out_of_reach_phi,
    }
}

fn reach_of(
    item: &Scored,
    level: &Level,
    view: Option<&PeerView>,
    need: Option<f64>,
) -> Option<(f64, bool)> {
    if matches!(need, Some(acc) if acc >= 100.0) {
        return Some((100.0, true));
    }
    let realistic = match view {
        Some(view) if view.median > 0.0 => Some(view.median.min(100.0)),
        _ => level.acc_at(item.constant),
    };
    let reach = match (need, realistic) {
        (Some(need), Some(realistic)) => need.max(realistic),
        (Some(need), None) => need,
        (None, Some(realistic)) => realistic,
        (None, None) => return None,
    };
    Some((reach, false))
}

struct Ledger {
    top_sum: f64,
    cutoff: f64,
    phi: Vec<f64>,
    rks: Vec<f64>,
    constants: Vec<f64>,
    in_top: Vec<bool>,
}

impl Ledger {
    fn of(scored: &[Scored]) -> Self {
        let mut order: Vec<usize> = (0..scored.len())
            .filter(|index| !scored[*index].suspect)
            .collect();
        order.sort_by(|left, right| {
            scored[*right]
                .rks
                .partial_cmp(&scored[*left].rks)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut in_top = vec![false; scored.len()];
        let mut top_sum = 0.0;
        for (position, index) in order.iter().enumerate() {
            if position >= COUNTED_BEST {
                break;
            }
            in_top[*index] = true;
            top_sum += scored[*index].rks;
        }
        let cutoff = order
            .get(COUNTED_BEST - 1)
            .map(|index| scored[*index].rks)
            .unwrap_or_default();
        let mut phi: Vec<f64> = Vec::with_capacity(COUNTED_PHI);
        for index in &order {
            if scored[*index].record.score < MAX_SCORE {
                continue;
            }
            phi.push(scored[*index].rks);
            if phi.len() >= COUNTED_PHI {
                break;
            }
        }
        Self {
            top_sum,
            cutoff,
            phi,
            rks: scored.iter().map(|item| item.rks).collect(),
            constants: scored.iter().map(|item| item.constant).collect(),
            in_top,
        }
    }

    fn next_rks(&self, index: usize, acc: f64) -> f64 {
        match acc >= 100.0 {
            true => self.constants[index],
            false => rks::single_rks(acc, self.constants[index]),
        }
    }

    fn gain(&self, index: usize, acc: f64) -> f64 {
        let mut top = self.top_sum;
        let next_rks = self.next_rks(index, acc);
        if self.in_top[index] {
            top += next_rks - self.rks[index];
        } else if next_rks > self.cutoff {
            top += next_rks - self.cutoff;
        }
        let mut phi = self.phi.clone();
        if acc >= 100.0 {
            phi.push(next_rks);
            phi.sort_by(|left, right| right.partial_cmp(left).unwrap_or(std::cmp::Ordering::Equal));
            phi.truncate(COUNTED_PHI);
        }
        (top + phi.iter().sum::<f64>()) / BEST_SIZE as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::PlayRecord;

    fn scored(constant: f64, acc: f64, score: i32) -> Scored {
        Scored {
            record: PlayRecord {
                song_id: format!("s{constant}"),
                difficulty: Difficulty::In,
                score,
                acc,
                fc: false,
            },
            title: format!("s{constant}"),
            constant,
            known: true,
            rks: rks::single_rks(acc, constant),
            ..Scored::default()
        }
    }

    #[test]
    fn gain_is_total_rks_delta_not_single_chart_delta() {
        let mut records: Vec<Scored> = (0..30)
            .map(|index| scored(15.0 + index as f64 * 0.1, 99.0, 990_000))
            .collect();
        records.push(scored(16.0, 96.0, 960_000));
        let board = push(&records, 0, &());
        let item = board
            .candidates
            .iter()
            .find(|candidate| candidate.song_id == "s16")
            .expect("16.0 那条应该能推");
        let mut hypothetical = records.clone();
        hypothetical[30].record.acc = item.target_acc;
        hypothetical[30].rks = rks::single_rks(item.target_acc, 16.0);
        let expect = rks::rks(&hypothetical) - rks::rks(&records);
        assert!(
            (item.gain - expect).abs() < 1e-12,
            "增益必须是整份 RKS 的差：{} 对 {}",
            item.gain,
            expect
        );
        let single = item.rks - hypothetical[30].rks;
        assert!(
            (item.gain - single).abs() > 1e-6,
            "不该把单曲 RKS 的差当总增量：{} 对 {}",
            item.gain,
            single
        );
        assert!(item.gain < 0.1, "总 RKS 增量不可能这么大：{}", item.gain);
    }

    #[test]
    fn cutoff_uses_whole_score_set() {
        let records: Vec<Scored> = (0..40)
            .map(|index| scored(10.0 + index as f64 * 0.1, 97.0, 970_000))
            .collect();
        let board = push(&records, 0, &());
        let mut ranked: Vec<f64> = records.iter().map(|item| item.rks).collect();
        ranked.sort_by(|left, right| right.partial_cmp(left).unwrap());
        assert!((board.cutoff - ranked[26]).abs() < 1e-9);
    }

    #[test]
    fn tier_limits_follow_go() {
        assert_eq!(tier_of_gap(0.2), 0);
        assert_eq!(tier_of_gap(0.21), 1);
        assert_eq!(tier_of_gap(1.0), 2);
        assert_eq!(tier_of_gap(2.5), 3);
        assert_eq!(tier_of_gap(3.5), 4);
        assert_eq!(tier_gap_limit(3), Some(3.0));
        assert_eq!(tier_gap_limit(4), None);
    }

    #[test]
    fn records_below_cutoff_are_counted_not_listed() {
        let mut records: Vec<Scored> = (0..30)
            .map(|index| scored(16.0 + index as f64 * 0.05, 99.0, 990_000))
            .collect();
        for constant in [16.0, 16.05, 16.1] {
            records.push(scored(constant, 100.0, MAX_SCORE));
        }
        records.push(scored(9.0, 99.0, 990_000));
        let board = push(&records, 0, &());
        assert_eq!(board.out_of_reach, 1, "定数低于计入线的那条只记账");
        assert!(
            board
                .candidates
                .iter()
                .all(|candidate| candidate.constant >= board.cutoff)
        );
    }

    #[test]
    fn candidates_below_display_resolution_are_dropped() {
        let mut records: Vec<Scored> = (0..40)
            .map(|index| scored(15.0, 99.0 - f64::from(index) * 0.0002, 990_000))
            .collect();
        records.push(scored(15.0, 98.99, 989_900));
        let board = push(&records, 0, &());
        assert!(!board.candidates.is_empty(), "这一档本来就该有候选");
        for candidate in &board.candidates {
            assert!(
                candidate.gain >= PUSH_MIN_GAIN,
                "收益低于显示精度的候选不该出现: {}",
                candidate.gain
            );
            assert_ne!(
                format!("{:.3}", candidate.gain),
                "0.000",
                "卡片上写 +0.000 的候选等于没建议"
            );
        }
    }

    struct SingleView {
        song_id: &'static str,
        view: crate::rank::peer_index::PeerView,
    }

    impl PeerQuery for SingleView {
        fn view(&self, song_id: &str, _difficulty: Difficulty) -> Option<crate::rank::peer_index::PeerView> {
            (song_id == self.song_id).then_some(self.view)
        }
    }

    #[test]
    fn low_constant_phi_push_is_included_not_skipped() {
        let mut records: Vec<Scored> = (0..27)
            .map(|index| scored(17.0 - index as f64 * 0.1, 99.0, 990_000))
            .collect();
        for _ in 0..3 {
            records.push(scored(13.0, 100.0, MAX_SCORE));
        }
        records.push(scored(13.5, 98.5, 985_000));
        let mut histo = crate::rank::peer_index::Histo::default();
        for _ in 0..40 {
            histo.add(100.0);
        }
        let peers = SingleView {
            song_id: "s13.5",
            view: histo.view(),
        };
        let board = push(&records, 0, &peers);
        let low = board
            .candidates
            .iter()
            .find(|candidate| candidate.song_id == "s13.5")
            .expect("低于进榜线但高于 P3 底线的良心谱面必须进打满档");
        let floor = rks::phi_floor(&records);
        assert!(
            low.constant < board.cutoff && low.constant > floor,
            "夹具必须落在进榜线以下、P3 底线以上: {} / {} / {floor}",
            low.constant,
            board.cutoff
        );
        assert!(low.via_phi && (low.target_acc - 100.0).abs() < 1e-9);
        assert_eq!(board.out_of_reach_phi, 0, "真能 AP 冲 P3 的不得再被记成略过");
    }

    #[test]
    fn gain_floor_sits_below_the_third_decimal() {
        let floor = PUSH_MIN_GAIN;
        assert!(floor > 0.0 && floor <= 0.001, "地板要落在第三位小数的精度里");
        assert_eq!(format!("{:.3}", floor / 2.0), "0.000", "地板的一半不该显示成收益");
    }

    #[test]
    fn suggestions_only_cover_charts_that_really_raise_rks() {
        let mut records: Vec<Scored> = (0..27)
            .map(|index| scored(15.0 - index as f64 * 0.1, 97.0, 970_000))
            .collect();
        for constant in [15.2, 15.4, 15.6] {
            records.push(scored(constant, 100.0, MAX_SCORE));
        }
        records.push(scored(14.0, 97.0, 970_000));
        records.push(scored(15.05, 99.99, 999_900));
        records.push(scored(13.0, 93.0, 930_000));
        records.push(scored(15.8, 99.99, 999_900));

        let mut histo = crate::rank::peer_index::Histo::default();
        for _ in 0..40 {
            histo.add(96.0);
        }
        let prior = SingleView {
            song_id: "s14",
            view: histo.view(),
        };
        let rule = rks::PushRule::of(&records, rks::round_up(rks::rks(&records)));
        let board = push(&records, 0, &prior);
        let target = |constant: f64| {
            board
                .candidates
                .iter()
                .find(|candidate| (candidate.constant - constant).abs() < 1e-9)
                .map(|candidate| (candidate.target_acc, candidate.via_phi))
        };

        let inside = rule.push_acc(records[30].rks, 14.0, 97.0).expect("榜内必须可推");
        let enter = rule.enter_acc(14.0).expect("进榜线也算得出来");
        assert!(inside > enter, "榜内门槛必须按自身 rks 起算: {inside} 对 {enter}");
        let got = target(14.0).expect("榜内可推的谱面必须进候选");
        assert!(
            (got.0 - inside).abs() < 1e-9 && !got.1,
            "榜内目标必须是单一真源门槛，不能停在人群中位数: {got:?} 对 {inside}"
        );

        assert!(rule.push_acc(records[31].rks, 15.05, 99.99).is_none());
        assert_eq!(target(15.05), None, "打满也涨不动的谱面必须被拦截");
        assert!(target(13.0).is_some(), "榜外潜力谱面必须进候选");
        assert_eq!(target(15.8), Some((100.0, true)), "P3 冲榜是合法目标");

        let base = rks::rks(&records);
        for candidate in &board.candidates {
            let mut hypothetical = records.clone();
            hypothetical[candidate.index].record.acc = candidate.target_acc;
            hypothetical[candidate.index].rks =
                rks::single_rks(candidate.target_acc, candidate.constant);
            if candidate.target_acc >= 100.0 {
                hypothetical[candidate.index].record.score = MAX_SCORE;
            }
            let gain = rks::rks(&hypothetical) - base;
            assert!(
                gain >= PUSH_MIN_GAIN,
                "{} 的目标 {} 涨不动: {gain}",
                candidate.song_id,
                candidate.target_acc
            );
        }
    }
}
