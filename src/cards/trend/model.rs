use aurorix_render::skia_safe::Rect;
use chrono::{DateTime, Datelike, TimeZone, Utc};

use crate::repo::RksPoint;

pub const MAX_POINTS: usize = 240;

pub const TARGET_TICKS: usize = 5;

pub const MAX_TICKS: usize = 6;

pub const PAD_RATIO: f64 = 0.10;

pub const MIN_Y_STEP: f64 = 0.02;

pub const MIN_Y_SPAN: f64 = 0.08;

pub const FLAT_EPS: f64 = 1e-4;

pub const Y_STEPS: [f64; 16] = [
    0.02, 0.05, 0.10, 0.20, 0.25, 0.50, 1.00, 2.00, 2.50, 5.00, 10.00, 20.00, 25.00, 50.00, 100.00,
    200.00,
];

pub const LOCKED: usize = 4;

pub const X_TICKS: usize = 6;

pub const HOUR: i64 = 3_600;

pub const DAY: i64 = 86_400;

pub const SHORT_FORMATS: i64 = 6 * DAY;

pub const CROSS_YEAR_FORMATS: i64 = 3 * 365 * DAY;

pub const CHALLENGE_TIERS: i64 = 5;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub ts: i64,
    pub rks: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChallengeRank {
    pub tier: i64,
    pub level: i64,
}

impl ChallengeRank {
    pub fn parse(raw: i64) -> Option<Self> {
        if raw <= 0 {
            return None;
        }
        let tier = raw / 100;
        let level = raw % 100;
        if !(1..=CHALLENGE_TIERS).contains(&tier) || level < 1 {
            return None;
        }
        Some(Self { tier, level })
    }

    pub fn raw(&self) -> i64 {
        self.tier * 100 + self.level
    }

    pub fn name(&self) -> &'static str {
        CHALLENGE_NAMES[(self.tier - 1).clamp(0, CHALLENGE_TIERS - 1) as usize]
    }
}

pub const CHALLENGE_NAMES: [&str; 5] = ["绿", "蓝", "红", "金", "彩"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChallengePoint {
    pub ts: i64,
    pub rank: Option<ChallengeRank>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Domain {
    pub start: i64,
    pub end: i64,
}

impl Domain {
    pub fn span(&self) -> i64 {
        (self.end - self.start).max(0)
    }

    pub fn single(&self) -> bool {
        self.end <= self.start
    }

    pub fn at(&self, index: usize, count: usize) -> i64 {
        if count <= 1 || self.single() {
            return self.start;
        }
        self.start + self.span() * index as i64 / (count as i64 - 1)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Anchor {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct XLabel {
    pub ts: i64,
    pub text: String,
    pub anchor: Anchor,
}


#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ticks {
    pub low: f64,
    pub high: f64,
    pub step: f64,
    pub count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct YScale {
    pub low: f64,
    pub high: f64,
    pub top: f32,
    pub bottom: f32,
}

impl YScale {
    pub fn of(plot: Rect, ticks: &Ticks) -> Self {
        Self {
            low: ticks.low,
            high: ticks.high,
            top: plot.top(),
            bottom: plot.bottom(),
        }
    }

    pub fn y_of(&self, value: f64) -> f32 {
        let span = (self.high - self.low).max(1e-9);
        let ratio = ((value - self.low) / span).clamp(0.0, 1.0);
        (self.bottom - ratio as f32 * (self.bottom - self.top)).round()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Series {
    pub points: Vec<Point>,
    pub challenge: Vec<ChallengePoint>,
    pub total: usize,
    pub first: Point,
    pub last: Point,
    pub low: Point,
    pub high: Point,
}

impl Series {
    pub fn of(raw: &[Point]) -> Option<Self> {
        let mut kept: Vec<Point> = raw
            .iter()
            .copied()
            .filter(|point| point.rks > 0.0)
            .collect();
        if kept.is_empty() {
            return None;
        }
        kept.sort_by_key(|point| point.ts);
        let total = kept.len();
        let first = kept[0];
        let last = kept[total - 1];
        let mut low = kept[0];
        let mut high = kept[0];
        for point in &kept {
            if point.rks < low.rks {
                low = *point;
            }
            if point.rks > high.rks {
                high = *point;
            }
        }
        Some(Self {
            points: decimate(&kept, MAX_POINTS),
            challenge: Vec::new(),
            total,
            first,
            last,
            low,
            high,
        })
    }

    pub fn set_challenge(&mut self, points: Vec<ChallengePoint>) {
        let mut out: Vec<ChallengePoint> = Vec::with_capacity(points.len());
        for point in points {
            if out.last().map(|last| last.rank == point.rank).unwrap_or(false) {
                continue;
            }
            out.push(point);
        }
        self.challenge = out;
    }

    pub fn has_challenge(&self) -> bool {
        self.challenge.iter().any(|point| point.rank.is_some())
    }


    pub fn from_repo(points: &[RksPoint]) -> Option<Self> {
        let computed = RksPoint::prefers_computed(points);
        let mapped: Vec<Point> = points
            .iter()
            .map(|point| Point {
                ts: point.observed_at,
                rks: point.curve_value(computed),
            })
            .collect();
        let mut series = Self::of(&mapped)?;
        let challenge: Vec<ChallengePoint> = points
            .iter()
            .map(|point| ChallengePoint {
                ts: point.observed_at,
                rank: ChallengeRank::parse(point.challenge),
            })
            .collect();
        series.set_challenge(challenge);
        Some(series)
    }

    pub fn delta(&self) -> f64 {
        self.last.rks - self.first.rks
    }

    pub fn span_seconds(&self) -> i64 {
        (self.last.ts - self.first.ts).max(0)
    }

    pub fn days(&self) -> i64 {
        self.span_seconds().div_euclid(DAY).max(1)
    }

    pub fn flat(&self) -> bool {
        (self.high.rks - self.low.rks).abs() < FLAT_EPS
    }

    pub fn decimated(&self) -> bool {
        self.points.len() < self.total
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Milestone {
    pub ts: i64,
    pub rank: ChallengeRank,
}

pub fn milestones(challenge: &[ChallengePoint], domain: &Domain) -> Vec<Milestone> {
    let mut out: Vec<Milestone> = Vec::with_capacity(challenge.len());
    let mut last: Option<ChallengeRank> = None;
    for point in challenge {
        let Some(rank) = point.rank else {
            continue;
        };
        if last == Some(rank) {
            continue;
        }
        last = Some(rank);
        if point.ts < domain.start || point.ts > domain.end {
            continue;
        }
        out.push(Milestone {
            ts: point.ts,
            rank,
        });
    }
    out
}

pub fn domain_of(series: &Series, window: Option<(i64, i64)>) -> Domain {
    match window {
        Some((start, end)) => Domain {
            start,
            end: end.max(start),
        },
        None => Domain {
            start: series.first.ts,
            end: series.last.ts,
        },
    }
}

pub fn decimate(points: &[Point], max: usize) -> Vec<Point> {
    if points.len() <= max {
        return points.to_vec();
    }
    let buckets = ((max.saturating_sub(LOCKED)) / 2).max(1);
    let size = points.len().div_ceil(buckets).max(1);
    let mut keep: Vec<usize> = Vec::with_capacity(max);
    for chunk_start in (0..points.len()).step_by(size) {
        let chunk = &points[chunk_start..(chunk_start + size).min(points.len())];
        let mut lo = 0usize;
        let mut hi = 0usize;
        for (offset, point) in chunk.iter().enumerate() {
            if point.rks < chunk[lo].rks {
                lo = offset;
            }
            if point.rks > chunk[hi].rks {
                hi = offset;
            }
        }
        keep.push(chunk_start + lo.min(hi));
        keep.push(chunk_start + hi.max(lo));
    }
    keep.push(0);
    keep.push(points.len() - 1);
    let mut lowest = 0usize;
    let mut highest = 0usize;
    for (index, point) in points.iter().enumerate() {
        if point.rks < points[lowest].rks {
            lowest = index;
        }
        if point.rks > points[highest].rks {
            highest = index;
        }
    }
    keep.push(lowest);
    keep.push(highest);
    keep.sort_unstable();
    keep.dedup();
    keep.into_iter().map(|index| points[index]).collect()
}

fn ticks_with_step(low: f64, high: f64, step: f64) -> Ticks {
    let floor = (low / step).floor() * step;
    let ceil = (high / step).ceil() * step;
    Ticks {
        low: floor,
        high: ceil,
        step,
        count: ((ceil - floor) / step).round() as usize + 1,
    }
}

fn ticks_are_distinct(ticks: &Ticks) -> bool {
    let mut previous_text: Option<String> = None;
    let mut previous_value = f64::NEG_INFINITY;
    for index in 0..ticks.count {
        let value = ticks_value(ticks, index);
        if !value.is_finite() || value <= previous_value {
            return false;
        }
        let text = tick_text(value, ticks.step);
        if previous_text.as_deref() == Some(text.as_str()) {
            return false;
        }
        previous_value = value;
        previous_text = Some(text);
    }
    true
}

fn y_ticks_valid(ticks: &Ticks) -> bool {
    (4..=MAX_TICKS + 1).contains(&ticks.count)
        && ticks.step >= MIN_Y_STEP * (1.0 - 1e-9)
        && ticks.high - ticks.low >= MIN_Y_SPAN * (1.0 - 1e-6)
        && ticks_are_distinct(ticks)
}

pub fn nice_ticks(low: f64, high: f64) -> Ticks {
    let (low, high) = match low.is_finite() && high.is_finite() {
        true => (low.min(high), low.max(high)),
        false => (0.0, 0.0),
    };
    let center = (low + high) / 2.0;
    let raw_span = high - low;
    let (base_low, base_high) = match raw_span < MIN_Y_SPAN {
        true => (center - MIN_Y_SPAN / 2.0, center + MIN_Y_SPAN / 2.0),
        false => {
            let pad = raw_span * PAD_RATIO;
            (low - pad, high + pad)
        }
    };
    let span = base_high - base_low;
    for step in Y_STEPS {
        if step * (MAX_TICKS as f64) < span - 1e-9 {
            continue;
        }
        let ticks = ticks_with_step(base_low, base_high, step);
        if y_ticks_valid(&ticks) {
            return ticks;
        }
    }
    ticks_with_step(base_low, base_high, Y_STEPS[Y_STEPS.len() - 1])
}

pub fn ticks_value(ticks: &Ticks, index: usize) -> f64 {
    ticks.low + ticks.step * index as f64
}

pub fn decimals_for(step: f64) -> usize {
    match step < 0.01 {
        true => 3,
        false => 2,
    }
}

pub fn tick_text(value: f64, step: f64) -> String {
    format!("{value:.width$}", width = decimals_for(step))
}

fn at(ts: i64) -> DateTime<Utc> {
    Utc.timestamp_opt(ts, 0).single().unwrap_or_default()
}

pub fn same_day(first: i64, last: i64) -> bool {
    at(first).date_naive() == at(last).date_naive()
}

fn same_year(first: i64, last: i64) -> bool {
    at(first).year() == at(last).year()
}

fn clock_of(ts: i64) -> String {
    at(ts).format("%H:%M").to_string()
}

fn day_clock_of(ts: i64) -> String {
    at(ts).format("%m-%d %H:%M").to_string()
}

fn month_day_of(ts: i64) -> String {
    at(ts).format("%m-%d").to_string()
}

fn full_date_of(ts: i64) -> String {
    at(ts).format("%Y-%m-%d").to_string()
}

pub fn x_texts(domain: &Domain, stamps: &[i64]) -> Vec<String> {
    let span = domain.span();
    let same_year_span = same_year(domain.start, domain.end);
    let same_day_span = same_day(domain.start, domain.end);
    let distinct_days = stamps.windows(2).all(|pair| !same_day(pair[0], pair[1]));
    let mut out = Vec::with_capacity(stamps.len());
    for (index, ts) in stamps.iter().enumerate() {
        let previous = index.checked_sub(1).map(|prev| stamps[prev]);
        let new_day = previous.map(|prev| !same_day(prev, *ts)).unwrap_or(true);
        let new_year = previous
            .map(|prev| at(prev).year() != at(*ts).year())
            .unwrap_or(true);
        let text = if span <= DAY && same_day_span {
            clock_of(*ts)
        } else if span <= 2 * DAY {
            match new_day {
                true => day_clock_of(*ts),
                false => clock_of(*ts),
            }
        } else if span <= SHORT_FORMATS {
            match distinct_days || !new_day {
                true => month_day_of(*ts),
                false => day_clock_of(*ts),
            }
        } else if same_year_span {
            month_day_of(*ts)
        } else if span <= CROSS_YEAR_FORMATS {
            match new_year {
                true => full_date_of(*ts),
                false => month_day_of(*ts),
            }
        } else {
            match new_year {
                true => at(*ts).format("%Y-%m").to_string(),
                false => at(*ts).format("%m月").to_string(),
            }
        };
        out.push(text);
    }
    out
}

pub fn x_labels(domain: &Domain, count: usize) -> Vec<XLabel> {
    let count = count.max(2);
    if domain.single() {
        return vec![
            XLabel {
                ts: domain.start,
                text: full_date_of(domain.start),
                anchor: Anchor::Left,
            },
            XLabel {
                ts: domain.end,
                text: full_date_of(domain.end),
                anchor: Anchor::Right,
            },
        ];
    }
    let stamps: Vec<i64> = (0..count).map(|index| domain.at(index, count)).collect();
    let texts = x_texts(domain, &stamps);
    let mut out: Vec<XLabel> = Vec::with_capacity(count);
    for (index, (ts, text)) in stamps.iter().zip(texts).enumerate() {
        let anchor = match index {
            0 => Anchor::Left,
            last if last + 1 == count => Anchor::Right,
            _ => Anchor::Center,
        };
        if out.last().map(|item| item.text == text).unwrap_or(false) {
            continue;
        }
        out.push(XLabel {
            ts: *ts,
            text,
            anchor,
        });
    }
    out
}

pub fn y_domain(series: &Series) -> (f64, f64) {
    (series.low.rks, series.high.rks)
}

pub fn day_text(ts: i64) -> String {
    at(ts).format("%Y-%m-%d").to_string()
}

pub fn clock_text(ts: i64) -> String {
    at(ts).format("%Y-%m-%d %H:%M").to_string()
}

pub fn created_text(ts: i64) -> String {
    format!("Created At {}", clock_text(ts))
}

pub fn chart_note(series: &Series) -> String {
    if series.total <= 1 {
        return format!("共 {} 次", series.total);
    }
    match series.decimated() {
        true => format!(
            "跨度 {} 天 · {} 点（{} 次抽稀）",
            series.days(),
            series.points.len(),
            series.total
        ),
        false => format!("跨度 {} 天", series.days()),
    }
}

pub fn delta_text(delta: f64) -> String {
    format!("{delta:+.4}")
}

pub fn backdrop_song(seed: &str, songs: &[String]) -> String {
    if songs.is_empty() {
        return String::new();
    }
    let hash = crate::service::fingerprint("trend.backdrop", &seed);
    songs[(hash % songs.len() as u64) as usize].clone()
}

pub fn plot_x(plot: Rect, domain: &Domain, ts: i64) -> f32 {
    let span = domain.span().max(1);
    let ratio = (ts - domain.start) as f64 / span as f64;
    let raw = plot.left() + (ratio as f32) * plot.width();
    raw.clamp(plot.left(), plot.right()).round()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dense() -> Vec<Point> {
        (0..500)
            .map(|index| Point {
                ts: 1_700_000_000 + index as i64 * HOUR,
                rks: 15.0 + (index as f64 * 0.31).sin() * 0.35 + index as f64 * 0.0004,
            })
            .collect()
    }

    #[test]
    fn decimation_keeps_extremes_and_caps_the_point_count() {
        let raw = dense();
        let series = Series::of(&raw).expect("五百条必须有序列");
        assert!(series.points.len() <= MAX_POINTS, "抽稀点数 {}", series.points.len());
        assert!(series.points.len() < series.total);
        assert_eq!(series.first, raw[0]);
        assert_eq!(series.last, raw[raw.len() - 1]);
        assert!(series.points.contains(&series.high), "峰值必须原样保留");
        assert!(series.points.contains(&series.low), "谷值必须原样保留");
        assert_eq!(series.points[0], series.first);
        assert_eq!(series.points[series.points.len() - 1], series.last);
        assert!(series
            .points
            .windows(2)
            .all(|pair| pair[0].ts <= pair[1].ts), "抽稀后时间必须单调");
        assert!(Series::of(&raw).unwrap() == series, "同输入必须同输出");
    }

    #[test]
    fn nice_ticks_cover_the_range_with_five_or_six_lines() {
        for (low, high) in [(16.312, 16.974), (10.0, 10.001), (7.5, 15.25)] {
            let ticks = nice_ticks(low, high);
            assert!(
                (4..=MAX_TICKS + 1).contains(&ticks.count),
                "{low}..{high} 刻度数 {}",
                ticks.count
            );
            assert!(ticks.low <= low && ticks.high >= high, "刻度必须覆盖数据区间");
            assert!(ticks.step > 0.0);
            assert!((ticks_value(&ticks, ticks.count - 1) - ticks.high).abs() < 1e-9);
        }
        let rks = nice_ticks(16.312, 16.974);
        assert!(
            (5..=MAX_TICKS).contains(&rks.count),
            "真实 RKS 区间必须是 5-6 条刻度，实际 {}",
            rks.count
        );
        let flat = nice_ticks(16.5, 16.5);
        assert!(flat.low < 16.5 && flat.high > 16.5, "平线必须上下扩");
        assert!(
            ((flat.low + flat.high) / 2.0 - 16.5).abs() < 0.02,
            "平线必须稳居中心"
        );
        assert_eq!(decimals_for(0.005), 3);
        assert_eq!(decimals_for(0.02), 2);
        assert_eq!(tick_text(16.4, 0.2), "16.40");
    }

    #[test]
    fn x_axis_is_strictly_even_and_never_repeats() {
        let windows = [
            (1_760_486_400, 1_760_486_400 + 30 * DAY),
            (1_760_486_400, 1_760_486_400 + 305 * DAY),
            (1_760_486_400, 1_760_486_400 + 20 * HOUR),
            (1_760_486_400, 1_760_486_400 + 3 * DAY),
            (1_760_486_400, 1_760_486_400 + 1_600 * DAY),
        ];
        let plot = Rect::from_xywh(128.0, 339.0, 1466.0, 485.0);
        for (start, end) in windows {
            let domain = Domain { start, end };
            let labels = x_labels(&domain, X_TICKS);
            assert_eq!(labels.len(), X_TICKS, "必须出满 6 个等距刻度: {labels:?}");
            assert_eq!(labels[0].anchor, Anchor::Left);
            assert_eq!(labels[labels.len() - 1].anchor, Anchor::Right);
            let xs: Vec<f32> = labels
                .iter()
                .map(|label| plot_x(plot, &domain, label.ts))
                .collect();
            assert!((xs[0] - plot.left()).abs() < 1e-6, "首刻度必须贴左缘");
            assert!((xs[xs.len() - 1] - plot.right()).abs() < 1e-6, "末刻度必须贴右缘");
            let gaps: Vec<f32> = xs.windows(2).map(|pair| pair[1] - pair[0]).collect();
            let max = gaps.iter().cloned().fold(f32::MIN, f32::max);
            let min = gaps.iter().cloned().fold(f32::MAX, f32::min);
            assert!(
                min > 0.0 && max / min <= 1.02,
                "相邻刻度像素间距必须等距: {gaps:?}"
            );
            for pair in labels.windows(2) {
                assert_ne!(pair[0].text, pair[1].text, "相邻刻度不得出现重复字符串");
            }
        }
    }

    #[test]
    fn x_labels_speak_the_shortest_clear_date() {
        let texts = |start: i64, end: i64| {
            let domain = Domain { start, end };
            let stamps: Vec<i64> = (0..X_TICKS).map(|index| domain.at(index, X_TICKS)).collect();
            x_texts(&domain, &stamps)
        };
        let day = 1_746_835_200;
        let hourly = texts(day, day + 12 * HOUR);
        assert!(
            hourly.iter().all(|text| text.len() == 5 && text.contains(':')),
            "同一天内只显 HH:MM: {hourly:?}"
        );
        let cross_day = texts(day, day + 36 * HOUR);
        assert!(cross_day[0].len() > 5, "跨天首刻度必须带日期: {cross_day:?}");
        assert!(
            cross_day.iter().any(|text| text.len() == 5),
            "同日后续刻度必须精简为 HH:MM: {cross_day:?}"
        );
        let four_days = texts(day, day + 4 * DAY);
        assert!(
            four_days
                .iter()
                .all(|text| text.len() == 5 || text.len() == 11),
            "48h..6d 只允许 MM-DD 或 MM-DD HH:MM: {four_days:?}"
        );
        let same_year = texts(1_736_467_200, 1_736_467_200 + 90 * DAY);
        assert!(
            same_year.iter().all(|text| text.len() == 5 && !text.contains(':')),
            "同年只显 MM-DD: {same_year:?}"
        );
        let cross_year = texts(day, day + 305 * DAY);
        assert_eq!(cross_year[0].len(), 10, "跨年首刻度必须带 4 位年份: {cross_year:?}");
        assert_eq!(
            cross_year.iter().filter(|text| text.len() == 10).count(),
            2,
            "只允许首刻度与新年首个刻度带年份: {cross_year:?}"
        );
        let multi = texts(day, day + 1_500 * DAY);
        assert!(
            multi[0].len() == 7 && multi[0].contains('-'),
            "多年首刻度用 YYYY-MM: {multi:?}"
        );
        assert!(
            multi
                .iter()
                .skip(1)
                .all(|text| text.len() == 7 || text.ends_with('月')),
            "同年后续必须统一为 MM月: {multi:?}"
        );
        assert!(
            multi.iter().filter(|text| text.starts_with('2')).count() >= 2,
            "跨年节点必须带年份: {multi:?}"
        );
    }

    #[test]
    fn single_record_becomes_a_straight_line_at_the_centre() {
        let single = Series::of(&[Point {
            ts: 1_760_486_400,
            rks: 16.0,
        }])
        .expect("单点序列");
        assert_eq!(single.total, 1);
        assert!(single.flat());
        let domain = domain_of(&single, None);
        assert!(domain.single());
        let labels = x_labels(&domain, X_TICKS);
        assert_eq!(labels.len(), 2);
        assert_eq!(labels[0].anchor, Anchor::Left);
        assert_eq!(labels[1].anchor, Anchor::Right);
        let ticks = nice_ticks(single.low.rks, single.high.rks);
        let plot = Rect::from_xywh(128.0, 339.0, 1104.0, 485.0);
        let y = YScale::of(plot, &ticks).y_of(single.last.rks);
        assert_eq!(y, plot.center_y().round());
    }

    #[test]
    fn window_domain_matches_the_requested_period() {
        let raw = dense();
        let series = Series::of(&raw).expect("序列");
        let now = raw[raw.len() - 1].ts;
        let window = (now - 30 * DAY, now);
        let domain = domain_of(&series, Some(window));
        assert_eq!(domain.start, now - 30 * DAY);
        assert_eq!(domain.end, now);
        let all = domain_of(&series, None);
        assert_eq!((all.start, all.end), (series.first.ts, series.last.ts));
    }

    #[test]
    fn challenge_rank_parses_tier_and_level_and_breaks_on_zero() {
        let red = ChallengeRank::parse(319).expect("319 必须是红 19");
        assert_eq!((red.tier, red.level), (3, 19));
        assert_eq!(red.raw(), 319);
        assert_eq!(red.name(), "红");
        let rainbow = ChallengeRank::parse(548).expect("548 必须是彩 48");
        assert_eq!((rainbow.tier, rainbow.level), (5, 48));
        assert_eq!(rainbow.name(), "彩");
        assert_eq!(ChallengeRank::parse(0), None, "未打课题必须断开而不是画到 0");
        assert_eq!(ChallengeRank::parse(100), None, "没有级数不算课题");
        assert_eq!(ChallengeRank::parse(619), None, "超出彩框的档位必须拒绝");
        assert_eq!(ChallengeRank::parse(-319), None);
        let mut series = Series::of(&[
            Point {
                ts: 0,
                rks: 15.0,
            },
            Point {
                ts: DAY,
                rks: 15.1,
            },
        ])
        .expect("序列");
        let domain = Domain {
            start: 0,
            end: 4 * DAY,
        };
        assert!(!series.has_challenge());
        assert!(
            milestones(&series.challenge, &domain).is_empty(),
            "无课题必须整段折叠"
        );
        series.set_challenge(vec![
            ChallengePoint {
                ts: 0,
                rank: None,
            },
            ChallengePoint {
                ts: DAY,
                rank: ChallengeRank::parse(319),
            },
            ChallengePoint {
                ts: 2 * DAY,
                rank: ChallengeRank::parse(319),
            },
            ChallengePoint {
                ts: 3 * DAY,
                rank: ChallengeRank::parse(419),
            },
        ]);
        assert!(series.has_challenge());
        assert_eq!(
            series.challenge.len(),
            3,
            "相同段位必须合并: {:?}",
            series.challenge
        );
        let events = milestones(&series.challenge, &domain);
        assert_eq!(events.len(), 2, "只有两次真实升段: {events:?}");
        assert_eq!(events[0].ts, DAY);
        assert_eq!(events[0].rank.level, 19);
        assert_eq!(events[1].ts, 3 * DAY);
        assert_eq!(events[1].rank.tier, 4);
        assert!(
            milestones(
                &series.challenge,
                &Domain {
                    start: 3 * DAY / 2,
                    end: 5 * DAY / 2,
                },
            )
            .is_empty(),
            "窗口内没有升段时不得凭空生出里程碑"
        );
        let late = milestones(
            &series.challenge,
            &Domain {
                start: 3 * DAY / 2,
                end: 4 * DAY,
            },
        );
        assert_eq!(late.len(), 1, "窗口内只认自己发生的升段: {late:?}");
        assert_eq!(late[0].ts, 3 * DAY);
    }

    #[test]
    fn backdrop_fingerprint_is_deterministic_per_dataset() {
        let songs: Vec<String> = (0..40).map(|index| format!("song{index}")).collect();
        let seed = "user|2025-05-01|184";
        assert_eq!(backdrop_song(seed, &songs), backdrop_song(seed, &songs));
        let other = backdrop_song("user|2025-05-02|185", &songs);
        assert!(songs.contains(&other));
        assert_eq!(backdrop_song(seed, &[]), "");
        assert_eq!(created_text(1_760_486_400), "Created At 2025-10-15 00:00");
    }

    #[test]
    fn tiny_float_tail_stays_flat_without_duplicate_ticks() {
        let raw = [
            Point {
                ts: 1_760_832_000,
                rks: 15.25782,
            },
            Point {
                ts: 1_796_716_800,
                rks: 15.25779,
            },
        ];
        let series = Series::of(&raw).expect("两条记录");
        assert!(series.flat(), "四位精度下无波动必须判平，不得标虚假峰值金点");
        let ticks = nice_ticks(series.low.rks, series.high.rks);
        assert!(
            ticks.high - ticks.low >= MIN_Y_SPAN,
            "微小尾差必须展开到最小视觉跨度: {}",
            ticks.high - ticks.low
        );
        assert!(
            ticks.step >= MIN_Y_STEP,
            "步长不得细于最小步长: {}",
            ticks.step
        );
        let texts: Vec<String> = (0..ticks.count)
            .map(|index| tick_text(ticks_value(&ticks, index), ticks.step))
            .collect();
        for pair in texts.windows(2) {
            assert!(
                pair[0] < pair[1],
                "相邻刻度格式化后必须严格递增且互异: {texts:?}"
            );
        }
        let plot = Rect::from_xywh(128.0, 339.0, 1466.0, 485.0);
        let scale = YScale::of(plot, &ticks);
        let first = scale.y_of(raw[0].rks);
        let last = scale.y_of(raw[1].rks);
        assert!(
            (first - last).abs() < 2.0,
            "浮点噪声不得斜穿画布: {first} vs {last}"
        );
    }

    #[test]
    fn single_and_equal_records_keep_distinct_ticks_without_nan() {
        let single = Series::of(&[Point {
            ts: 1_760_832_000,
            rks: 15.25,
        }])
        .expect("单点序列");
        let equal = Series::of(&[
            Point {
                ts: 1_760_832_000,
                rks: 15.25,
            },
            Point {
                ts: 1_770_000_000,
                rks: 15.25,
            },
            Point {
                ts: 1_796_716_800,
                rks: 15.25,
            },
        ])
        .expect("全平序列");
        let plot = Rect::from_xywh(128.0, 339.0, 1466.0, 485.0);
        for series in [single, equal] {
            assert!(series.flat());
            let ticks = nice_ticks(series.low.rks, series.high.rks);
            assert!(ticks.high - ticks.low >= MIN_Y_SPAN);
            let mut previous = f64::NEG_INFINITY;
            let mut texts = Vec::new();
            for index in 0..ticks.count {
                let value = ticks_value(&ticks, index);
                assert!(value.is_finite(), "刻度不得出现 NaN");
                assert!(value > previous, "刻度必须严格递增: {value}");
                previous = value;
                texts.push(tick_text(value, ticks.step));
            }
            for pair in texts.windows(2) {
                assert!(pair[0] < pair[1], "刻度文本不得重复: {texts:?}");
            }
            let y = YScale::of(plot, &ticks).y_of(series.last.rks);
            assert!(y.is_finite(), "屏幕坐标不得出现 NaN");
        }
    }

    #[test]
    fn wide_range_ticks_keep_the_trend_7_ladder() {
        let ticks = nice_ticks(15.04, 16.28);
        assert_eq!(ticks.step, 0.5, "正常跨度必须保持原有 0.5 步长");
        let texts: Vec<String> = (0..ticks.count)
            .map(|index| tick_text(ticks_value(&ticks, index), ticks.step))
            .collect();
        assert_eq!(texts, ["14.50", "15.00", "15.50", "16.00", "16.50"]);
    }
}
