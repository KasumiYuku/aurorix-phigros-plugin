use std::cmp::Ordering;
use std::collections::HashSet;

use crate::domain::catalog::Catalog;
use crate::domain::rks;
use crate::domain::span::Span;
use crate::model::{Difficulty, Scored, Song, BEST_SIZE};
use crate::rank::feasibility;
use crate::rank::level::{level_of, Level};
use crate::rank::peer_index::PeerQuery;
use crate::rank::phi;

pub const ENTRY_FLOOR_ACC: f64 = 70.0;

pub const ENTRY_PHI_SLACK: f64 = 0.5;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EntryCandidate {
    pub song_id: String,
    pub title: String,
    pub difficulty: Difficulty,
    pub constant: f64,
    pub notes: i32,
    pub target: f64,
    pub required_acc: f64,
    pub reach_acc: f64,
    pub reach_ok: bool,
    pub gain: f64,
    pub short: f64,
    pub via_phi: bool,
    pub peer_median: f64,
    pub peer_users: i32,
    pub rate: f64,
    pub feasible: bool,
    pub ev: f64,
}

impl EntryCandidate {
    pub fn reachable(&self) -> bool {
        self.reach_ok && self.short <= 0.0
    }

    fn short_rank(&self) -> f64 {
        if self.reach_ok {
            self.short.max(0.0)
        } else {
            f64::INFINITY
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EntryScope {
    pub span: Span,
    pub levels: Vec<Difficulty>,
}

impl EntryScope {
    pub fn contains(&self, constant: f64, difficulty: Difficulty) -> bool {
        if !self.span.contains(constant) {
            return false;
        }
        self.levels.is_empty() || self.levels.contains(&difficulty)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EntryBoard {
    pub candidates: Vec<EntryCandidate>,
    pub total: i32,
    pub unreached: i32,
    pub too_hard: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EntryFit {
    #[default]
    Skipped,
    Reached,
    Unreached,
}

pub fn board(
    scored: &[Scored],
    catalog: &Catalog,
    scope: &EntryScope,
    limit: usize,
    peers: &dyn PeerQuery,
) -> EntryBoard {
    let push = rks::PushRule::of(scored, rks::round_up(rks::rks(scored)));
    let rule = EntryRule {
        target: push.target_rks(0.0),
        cutoff: push.cutoff,
        phi_floor: push.phi_floor,
        phi_top: phi::top(scored),
        level: level_of(scored),
        peers,
    };
    let played = played_charts(scored, catalog);
    let mut out: Vec<EntryCandidate> = Vec::new();
    let mut board = EntryBoard::default();
    for song in catalog.songs() {
        if !song.counts_for_stats() {
            continue;
        }
        let (candidate, fit) = entry_of(song, &played, scope, &rule);
        match fit {
            EntryFit::Skipped => continue,
            EntryFit::Unreached => {
                board.total += 1;
                board.unreached += 1;
            }
            EntryFit::Reached => {
                board.total += 1;
                out.push(candidate);
            }
        }
    }
    out.sort_by(|left, right| {
        if entry_less(left, right) {
            Ordering::Less
        } else if entry_less(right, left) {
            Ordering::Greater
        } else {
            Ordering::Equal
        }
    });
    let (reachable, unreachable): (Vec<EntryCandidate>, Vec<EntryCandidate>) = out
        .into_iter()
        .partition(|candidate| candidate.reachable() && candidate.feasible);
    board.too_hard = unreachable.len() as i32;
    board.candidates = reachable.into_iter().take(limit).collect();
    board
}

pub fn entry_less(left: &EntryCandidate, right: &EntryCandidate) -> bool {
    if left.reachable() != right.reachable() {
        return left.reachable();
    }
    if left.reachable() {
        if left.ev != right.ev {
            return left.ev > right.ev;
        }
        if left.gain != right.gain {
            return left.gain > right.gain;
        }
        if left.required_acc != right.required_acc {
            return left.required_acc < right.required_acc;
        }
        if left.constant != right.constant {
            return left.constant > right.constant;
        }
    } else {
        if left.short_rank() != right.short_rank() {
            return left.short_rank() < right.short_rank();
        }
        if left.constant != right.constant {
            return left.constant < right.constant;
        }
    }
    if left.difficulty != right.difficulty {
        return left.difficulty < right.difficulty;
    }
    left.song_id < right.song_id
}

struct EntryRule<'a> {
    target: f64,
    cutoff: f64,
    phi_floor: f64,
    phi_top: f64,
    level: Level,
    peers: &'a dyn PeerQuery,
}

impl EntryRule<'_> {
    fn fill(&self, candidate: &mut EntryCandidate) {
        let view = self.peers.view(&candidate.song_id, candidate.difficulty);
        let expected = self.level.acc_at(candidate.constant);
        if let Some(view) = view.as_ref() {
            candidate.reach_acc = view.median.min(100.0);
            candidate.reach_ok = true;
            candidate.peer_median = view.median;
            candidate.peer_users = view.users as i32;
            candidate.rate = view.rate(candidate.required_acc);
        } else if let Some(reach) = self.level.acc_at(candidate.constant) {
            candidate.reach_acc = reach;
            candidate.reach_ok = true;
        } else {
            return;
        }
        candidate.short = candidate.required_acc - candidate.reach_acc;
        let mut gain = (rks::single_rks(candidate.required_acc, candidate.constant) - self.cutoff)
            .max(0.0)
            / BEST_SIZE as f64;
        if candidate.short <= 0.0 {
            gain = (rks::single_rks(candidate.reach_acc, candidate.constant) - self.cutoff).max(0.0)
                / BEST_SIZE as f64;
        }
        if candidate.peer_users > 0
            && candidate.rate > 0.0
            && self.phi_floor > 0.0
            && candidate.constant > self.phi_floor
            && self.phi_top > 0.0
            && candidate.constant <= self.phi_top + ENTRY_PHI_SLACK
            && feasibility::ap_prob(view.as_ref(), expected, None) >= feasibility::MIN_PHI
        {
            let mut phi = (rks::single_rks(100.0, candidate.constant) - self.cutoff).max(0.0)
                / BEST_SIZE as f64;
            phi += (candidate.constant - self.phi_floor) / BEST_SIZE as f64;
            if phi > gain {
                gain = phi;
                candidate.via_phi = true;
                candidate.required_acc = 100.0;
                candidate.reach_acc = 100.0;
                candidate.short = 0.0;
            }
        }
        candidate.gain = gain;
        let prob = match candidate.via_phi {
            true => feasibility::ap_prob(view.as_ref(), expected, None),
            false => feasibility::reach_prob(view.as_ref(), candidate.required_acc, expected),
        };
        let floor = match candidate.via_phi {
            true => feasibility::MIN_PHI,
            false => feasibility::MIN_ENTRY,
        };
        candidate.feasible = feasibility::reachable(prob, floor);
        candidate.ev = feasibility::expected(gain, prob, candidate.short.max(0.0), 0.0);
    }
}

fn entry_of(
    song: &Song,
    played: &HashSet<String>,
    scope: &EntryScope,
    rule: &EntryRule<'_>,
) -> (EntryCandidate, EntryFit) {
    let mut fit = EntryFit::Skipped;
    let mut best = EntryCandidate::default();
    for level in Difficulty::playable_all() {
        let Some(chart) = song.chart(*level) else {
            continue;
        };
        if played.contains(&chart_key(&song.id, *level)) {
            continue;
        }
        if !scope.contains(chart.constant, *level) {
            continue;
        }
        let Some(required_acc) = entry_acc(rule.target, chart.constant) else {
            if fit == EntryFit::Skipped {
                fit = EntryFit::Unreached;
            }
            continue;
        };
        let mut candidate = EntryCandidate {
            song_id: song.id.clone(),
            title: song.title.clone(),
            difficulty: *level,
            constant: chart.constant,
            notes: chart.notes.combo(),
            target: rule.target,
            required_acc,
            ..EntryCandidate::default()
        };
        rule.fill(&mut candidate);
        if fit != EntryFit::Reached || entry_less(&candidate, &best) {
            best = candidate;
        }
        fit = EntryFit::Reached;
    }
    (best, fit)
}

fn entry_acc(target: f64, constant: f64) -> Option<f64> {
    let floor = rks::single_rks(ENTRY_FLOOR_ACC, constant);
    let target = target.max(floor);
    rks::required_acc(target, constant).map(ceil_acc)
}

fn ceil_acc(acc: f64) -> f64 {
    (acc * 100.0).ceil() / 100.0
}

pub fn chart_key(song_id: &str, difficulty: Difficulty) -> String {
    format!("{song_id}#{}", difficulty.index())
}

fn played_charts(scored: &[Scored], catalog: &Catalog) -> HashSet<String> {
    let mut out: HashSet<String> = HashSet::with_capacity(scored.len());
    for item in scored {
        if item.unrecorded() {
            continue;
        }
        let id = match catalog.song(item.song_id()) {
            Some(song) if song.variant() => song.variant_of.as_str(),
            _ => item.song_id(),
        };
        out.insert(chart_key(id, item.difficulty()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::PlayRecord;
    use crate::rank::peer_index::{Histo, PeerView};

    struct SingleView {
        song_id: &'static str,
        view: PeerView,
    }

    impl PeerQuery for SingleView {
        fn view(&self, song_id: &str, _difficulty: Difficulty) -> Option<PeerView> {
            (song_id == self.song_id).then_some(self.view)
        }
    }

    fn peer() -> SingleView {
        let mut histo = Histo::default();
        for _ in 0..24 {
            histo.add(98.0);
        }
        for _ in 0..16 {
            histo.add(99.5);
        }
        SingleView {
            song_id: "song",
            view: histo.view(),
        }
    }

    fn rule<'a>(peers: &'a dyn PeerQuery, phi_top: f64) -> EntryRule<'a> {
        EntryRule {
            target: 14.03,
            cutoff: 14.0,
            phi_floor: 14.0,
            phi_top,
            level: Level::default(),
            peers,
        }
    }

    fn scored(acc: f64, constant: f64) -> Scored {
        Scored {
            record: PlayRecord {
                song_id: String::from("played"),
                difficulty: Difficulty::In,
                score: 900_000,
                acc,
                fc: false,
            },
            constant,
            known: true,
            ..Scored::default()
        }
    }

    fn candidate(constant: f64) -> EntryCandidate {
        EntryCandidate {
            song_id: String::from("song"),
            title: String::from("Song"),
            difficulty: Difficulty::At,
            constant,
            target: 14.03,
            required_acc: 99.11,
            ..EntryCandidate::default()
        }
    }

    #[test]
    fn entry_less_prefers_reachable_then_gain() {
        let low = EntryCandidate {
            gain: 0.01,
            reach_ok: true,
            short: -0.5,
            ..EntryCandidate::default()
        };
        let high = EntryCandidate {
            gain: 0.02,
            reach_ok: true,
            short: -0.1,
            ..EntryCandidate::default()
        };
        let far = EntryCandidate {
            gain: 0.5,
            reach_ok: false,
            short: 2.0,
            ..EntryCandidate::default()
        };
        assert!(entry_less(&high, &low));
        assert!(entry_less(&low, &far));
        assert!(!entry_less(&far, &low));
        assert!(!far.reachable());
    }

    #[test]
    fn via_phi_switches_the_target_to_a_full_score() {
        let peers = peer();
        let mut entry = candidate(14.6);
        rule(&peers, 14.6).fill(&mut entry);
        assert!(entry.via_phi);
        assert_eq!(entry.required_acc, 100.0);
        assert_eq!(entry.short, 0.0);
        assert!(entry.reachable());
        assert!(entry.gain > 0.03);
    }

    #[test]
    fn via_phi_needs_a_full_score_within_reach() {
        let peers = peer();
        let mut entry = candidate(15.4);
        rule(&peers, 14.6).fill(&mut entry);
        assert!(!entry.via_phi);
        assert!((entry.required_acc - 99.11).abs() < 1e-9);
        assert!(entry.short > 0.0);
        assert!(!entry.reachable());
    }

    #[test]
    fn entry_reach_falls_back_to_the_players_own_curve() {
        let peers = ();
        let level = level_of(&[
            scored(90.0, 13.0),
            scored(88.0, 13.0),
            scored(86.0, 13.0),
            scored(80.0, 14.0),
            scored(78.0, 14.0),
            scored(76.0, 14.0),
        ]);
        let mut entry = candidate(14.0);
        EntryRule {
            level,
            ..rule(&peers, 0.0)
        }
        .fill(&mut entry);
        assert!(entry.reach_ok);
        assert_eq!(entry.peer_users, 0);
        assert!((entry.reach_acc - 78.0).abs() < 1e-9);
        assert!(entry.short > 0.0);
    }
}
