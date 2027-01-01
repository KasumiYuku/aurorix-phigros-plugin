use std::collections::HashSet;

use crate::domain::span::Span;
use crate::model::{Difficulty, Grade};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ListOrder {
    #[default]
    Constant,
    Rks,
    Acc,
    Score,
    Title,
    Rank,
}

impl ListOrder {
    #[must_use]
    pub const fn descending(self) -> bool {
        match self {
            ListOrder::Title => false,
            ListOrder::Constant | ListOrder::Rks | ListOrder::Acc | ListOrder::Score => true,
            ListOrder::Rank => true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ordering {
    pub key: ListOrder,
    pub reverse: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ListGroup {
    #[default]
    None,
    Difficulty,
    Constant,
    Grade,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct States {
    pub un_fc: bool,
    pub un_phi: bool,
    pub noclear: bool,
    pub counted: bool,
    pub unknown: bool,
    pub variant: bool,
}

impl States {
    pub fn any(self) -> bool {
        self.un_fc || self.un_phi || self.noclear || self.counted || self.unknown || self.variant
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EntityKey {
    Title,
    Chapter,
    Composer,
    Charter,
    Illustrator,
}

impl EntityKey {
    pub fn noun(self) -> &'static str {
        match self {
            EntityKey::Title => "曲名",
            EntityKey::Chapter => "章节",
            EntityKey::Composer => "曲师",
            EntityKey::Charter => "谱师",
            EntityKey::Illustrator => "画师",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpanField {
    Constant,
    Acc,
    Score,
    Rks,
    Bpm,
    Notes,
}

impl SpanField {
    pub const COUNT: usize = 6;

    pub fn slot(self) -> usize {
        match self {
            SpanField::Constant => 0,
            SpanField::Acc => 1,
            SpanField::Score => 2,
            SpanField::Rks => 3,
            SpanField::Bpm => 4,
            SpanField::Notes => 5,
        }
    }

    pub fn noun(self) -> &'static str {
        match self {
            SpanField::Constant => "定数",
            SpanField::Acc => "acc",
            SpanField::Score => "分数",
            SpanField::Rks => "rks",
            SpanField::Bpm => "bpm",
            SpanField::Notes => "物量",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScoreView {
    pub acc: f64,
    pub score: i32,
    pub rks: f64,
    pub fc: bool,
    pub counted: bool,
    pub unknown: bool,
    pub variant: bool,
    pub rank: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub raw: String,
    pub songs: Option<HashSet<String>>,
    pub song_charts: Option<HashSet<String>>,
    pub difficulties: Vec<Difficulty>,
    pub legacy: bool,
    pub sp: bool,
    pub constant: Span,
    pub acc: Span,
    pub score: Span,
    pub rks: Span,
    pub bpm: Span,
    pub notes: Span,
    pub grades: Vec<Grade>,
    pub states: States,
    pub order: Option<Ordering>,
    pub group: Option<ListGroup>,
    pub limit: Option<usize>,
    pub page: Option<usize>,
    pub labels: Vec<String>,
}

pub trait Resolver {
    fn songs_of(&self, key: EntityKey, text: &str) -> Option<HashSet<String>>;

    fn charts_of(&self, key: EntityKey, text: &str) -> Option<HashSet<String>>;
}

pub fn chart_slot(song_id: &str, difficulty: Difficulty) -> String {
    format!("{song_id}#{}", difficulty.index())
}

impl ListOrder {
    pub fn label(self) -> &'static str {
        match self {
            ListOrder::Constant => "定数",
            ListOrder::Rks => "单曲 RKS",
            ListOrder::Acc => "ACC",
            ListOrder::Score => "分数",
            ListOrder::Title => "曲名",
            ListOrder::Rank => "全库名次",
        }
    }
}

impl ListGroup {
    pub fn label(self) -> &'static str {
        match self {
            ListGroup::None => "不分带",
            ListGroup::Difficulty => "分难度",
            ListGroup::Constant => "分定数",
            ListGroup::Grade => "分评级",
        }
    }
}
