use std::cmp::Ordering;
use std::collections::HashSet;

use crate::model::{grade_of, Difficulty, Scored};
use crate::repo::ScoreEvent;

use super::model::{Card, SyncItem};

pub type ChartKey<'a> = (&'a str, Difficulty);

pub type ChartSet<'a> = HashSet<ChartKey<'a>>;

pub fn key<'a>(song: &'a str, diff: Difficulty) -> ChartKey<'a> {
    (song, diff)
}

pub fn best_set<'a>(keys: impl IntoIterator<Item = ChartKey<'a>>) -> ChartSet<'a> {
    let mut out: ChartSet<'a> = ChartSet::new();
    for item in keys {
        out.insert(item);
    }
    out
}

pub fn grade_is_phi(grade: &str) -> bool {
    grade.eq_ignore_ascii_case("phi")
}


pub fn ranking(scored: &[Scored]) -> Vec<&Scored> {
    let mut sorted: Vec<&Scored> = scored.iter().filter(|item| !item.suspect).collect();
    sorted.sort_by(|left, right| {
        right
            .rks
            .partial_cmp(&left.rks)
            .unwrap_or(Ordering::Equal)
            .then(right.score().cmp(&left.score()))
    });
    sorted
}


pub fn scored_item(record: &Scored, in_best: bool) -> SyncItem {
    let title = if record.title.is_empty() {
        record.song_id().to_string()
    } else {
        record.title.clone()
    };
    SyncItem {
        song_id: record.song_id().to_string(),
        title,
        difficulty: String::from(record.difficulty().name()),
        constant: record.constant,
        known: record.known,
        old_score: 0,
        new_score: record.score(),
        old_acc: 0.0,
        new_acc: record.acc(),
        delta: 0,
        rks: record.rks,
        grade: String::from(record.grade.name()),
        in_best,
        rks_delta: record.rks,
    }
}

fn event_item<'a>(event: &ScoreEvent, record: Option<&'a Scored>, set: &ChartSet<'a>) -> SyncItem {
    let mut item = match record {
        Some(record) => scored_item(
            record,
            set.contains(&key(record.song_id(), record.difficulty())),
        ),
        None => SyncItem {
            song_id: event.song_id.clone(),
            title: event.song_id.clone(),
            difficulty: String::from(event.difficulty.name()),
            ..SyncItem::default()
        },
    };
    if event.has_old {
        item.old_score = event.old_score;
        item.old_acc = event.old_acc;
        item.delta = event.new_score - event.old_score;
    } else {
        item.old_score = 0;
        item.old_acc = 0.0;
        item.delta = 0;
    }
    item.new_score = event.new_score;
    item.new_acc = event.new_acc;
    item.rks = event.new_rks;
    item.grade = String::from(grade_of(event.new_score, event.new_fc).name());
    item.rks_delta = event.new_rks - event.old_rks;
    item
}

pub fn improved_item<'a>(
    event: &ScoreEvent,
    record: Option<&'a Scored>,
    set: &ChartSet<'a>,
) -> (SyncItem, Option<super::model::ScoreDelta>) {
    let delta = if !event.has_old {
        None
    } else if event.new_score > event.old_score {
        Some(super::model::ScoreDelta {
            score: event.new_score - event.old_score,
            acc_milli: ((event.new_acc - event.old_acc) * 100.0).round() as i32,
            rks: event.new_rks - event.old_rks,
        })
    } else {
        return (event_item(event, record, set), None);
    };
    (event_item(event, record, set), delta)
}

pub fn pick<'a>(
    picked: &[(usize, &'a Scored)],
    set: &ChartSet<'a>,
) -> (Vec<(u8, SyncItem)>, ChartSet<'a>) {
    let mut keys: ChartSet<'a> = ChartSet::with_capacity(picked.len());
    let mut items: Vec<(u8, SyncItem)> = Vec::with_capacity(picked.len());
    for (place, record) in picked {
        let item_key = key(record.song_id(), record.difficulty());
        keys.insert(item_key);
        items.push(((*place + 1) as u8, scored_item(record, set.contains(&item_key))));
    }
    (items, keys)
}

pub fn cards_of(items: Vec<(u8, SyncItem)>, make: impl Fn(SyncItem, u8) -> Card) -> Vec<Card> {
    items
        .into_iter()
        .map(|(place, item)| make(item, place))
        .collect()
}

pub fn sorted_by_rks(cards: &mut [Card]) {
    cards.sort_by(|left, right| {
        right
            .item
            .rks_delta
            .partial_cmp(&left.item.rks_delta)
            .unwrap_or(Ordering::Equal)
            .then(
                (right.item.new_score - right.item.old_score)
                    .cmp(&(left.item.new_score - left.item.old_score)),
            )
    });
}
