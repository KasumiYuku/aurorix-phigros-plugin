use crate::model::MAX_SCORE;
use crate::repo::{LeaderBoard, LeaderRow, LeaderWindow, RankedLeaderRow, RksPoint, ScoreEvent};

pub const MILESTONE_BREAKS: usize = 2;

pub const RANK_WINDOW: usize = 6;

pub const IDENTITY_RKS_EPS: f64 = 0.01;

fn normalized_name(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn same_identity(left: &LeaderRow, right: &LeaderRow) -> bool {
    normalized_name(&left.nickname) == normalized_name(&right.nickname)
        && left.avatar.trim() == right.avatar.trim()
        && left.challenge == right.challenge
        && (left.rks - right.rks).abs() <= IDENTITY_RKS_EPS
}

pub fn same_player(left: &LeaderRow, right: &LeaderRow) -> bool {
    let left_id = left.user_id.trim();
    let right_id = right.user_id.trim();
    if !left_id.is_empty() && !right_id.is_empty() {
        return left_id == right_id;
    }
    same_identity(left, right)
}

pub fn dedupe_window_rows(mut rows: Vec<RankedLeaderRow>) -> Vec<RankedLeaderRow> {
    rows.sort_by_key(|item| item.place);
    let mut out: Vec<RankedLeaderRow> = Vec::with_capacity(rows.len());
    for item in rows {
        if item.place <= 0 {
            continue;
        }
        if out.iter().any(|prev| prev.place == item.place) {
            continue;
        }
        if out.iter().any(|prev| same_player(&prev.row, &item.row)) {
            continue;
        }
        out.push(item);
    }
    out
}

pub fn window_span(total: i64, me_place: i64, count: usize) -> (i64, i64) {
    if total <= 0 {
        return (1, 0);
    }
    let width = (count.max(1) as i64).min(total);
    let before = width / 2;
    let me = me_place.clamp(1, total);
    let max_start = (total - width + 1).max(1);
    let start = (me - before).clamp(1, max_start);
    (start, start + width - 1)
}

pub const MAX_CHALLENGE_COLOR: i64 = 5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MilestoneKind {
    #[default]
    Joined,
    FirstPhi,
    FirstFc,
    Rks,
    Peak,
    Recent,
}

impl MilestoneKind {
    pub fn label(self) -> &'static str {
        match self {
            MilestoneKind::Joined => "入坑",
            MilestoneKind::FirstPhi => "首个 φ",
            MilestoneKind::FirstFc => "首个 FC",
            MilestoneKind::Rks => "破 RKS",
            MilestoneKind::Peak => "最高 RKS",
            MilestoneKind::Recent => "最近提升",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Milestone {
    pub at: i64,
    pub day: String,
    pub kind: MilestoneKind,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RankRow {
    pub place: i32,
    pub nickname: String,
    pub avatar: String,
    pub badge: i32,
    pub badge_level: i32,
    pub rks: f64,
    pub me: bool,
    pub hidden: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RankBoard {
    pub has_data: bool,
    pub scope: String,
    pub total: i32,
    pub me: RankRow,
    pub top: Vec<RankRow>,
    pub omitted: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Dan {
    pub level: i32,
    pub progress: i32,
}

pub fn dan_of(challenge: i64) -> Dan {
    if challenge <= 0 {
        return Dan::default();
    }
    Dan {
        level: (challenge / 100).clamp(0, MAX_CHALLENGE_COLOR) as i32,
        progress: (challenge % 100).clamp(0, 99) as i32,
    }
}

fn rank_row(entry: &LeaderRow, place: i32) -> RankRow {
    let dan = dan_of(entry.challenge);
    RankRow {
        place,
        nickname: entry.nickname.trim().to_string(),
        avatar: entry.avatar.trim().to_string(),
        badge: dan.progress,
        badge_level: dan.level,
        rks: entry.rks,
        me: false,
        hidden: false,
    }
}

pub fn rank_rows(board: &LeaderBoard, hidden: bool, scope: &str) -> RankBoard {
    if board.total <= 0 {
        return RankBoard::default();
    }
    let mut out = RankBoard {
        has_data: true,
        scope: scope.trim().to_string(),
        total: board.total as i32,
        me: RankRow::default(),
        top: Vec::with_capacity(board.top.len()),
        omitted: 0,
    };
    for (index, entry) in board.top.iter().enumerate() {
        out.top.push(rank_row(entry, index as i32 + 1));
    }
    if board.me_place > 0 {
        if let Some(entry) = board.me.as_ref() {
            out.me = rank_row(entry, board.me_place as i32);
        }
    }
    if hidden {
        out.me.hidden = true;
        out.me.place = 0;
        out.omitted = 0;
        return out;
    }
    if out.me.place > 0 {
        let omitted = out.me.place - 1 - out.top.len() as i32;
        if omitted > 0 {
            out.omitted = omitted;
        }
        for row in out.top.iter_mut() {
            row.me = row.place == out.me.place;
        }
    }
    out
}

fn window_range(len: usize, center: Option<usize>, count: usize) -> std::ops::Range<usize> {
    if len == 0 {
        return 0..0;
    }
    let width = count.min(len);
    let start = match center {
        Some(index) => index
            .saturating_sub(width / 2)
            .min(len.saturating_sub(width)),
        None => 0,
    };
    start..start + width
}

pub fn window_rows(board: &LeaderWindow, hidden: bool, scope: &str) -> RankBoard {
    if board.total <= 0 {
        return RankBoard::default();
    }
    let total = board.total;
    let mut rows = dedupe_window_rows(board.rows.clone());
    let mut out = RankBoard {
        has_data: true,
        scope: scope.trim().to_string(),
        total: total as i32,
        me: RankRow::default(),
        top: Vec::with_capacity(RANK_WINDOW),
        omitted: 0,
    };
    if hidden {
        for item in rows.iter().take(RANK_WINDOW) {
            out.top.push(rank_row(&item.row, item.place));
        }
        if let Some(me) = board.me.as_ref() {
            out.me = rank_row(me, 0);
        }
        out.me.hidden = true;
        out.me.place = 0;
        return out;
    }
    let mut me_index: Option<usize> = None;
    if let Some(me) = board.me.as_ref() {
        me_index = rows.iter().position(|item| same_player(me, &item.row));
        if me_index.is_none() && board.me_place > 0 {
            let place = board.me_place.clamp(1, total.max(1)) as i32;
            rows.retain(|item| item.place != place);
            let at = rows.partition_point(|item| item.place < place);
            rows.insert(
                at,
                RankedLeaderRow {
                    place,
                    row: me.clone(),
                },
            );
            me_index = Some(at);
        }
        out.me = match me_index {
            Some(index) => {
                let mut row = rank_row(&rows[index].row, rows[index].place);
                row.me = true;
                row
            }
            None => rank_row(me, board.me_place.max(0) as i32),
        };
    } else if board.me_place > 0 {
        out.me.place = board.me_place as i32;
    }
    for index in window_range(rows.len(), me_index, RANK_WINDOW) {
        let item = &rows[index];
        let mut row = rank_row(&item.row, item.place);
        row.me = me_index == Some(index);
        out.top.push(row);
    }
    out
}

fn day_text(at: i64) -> String {
    match chrono::DateTime::from_timestamp(at, 0) {
        Some(stamp) => stamp.format("%Y-%m-%d").to_string(),
        None => String::new(),
    }
}

fn joined_span(from: i64, now: i64) -> String {
    if now <= from {
        return String::from("刚入坑");
    }
    let days = (now - from) / 86_400;
    if days >= 365 {
        return format!("{} 年 {} 天", days / 365, days % 365);
    }
    if days >= 30 {
        return format!("{} 个月 {} 天", days / 30, days % 30);
    }
    format!("{days} 天")
}

fn rks_breaks(points: &[RksPoint], count: usize, computed: bool) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::with_capacity(count);
    let mut prev = 0.0_f64;
    for (index, point) in points.iter().enumerate() {
        let value = point.curve_value(computed);
        if value <= 0.0 {
            continue;
        }
        if prev > 0.0 && value as i32 > prev as i32 {
            out.push(index);
        }
        prev = value;
    }
    if out.len() > count {
        out = out[out.len() - count..].to_vec();
    }
    out
}

fn rks_peak(points: &[RksPoint], computed: bool) -> Option<usize> {
    let mut best: Option<usize> = None;
    for (index, point) in points.iter().enumerate() {
        let value = point.curve_value(computed);
        if value <= 0.0 {
            continue;
        }
        match best {
            Some(at) if points[at].curve_value(computed) >= value => {}
            _ => best = Some(index),
        }
    }
    best
}

fn rks_last_gain(points: &[RksPoint], computed: bool) -> Option<(usize, f64)> {
    for index in (1..points.len()).rev() {
        let gain = points[index].curve_value(computed) - points[index - 1].curve_value(computed);
        if gain > 0.0 {
            return Some((index, gain));
        }
    }
    None
}

pub fn milestones(
    events: &[ScoreEvent],
    points: &[RksPoint],
    joined_at: i64,
    now: i64,
) -> Vec<Milestone> {
    let mut out: Vec<Milestone> = Vec::with_capacity(6);
    if joined_at > 0 {
        out.push(Milestone {
            at: joined_at,
            day: day_text(joined_at),
            kind: MilestoneKind::Joined,
            text: format!("到现在 {}", joined_span(joined_at, now)),
        });
    }
    let first_phi = events
        .iter()
        .find(|event| event.has_old && event.new_score >= MAX_SCORE && event.old_score < MAX_SCORE);
    let first_fc = events
        .iter()
        .find(|event| event.has_old && event.new_fc && !event.old_fc);
    if let Some(event) = first_phi {
        out.push(Milestone {
            at: event.observed_at,
            day: day_text(event.observed_at),
            kind: MilestoneKind::FirstPhi,
            text: event.song_id.clone(),
        });
    }
    if let Some(event) = first_fc {
        let same = first_phi
            .map(|phi| {
                phi.song_id == event.song_id
                    && phi.difficulty == event.difficulty
                    && phi.observed_at == event.observed_at
            })
            .unwrap_or(false);
        if !same {
            out.push(Milestone {
                at: event.observed_at,
                day: day_text(event.observed_at),
                kind: MilestoneKind::FirstFc,
                text: event.song_id.clone(),
            });
        }
    }
    let computed = RksPoint::prefers_computed(points);
    for index in rks_breaks(points, MILESTONE_BREAKS, computed) {
        let point = &points[index];
        out.push(Milestone {
            at: point.observed_at,
            day: day_text(point.observed_at),
            kind: MilestoneKind::Rks,
            text: format!("RKS {}.00", point.curve_value(computed) as i32),
        });
    }
    if let Some(index) = rks_peak(points, computed) {
        let point = &points[index];
        out.push(Milestone {
            at: point.observed_at,
            day: day_text(point.observed_at),
            kind: MilestoneKind::Peak,
            text: format!("RKS {:.4}", point.curve_value(computed)),
        });
    }
    if let Some((index, gain)) = rks_last_gain(points, computed) {
        let point = &points[index];
        out.push(Milestone {
            at: point.observed_at,
            day: day_text(point.observed_at),
            kind: MilestoneKind::Recent,
            text: format!("+{gain:.4}"),
        });
    }
    out.sort_by_key(|item| item.at);
    out
}

pub fn pick_milestones(items: &[Milestone], max: usize) -> Vec<Milestone> {
    if items.len() <= max {
        return items.to_vec();
    }
    if max < 1 {
        return Vec::new();
    }
    let mut latest: Vec<(MilestoneKind, usize)> = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        match latest.iter_mut().find(|(kind, _)| *kind == item.kind) {
            Some(slot) => slot.1 = index,
            None => latest.push((item.kind, index)),
        }
    }
    latest.sort_by_key(|(_, index)| *index);
    let mut picked: Vec<usize> = Vec::with_capacity(max);
    for (_, index) in latest.iter().rev() {
        if picked.len() >= max {
            break;
        }
        picked.push(*index);
    }
    for index in (0..items.len()).rev() {
        if picked.len() >= max {
            break;
        }
        if !picked.contains(&index) {
            picked.push(index);
        }
    }
    picked.sort_by_key(|index| *index);
    picked
        .into_iter()
        .map(|index| items[index].clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Difficulty;

    fn entry(user: &str, rks: f64, challenge: i64) -> LeaderRow {
        LeaderRow {
            user_id: user.to_string(),
            nickname: format!("名 {user}"),
            avatar: String::from("Introduction"),
            rks,
            challenge,
        }
    }

    fn point(at: i64, rks: f64) -> RksPoint {
        RksPoint {
            observed_at: at,
            rks,
            computed: rks,
            records: 0,
            phi: 0,
            challenge: 0,
        }
    }

    fn event(
        at: i64,
        song: &str,
        has_old: bool,
        old_score: i32,
        new_score: i32,
        old_fc: bool,
        new_fc: bool,
    ) -> ScoreEvent {
        ScoreEvent {
            observed_at: at,
            song_id: song.to_string(),
            difficulty: Difficulty::In,
            has_old,
            old_score,
            old_acc: 0.0,
            old_fc,
            new_score,
            new_acc: 0.0,
            new_fc,
            old_rks: 0.0,
            new_rks: 0.0,
        }
    }

    #[test]
    fn rank_rows_place_me_and_count_the_omitted() {
        let board = LeaderBoard {
            total: 4_096,
            me_place: 12,
            me: Some(entry("me", 15.9, 502)),
            top: vec![
                entry("a", 16.4, 300),
                entry("b", 16.2, 0),
                entry("c", 16.0, 501),
            ],
        };
        let rows = rank_rows(&board, false, "全服排名");
        assert!(rows.has_data);
        assert_eq!(rows.total, 4_096);
        assert_eq!(rows.scope, "全服排名");
        assert_eq!(rows.top.len(), 3);
        assert_eq!(rows.top[0].place, 1);
        assert_eq!(rows.top[2].place, 3);
        assert!(rows.top.iter().all(|row| !row.me));
        assert_eq!(rows.me.place, 12);
        assert_eq!(rows.me.badge_level, 5);
        assert_eq!(rows.me.badge, 2);
        assert_eq!(rows.omitted, 8);
        assert_eq!(rows.top[0].badge_level, 3);
    }

    #[test]
    fn hidden_me_row_drops_place_and_omitted() {
        let board = LeaderBoard {
            total: 512,
            me_place: 2,
            me: Some(entry("me", 16.0, 0)),
            top: vec![entry("a", 16.4, 0), entry("me", 16.0, 0)],
        };
        let rows = rank_rows(&board, true, "");
        assert!(rows.me.hidden);
        assert_eq!(rows.me.place, 0);
        assert_eq!(rows.omitted, 0);
        assert!(rows.top.iter().all(|row| !row.me));
        assert_eq!(
            rank_rows(&LeaderBoard::default(), false, ""),
            RankBoard::default()
        );
    }

    #[test]
    fn me_row_is_highlighted_inside_the_top() {
        let board = LeaderBoard {
            total: 90,
            me_place: 2,
            me: Some(entry("me", 16.0, 0)),
            top: vec![
                entry("a", 16.4, 0),
                entry("me", 16.0, 0),
                entry("b", 15.4, 0),
            ],
        };
        let rows = rank_rows(&board, false, "");
        assert!(rows.top[1].me);
        assert_eq!(rows.omitted, 0);
    }

    fn remote(name: &str, avatar: &str, rks: f64, challenge: i64) -> LeaderRow {
        LeaderRow {
            user_id: String::new(),
            nickname: name.to_string(),
            avatar: avatar.to_string(),
            rks,
            challenge,
        }
    }

    fn ranked(place: i32, row: LeaderRow) -> RankedLeaderRow {
        RankedLeaderRow { place, row }
    }

    #[test]
    fn window_identity_recenters_ties_and_deduplicates_pages() {
        let me = LeaderRow {
            user_id: String::from("qq-me"),
            nickname: String::from("什么时候才能上16"),
            avatar: String::from("Credits"),
            rks: 15.257_76,
            challenge: 345,
        };
        let duplicate = remote("古希腊掌管糊的神", "云女孩", 15.257_757_4, 513);
        let window = LeaderWindow {
            total: 162_492,
            me_place: 82_189,
            me: Some(me),
            rows: vec![
                ranked(
                    82_186,
                    remote("俺木息168L", "Oblivion: PHIN", 15.257_839, 248),
                ),
                ranked(
                    82_187,
                    remote("in", "Artificial Existence", 15.257_803, 348),
                ),
                ranked(
                    82_188,
                    remote("什么时候才能上16", "Credits", 15.257_783, 345),
                ),
                ranked(82_189, duplicate.clone()),
                ranked(82_189, duplicate),
                ranked(
                    82_190,
                    remote("咿呀咿呀哟咿呀咿呀哟", "FULi AUTO SHOOTER", 15.257_747, 245),
                ),
                ranked(82_185, remote("月下独酌", "开心病2", 15.257_843, 445)),
            ],
        };
        let rows = window_rows(&window, false, "全服排名");
        assert_eq!(rows.me.place, 82_188, "标题名次必须等于本人真实行");
        assert_eq!(rows.top.len(), RANK_WINDOW);
        let places: Vec<i32> = rows.top.iter().map(|row| row.place).collect();
        assert_eq!(places, [82_185, 82_186, 82_187, 82_188, 82_189, 82_190]);
        assert!(
            places.windows(2).all(|pair| pair[0] < pair[1]),
            "窗口必须严格递增且无重复名次"
        );
        assert_eq!(
            rows.top
                .iter()
                .filter(|row| row.nickname == "古希腊掌管糊的神")
                .count(),
            1,
            "重叠分页的重复玩家必须去重"
        );
        let highlighted: Vec<&RankRow> = rows.top.iter().filter(|row| row.me).collect();
        assert_eq!(highlighted.len(), 1);
        assert_eq!(highlighted[0].place, 82_188);
        assert_eq!(highlighted[0].nickname, "什么时候才能上16");
        assert_eq!(highlighted[0].badge, 45);
        assert_eq!(highlighted[0].badge_level, 3);
        assert_eq!(rows.me.place, highlighted[0].place);
        assert!(
            !rows.top.iter().any(|row| row.place == 82_189 && row.me),
            "估算名次上的路人绝不能获得高亮"
        );
    }

    #[test]
    fn window_boundaries_dedupe_pages_and_never_highlight_strangers() {
        let centers = crate::backend::phi::window_centers(1, 6);
        let mut pages = Vec::new();
        for center in centers {
            for place in (center - 2)..=(center + 2) {
                let index = place.max(1);
                pages.push(ranked(
                    index as i32,
                    remote(
                        &format!("玩家{index}"),
                        &format!("头像{index}"),
                        16.0 - index as f64 * 0.01,
                        500 + index,
                    ),
                ));
            }
        }
        let deduped = dedupe_window_rows(pages);
        let places: Vec<i32> = deduped.iter().map(|item| item.place).collect();
        assert_eq!(places, [1, 2, 3, 4, 5, 6, 7, 8]);
        assert!(places.windows(2).all(|pair| pair[0] < pair[1]));

        for (place, expected_pos) in [(1_i64, 0_usize), (2, 1)] {
            let me = remote("榜首我", "头像我", 16.0, 600);
            let rows: Vec<RankedLeaderRow> = (1..=6)
                .map(|at| {
                    let who = if at == place {
                        me.clone()
                    } else {
                        remote(
                            &format!("玩家{at}"),
                            &format!("头像{at}"),
                            16.0 - at as f64 * 0.01,
                            500 + at,
                        )
                    };
                    ranked(at as i32, who)
                })
                .collect();
            let board = window_rows(
                &LeaderWindow {
                    total: 100,
                    me_place: place,
                    me: Some(me),
                    rows,
                },
                false,
                "全服排名",
            );
            assert_eq!(i64::from(board.me.place), place);
            assert_eq!(board.top.len(), RANK_WINDOW);
            assert_eq!(
                board.top.iter().position(|row| row.me),
                Some(expected_pos),
                "#{place} 边界窗口本人位置错误"
            );
            assert_eq!(
                board.top.iter().filter(|row| row.me).count(),
                1,
                "只能有唯一高亮本人"
            );
        }

        let me = remote("末位我", "头像尾", 15.0, 600);
        let rows: Vec<RankedLeaderRow> = (95..=100)
            .map(|at| {
                let who = if at == 100 {
                    me.clone()
                } else {
                    remote(
                        &format!("玩家{at}"),
                        &format!("头像{at}"),
                        16.0 - at as f64 * 0.01,
                        500 + at,
                    )
                };
                ranked(at as i32, who)
            })
            .collect();
        let tail = window_rows(
            &LeaderWindow {
                total: 100,
                me_place: 100,
                me: Some(me),
                rows,
            },
            false,
            "全服排名",
        );
        let places: Vec<i32> = tail.top.iter().map(|row| row.place).collect();
        assert_eq!(places, [95, 96, 97, 98, 99, 100]);
        assert!(tail.top[5].me);
        assert_eq!(tail.top.iter().filter(|row| row.me).count(), 1);

        let missing = remote("窗口外我", "头像外", 15.5, 600);
        let rows: Vec<RankedLeaderRow> = (1..=6)
            .map(|at| {
                ranked(
                    at as i32,
                    remote(
                        &format!("路人{at}"),
                        &format!("路人头像{at}"),
                        15.5 - at as f64 * 0.01,
                        400 + at,
                    ),
                )
            })
            .collect();
        let fallback = window_rows(
            &LeaderWindow {
                total: 100,
                me_place: 2,
                me: Some(missing),
                rows,
            },
            false,
            "全服排名",
        );
        let places: Vec<i32> = fallback.top.iter().map(|row| row.place).collect();
        assert_eq!(places, [1, 2, 3, 4, 5, 6]);
        let highlighted: Vec<&RankRow> = fallback.top.iter().filter(|row| row.me).collect();
        assert_eq!(highlighted.len(), 1);
        assert_eq!(highlighted[0].place, 2);
        assert_eq!(highlighted[0].nickname, "窗口外我");
        assert!(
            !fallback
                .top
                .iter()
                .any(|row| row.nickname.starts_with("路人") && row.me),
            "未找到身份时必须构造本人行，不能误高亮路人"
        );
    }

    #[test]
    fn milestones_cover_joined_phi_fc_break_peak_and_gain() {
        let events = vec![
            event(10, "A", true, 950_000, 1_000_000, true, true),
            event(20, "B", true, 900_000, 990_000, false, true),
        ];
        let points = vec![
            point(0, 13.90),
            point(100, 14.91),
            point(200, 15.02),
            point(300, 15.34),
            point(400, 15.30),
        ];
        let list = milestones(&events, &points, 5, 5 + 400 * 86_400);
        let kinds: Vec<MilestoneKind> = list.iter().map(|item| item.kind).collect();
        assert_eq!(kinds[0], MilestoneKind::Joined);
        assert_eq!(list[0].text, "到现在 1 年 35 天");
        assert!(kinds.contains(&MilestoneKind::FirstPhi));
        assert!(kinds.contains(&MilestoneKind::FirstFc));
        assert_eq!(
            list.iter()
                .filter(|item| item.kind == MilestoneKind::Rks)
                .count(),
            MILESTONE_BREAKS
        );
        let rks: Vec<&Milestone> = list
            .iter()
            .filter(|item| item.kind == MilestoneKind::Rks)
            .collect();
        assert_eq!(rks[0].text, "RKS 14.00");
        assert_eq!(rks[1].text, "RKS 15.00");
        let peak = list
            .iter()
            .find(|item| item.kind == MilestoneKind::Peak)
            .unwrap();
        assert_eq!(peak.text, "RKS 15.3400");
        assert_eq!(peak.day, day_text(300));
        let recent = list
            .iter()
            .find(|item| item.kind == MilestoneKind::Recent)
            .unwrap();
        assert_eq!(recent.text, "+0.3200");
        assert!(list.windows(2).all(|pair| pair[0].at <= pair[1].at));
        assert_eq!(
            list.iter()
                .find(|item| item.kind == MilestoneKind::FirstPhi)
                .unwrap()
                .text,
            "A"
        );
    }

    #[test]
    fn milestones_skip_the_fc_that_is_the_first_phi() {
        let events = vec![event(10, "A", true, 950_000, 1_000_000, true, true)];
        let list = milestones(&events, &[], 0, 0);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].kind, MilestoneKind::FirstPhi);
    }

    #[test]
    fn pick_keeps_one_row_per_kind_newest_first() {
        let items: Vec<Milestone> = (0..7)
            .map(|index| Milestone {
                at: index,
                day: String::new(),
                kind: MilestoneKind::Rks,
                text: String::new(),
            })
            .collect();
        let picked = pick_milestones(&items, 5);
        assert_eq!(picked.len(), 5);
        assert_eq!(picked[picked.len() - 1].at, 6);
        let mixed = vec![
            Milestone {
                at: 1,
                day: String::new(),
                kind: MilestoneKind::Joined,
                text: String::new(),
            },
            Milestone {
                at: 2,
                day: String::new(),
                kind: MilestoneKind::Peak,
                text: String::new(),
            },
            Milestone {
                at: 3,
                day: String::new(),
                kind: MilestoneKind::Rks,
                text: String::new(),
            },
            Milestone {
                at: 4,
                day: String::new(),
                kind: MilestoneKind::Rks,
                text: String::new(),
            },
            Milestone {
                at: 5,
                day: String::new(),
                kind: MilestoneKind::Peak,
                text: String::new(),
            },
            Milestone {
                at: 6,
                day: String::new(),
                kind: MilestoneKind::Recent,
                text: String::new(),
            },
        ];
        let picked = pick_milestones(&mixed, 3);
        assert_eq!(picked.len(), 3);
        assert_eq!(picked[0].at, 4);
        assert_eq!(picked[1].at, 5);
        assert_eq!(picked[2].at, 6);
    }

    #[test]
    fn dan_of_splits_level_and_progress() {
        assert_eq!(dan_of(0), Dan::default());
        assert_eq!(
            dan_of(501),
            Dan {
                level: 5,
                progress: 1
            }
        );
        assert_eq!(
            dan_of(399),
            Dan {
                level: 3,
                progress: 99
            }
        );
        assert_eq!(
            dan_of(999),
            Dan {
                level: 5,
                progress: 99
            }
        );
        assert_eq!(
            dan_of(227),
            Dan {
                level: 2,
                progress: 27
            }
        );
    }
}
