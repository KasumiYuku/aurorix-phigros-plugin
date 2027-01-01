use crate::rank::peer_index::PeerView;

pub const PRIOR_STRENGTH: f64 = 10.0;

pub const MIN_REACH: f64 = 0.02;

pub const MIN_PHI: f64 = 0.02;

pub const MIN_ENTRY: f64 = 0.05;

pub const ACC_CLOSE: f64 = 99.0;

pub const PHI_FREE: f64 = 0.25;

pub const PRIOR_HIT: f64 = 0.85;

pub const PRIOR_SCALE: f64 = 0.6;

pub const PRIOR_FLOOR: f64 = 0.01;

pub const GAP_SCALE: f64 = 2.5;

pub const UPSIDE_SPAN: f64 = 1.0;

pub const UPSIDE_BONUS: f64 = 0.12;

pub const EV_POWER: f64 = 1.0;

pub fn smoothed(hits: f64, users: f64, prior: f64) -> f64 {
    let prior = prior.clamp(0.0, 1.0);
    if users <= 0.0 {
        return prior;
    }
    ((hits + PRIOR_STRENGTH * prior) / (users + PRIOR_STRENGTH)).clamp(0.0, 1.0)
}

pub fn prior_reach(target: f64, expected: Option<f64>) -> f64 {
    let Some(expected) = expected else {
        return 0.5;
    };
    let delta = target - expected;
    if delta <= 0.0 {
        return PRIOR_HIT;
    }
    (PRIOR_HIT * (-delta / PRIOR_SCALE).exp()).max(PRIOR_FLOOR)
}

pub fn reach_prob(peer: Option<&PeerView>, target: f64, expected: Option<f64>) -> f64 {
    let prior = prior_reach(target, expected);
    match peer {
        Some(view) => smoothed(view.users * view.rate(target), view.users, prior),
        None => prior,
    }
}

pub fn ap_prob(peer: Option<&PeerView>, expected: Option<f64>, own: Option<f64>) -> f64 {
    let anchor = match (expected, own) {
        (Some(expected), Some(own)) => Some(expected.max(own)),
        (Some(expected), None) => Some(expected),
        (None, Some(own)) => Some(own),
        (None, None) => None,
    };
    let prior = prior_reach(100.0, anchor);
    match peer {
        Some(view) => smoothed(view.users * view.ap_rate, view.users, prior),
        None => prior,
    }
}

pub fn phi_feasible(peer: Option<&PeerView>, acc: f64, expected: Option<f64>) -> bool {
    let prob = ap_prob(peer, expected, Some(acc));
    (acc >= ACC_CLOSE || prob >= PHI_FREE) && prob >= MIN_PHI
}

pub fn reachable(prob: f64, floor: f64) -> bool {
    prob >= floor
}

pub fn upside(peer: Option<&PeerView>, acc: f64) -> f64 {
    match peer {
        Some(view) if view.median > 0.0 => ((view.median - acc) / UPSIDE_SPAN).clamp(0.0, 1.0),
        _ => 0.0,
    }
}

pub fn effort(gap: f64, upside: f64) -> f64 {
    let cost = (-gap.max(0.0) / GAP_SCALE).exp();
    (cost * (1.0 + UPSIDE_BONUS * upside)).clamp(0.05, 2.0)
}

pub fn expected(gain: f64, prob: f64, gap: f64, upside: f64) -> f64 {
    gain * prob.clamp(0.0, 1.0).powf(EV_POWER) * effort(gap, upside)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rank::peer_index::{bin_of, Histo};

    fn view(samples: &[(f64, u32)]) -> PeerView {
        let mut histo = Histo::default();
        for (acc, count) in samples {
            histo.add_bin(bin_of(*acc), *count);
        }
        histo.view()
    }

    #[test]
    fn blind_push_against_a_ceiling_is_blocked() {
        let mut samples: Vec<(f64, u32)> = vec![(95.0, 990)];
        samples.push((99.1, 3));
        samples.push((99.5, 2));
        samples.push((100.0, 1));
        let peer = view(&samples);
        assert!(peer.available());
        let prob = reach_prob(Some(&peer), 99.1, Some(95.0));
        assert!(
            !reachable(prob, MIN_REACH),
            "同水平 99.1% 达标率 < 1% 的粪谱必须被拦截: {prob}"
        );
        let fat = reach_prob(Some(&peer), 95.0, Some(95.0));
        assert!(reachable(fat, MIN_REACH), "曲线内的目标必须放行: {fat}");
        let smoothed_single = smoothed(0.0, 1.0, 0.85);
        assert!(
            smoothed_single < 0.85 && smoothed_single > 0.5,
            "小样本必须被先验拉回: {smoothed_single}"
        );
    }

    #[test]
    fn fat_charts_outrank_traps_at_equal_theory() {
        let fat_gain = 0.014;
        let fat = expected(fat_gain, 0.7, 0.6, 0.9);
        let trap = expected(0.018, 0.05, 3.0, 0.0);
        assert!(
            fat > trap,
            "70% 可达的大水曲必须压过 5% 可达的诈骗曲: {fat} 对 {trap}"
        );
        assert!(upside(Some(&view(&[(95.0, 40)])), 94.2) > 0.5);
        assert_eq!(upside(Some(&view(&[(95.0, 40)])), 99.0), 0.0);
    }

    #[test]
    fn phi_gate_needs_peer_ap_or_a_close_run() {
        let dead = view(&[(97.0, 90), (98.5, 9), (99.0, 1)]);
        assert!(
            !phi_feasible(Some(&dead), 96.0, Some(96.0)),
            "同水平近乎 0% AP 的越级谱面不得进入打满档"
        );
        assert!(
            phi_feasible(Some(&dead), 99.4, Some(96.0)),
            "自身已在 99% 以上的冲 phi 必须放行"
        );
        let alive = view(&[(99.5, 30), (100.0, 40)]);
        assert!(
            phi_feasible(Some(&alive), 98.2, Some(99.0)),
            "同水平 AP 率高时必须放行良心打满谱"
        );
        assert!(!phi_feasible(None, 98.2, Some(97.0)));
    }
}
