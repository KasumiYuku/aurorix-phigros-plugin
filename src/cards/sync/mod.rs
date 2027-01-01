pub mod assemble;
pub mod card;
pub mod grid;
pub mod header;
pub mod items;
pub mod layout;
pub mod model;
pub mod phi;
pub mod section;
pub mod text;

pub use assemble::*;
pub use card::*;
pub use grid::*;
pub use header::*;
pub use items::*;
pub use layout::*;
pub use model::*;
pub use section::*;
pub use text::*;

use std::path::Path;

use aurorix_render::skia_safe::Rect;
use aurorix_render::CanvasKit;

use crate::cards::backdrop;
use crate::cards::panel;


#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub shown: Vec<usize>,
}

pub fn plan(req: &SyncRequest) -> Plan {
    let shown: Vec<usize> = req
        .scene
        .sections()
        .iter()
        .map(|section| grid::rows_shown(section.items.len()))
        .collect();
    Plan { shown }
}

pub fn backdrop_art(kit: &CanvasKit<'_>, root: &Path, req: &SyncRequest) -> String {
    let first = req
        .scene
        .sections()
        .iter()
        .flat_map(|section| section.items.iter())
        .find_map(|card| phi::support::art_key(kit, root, &card.item.song_id));
    first
        .or_else(|| phi::support::art_key(kit, root, &req.backdrop))
        .unwrap_or_default()
        .to_string()
}

pub fn backdrop(kit: &CanvasKit<'_>, canvas: Rect, art: &str) {
    backdrop::draw(kit, canvas, art);
}

pub fn groups(kit: &CanvasKit<'_>, root: &Path, req: &SyncRequest, plan: &Plan) {
    for (index, group) in req.scene.sections().into_iter().enumerate() {
        if index >= plan.shown.len() {
            break;
        }
        section::bar(kit, plan, index, group);
        for (item_index, entry) in group
            .items
            .iter()
            .enumerate()
            .take(plan.shown[index].min(group.items.len()))
        {
            card::card(kit, root, entry, grid::card_at(plan, index, item_index));
        }
    }
}

pub fn canvas_size(req: &SyncRequest) -> (i32, i32) {
    let height = grid::canvas_h(&plan(req)).round() as i32;
    (layout::CANVAS_W as i32, height)
}

pub fn draw(kit: &CanvasKit<'_>, root: &Path, req: &SyncRequest) {
    let plan = plan(req);
    let height = grid::canvas_h(&plan).round();
    let canvas = Rect::from_xywh(0.0, 0.0, layout::CANVAS_W, height);
    let art = backdrop_art(kit, root, req);
    backdrop(kit, canvas, &art);
    header::top_bar(kit, root, req);
    header::judge(kit);
    if plan.shown.is_empty() {
        section::empty(kit);
        panel::draw_footer(
            kit,
            layout::MARGIN_X,
            layout::CANVAS_W,
            grid::footer_baseline(height),
            text::EMPTY_FOOTER,
        );
        return;
    }
    groups(kit, root, req, &plan);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(old_score: i32, new_score: i32) -> SyncItem {
        SyncItem {
            song_id: String::from("Spasmodic"),
            title: String::from("Spasmodic"),
            difficulty: String::from("IN"),
            constant: 15.7,
            known: true,
            old_score,
            new_score,
            old_acc: 98.1,
            new_acc: 99.2,
            delta: new_score - old_score,
            rks: 15.6,
            grade: String::from("V"),
            in_best: true,
            rks_delta: 0.02,
        }
    }

    fn bucket(count: usize) -> Section {
        let cards: Vec<Card> = (0..count)
            .map(|index| Card::ranked(item(index as i32, 900_000), (index + 1) as u8))
            .collect();
        Section::new(SectionKind::History, None, cards, count as i32)
    }

    fn request(buckets: Vec<Section>) -> SyncRequest {
        let scene = SyncScene::Adopt(AdoptView { buckets });
        let summary = summarize(&scene, &[]);
        SyncRequest {
            scene,
            summary,
            ..SyncRequest::default()
        }
    }

    #[test]
    fn canvas_height_keeps_four_by_three_floor_and_grows_with_buckets() {
        let hint = canvas_size(&SyncRequest::default());
        let first = canvas_size(&request(vec![bucket(2)]));
        let second = canvas_size(&request(vec![bucket(2), bucket(2)]));
        assert_eq!((hint.0, first.0, second.0), (1680, 1680, 1680));
        assert_eq!(
            (hint.1, first.1, second.1),
            (1260, 1260, 1260),
            "稀疏同步画布必须停在 4:3 下限"
        );
        let dense = canvas_size(&request(vec![
            bucket(10),
            bucket(10),
            bucket(10),
            bucket(10),
            bucket(10),
            bucket(10),
        ]));
        assert!(dense.1 > 1260, "密集同步画布必须自然增长: {dense:?}");
    }

    #[test]
    fn grid_caps_at_ten_cards_per_bucket() {
        assert_eq!(SY_PER_GROUP, 10);
        assert_eq!(rows_shown(0), 0);
        assert_eq!(rows_shown(3), 3);
        assert_eq!(rows_shown(10), 10);
        assert_eq!(rows_shown(12), 10);
        let plan = Plan { shown: vec![10] };
        let last = card_at(&plan, 0, 9);
        assert!(
            (last.top()
                - (section_top(&plan, 0) + SECTION_H + SECTION_CARD_GAP + card_h() + SY_ROW_GAP))
                .abs()
                < 0.01
        );
        assert_eq!(
            canvas_size(&request(vec![bucket(10), bucket(10)])).1,
            1260,
            "两桶仍稀疏，必须停在 4:3 下限"
        );
    }
}
