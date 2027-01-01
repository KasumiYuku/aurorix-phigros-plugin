use crate::domain::span::Span;
use crate::model::{grade_of, Chart, Difficulty, Song, CLEAR_SCORE, MAX_SCORE};

use super::ast::{chart_slot, Plan, ScoreView};

impl Plan {
    pub fn filter_on(&self) -> bool {
        self.songs.is_some()
            || !self.difficulties.is_empty()
            || self.legacy
            || self.sp
            || self.constant.on()
            || self.acc.on()
            || self.score.on()
            || self.rks.on()
            || self.bpm.on()
            || self.notes.on()
            || !self.grades.is_empty()
            || self.states.any()
    }

    pub fn allows_level(&self, level: Difficulty) -> bool {
        difficulty_allowed(self, level)
    }

    pub fn matches_song(&self, song: &Song) -> bool {
        if let Some(songs) = &self.songs {
            if !songs.contains(&song.id) {
                return false;
            }
        }
        if self.states.variant && !song.variant() {
            return false;
        }
        if self.bpm.on() {
            let Some(range) = song.bpm_range else {
                return false;
            };
            if !range.overlaps(&self.bpm) {
                return false;
            }
        }
        true
    }

    pub fn matches_chart(&self, song: &Song, chart: &Chart) -> bool {
        self.matches_song(song) && chart_matches(self, &song.id, chart)
    }

    pub fn matches_score(&self, song: &Song, chart: &Chart, view: &ScoreView) -> bool {
        self.matches_song(song) && chart_matches(self, &song.id, chart) && score_matches(self, view)
    }

    pub fn matches_bare_score(&self, song_id: &str, chart: &Chart, view: &ScoreView) -> bool {
        chart_matches(self, song_id, chart) && score_matches(self, view)
    }

    pub fn describe(&self) -> String {
        let mut parts: Vec<String> = Vec::with_capacity(self.labels.len() + 8);
        parts.extend(self.labels.iter().cloned());
        if self.constant.on() {
            parts.push(format!("定数 {}", self.constant.label()));
        }
        if self.score.on() {
            parts.push(format!("分数 {}", self.score.label()));
        }
        if self.acc.on() {
            parts.push(format!("acc {}%", self.acc.label()));
        }
        if self.rks.on() {
            parts.push(format!("rks {}", self.rks.label()));
        }
        if self.bpm.on() {
            parts.push(format!("bpm {}", self.bpm.label()));
        }
        if self.notes.on() {
            parts.push(format!("物量 {}", self.notes.label()));
        }
        if !self.difficulties.is_empty() {
            parts.push(names(self.difficulties.iter().map(|level| level.name())));
        }
        if self.legacy {
            parts.push(String::from("LEGACY"));
        }
        if self.sp {
            parts.push(String::from("SP"));
        }
        if !self.grades.is_empty() {
            parts.push(names(self.grades.iter().map(|grade| grade.name())));
        }
        if self.states.un_fc {
            parts.push(String::from("未FC"));
        }
        if self.states.un_phi {
            parts.push(String::from("未PHI"));
        }
        if self.states.noclear {
            parts.push(String::from("未通关"));
        }
        if self.states.counted {
            parts.push(String::from("已计入"));
        }
        if self.states.unknown {
            parts.push(String::from("未收录"));
        }
        if self.states.variant {
            parts.push(String::from("变体"));
        }
        if let Some(text) = self.order_text() {
            parts.push(text);
        }
        if let Some(text) = self.group_text() {
            parts.push(String::from(text));
        }
        if let Some(limit) = self.limit {
            parts.push(format!("前 {limit} 条"));
        }
        if let Some(page) = self.page {
            parts.push(format!("第 {page} 页"));
        }
        parts.join(" · ")
    }

    pub fn order_text(&self) -> Option<String> {
        let ordering = self.order?;
        let descending = ordering.key.descending() != ordering.reverse;
        let direction = match descending {
            true => "倒序",
            false => "正序",
        };
        Some(format!("按{}{direction}", ordering.key.label()))
    }

    pub fn group_text(&self) -> Option<&'static str> {
        self.group.map(|group| group.label())
    }
}

fn names(items: impl Iterator<Item = &'static str>) -> String {
    items.collect::<Vec<_>>().join("/")
}

fn within(span: Span, value: f64) -> bool {
    value.is_finite() && span.contains(value)
}

fn difficulty_allowed(plan: &Plan, level: Difficulty) -> bool {
    if plan.difficulties.contains(&level) {
        return true;
    }
    match level {
        Difficulty::Legacy => plan.legacy,
        Difficulty::Sp => plan.sp,
        Difficulty::Ez | Difficulty::Hd | Difficulty::In | Difficulty::At => {
            plan.difficulties.is_empty() && !plan.legacy && !plan.sp
        }
    }
}

fn chart_matches(plan: &Plan, song_id: &str, chart: &Chart) -> bool {
    if !difficulty_allowed(plan, chart.difficulty) {
        return false;
    }
    if let Some(slots) = &plan.song_charts {
        if !slots.contains(&chart_slot(song_id, chart.difficulty)) {
            return false;
        }
    }
    if plan.constant.on() {
        if !chart.known() {
            return false;
        }
        if !within(plan.constant, chart.constant) {
            return false;
        }
    }
    if plan.notes.on() {
        if chart.notes.empty() {
            return false;
        }
        if !within(plan.notes, f64::from(chart.notes.combo())) {
            return false;
        }
    }
    true
}

fn score_matches(plan: &Plan, view: &ScoreView) -> bool {
    if plan.acc.on() && !within(plan.acc, view.acc) {
        return false;
    }
    if plan.score.on() && !within(plan.score, f64::from(view.score)) {
        return false;
    }
    if plan.rks.on() && !within(plan.rks, view.rks) {
        return false;
    }
    if !plan.grades.is_empty() && !plan.grades.contains(&grade_of(view.score, view.fc)) {
        return false;
    }
    if plan.states.un_fc && view.fc {
        return false;
    }
    if plan.states.un_phi && view.score >= MAX_SCORE {
        return false;
    }
    if plan.states.noclear && view.score >= CLEAR_SCORE {
        return false;
    }
    if plan.states.counted && !view.counted {
        return false;
    }
    if plan.states.unknown && !view.unknown {
        return false;
    }
    if plan.states.variant && !view.variant {
        return false;
    }
    true
}
