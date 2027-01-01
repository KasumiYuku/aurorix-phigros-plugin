use std::borrow::Cow;
use std::sync::OnceLock;

use aurorix_render::skia_safe::Rect;

use super::rank::{alias_lines, alias_rows, history_rows, label_width, rank_groups, RankGroup};
use super::rank::{EXTEND_ALIAS_TITLE, EXTEND_BOTH_META, EXTEND_BOTH_TITLE, EXTEND_HISTORY_TITLE};
use super::rank::EXTEND_LABEL_GAP;
use super::{
    sketch, SongRequest, ALIAS_LABEL, BLOCK_GAP, BOTTOM_MARGIN, CONTENT_W, HEAD_H, MARGIN_X,
    TOP_PAD, WHITE_INK,
};

pub const HERO_COVER_RATIO: f32 = 338.0 / 640.0;
pub const HERO_COVER_W: f32 = 520.0;
pub const HERO_H: f32 = HERO_COVER_W * HERO_COVER_RATIO;
pub const HERO_GAP: f32 = 28.0;
pub const HERO_INFO_W: f32 = CONTENT_W - HERO_COVER_W - HERO_GAP;
pub const HERO_HEAD_H: f32 = 28.0;
pub const HERO_TITLE_SIZE: f32 = 46.0;
pub const HERO_TITLE_LINE_H: f32 = 52.0;
pub const HERO_TITLE_GAP: f32 = 6.0;
pub const HERO_TEXT_OPTICAL: f32 = 0.46;
pub const HERO_COMPOSER_SIZE: f32 = 21.0;
pub const HERO_COMPOSER_H: f32 = 28.0;
pub const HERO_CARD_H: f32 = 80.0;
pub const HERO_CARD_GAP: f32 = 16.0;
pub const HERO_CARD_W: f32 = (HERO_INFO_W - 2.0 * HERO_CARD_GAP) / 3.0;
pub const HERO_CARD_WIDTHS: [f32; 3] = [HERO_CARD_W; 3];
pub const GUIDE_H: f32 = 26.0;
pub const MATRIX_HEAD_GAP: f32 = 12.0;
pub const MATRIX_HEAD_H: f32 = 26.0;
pub const MATRIX_ROW_H: f32 = 58.0;
pub const MATRIX_EMPTY_H: f32 = 44.0;
pub const RANK_GRID_GAP: f32 = 16.0;
pub const RANK_COL_GAP: f32 = 16.0;
pub const RANK_ROW_GAP: f32 = 16.0;
pub const RANK_PAD: f32 = 16.0;
pub const RANK_CARD_HEAD_H: f32 = 26.0;
pub const RANK_ROW_H: f32 = 40.0;
pub const EXTEND_HEAD_H: f32 = 26.0;
pub const EXTEND_HEAD_GAP: f32 = 16.0;
pub const EXTEND_ROW_H: f32 = 22.0;
pub const EXTEND_BLOCK_GAP: f32 = 14.0;
pub const FOOT_H: f32 = 22.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Flow {
    pub y: f32,
    x: f32,
    w: f32,
}

impl Flow {
    pub fn page() -> Self {
        Self {
            y: TOP_PAD.round(),
            x: MARGIN_X.round(),
            w: CONTENT_W.round(),
        }
    }

    pub fn within(area: Rect) -> Self {
        Self {
            y: area.top().round(),
            x: area.left().round(),
            w: area.width().round(),
        }
    }

    pub fn take(&mut self, height: f32) -> Rect {
        let top = self.y.round();
        let height = height.round().max(0.0);
        self.y = top + height;
        Rect::from_xywh(self.x, top, self.w, height)
    }

    pub fn skip(&mut self, gap: f32) {
        self.y = (self.y + gap).round();
    }
}

pub fn split_row<const N: usize>(area: Rect, cols: [f32; N], gap: f32) -> [Rect; N] {
    let mut out = [Rect::from_xywh(area.left(), area.top(), 0.0, 0.0); N];
    let mut x = area.left().round();
    let top = area.top().round();
    let height = area.height().round().max(0.0);
    for (index, width) in cols.iter().enumerate() {
        let width = width.round().max(0.0);
        out[index] = Rect::from_xywh(x, top, width, height);
        x += width + gap;
    }
    out
}

pub fn rank_row_counts(count: usize) -> Vec<usize> {
    match count {
        0 => Vec::new(),
        1 => vec![1],
        2 => vec![2],
        3 => vec![3],
        4 => vec![2, 2],
        5 => vec![2, 3],
        _ => {
            let full = count / 3;
            let rem = count % 3;
            let mut rows: Vec<usize> = Vec::new();
            match rem {
                0 => rows.extend(std::iter::repeat_n(3, full)),
                2 => {
                    rows.extend(std::iter::repeat_n(3, full));
                    rows.push(2);
                }
                _ => {
                    rows.extend(std::iter::repeat_n(3, full.saturating_sub(1)));
                    rows.push(2);
                    rows.push(2);
                }
            }
            rows
        }
    }
}

pub fn rank_col_widths(cols: usize) -> Vec<f32> {
    let cols = cols.max(1);
    let gap = RANK_COL_GAP * (cols - 1) as f32;
    let usable = (CONTENT_W - gap).max(0.0);
    let base = (usable / cols as f32).floor();
    let extra = (usable - base * cols as f32).round().max(0.0) as usize;
    (0..cols)
        .map(|index| base + if index < extra { 1.0 } else { 0.0 })
        .collect()
}

pub fn split_row_widths(area: Rect, cols: &[f32], gap: f32) -> Vec<Rect> {
    let mut out = Vec::with_capacity(cols.len());
    let mut x = area.left().round();
    let top = area.top().round();
    let height = area.height().round().max(0.0);
    for width in cols {
        let width = width.round().max(0.0);
        out.push(Rect::from_xywh(x, top, width, height));
        x += width + gap;
    }
    out
}

#[derive(Clone, Debug)]
pub struct Charts {
    pub title: Rect,
    pub head: Rect,
    pub rows: Vec<Rect>,
}

#[derive(Clone, Debug)]
pub struct Hero {
    pub rect: Rect,
    pub cover: Rect,
    pub head: Rect,
    pub title: Rect,
    pub title_lines: usize,
    pub title_split: usize,
    pub composer: Rect,
    pub cells: [Rect; 3],
    pub hist_strip: Option<Rect>,
}

#[derive(Clone, Debug)]
pub struct Extend {
    pub rect: Rect,
    pub head: Rect,
    pub title: &'static str,
    pub meta: &'static str,
    pub history_label: Option<Rect>,
    pub history_rows: Vec<Vec<usize>>,
    pub alias: Option<Rect>,
    pub alias_label: Option<Rect>,
    pub alias_lines: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Card {
    pub rect: Rect,
    pub head: Rect,
    pub rows: Vec<Rect>,
}

#[derive(Clone, Debug)]
pub struct Rank {
    pub title: Rect,
    pub cards: Vec<Card>,
}

#[derive(Clone, Debug)]
pub struct SongLayout {
    pub head: Rect,
    pub cover: Rect,
    pub info: Hero,
    pub charts: Charts,
    pub rank: Option<Rank>,
    pub alias: Option<Rect>,
    pub extend: Option<Extend>,
    pub footer: Rect,
    pub height: f32,
}

fn split_label(area: Rect, label: &str) -> (Rect, Rect) {
    let gutter = (label_width(label) + EXTEND_LABEL_GAP).round();
    let label_rect = Rect::from_xywh(
        area.left().round(),
        area.top().round(),
        (gutter - EXTEND_LABEL_GAP).max(0.0),
        EXTEND_ROW_H,
    );
    let content = Rect::from_ltrb(
        area.left().round() + gutter,
        area.top().round(),
        area.right().round(),
        area.bottom().round(),
    );
    (label_rect, content)
}

fn extend_layout(flow: &mut Flow, req: &SongRequest) -> (Option<Extend>, Option<Rect>) {
    let has_history = !req.history.is_empty();
    let has_alias = !alias_lines(req).is_empty();
    if !has_history && !has_alias {
        return (None, None);
    }
    let labels = has_history && has_alias;
    let (title, meta) = if labels {
        (EXTEND_BOTH_TITLE, EXTEND_BOTH_META)
    } else if has_history {
        (EXTEND_HISTORY_TITLE, "")
    } else {
        (EXTEND_ALIAS_TITLE, "")
    };
    let history_rows = history_rows(req, labels);
    let alias_lines = alias_rows(req, labels);
    let history_h = history_rows.len() as f32 * EXTEND_ROW_H;
    let alias_h = alias_lines.len() as f32 * EXTEND_ROW_H;
    let block_gap = if labels { EXTEND_BLOCK_GAP } else { 0.0 };
    let height = EXTEND_HEAD_H + EXTEND_HEAD_GAP + history_h + block_gap + alias_h;
    flow.skip(BLOCK_GAP);
    let rect = flow.take(height);
    let mut inner = Flow::within(rect);
    let head = inner.take(EXTEND_HEAD_H);
    inner.skip(EXTEND_HEAD_GAP);
    let mut history_label = None;
    let mut history = None;
    if has_history {
        let area = inner.take(history_h);
        if labels {
            let (label_rect, content) = split_label(area, EXTEND_HISTORY_TITLE);
            history_label = Some(label_rect);
            history = Some(content);
        } else {
            history = Some(area);
        }
        inner.skip(block_gap);
    }
    let mut alias = None;
    let mut alias_label = None;
    if has_alias {
        let area = inner.take(alias_h);
        if labels {
            let (label_rect, content) = split_label(area, ALIAS_LABEL);
            alias_label = Some(label_rect);
            alias = Some(content);
        } else {
            alias = Some(area);
        }
    }
    let extend = Extend {
        rect,
        head,
        title,
        meta,
        history_label,
        history_rows,
        alias,
        alias_label,
        alias_lines,
    };
    (Some(extend), history)
}

fn title_fonts() -> &'static aurorix_render::FontBook {
    static BOOK: OnceLock<aurorix_render::FontBook> = OnceLock::new();
    BOOK.get_or_init(|| aurorix_render::FontBook::new(64, None))
}

fn measure_hero_title(value: &str) -> f32 {
    let style = sketch::text_style(sketch::FONT_DISPLAY, HERO_TITLE_SIZE, WHITE_INK);
    let measured = aurorix_render::measure_text(title_fonts(), value, &style).unwrap_or(0.0);
    if measured > 0.0 {
        return measured;
    }
    value
        .chars()
        .map(|ch| if ch.is_ascii() { 0.55 } else { 1.0 })
        .sum::<f32>()
        * HERO_TITLE_SIZE
}

pub fn hero_text(value: &str) -> Cow<'_, str> {
    if value.contains('\n') || value.contains('\r') {
        Cow::Owned(super::collapse_lines(value))
    } else {
        Cow::Borrowed(value.trim())
    }
}

pub fn split_hero_title<'a>(
    value: &'a str,
    width: f32,
    measure: &impl Fn(&str) -> f32,
) -> (&'a str, &'a str) {
    let text = value.trim();
    if text.is_empty() {
        return ("", "");
    }
    let limit = width.round();
    if measure(text).round() <= limit {
        return (text, "");
    }
    let mut fit_end = 0usize;
    let mut space_break = None;
    for (index, ch) in text.char_indices() {
        let end = index + ch.len_utf8();
        if measure(&text[..end]).round() <= limit {
            fit_end = end;
            if ch.is_whitespace() {
                space_break = Some(index);
            }
        } else {
            break;
        }
    }
    if fit_end == 0 {
        fit_end = text
            .char_indices()
            .nth(1)
            .map(|(index, _)| index)
            .unwrap_or(text.len());
    }
    let head = match space_break {
        Some(index) if !text[..index].trim().is_empty() => &text[..index],
        _ => &text[..fit_end],
    };
    (head.trim_end(), text[head.len()..].trim())
}

fn hero_layout(req: &SongRequest, cover: Rect, band: Rect) -> Hero {
    let mut flow = Flow::within(band);
    let head = flow.take(HERO_HEAD_H);
    let card_top = (cover.bottom() - HERO_CARD_H).round();
    let cells_row = Rect::from_xywh(band.left(), card_top, band.width(), HERO_CARD_H);
    let cells = split_row(cells_row, HERO_CARD_WIDTHS, HERO_CARD_GAP);
    let title_text = hero_text(&req.title);
    let (first, second) =
        split_hero_title(title_text.as_ref(), band.width(), &measure_hero_title);
    let title_lines = if first.is_empty() {
        0
    } else if second.is_empty() {
        1
    } else {
        2
    };
    let title_split = first.len();
    let title_h = title_lines as f32 * HERO_TITLE_LINE_H;
    let composer_text = hero_text(&req.composer);
    let composer_h = if composer_text.trim().is_empty() {
        0.0
    } else {
        HERO_COMPOSER_H
    };
    let text_gap = if title_h > 0.0 && composer_h > 0.0 {
        HERO_TITLE_GAP
    } else {
        0.0
    };
    let block_h = title_h + text_gap + composer_h;
    let slot_top = head.bottom();
    let slot_h = (card_top - slot_top).max(0.0);
    let text_top = (slot_top + (slot_h - block_h).max(0.0) * HERO_TEXT_OPTICAL).round();
    let title = Rect::from_xywh(band.left(), text_top, band.width(), title_h);
    let composer = Rect::from_xywh(
        band.left(),
        text_top + title_h + text_gap,
        band.width(),
        composer_h,
    );
    Hero {
        rect: band,
        cover,
        head,
        title,
        title_lines,
        title_split,
        composer,
        cells,
        hist_strip: None,
    }
}

fn card_layout(rect: Rect, rows: usize) -> Card {
    let inner = Rect::from_xywh(
        rect.left() + RANK_PAD,
        rect.top() + RANK_PAD,
        rect.width() - 2.0 * RANK_PAD,
        rect.height() - 2.0 * RANK_PAD,
    );
    let mut flow = Flow::within(inner);
    let head = flow.take(RANK_CARD_HEAD_H);
    let rows = (0..rows).map(|_| flow.take(RANK_ROW_H)).collect();
    Card { rect, head, rows }
}

pub fn card_height(rows: usize) -> f32 {
    RANK_PAD * 2.0 + RANK_CARD_HEAD_H + rows as f32 * RANK_ROW_H
}

fn rank_layout(flow: &mut Flow, groups: &[RankGroup<'_>]) -> Rank {
    flow.skip(BLOCK_GAP);
    let title = flow.take(GUIDE_H);
    flow.skip(RANK_GRID_GAP);
    let row_counts = rank_row_counts(groups.len());
    let mut cards: Vec<Card> = Vec::with_capacity(groups.len());
    let mut cursor = 0usize;
    for (index, &cols) in row_counts.iter().enumerate() {
        let slice = &groups[cursor..cursor + cols];
        cursor += cols;
        let tallest = slice
            .iter()
            .map(|group| card_height(group.rows.len()))
            .fold(0.0_f32, f32::max);
        let row = flow.take(tallest);
        let rects = split_row_widths(row, &rank_col_widths(cols), RANK_COL_GAP);
        for (slot, group) in slice.iter().enumerate() {
            cards.push(card_layout(rects[slot], group.rows.len()));
        }
        if index + 1 < row_counts.len() {
            flow.skip(RANK_ROW_GAP);
        }
    }
    Rank { title, cards }
}

pub fn compute(req: &SongRequest) -> SongLayout {
    let mut flow = Flow::page();
    let head = flow.take(HEAD_H);
    flow.skip(BLOCK_GAP);
    let hero = flow.take(HERO_H);
    let [cover, band] = split_row(hero, [HERO_COVER_W, HERO_INFO_W], HERO_GAP);
    flow.skip(BLOCK_GAP);
    let charts_title = flow.take(GUIDE_H);
    flow.skip(MATRIX_HEAD_GAP);
    let charts_head = flow.take(MATRIX_HEAD_H);
    let row_h = if req.levels.is_empty() {
        MATRIX_EMPTY_H
    } else {
        MATRIX_ROW_H
    };
    let count = req.levels.len().max(1);
    let rows = (0..count).map(|_| flow.take(row_h)).collect();
    let charts = Charts {
        title: charts_title,
        head: charts_head,
        rows,
    };
    let mut info = hero_layout(req, cover, band);
    let groups = rank_groups(&req.ranking);
    let rank = (!groups.is_empty()).then(|| rank_layout(&mut flow, &groups));
    let (extend, history) = extend_layout(&mut flow, req);
    info.hist_strip = history;
    let alias = extend.as_ref().map(|block| block.rect);
    flow.skip(BLOCK_GAP);
    let footer = flow.take(FOOT_H);
    let height = (footer.bottom() + BOTTOM_MARGIN).round();
    SongLayout {
        head,
        cover,
        info,
        charts,
        rank,
        alias,
        extend,
        footer,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::song::{SongConstChange, SongLevel, SongRankRow, SongRanking};
    use crate::model::Notes;

    fn sample() -> SongRequest {
        let mut rows: Vec<SongRankRow> = Vec::new();
        for (index, diff) in ["EZ", "HD", "IN", "AT"].iter().enumerate() {
            let places = match index {
                0 | 1 => 2,
                2 => 5,
                _ => 3,
            };
            for place in 0..places {
                rows.push(SongRankRow {
                    diff: String::from(*diff),
                    rank: place + 1,
                    name: format!("Player {place}"),
                    avatar: String::from("Introduction"),
                    score: 998_000 - place * 1000,
                    acc: 99.5 - f64::from(place),
                    dan_level: 4,
                    dan_progress: 7,
                    self_row: index == 2 && place == 4,
                });
            }
        }
        let level = |diff: &str, constant: f64| SongLevel {
            diff: String::from(diff),
            constant,
            known: true,
            const_text: String::new(),
            notes: Notes {
                tap: 900,
                drag: 210,
                hold: 130,
                flick: 64,
            },
            charter: String::from("Charter Name"),
        };
        SongRequest {
            song_id: String::from("song.id"),
            title: String::from("A Fairly Long Song Title For The Archive Page"),
            composer: String::from("Composer Name"),
            illustrator: String::from("Illustrator Name"),
            chapter: String::from("Chapter 7"),
            length: String::from("2:30"),
            bpm: String::from("180"),
            version: String::from("157"),
            aliases: (0..16).map(|index| format!("Alias {index}")).collect(),
            variant_of: String::new(),
            sp: String::new(),
            ranking: SongRanking { total: 512, rows },
            history: vec![SongConstChange {
                diff: String::from("IN"),
                version: String::from("157"),
                from: 16.9,
                to: 16.8,
            }],
            levels: vec![
                level("EZ", 8.7),
                level("HD", 13.2),
                level("IN", 16.9),
                level("AT", 17.2),
            ],
        }
    }

    fn apart(items: &[(&'static str, Rect)]) {
        for (index, (name, rect)) in items.iter().enumerate() {
            assert!(
                rect.width() > 0.0 && rect.height() > 0.0,
                "{name} 面积必须为正: {rect:?}"
            );
            for (other, peer) in &items[index + 1..] {
                assert!(
                    !rect.intersects(peer),
                    "{name} 与 {other} 重叠: {rect:?} / {peer:?}"
                );
            }
        }
    }

    fn inside(outer: Rect, inner: Rect) -> bool {
        inner.left() >= outer.left()
            && inner.top() >= outer.top()
            && inner.right() <= outer.right()
            && inner.bottom() <= outer.bottom()
    }

    #[test]
    fn every_block_keeps_its_own_space() {
        let plan = compute(&sample());
        let info = &plan.info;
        let rank = plan.rank.as_ref().expect("有排行时必须有排行块");
        let extend = plan.extend.as_ref().expect("有别名与变迁时必须出延伸块");
        let mut out = vec![
            ("顶栏", plan.head),
            ("曲绘", plan.cover),
            ("资料带", info.rect),
            ("物量标题", plan.charts.title),
            ("物量列头", plan.charts.head),
            ("延伸信息", extend.rect),
            ("页脚", plan.footer),
        ];
        out.extend(plan.charts.rows.iter().map(|row| ("物量行", *row)));
        out.push(("排行标题", rank.title));
        out.extend(rank.cards.iter().map(|card| ("排行子卡", card.rect)));
        apart(&out);

        let mut band = vec![
            ("资料首行", info.head),
            ("主曲名", info.title),
            ("曲师", info.composer),
            ("资料首列", info.cells[0]),
            ("资料次列", info.cells[1]),
            ("资料尾列", info.cells[2]),
        ];
        for card in &rank.cards {
            band.push(("子卡标题", card.head));
            band.extend(card.rows.iter().map(|row| ("子卡记录行", *row)));
        }
        apart(&band);
        for (_, rect) in &band[..6] {
            assert!(inside(info.rect, *rect), "资料各行必须落在资料带内");
        }

        let mut block = vec![("延伸标题", extend.head)];
        block.extend(extend.history_label.map(|rect| ("变迁标签", rect)));
        block.extend(info.hist_strip.map(|rect| ("变迁正文", rect)));
        block.extend(extend.alias_label.map(|rect| ("别名标签", rect)));
        block.extend(extend.alias.map(|rect| ("别名正文", rect)));
        apart(&block);
        for (_, rect) in &block {
            assert!(inside(extend.rect, *rect), "延伸各行必须落在延伸块内");
        }

        assert_eq!(plan.charts.rows.len(), 4);
        assert_eq!(rank.cards.len(), 4);
        assert_eq!(
            rank.cards[2].rect.top(),
            rank.cards[0].rect.bottom() + RANK_ROW_GAP
        );
        assert!(rank.title.bottom() + RANK_GRID_GAP <= rank.cards[0].rect.top());
        assert_eq!(rank.cards[0].rect.height(), rank.cards[1].rect.height());
        assert!(rank.cards[0].rect.height() < rank.cards[2].rect.height());
        assert_eq!(info.cells[0].bottom(), info.cover.bottom());
        assert_eq!(plan.cover.width(), HERO_COVER_W);
        assert_eq!(plan.cover.height(), HERO_H.round());
        assert!(
            (plan.cover.height() - HERO_H).abs() <= 0.5,
            "Hero 曲绘必须保持原生纵横比"
        );
        assert_eq!(plan.height, plan.footer.bottom() + BOTTOM_MARGIN);
    }

    #[test]
    fn hero_keeps_its_height_with_or_without_history() {
        let with = compute(&sample());
        let mut bare = sample();
        bare.history.clear();
        let without = compute(&bare);
        assert_eq!(with.info.rect.height(), HERO_H.round());
        assert_eq!(
            (with.info.rect, with.cover, with.info.cells[0].bottom()),
            (without.info.rect, without.cover, without.info.cells[0].bottom()),
            "有无定数变迁都必须给 Hero 同样的高度与资料底边"
        );
    }

    fn request_with_diffs(diffs: &[&str]) -> SongRequest {
        let mut req = sample();
        req.levels = diffs
            .iter()
            .map(|diff| SongLevel {
                diff: String::from(*diff),
                constant: 15.0,
                known: true,
                const_text: String::new(),
                notes: Notes::default(),
                charter: String::from("Charter"),
            })
            .collect();
        let mut rows: Vec<SongRankRow> = Vec::new();
        for diff in diffs {
            for place in 1..=2 {
                rows.push(SongRankRow {
                    diff: String::from(*diff),
                    rank: place,
                    name: String::from("超长昵称测试玩家甲乙丙丁"),
                    avatar: String::from("Introduction"),
                    score: 1_000_000 - place,
                    acc: 100.0,
                    dan_level: 4,
                    dan_progress: 7,
                    self_row: false,
                });
            }
        }
        req.ranking = SongRanking {
            total: rows.len() as i32,
            rows,
        };
        req
    }

    #[test]
    fn rank_rows_fill_the_content_width_for_every_group_count() {
        let samples: [Vec<&str>; 5] = [
            vec!["IN"],
            vec!["IN", "HD"],
            vec!["IN", "HD", "EZ"],
            vec!["AT", "IN", "HD", "EZ"],
            vec!["AT", "IN", "HD", "EZ", "LEGACY"],
        ];
        for diffs in samples {
            let plan = compute(&request_with_diffs(&diffs));
            let rank = plan.rank.as_ref().expect("有榜单必须有排行块");
            assert_eq!(rank.cards.len(), diffs.len());
            let rows = rank_row_counts(diffs.len());
            assert_eq!(rows.iter().sum::<usize>(), diffs.len());
            let mut cursor = 0usize;
            for &cols in &rows {
                let slice = &rank.cards[cursor..cursor + cols];
                cursor += cols;
                let left = slice[0].rect.left();
                let right = slice[cols - 1].rect.right();
                assert!(
                    (left - MARGIN_X).abs() <= 1.0,
                    "{diffs:?} 行左缘没有贴齐内容区: {left}"
                );
                assert!(
                    (right - (MARGIN_X + CONTENT_W)).abs() <= 1.0,
                    "{diffs:?} 行右缘没有贴齐内容区: {right}"
                );
                let top = slice[0].rect.top();
                assert!(
                    slice.iter().all(|card| card.rect.top() == top),
                    "{diffs:?} 同一行卡片顶边必须一致"
                );
                for pair in slice.windows(2) {
                    let gap = pair[1].rect.left() - pair[0].rect.right();
                    assert!(
                        (gap - RANK_COL_GAP).abs() <= 1.0,
                        "{diffs:?} 列间距异常: {gap}"
                    );
                }
                if cols == 3 {
                    let widths: Vec<f32> = slice.iter().map(|card| card.rect.width()).collect();
                    assert!(
                        widths.iter().all(|width| (*width - widths[0]).abs() <= 1.0),
                        "三列卡片宽度必须等宽: {widths:?}"
                    );
                }
            }
            assert_eq!(cursor, diffs.len());
        }
        assert_eq!(rank_row_counts(6), vec![3, 3]);
        assert_eq!(rank_row_counts(7), vec![3, 2, 2]);
        assert_eq!(rank_row_counts(8), vec![3, 3, 2]);
        assert_eq!(rank_row_counts(9), vec![3, 3, 3]);
    }

    #[test]
    fn hero_locks_to_the_ver_edge_and_cover_bottom() {
        let mut req = sample();
        req.illustrator = String::from("超级无敌长的画师名字测试超级无敌长的画师名字测试");
        req.song_id = String::from("ABYSSMOTION192333.ariiolTSAR奏Sou.0");
        let plan = compute(&req);
        let info = &plan.info;
        assert_eq!(info.cover.width(), HERO_COVER_W);
        assert_eq!(info.cover.height(), HERO_H.round());
        assert!(
            (info.cover.height() - HERO_H).abs() <= 0.5,
            "Hero 曲绘必须保持原生纵横比"
        );
        assert!(
            (info.rect.left() - (info.cover.right() + HERO_GAP)).abs() <= 1.0,
            "右半区与曲绘之间必须保持干净水平间距"
        );
        assert!(
            (info.rect.width() - HERO_INFO_W).abs() <= 1.0,
            "右半区宽度必须由 CONTENT_W 推导"
        );
        assert!(
            (info.rect.width() - 764.0).abs() <= 1.0,
            "右半区宽度必须为 764: {}",
            info.rect.width()
        );
        let right = info.head.right();
        assert_eq!(info.cells[0].left(), 592.0);
        assert_eq!(info.cells[2].right(), 1356.0);
        assert!(
            (info.cells[0].left() - info.head.left()).abs() <= 1.0,
            "首张信息卡左缘未贴齐内容区"
        );
        assert!(
            (info.cells[2].right() - right).abs() <= 1.0,
            "末张信息卡右缘未贴齐 VER 框"
        );
        let widths = [244.0_f32; 3];
        for (cell, width) in info.cells.iter().zip(widths) {
            assert_eq!(cell.width(), width, "元数据卡宽度必须严格为 244");
            assert!(
                (cell.height() - HERO_CARD_H).abs() <= 1.0,
                "信息卡高度必须为 {HERO_CARD_H}: {}",
                cell.height()
            );
            assert!(
                (cell.bottom() - info.cover.bottom()).abs() <= 1.0,
                "信息卡底缘必须贴齐曲绘底缘"
            );
        }
        for pair in info.cells.windows(2) {
            let gap = pair[1].left() - pair[0].right();
            assert_eq!(gap, HERO_CARD_GAP, "信息卡间距必须严格为 16");
        }
        assert_eq!(info.cells[0].width(), HERO_CARD_WIDTHS[0]);
        assert_eq!(info.cells[1].width(), HERO_CARD_WIDTHS[1]);
        assert_eq!(info.cells[2].width(), HERO_CARD_WIDTHS[2]);
        assert!(
            !include_str!("hero.rs").contains(concat!("曲目", " ID")),
            "图鉴 Hero 不得再渲染曲目 ID"
        );
        assert!(
            !include_str!("hero.rs").contains("HERO_CARD_EDGE"),
            "元数据卡不得再绘制左侧装饰竖条"
        );
    }

    #[test]
    fn hero_title_block_centers_between_header_and_cards() {
        let mut single_req = sample();
        single_req.title = String::from("IN");
        let single_plan = compute(&single_req);
        let single = &single_plan.info;
        assert_eq!(single.title_lines, 1);
        assert_eq!(single.title.height(), HERO_TITLE_LINE_H);
        let single_top = single.title.top() - single.head.bottom();
        let single_bottom = single.cells[0].top() - single.composer.bottom();
        assert!(single_top >= 12.0, "单行标题上方净距不足: {single_top}");
        assert!(
            (12.0..=52.0).contains(&single_bottom),
            "单行标题下方净距必须收敛到 12..=52: {single_bottom}"
        );

        let mut double_req = sample();
        double_req.title = "超级无敌长的曲名测试".repeat(8);
        let double_plan = compute(&double_req);
        let double = &double_plan.info;
        assert_eq!(double.title_lines, 2);
        assert_eq!(double.title.height(), 2.0 * HERO_TITLE_LINE_H);
        let double_top = double.title.top() - double.head.bottom();
        let double_bottom = double.cells[0].top() - double.composer.bottom();
        assert!(double_top >= 12.0, "双行标题上方净距不足: {double_top}");
        assert!(double_bottom >= 12.0, "双行标题下方净距不足: {double_bottom}");
        assert!(double.composer.bottom() < double.cells[0].top());
    }
}
