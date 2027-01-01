use std::collections::HashMap;

use chrono::{DateTime, Datelike, Local, Utc};

use crate::model::{Difficulty, Scored};
use crate::repo::ScoreEvent;

use super::items::{
    cards_of, grade_is_phi, improved_item, key, pick, ranking, sorted_by_rks, ChartSet,
};
use super::model::{
    AdoptView, Card, CardBadge, Section, SectionKind, SyncItem, SyncScene, UpdateView,
};

pub const DAY_LIMIT: usize = 10;

pub const PER_DAY: usize = 10;

const DAY_SECS: i64 = 86_400;

fn adopt_card(item: SyncItem, place: u8) -> Card {
    if grade_is_phi(&item.grade) {
        return Card::phi_ranked(item, place);
    }
    Card::ranked(item, place)
}

fn local_day(observed_at: i64) -> i64 {
    let Some(stamp) = DateTime::from_timestamp(observed_at, 0) else {
        return observed_at.div_euclid(DAY_SECS);
    };
    i64::from(
        stamp
            .with_timezone(&Local)
            .date_naive()
            .num_days_from_ce(),
    )
}

fn stamp_of(seconds: i64, at: Option<DateTime<Utc>>) -> Option<DateTime<Utc>> {
    DateTime::from_timestamp(seconds, 0).or(at)
}

fn bucket<'a>(ranked: &[&'a Scored], index: usize, set: &ChartSet<'a>) -> Option<Section> {
    let head: Vec<(usize, &Scored)> = ranked
        .iter()
        .skip(index * PER_DAY)
        .take(PER_DAY)
        .copied()
        .enumerate()
        .collect();
    if head.is_empty() {
        return None;
    }
    let total = head.len() as i32;
    let (items, _) = pick(&head, set);
    Some(Section::new(
        SectionKind::History,
        None,
        cards_of(items, adopt_card),
        total,
    ))
}

pub fn adopt_view<'a>(
    scored: &'a [Scored],
    set: &ChartSet<'a>,
    stamps: &[i64],
    at: Option<DateTime<Utc>>,
) -> AdoptView {
    let ranked = ranking(scored);
    let mut ordered: Vec<i64> = stamps.to_vec();
    ordered.sort_unstable_by(|left, right| right.cmp(left));
    ordered.truncate(DAY_LIMIT);
    if ordered.is_empty() {
        ordered.push(0);
    }
    let mut buckets: Vec<Section> = Vec::with_capacity(ordered.len());
    for (index, seconds) in ordered.iter().enumerate() {
        let Some(mut section) = bucket(&ranked, index, set) else {
            break;
        };
        section.at = stamp_of(*seconds, at);
        buckets.push(section);
    }
    AdoptView { buckets }
}

fn day_card(event: &ScoreEvent, record: Option<&Scored>, set: &ChartSet<'_>) -> Card {
    let (item, delta) = improved_item(event, record, set);
    match delta {
        Some(delta) => Card::improved(item, delta),
        None if event.has_old => Card::plain(item),
        None => Card::fresh(item),
    }
}

pub fn update_view<'a>(
    scored: &'a [Scored],
    events: &'a [ScoreEvent],
    set: &ChartSet<'a>,
    at: Option<DateTime<Utc>>,
    changed: bool,
) -> UpdateView {
    let mut index: HashMap<(&str, Difficulty), &'a Scored> = HashMap::with_capacity(scored.len());
    for record in scored {
        index
            .entry(key(record.song_id(), record.difficulty()))
            .or_insert(record);
    }
    let mut ordered: Vec<&ScoreEvent> = events.iter().collect();
    ordered.sort_by(|left, right| {
        (left.observed_at, left.song_id.as_str(), left.difficulty.index()).cmp(&(
            right.observed_at,
            right.song_id.as_str(),
            right.difficulty.index(),
        ))
    });
    let mut buckets: HashMap<i64, (i64, Vec<Card>)> = HashMap::new();
    for event in ordered {
        let record = index.get(&key(&event.song_id, event.difficulty)).copied();
        let card = day_card(event, record, set);
        let day = local_day(event.observed_at);
        let (latest, cards) = buckets
            .entry(day)
            .or_insert_with(|| (event.observed_at, Vec::new()));
        if event.observed_at > *latest {
            *latest = event.observed_at;
        }
        let chart = event.difficulty.name();
        match cards
            .iter_mut()
            .find(|existing| existing.item.song_id == event.song_id && existing.item.difficulty == chart)
        {
            Some(existing) => *existing = card,
            None => cards.push(card),
        }
    }
    let mut days: Vec<(i64, Vec<Card>)> = buckets.into_values().collect();
    days.sort_by_key(|(latest, _)| std::cmp::Reverse(*latest));
    let mut sections: Vec<Section> = Vec::with_capacity(days.len().min(DAY_LIMIT));
    for (position, (latest, mut cards)) in days.into_iter().take(DAY_LIMIT).enumerate() {
        sorted_by_rks(&mut cards);
        let total = cards.len() as i32;
        cards.truncate(PER_DAY);
        let fresh = changed && position == 0;
        if !fresh {
            for (place, card) in cards.iter_mut().enumerate() {
                card.badge = CardBadge::Rank((place + 1) as u8);
            }
        }
        let kind = match fresh {
            true => SectionKind::Delta,
            false => SectionKind::History,
        };
        sections.push(Section::new(kind, stamp_of(latest, at), cards, total));
    }
    let changed_section = match sections.first() {
        Some(section) if section.kind == SectionKind::Delta => Some(sections.remove(0)),
        _ => None,
    };
    UpdateView {
        changed: changed_section,
        days: sections,
    }
}

pub fn assemble_adopt<'a>(
    scored: &'a [Scored],
    set: &ChartSet<'a>,
    stamps: &[i64],
    at: Option<DateTime<Utc>>,
) -> SyncScene {
    SyncScene::Adopt(adopt_view(scored, set, stamps, at))
}

pub fn assemble_update<'a>(
    scored: &'a [Scored],
    events: &'a [ScoreEvent],
    set: &ChartSet<'a>,
    at: Option<DateTime<Utc>>,
    changed: bool,
) -> SyncScene {
    SyncScene::Update(update_view(scored, events, set, at, changed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::sync::phi::card::cover_key;
    use crate::cards::sync::text::{section_title, stamp_text, summarize};
    use crate::model::{Difficulty, Grade, PlayRecord, Scored};

    const NOW: i64 = 1_767_456_000;

    fn scored(song: &str, diff: Difficulty, score: i32, acc: f64, rks: f64, grade: Grade) -> Scored {
        Scored {
            record: PlayRecord {
                song_id: song.to_string(),
                difficulty: diff,
                score,
                acc,
                fc: matches!(grade, Grade::Fc | Grade::Phi),
            },
            title: song.to_string(),
            constant: 15.0,
            known: true,
            rks,
            grade,
            ..Scored::default()
        }
    }

    fn event(
        song: &str,
        diff: Difficulty,
        old_score: i32,
        new_score: i32,
        old_rks: f64,
        new_rks: f64,
    ) -> ScoreEvent {
        ScoreEvent {
            observed_at: NOW,
            song_id: song.to_string(),
            difficulty: diff,
            has_old: old_score > 0,
            old_score,
            old_acc: if old_score > 0 { 98.0 } else { 0.0 },
            old_fc: false,
            new_score,
            new_acc: 99.0,
            new_fc: false,
            old_rks,
            new_rks,
        }
    }

    fn list(count: usize) -> Vec<Scored> {
        (0..count)
            .map(|index| {
                scored(
                    &format!("s{index}"),
                    Difficulty::In,
                    900_000 + index as i32,
                    98.0,
                    16.0 - index as f64 * 0.1,
                    Grade::V,
                )
            })
            .collect()
    }

    fn stamp(at: Option<DateTime<Utc>>) -> String {
        section_title(&Section::new(SectionKind::History, at, Vec::new(), 0))
    }

    fn is_timestamp(title: &str) -> bool {
        let bytes = title.as_bytes();
        bytes.len() == 16
            && bytes[4] == b'-'
            && bytes[7] == b'-'
            && bytes[10] == b' '
            && bytes[13] == b':'
            && bytes
                .iter()
                .enumerate()
                .all(|(index, byte)| matches!(index, 4 | 7 | 10 | 13) || byte.is_ascii_digit())
    }

    #[test]
    fn every_state_groups_by_timestamp_only() {
        let rows = list(24);
        let set = ChartSet::new();
        let at = DateTime::from_timestamp(NOW, 0);
        let adopt = assemble_adopt(&rows, &set, &[NOW, NOW - DAY_SECS, NOW - 3 * DAY_SECS], at);
        let changed = assemble_update(
            &rows,
            &[
                event("s0", Difficulty::In, 0, 950_000, 0.0, 16.2),
                event("s1", Difficulty::In, 900_000, 960_000, 15.5, 15.9),
            ],
            &set,
            at,
            true,
        );
        let idle = assemble_update(&rows, &[], &set, at, false);
        for scene in [adopt, changed, idle] {
            let sections = scene.sections();
            for section in &sections {
                let title = section_title(section);
                assert!(
                    title == "本次同步" || is_timestamp(&title),
                    "分组标题只能是时间戳或本次同步, 实际 {title}"
                );
                for banned in ["历史记录", "核心战力", "当前核心", "高光表现"] {
                    assert!(!title.contains(banned), "假分组名 {banned} 仍在: {title}");
                }
            }
        }
        let adopt = adopt_view(&rows, &set, &[NOW, NOW - DAY_SECS], at);
        assert_eq!(adopt.buckets.len(), 2, "接入场景按存档时间点分桶");
        assert_eq!(stamp(adopt.buckets[0].at), stamp(Some(
            DateTime::from_timestamp(NOW, 0).unwrap_or_default()
        )));
    }

    #[test]
    fn adopt_and_history_never_carry_new_badges() {
        let mut rows = list(14);
        rows.push(scored("phi", Difficulty::In, 1_000_000, 100.0, 15.0, Grade::Phi));
        let set = ChartSet::new();
        let at = DateTime::from_timestamp(NOW, 0);
        let adopt = adopt_view(&rows, &set, &[NOW, NOW - DAY_SECS], at);
        for bucket in &adopt.buckets {
            assert_eq!(bucket.kind, SectionKind::History);
            for card in &bucket.items {
                assert!(
                    matches!(card.badge, CardBadge::Rank(_) | CardBadge::PhiRank(_)),
                    "接入分组只允许 Rank/φ 角标: {}",
                    card.item.title
                );
            }
        }
        let mut events = vec![
            event("s0", Difficulty::In, 0, 950_000, 0.0, 16.2),
            event("s1", Difficulty::In, 900_000, 960_000, 15.5, 15.9),
            event("s2", Difficulty::In, 900_000, 970_000, 15.0, 15.4),
        ];
        events[2].observed_at = NOW - DAY_SECS;
        let view = update_view(&rows, &events, &set, at, true);
        let changed = view.changed.as_ref().expect("有新增与推分就该有本次同步段");
        assert!(changed.items.iter().any(|card| matches!(card.badge, CardBadge::New)));
        for day in &view.days {
            assert_eq!(day.kind, SectionKind::History);
            assert!(
                day.items
                    .iter()
                    .all(|card| matches!(card.badge, CardBadge::Rank(_))),
                "历史天分组禁止出现 NEW 角标"
            );
        }
        let summary = summarize(&SyncScene::Update(view), &rows);
        assert_eq!((summary.new, summary.up), (1, 1));
    }

    #[test]
    fn idle_sync_keeps_history_and_zero_history_stays_empty() {
        let rows = list(4);
        let set = ChartSet::new();
        let at = DateTime::from_timestamp(NOW, 0);
        let mut flat = event("s0", Difficulty::In, 900_000, 900_000, 15.0, 15.0);
        flat.observed_at = NOW - 60 * DAY_SECS;
        let mut up = event("s1", Difficulty::In, 850_000, 860_000, 14.0, 14.2);
        up.observed_at = NOW - 60 * DAY_SECS;
        let view = update_view(&rows, &[flat, up], &set, at, false);
        assert!(view.changed.is_none());
        assert_eq!(view.days.len(), 1, "六十天前的历史必须有日期分组");
        assert_eq!(view.days[0].items.len(), 2, "未推分的历史事件不能被滤掉");
        assert!(view.days[0]
            .items
            .iter()
            .all(|card| matches!(card.badge, CardBadge::Rank(_))));
        let empty = update_view(&rows, &[], &set, at, false);
        assert!(empty.days.is_empty());
        let scene = SyncScene::Update(empty);
        assert!(scene.sections().is_empty());
    }

    #[test]
    fn mirror_and_local_history_dedupe_within_one_local_day() {
        use chrono::{Local, TimeZone};
        let rows = list(4);
        let set = ChartSet::new();
        let at = DateTime::from_timestamp(NOW, 0);
        let date = at
            .unwrap_or_default()
            .with_timezone(&Local)
            .date_naive();
        let noon = Local
            .from_local_datetime(&date.and_hms_opt(12, 0, 0).unwrap())
            .earliest()
            .expect("本地正午");
        let base = noon.timestamp();
        let mut mirror = event("s0", Difficulty::In, 900_000, 950_000, 15.0, 15.2);
        mirror.observed_at = base - 1800;
        let mut local = event("s0", Difficulty::In, 950_000, 980_000, 15.2, 15.5);
        local.observed_at = base - 1200;
        let mut other = event("s1", Difficulty::In, 850_000, 860_000, 14.0, 14.2);
        other.observed_at = base - 600;
        let view = update_view(&rows, &[mirror, local, other], &set, at, false);
        assert_eq!(view.days.len(), 1, "同一本地自然日只能有一组");
        assert_eq!(view.days[0].items.len(), 2, "同日同谱面必须只留最新一张");
        let s0 = view.days[0]
            .items
            .iter()
            .find(|card| card.item.song_id == "s0")
            .expect("s0 必须在");
        assert_eq!(
            (s0.item.old_score, s0.item.new_score),
            (950_000, 980_000),
            "保留最新一档且 old_score 不得被清空"
        );
        assert_eq!(
            view.days[0].at,
            DateTime::from_timestamp(base - 600, 0),
            "组时间取当天最后一刻"
        );
    }

    #[test]
    fn local_day_groups_follow_local_calendar_dates() {
        use chrono::{Local, NaiveDate, TimeZone};
        let date = NaiveDate::from_ymd_opt(2026, 3, 2).unwrap();
        let start = Local
            .from_local_datetime(&date.and_hms_opt(0, 30, 0).unwrap())
            .earliest()
            .expect("本地清晨");
        let end = Local
            .from_local_datetime(&date.and_hms_opt(23, 30, 0).unwrap())
            .earliest()
            .expect("本地深夜");
        let (early, late) = (start.timestamp(), end.timestamp());
        assert_eq!(local_day(early), local_day(late));
        let rows = list(2);
        let mut first = event("s0", Difficulty::In, 900_000, 910_000, 15.0, 15.1);
        first.observed_at = early;
        let mut second = event("s1", Difficulty::In, 850_000, 860_000, 14.0, 14.1);
        second.observed_at = late;
        let at = DateTime::from_timestamp(NOW, 0);
        let view = update_view(&rows, &[first, second], &ChartSet::new(), at, false);
        assert_eq!(view.days.len(), 1, "同一本地自然日不得因 UTC 边界拆组");
        assert_eq!(
            section_title(&view.days[0]),
            stamp_text(DateTime::from_timestamp(late, 0).unwrap())
        );
    }

    #[test]
    fn a_card_without_art_key_falls_back_instead_of_baking_a_blank_tile() {
        assert_eq!(cover_key(""), None, "没有曲绘时不该进入烘焙, 也就不会缓存空白贴片");
        assert_eq!(cover_key("thumb/Spasmodic.jpg"), Some("thumb/Spasmodic.jpg"));
        let rows = vec![scored("no-art.artist.0", Difficulty::In, 900_000, 98.0, 15.0, Grade::V)];
        let at = DateTime::from_timestamp(NOW, 0);
        let adopt = adopt_view(&rows, &ChartSet::new(), &[NOW], at);
        let card = &adopt.buckets[0].items[0];
        assert_eq!(card.item.song_id, "no-art.artist.0");
        assert!(matches!(card.badge, CardBadge::Rank(1)));
        assert_eq!(cover_key(""), None);
    }
}
