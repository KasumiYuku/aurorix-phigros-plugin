use chrono::{DateTime, Utc};

use crate::cards::player::Player;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SyncItem {
    pub song_id: String,
    pub title: String,
    pub difficulty: String,
    pub constant: f64,
    pub known: bool,
    pub old_score: i32,
    pub new_score: i32,
    pub old_acc: f64,
    pub new_acc: f64,
    pub delta: i32,
    pub rks: f64,
    pub grade: String,
    pub in_best: bool,
    pub rks_delta: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScoreDelta {
    pub score: i32,
    pub acc_milli: i32,
    pub rks: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SectionKind {
    #[default]
    Delta,
    History,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SectionCounts {
    pub total: i32,
    pub new: u32,
    pub up: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CardBadge {
    Rank(u8),
    PhiRank(u8),
    New,
    Up(ScoreDelta),
    Plain,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub item: SyncItem,
    pub badge: CardBadge,
}

impl Card {
    pub(crate) fn ranked(item: SyncItem, place: u8) -> Self {
        Card {
            item,
            badge: CardBadge::Rank(place),
        }
    }

    pub(crate) fn phi_ranked(item: SyncItem, place: u8) -> Self {
        Card {
            item,
            badge: CardBadge::PhiRank(place),
        }
    }

    pub(crate) fn fresh(item: SyncItem) -> Self {
        Card {
            item,
            badge: CardBadge::New,
        }
    }

    pub(crate) fn improved(item: SyncItem, delta: ScoreDelta) -> Self {
        Card {
            item,
            badge: CardBadge::Up(delta),
        }
    }

    pub(crate) fn plain(item: SyncItem) -> Self {
        Card {
            item,
            badge: CardBadge::Plain,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Section {
    pub kind: SectionKind,
    pub at: Option<DateTime<Utc>>,
    pub items: Vec<Card>,
    pub counts: SectionCounts,
}

impl Section {
    pub fn new(
        kind: SectionKind,
        at: Option<DateTime<Utc>>,
        items: Vec<Card>,
        total: i32,
    ) -> Self {
        let mut counts = SectionCounts {
            total,
            new: 0,
            up: 0,
        };
        for card in &items {
            match card.badge {
                CardBadge::New => counts.new += 1,
                CardBadge::Up(_) => counts.up += 1,
                CardBadge::Rank(_) | CardBadge::PhiRank(_) | CardBadge::Plain => {}
            }
        }
        Section {
            kind,
            at,
            items,
            counts,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AdoptView {
    pub buckets: Vec<Section>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct UpdateView {
    pub changed: Option<Section>,
    pub days: Vec<Section>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SyncScene {
    Adopt(AdoptView),
    Update(UpdateView),
}

impl Default for SyncScene {
    fn default() -> Self {
        SyncScene::Update(UpdateView::default())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SceneKind {
    Adopt,
    #[default]
    Update,
}

impl SyncScene {
    pub fn kind(&self) -> SceneKind {
        match self {
            SyncScene::Adopt(_) => SceneKind::Adopt,
            SyncScene::Update(_) => SceneKind::Update,
        }
    }

    pub fn sections(&self) -> Vec<&Section> {
        let mut out: Vec<&Section> = Vec::new();
        match self {
            SyncScene::Adopt(view) => out.extend(view.buckets.iter()),
            SyncScene::Update(view) => {
                if let Some(changed) = &view.changed {
                    out.push(changed);
                }
                out.extend(view.days.iter());
            }
        }
        out.retain(|section| !section.items.is_empty());
        out
    }

    pub fn is_empty_change(&self) -> bool {
        matches!(self, SyncScene::Update(view) if view.changed.is_none())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SyncSummary {
    pub new: u32,
    pub up: u32,
    pub total: i32,
    pub shown: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SyncRequest {
    pub player: Player,
    pub backdrop: String,
    pub at: Option<DateTime<Utc>>,
    pub save_modified: Option<DateTime<Utc>>,
    pub scene: SyncScene,
    pub summary: SyncSummary,
}

impl SyncRequest {
    pub fn scene_kind(&self) -> SceneKind {
        self.scene.kind()
    }
}
