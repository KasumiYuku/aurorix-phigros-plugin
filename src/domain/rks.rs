use std::collections::BTreeMap;

use crate::domain::catalog::Catalog;
use crate::model::{
    Grade, PlayRecord, Scored, BEST_SIZE, COUNTED_BEST, COUNTED_PHI, MAX_CHALLENGE_COLOR, MAX_SCORE,
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Theory {
    pub rks: f64,
    pub challenge: i64,
}

pub fn theory_of(catalog: &Catalog) -> Theory {
    let mut scored: Vec<Scored> = Vec::new();
    let mut levels: BTreeMap<&str, i32> = BTreeMap::new();
    for (song, difficulty, chart) in catalog.rks_charts() {
        let mut item = Scored {
            constant: chart.constant,
            known: true,
            grade: Grade::Phi,
            notes: chart.notes.combo(),
            ..Scored::default()
        };
        item.record = PlayRecord {
            song_id: song.id.clone(),
            difficulty,
            score: MAX_SCORE,
            acc: 100.0,
            fc: true,
        };
        item.rks = single_rks(100.0, chart.constant);
        scored.push(item);
        let level = chart.constant.trunc() as i32;
        levels
            .entry(song.id.as_str())
            .and_modify(|best| *best = (*best).max(level))
            .or_insert(level);
    }
    let mut best_levels: Vec<i32> = levels.into_values().collect();
    best_levels.sort_by(|left, right| right.cmp(left));
    let total: i32 = best_levels.iter().take(3).sum();
    let challenge = match total > 0 {
        true => i64::from(MAX_CHALLENGE_COLOR) * 100 + i64::from(total),
        false => 0,
    };
    Theory {
        rks: rks(&scored),
        challenge,
    }
}

pub fn single_rks(acc: f64, constant: f64) -> f64 {
    if (acc - 100.0).abs() <= f64::EPSILON {
        return constant;
    }
    if acc < 70.0 {
        return 0.0;
    }
    let k = (acc - 55.0) / 45.0;
    constant * k * k
}

pub fn rks(records: &[Scored]) -> f64 {
    let mut ranked: Vec<&Scored> = records.iter().filter(|item| item.counted()).collect();
    ranked.sort_by(|a, b| {
        b.rks
            .partial_cmp(&a.rks)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut sum = 0.0;
    for item in ranked.iter().take(COUNTED_BEST) {
        sum += item.rks;
    }
    let mut bonus = 0;
    for item in &ranked {
        if item.record.score < MAX_SCORE {
            continue;
        }
        sum += item.rks;
        bonus += 1;
        if bonus >= COUNTED_PHI {
            break;
        }
    }
    sum / BEST_SIZE as f64
}

pub fn cutoff(records: &[Scored]) -> f64 {
    let mut counted: Vec<f64> = records
        .iter()
        .filter(|item| item.counted() && !item.unrecorded())
        .map(|item| item.rks)
        .collect();
    counted.sort_by(|left, right| right.partial_cmp(left).unwrap_or(std::cmp::Ordering::Equal));
    counted.get(COUNTED_BEST - 1).copied().unwrap_or_default()
}

pub fn phi_floor(records: &[Scored]) -> f64 {
    let mut constants: Vec<f64> = records
        .iter()
        .filter(|item| item.record.score >= MAX_SCORE)
        .map(|item| item.constant)
        .collect();
    if constants.len() < COUNTED_PHI {
        return 0.0;
    }
    constants.sort_by(|left, right| right.partial_cmp(left).unwrap_or(std::cmp::Ordering::Equal));
    constants[COUNTED_PHI - 1]
}

pub fn required_acc(target: f64, constant: f64) -> Option<f64> {
    if constant <= 0.0 || target <= 0.0 {
        return None;
    }
    let acc = 45.0 * (target / constant).sqrt() + 55.0;
    if acc >= 100.0 {
        return None;
    }
    Some(acc)
}

pub fn board_count(size: usize) -> usize {
    let count = size.saturating_sub(COUNTED_PHI);
    count.max(1)
}

pub fn overflow_shown(size: usize) -> usize {
    if size > BEST_SIZE {
        0
    } else {
        6
    }
}

pub fn one_good_score(notes: i32) -> i32 {
    if notes < 2 {
        return 0;
    }
    let notes = i64::from(notes);
    let den = 20 * notes;
    let weighted = 20 * (notes - 1) + 13;
    let num = 900_000 * weighted + 2_000_000 * notes;
    ((num + den / 2) / den) as i32
}

pub fn just_one_good(score: i32, notes: i32) -> bool {
    let target = one_good_score(notes);
    if target <= 0 || score <= 0 {
        return false;
    }
    (score - target).abs() <= 2
}

pub fn round_up(official: f64) -> f64 {
    let mut delta = ((official * 100.0) as i64) as f64 / 100.0 + 0.005 - official;
    if delta < 0.0 {
        delta += 0.01;
    }
    delta
}

pub struct PushRule {
    pub step: f64,
    pub cutoff: f64,
    pub phi_floor: f64,
}

pub const PUSH_EPS: f64 = 1e-9;

impl PushRule {
    pub fn of(records: &[Scored], round: f64) -> Self {
        Self {
            step: round * BEST_SIZE as f64,
            cutoff: cutoff(records),
            phi_floor: phi_floor(records),
        }
    }

    pub fn round(records: &[Scored], official: f64) -> Self {
        Self::of(records, round_up(official))
    }

    pub fn target_rks(&self, own: f64) -> f64 {
        own.max(self.cutoff) + self.step
    }

    pub fn enter_acc(&self, constant: f64) -> Option<f64> {
        required_acc(self.cutoff + self.step, constant)
    }

    pub fn push_acc(&self, own: f64, constant: f64, acc: f64) -> Option<f64> {
        if acc >= 100.0 || constant <= 0.0 {
            return None;
        }
        if let Some(need) = required_acc(self.target_rks(own), constant) {
            return (need > acc).then_some(need);
        }
        (self.ap_gain(own, constant) + PUSH_EPS >= self.step).then_some(100.0)
    }

    fn ap_gain(&self, own: f64, constant: f64) -> f64 {
        let board = if own > self.cutoff {
            constant - own
        } else {
            (constant - self.cutoff).max(0.0)
        };
        let podium = if self.phi_floor > 0.0 {
            (constant - self.phi_floor).max(0.0)
        } else {
            constant
        };
        (board + podium).max(0.0)
    }
}

pub fn suggest(top: &mut [Scored], rule: &PushRule) {
    for item in top.iter_mut() {
        if !item.known || item.record.score >= MAX_SCORE {
            continue;
        }
        match rule.push_acc(item.rks, item.constant, item.acc()) {
            Some(acc) => {
                item.suggest = acc;
                item.suggest_ok = true;
            }
            None => {
                item.suggest = 0.0;
                item.suggest_ok = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Difficulty, PlayRecord};

    fn scored(acc: f64, constant: f64, score: i32) -> Scored {
        Scored {
            record: PlayRecord {
                song_id: String::from("s"),
                difficulty: Difficulty::In,
                score,
                acc,
                fc: false,
            },
            constant,
            known: true,
            rks: single_rks(acc, constant),
            ..Scored::default()
        }
    }

    #[test]
    fn single_rks_matches_go() {
        assert_eq!(single_rks(100.0, 16.5), 16.5);
        assert_eq!(single_rks(69.99, 16.5), 0.0);
        let value = single_rks(98.0, 16.0);
        let expect = 16.0 * ((98.0 - 55.0) / 45.0_f64).powi(2);
        assert!((value - expect).abs() < 1e-12);
        assert!((single_rks(96.0, 14.0) - 14.0 * (41.0_f64 / 45.0).powi(2)).abs() < 1e-12);
    }

    #[test]
    fn rks_sums_top_27_plus_3_phi_over_30() {
        let mut records: Vec<Scored> = (0..40)
            .map(|index| scored(98.0, 1.0 + index as f64 * 0.1, 990_000))
            .collect();
        records.push(scored(100.0, 16.0, MAX_SCORE));
        let value = rks(&records);
        let mut rks_all: Vec<f64> = records.iter().map(|item| item.rks).collect();
        rks_all.sort_by(|a, b| b.partial_cmp(a).unwrap());
        let expect: f64 = rks_all.iter().take(27).sum::<f64>() + 16.0;
        assert!((value - expect / 30.0).abs() < 1e-12);
    }

    #[test]
    fn board_counts_match_go() {
        assert_eq!(board_count(30), 27);
        assert_eq!(board_count(50), 47);
        assert_eq!(overflow_shown(30), 6);
        assert_eq!(overflow_shown(50), 0);
    }

    #[test]
    fn one_good_threshold_is_round_half_up() {
        assert_eq!(one_good_score(1), 0);
        assert_eq!(one_good_score(1000), 999_685);
        assert!(just_one_good(999_685, 1000));
        assert!(just_one_good(999_687, 1000));
        assert!(!just_one_good(999_690, 1000));
    }

    #[test]
    fn round_up_targets_the_next_hundredth() {
        assert!((round_up(12.3456) - 0.0094).abs() < 1e-9);
        assert!((round_up(12.34) - 0.005).abs() < 1e-9);
    }

    #[test]
    fn required_acc_inverts_single_rks() {
        let acc = required_acc(single_rks(97.0, 15.0), 15.0).unwrap();
        assert!((acc - 97.0).abs() < 1e-9);
        assert!(required_acc(99.0, 1.0).is_none());
    }
    fn ladder(count: usize, top: f64, acc: f64) -> Vec<Scored> {
        (0..count)
            .map(|index| scored(acc, top - index as f64 * 0.1, 990_000))
            .collect()
    }

    #[test]
    fn push_rule_covers_board_outside_and_podium() {
        let mut board = ladder(27, 16.0, 98.0);
        let rule = PushRule::of(&board, 0.005);
        assert!(
            (rule.cutoff - single_rks(98.0, 13.4)).abs() < 1e-12,
            "进榜线取第 27 名"
        );
        assert_eq!(rule.phi_floor, 0.0, "没有 AP 就没有 P3 底线");
        assert_eq!(
            rule.push_acc(0.99, 1.0, 99.9),
            Some(100.0),
            "P3 空槽时低定数打满也能补一格"
        );
        for constant in [15.2, 15.4, 15.6] {
            board.push(scored(100.0, constant, MAX_SCORE));
        }
        let rule = PushRule::of(&board, 0.005);
        assert!(
            (rule.phi_floor - 15.2).abs() < 1e-12,
            "P3 满编后底线取第三名定数"
        );

        let inside = &board[0];
        let expect = required_acc(inside.rks + rule.step, inside.constant).unwrap();
        let got = rule
            .push_acc(inside.rks, inside.constant, inside.acc())
            .unwrap();
        assert!(
            (got - expect).abs() < 1e-12 && got > inside.acc(),
            "榜内按自身 rks 起算"
        );

        let outside = scored(95.0, 13.0, 950_000);
        assert!(outside.rks < rule.cutoff, "这张必须在榜外");
        let need = rule
            .push_acc(outside.rks, outside.constant, outside.acc())
            .unwrap();
        let floor_line = required_acc(rule.cutoff + rule.step, 13.0).unwrap();
        assert!((need - floor_line).abs() < 1e-12, "榜外按进榜线起算");
        assert!(
            (need - required_acc(outside.rks + rule.step, 13.0).unwrap()).abs() > 0.5,
            "不能拿自身 rks 冒充进榜线"
        );

        let podium = scored(99.95, 16.2, 999_500);
        assert_eq!(
            rule.push_acc(podium.rks, podium.constant, podium.acc()),
            Some(100.0),
            "曲线推不动但打满能进 P3，100% 就是合法目标"
        );

        let low = scored(99.9, 1.0, 999_000);
        assert_eq!(
            rule.push_acc(low.rks, 1.0, low.acc()),
            None,
            "低定数打满也抬不动"
        );
    }

    #[test]
    fn push_acc_never_falls_back_to_the_floor_line() {
        let mut board = ladder(27, 16.0, 98.0);
        for constant in [15.2, 15.4, 15.6] {
            board.push(scored(100.0, constant, MAX_SCORE));
        }
        let rule = PushRule::of(&board, 0.005);
        assert!((rule.phi_floor - 15.2).abs() < 1e-12, "P3 底线取第三名定数");

        let stuck = scored(99.99, 15.0, 999_900);
        assert!(
            required_acc(rule.cutoff + rule.step, 15.0).is_some(),
            "旧实现会算出这个假目标"
        );
        assert_eq!(
            rule.push_acc(stuck.rks, stuck.constant, stuck.acc()),
            None,
            "榜内推不动又进不了 P3，必须返回 None"
        );
        assert_eq!(rule.push_acc(15.2, 15.2, 100.0), None, "已 AP 没有目标");

        let partial = PushRule::of(&board[..5], 0.005);
        assert_eq!(partial.cutoff, 0.0, "未满编没有进榜线");
        assert_eq!(partial.phi_floor, 0.0, "P3 未满编没有底线");
        assert_eq!(
            partial.push_acc(0.0, 15.0, 0.0),
            required_acc(partial.step, 15.0),
            "未满编任何新谱都直接吃空槽"
        );
    }
}
