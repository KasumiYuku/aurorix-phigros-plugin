use std::path::Path;

use aurorix_render::skia_safe::Rect;
use aurorix_render::{CanvasKit, Color};

use super::layout::{Card, SongLayout};
use super::{
    arrow_ink, arrow_of, collapse_lines, const_of, panel, sketch, SongConstChange, SongRankRow,
    SongRanking, SongRequest, ALIAS_LABEL, ALIAS_SEPARATOR, BODY_INK, BRONZE_INK, CONTENT_RIGHT,
    CONTENT_W, FOOT_LEFT, GOLD_INK, LABEL_INK, MARGIN_X, RANK_TITLE, RANK_TOTAL_PREFIX,
    RANK_TOTAL_SUFFIX, SIGNATURE_MARK, SIGNATURE_PREFIX, SIGNATURE_TAIL, SILVER_INK, TOP_PREFIX,
    WHITE_INK,
};
use crate::cards::overview::{list_dan_badge, LIST_DAN_H, LIST_DAN_W};
use crate::cards::{memo, settlement};

pub const TOP_ROWS: usize = 4;
pub const CARD_HEAD_SIZE: f32 = 16.0;
pub const TOP_SIZE: f32 = 14.0;
pub const RANK_LABEL_SIZE: f32 = 16.0;
pub const NAME_SIZE: f32 = 16.0;
pub const ACC_SIZE: f32 = 15.0;
pub const SCORE_SIZE: f32 = 19.0;
pub const AVATAR: f32 = 26.0;
pub const AVATAR_GAP: f32 = 40.0;
pub const NAME_GAP: f32 = 12.0;
pub const DAN_GAP: f32 = 8.0;
pub const ACC_W: f32 = 72.0;
pub const SCORE_W: f32 = 96.0;
pub const COL_GAP: f32 = 16.0;
pub const FOOT_SIZE: f32 = 15.0;
pub const ROW_SEP_INK: Color = Color::new(0xFF, 0xFF, 0xFF, 0x12);

pub const EXTEND_BOTH_TITLE: &str = "延伸信息";
pub const EXTEND_BOTH_META: &str = "定数变迁 · 别名";
pub const EXTEND_HISTORY_TITLE: &str = "定数变迁";
pub const EXTEND_ALIAS_TITLE: &str = "曲目别名";
pub const EXTEND_LABEL_SIZE: f32 = 14.0;
pub const EXTEND_BODY_SIZE: f32 = 15.0;
pub const EXTEND_RECORD_SIZE: f32 = 15.0;
pub const EXTEND_LABEL_GAP: f32 = 12.0;
pub const EXTEND_ITEM_GAP: f32 = 24.0;
pub const EXTEND_PART_GAP: f32 = 4.0;
pub const EXTEND_EDGE_W: f32 = 3.0;
pub const EXTEND_EDGE_H: f32 = 14.0;
pub const EXTEND_EDGE_GAP: f32 = 8.0;
pub const EXTEND_TEXT_BASE: f32 = 15.0;
pub const EXTEND_LABEL_INK: Color = Color::new(0xBE, 0xCE, 0xE4, 0xC7);
pub const EXTEND_BODY_INK: Color = Color::new(0xE8, 0xF0, 0xFA, 0xE6);

pub struct RankGroup<'a> {
    pub label: &'a str,
    pub rows: Vec<&'a SongRankRow>,
    pub split: bool,
}

fn trim_group(group: &mut RankGroup<'_>) {
    if group.rows.len() <= TOP_ROWS {
        return;
    }
    let own = group
        .rows
        .iter()
        .skip(TOP_ROWS)
        .position(|row| row.self_row)
        .map(|index| index + TOP_ROWS);
    match own {
        Some(index) => {
            let player = group.rows[index];
            group.rows.truncate(TOP_ROWS - 1);
            group.rows.push(player);
            group.split = true;
        }
        None => group.rows.truncate(TOP_ROWS),
    }
}

pub fn rank_groups(ranking: &SongRanking) -> Vec<RankGroup<'_>> {
    let mut groups: Vec<RankGroup<'_>> = Vec::new();
    for row in &ranking.rows {
        let label = row.diff.trim();
        match groups.iter_mut().find(|group| group.label == label) {
            Some(group) => group.rows.push(row),
            None => groups.push(RankGroup {
                label,
                rows: vec![row],
                split: false,
            }),
        }
    }
    for group in groups.iter_mut() {
        trim_group(group);
    }
    groups
}

fn font_book() -> &'static aurorix_render::FontBook {
    static BOOK: std::sync::OnceLock<aurorix_render::FontBook> = std::sync::OnceLock::new();
    BOOK.get_or_init(|| aurorix_render::FontBook::new(64, None))
}

fn measure(value: &str, size: f32) -> f32 {
    let style = sketch::text_style(sketch::FONT_BODY, size, Color::WHITE);
    aurorix_render::measure_text(font_book(), value, &style).unwrap_or(0.0)
}

pub fn label_width(label: &str) -> f32 {
    let measured = measure(label, EXTEND_LABEL_SIZE).round();
    if measured > 0.0 {
        return measured;
    }
    (label.chars().count() as f32 * EXTEND_LABEL_SIZE).round()
}

pub fn content_width(labels: bool, label: &str) -> f32 {
    if labels {
        (CONTENT_W - label_width(label) - EXTEND_LABEL_GAP).max(1.0).round()
    } else {
        CONTENT_W
    }
}

fn wrap_words(words: &[String], limit: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in words {
        let joined = if current.is_empty() {
            word.clone()
        } else {
            format!("{current}{ALIAS_SEPARATOR}{word}")
        };
        if measure(&joined, EXTEND_BODY_SIZE).round() <= limit {
            current = joined;
            continue;
        }
        if !current.is_empty() {
            lines.push(std::mem::take(&mut current));
        }
        let mut chunk = String::new();
        for ch in word.chars() {
            let mut probe = chunk.clone();
            probe.push(ch);
            if !chunk.is_empty() && measure(&probe, EXTEND_BODY_SIZE).round() > limit {
                lines.push(std::mem::take(&mut chunk));
            }
            chunk.push(ch);
        }
        current = chunk;
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

fn alias_words(req: &SongRequest) -> Vec<String> {
    req.aliases
        .iter()
        .map(|item| collapse_lines(item))
        .map(|word| word.trim().to_string())
        .filter(|word| !word.is_empty())
        .collect()
}

pub fn alias_lines(req: &SongRequest) -> Vec<String> {
    wrap_words(&alias_words(req), CONTENT_W)
}

pub fn alias_rows(req: &SongRequest, labels: bool) -> Vec<String> {
    wrap_words(&alias_words(req), content_width(labels, ALIAS_LABEL))
}

fn record_parts(change: &SongConstChange) -> [(String, Color); 4] {
    let ink = arrow_ink(change);
    [
        (super::history_tag(change), WHITE_INK),
        (sketch::one_decimal(change.from), BODY_INK),
        (arrow_of(change).to_string(), ink),
        (sketch::one_decimal(change.to), ink),
    ]
}

fn record_width(parts: &[(String, Color); 4], measure: impl Fn(&str) -> f32) -> f32 {
    let text: f32 = parts
        .iter()
        .map(|(part, _)| measure(part).round())
        .sum::<f32>()
        + EXTEND_PART_GAP * (parts.len() - 1) as f32;
    EXTEND_EDGE_W + EXTEND_EDGE_GAP + text
}

pub fn history_rows(req: &SongRequest, labels: bool) -> Vec<Vec<usize>> {
    let limit = content_width(labels, EXTEND_HISTORY_TITLE);
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut current: Vec<usize> = Vec::new();
    let mut used = 0.0_f32;
    for (index, change) in req.history.iter().enumerate() {
        let width = record_width(&record_parts(change), |text| {
            measure(text, EXTEND_RECORD_SIZE)
        });
        if !current.is_empty() && (used + EXTEND_ITEM_GAP + width).round() > limit {
            rows.push(std::mem::take(&mut current));
            used = 0.0;
        }
        if !current.is_empty() {
            used += EXTEND_ITEM_GAP;
        }
        used += width;
        current.push(index);
    }
    if !current.is_empty() {
        rows.push(current);
    }
    rows
}

fn rank_ink(rank: i32) -> Color {
    match rank {
        1 => GOLD_INK,
        2 => SILVER_INK,
        3 => BRONZE_INK,
        _ => LABEL_INK,
    }
}
fn avatar_right(row: Rect) -> f32 {
    row.left() + AVATAR_GAP + AVATAR
}

pub fn name_left(row: Rect, badge: bool) -> f32 {
    if badge {
        avatar_right(row) + DAN_GAP + LIST_DAN_W + DAN_GAP
    } else {
        avatar_right(row) + NAME_GAP
    }
}

pub fn name_budget(row: Rect, badge: bool) -> f32 {
    let acc_right = row.right() - SCORE_W - COL_GAP;
    (acc_right - ACC_W - COL_GAP - name_left(row, badge))
        .max(0.0)
        .floor()
}

pub fn dan_rect(row: Rect, entry: &SongRankRow) -> Option<Rect> {
    if entry.dan_level <= 0 {
        return None;
    }
    Some(Rect::from_xywh(
        (avatar_right(row) + DAN_GAP).round(),
        (row.center_y() - LIST_DAN_H / 2.0).round(),
        LIST_DAN_W,
        LIST_DAN_H,
    ))
}

fn draw_row(
    kit: &CanvasKit<'_>,
    root: &Path,
    row: Rect,
    entry: &SongRankRow,
    split: bool,
    last: bool,
) {
    if split {
        sketch::ph_fill(
            kit,
            Rect::from_ltrb(row.left(), row.top(), row.right(), row.top() + 1.0),
            ROW_SEP_INK,
        );
    }
    if !last {
        sketch::ph_fill(
            kit,
            Rect::from_ltrb(row.left(), row.bottom() - 1.0, row.right(), row.bottom()),
            ROW_SEP_INK,
        );
    }
    let base = (row.center_y() + RANK_LABEL_SIZE * 0.36).round();
    let ink = rank_ink(entry.rank);
    let label_style = sketch::text_style(sketch::FONT_DISPLAY, RANK_LABEL_SIZE, ink);
    sketch::draw_text(
        kit,
        &label_style,
        &format!("#{}", entry.rank.max(0)),
        row.left(),
        base,
        ink,
    );
    let avatar = Rect::from_xywh(
        row.left() + AVATAR_GAP,
        (row.center_y() - AVATAR / 2.0).round(),
        AVATAR,
        AVATAR,
    );
    match settlement::avatar_image(kit, root, &entry.avatar) {
        Some(image) => sketch::image_fill(kit, image.image(), avatar),
        None => sketch::ph_fill(kit, avatar, panel::BAND_DEEP),
    }
    let acc_right = row.right() - SCORE_W - COL_GAP;
    let badge = entry.dan_level > 0;
    if let Some(area) = dan_rect(row, entry) {
        list_dan_badge(
            kit,
            root,
            area.center_x(),
            area.center_y(),
            entry.dan_progress,
            entry.dan_level,
        );
    }
    let name_left = name_left(row, badge);
    let name_style = sketch::text_style(sketch::FONT_BODY, NAME_SIZE, WHITE_INK);
    let name = sketch::ellipsize(
        kit,
        &name_style,
        collapse_lines(&entry.name).trim(),
        name_budget(row, badge),
    );
    sketch::draw_text(kit, &name_style, &name, name_left, base, WHITE_INK);
    let acc_style = sketch::text_style(sketch::FONT_BODY, ACC_SIZE, LABEL_INK);
    sketch::text_right(
        kit,
        &acc_style,
        &sketch::acc_percent(entry.acc),
        acc_right,
        base,
        LABEL_INK,
    );
    let score_style = sketch::text_style(sketch::FONT_DISPLAY, SCORE_SIZE, WHITE_INK);
    sketch::text_right(
        kit,
        &score_style,
        &super::score_text(entry.score),
        row.right(),
        base,
        WHITE_INK,
    );
}

fn draw_card(kit: &CanvasKit<'_>, root: &Path, req: &SongRequest, card: &Card, group: &RankGroup<'_>) {
    panel::band(kit, card.rect, panel::GLASS);
    panel::accent_edge(kit, card.rect, memo::difficulty_chip(group.label));
    let head_style = sketch::text_style(sketch::FONT_DISPLAY, CARD_HEAD_SIZE, WHITE_INK);
    let head = format!("{} {}", group.label, const_of(req, group.label));
    let base = (card.head.center_y() + CARD_HEAD_SIZE * 0.36).round();
    sketch::draw_text(kit, &head_style, &head, card.head.left(), base, WHITE_INK);
    let top_style = sketch::text_style(sketch::FONT_BODY, TOP_SIZE, LABEL_INK);
    sketch::text_right(
        kit,
        &top_style,
        &format!("{TOP_PREFIX}{}", group.rows.len()),
        card.head.right(),
        base,
        LABEL_INK,
    );
    for (index, (row, entry)) in card.rows.iter().zip(&group.rows).enumerate() {
        let split = group.split && index + 1 == group.rows.len();
        draw_row(kit, root, *row, entry, split, index + 1 == card.rows.len());
    }
}

fn draw_label(kit: &CanvasKit<'_>, label: Rect, text: &str) {
    let style = sketch::text_style(sketch::FONT_BODY, EXTEND_LABEL_SIZE, EXTEND_LABEL_INK);
    panel::soft_text(
        kit,
        &style,
        text,
        panel::Text::left(
            label.left(),
            (label.top() + EXTEND_TEXT_BASE).round(),
            EXTEND_LABEL_SIZE,
            EXTEND_LABEL_INK,
        ),
    );
}

fn draw_history(kit: &CanvasKit<'_>, req: &SongRequest, area: Rect, rows: &[Vec<usize>]) {
    let style = sketch::text_style(sketch::FONT_BODY, EXTEND_RECORD_SIZE, WHITE_INK);
    for (line, indexes) in rows.iter().enumerate() {
        let top = (area.top() + line as f32 * super::layout::EXTEND_ROW_H).round();
        let base = (top + EXTEND_TEXT_BASE).round();
        let mut x = area.left().round();
        for (slot, index) in indexes.iter().enumerate() {
            if slot > 0 {
                x += EXTEND_ITEM_GAP;
            }
            let change = &req.history[*index];
            let parts = record_parts(change);
            let width = record_width(&parts, |text| sketch::text_width(kit, &style, text));
            if x + width > area.right() {
                break;
            }
            sketch::ph_fill(
                kit,
                Rect::from_xywh(
                    x,
                    (top + (super::layout::EXTEND_ROW_H - EXTEND_EDGE_H) / 2.0).round(),
                    EXTEND_EDGE_W,
                    EXTEND_EDGE_H,
                ),
                memo::difficulty_chip(&change.diff),
            );
            x += EXTEND_EDGE_W + EXTEND_EDGE_GAP;
            for (part, ink) in parts {
                let part_width = sketch::text_width(kit, &style, &part).round();
                panel::soft_text(
                    kit,
                    &style,
                    &part,
                    panel::Text::left(x, base, EXTEND_RECORD_SIZE, ink),
                );
                x += part_width + EXTEND_PART_GAP;
            }
            x = (x - EXTEND_PART_GAP).round();
        }
    }
}

fn draw_alias(kit: &CanvasKit<'_>, lines: &[String], area: Rect) {
    let style = sketch::text_style(sketch::FONT_BODY, EXTEND_BODY_SIZE, EXTEND_BODY_INK);
    for (index, line) in lines.iter().enumerate() {
        let base = (area.top() + index as f32 * super::layout::EXTEND_ROW_H + EXTEND_TEXT_BASE)
            .round();
        panel::soft_text(
            kit,
            &style,
            line,
            panel::Text::left(area.left(), base, EXTEND_BODY_SIZE, EXTEND_BODY_INK),
        );
    }
}

fn draw_extend(kit: &CanvasKit<'_>, req: &SongRequest, plan: &SongLayout) {
    let Some(extend) = plan.extend.as_ref() else {
        return;
    };
    panel::inline_header(kit, extend.head, extend.title, extend.meta);
    if let Some(area) = plan.info.hist_strip {
        if let Some(label) = extend.history_label {
            draw_label(kit, label, EXTEND_HISTORY_TITLE);
        }
        draw_history(kit, req, area, &extend.history_rows);
    }
    if let Some(area) = extend.alias {
        if let Some(label) = extend.alias_label {
            draw_label(kit, label, ALIAS_LABEL);
        }
        draw_alias(kit, &extend.alias_lines, area);
    }
}

pub fn draw(kit: &CanvasKit<'_>, root: &Path, req: &SongRequest, plan: &SongLayout) {
    let groups = rank_groups(&req.ranking);
    if let Some(rank) = &plan.rank {
        let total = format!(
            "{RANK_TOTAL_PREFIX}{}{RANK_TOTAL_SUFFIX}",
            req.ranking.total.max(0)
        );
        panel::inline_header(kit, rank.title, RANK_TITLE, &total);
        for (card, group) in rank.cards.iter().zip(&groups) {
            draw_card(kit, root, req, card, group);
        }
    }
    draw_extend(kit, req, plan);
    let base = (plan.footer.bottom() - FOOT_SIZE * 0.4).round();
    let style = sketch::text_style(sketch::FONT_BODY, FOOT_SIZE, LABEL_INK);
    sketch::draw_text(kit, &style, FOOT_LEFT, MARGIN_X, base, LABEL_INK);
    let signature = format!("{SIGNATURE_PREFIX}{SIGNATURE_MARK}{SIGNATURE_TAIL}");
    sketch::text_right(kit, &style, &signature, CONTENT_RIGHT, base, LABEL_INK);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(diff: &str, rank: i32, self_row: bool) -> SongRankRow {
        SongRankRow {
            diff: String::from(diff),
            rank,
            name: String::from("Player"),
            avatar: String::from("Introduction"),
            score: 1_000_000 - rank,
            acc: 99.0,
            dan_level: 4,
            dan_progress: 7,
            self_row,
        }
    }

    #[test]
    fn groups_keep_four_rows_and_the_own_run() {
        let ranking = SongRanking {
            total: 9,
            rows: vec![
                row("IN", 1, false),
                row("IN", 2, false),
                row("IN", 3, false),
                row("IN", 4, false),
                row("IN", 9, true),
                row("AT", 1, false),
            ],
        };
        let groups = rank_groups(&ranking);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].rows.len(), TOP_ROWS);
        assert!(groups[0].split, "玩家在 TOP4 之外时必须留一条分隔线");
        assert_eq!(groups[0].rows[TOP_ROWS - 1].rank, 9);
        assert_eq!(groups[1].rows.len(), 1);
        assert!(!groups[1].split);
        assert_eq!(rank_ink(1), GOLD_INK);
        assert_eq!(rank_ink(4), LABEL_INK);
    }

    #[test]
    fn three_column_rows_keep_name_and_score_apart() {
        use super::super::layout::{rank_col_widths, RANK_CARD_HEAD_H, RANK_PAD};
        let widths = rank_col_widths(3);
        assert_eq!(widths.iter().sum::<f32>() + COL_GAP * 2.0, CONTENT_W);
        let card = Rect::from_xywh(MARGIN_X, 0.0, widths[0], 220.0);
        let row = Rect::from_xywh(
            card.left() + RANK_PAD,
            card.top(),
            card.width() - 2.0 * RANK_PAD,
            RANK_CARD_HEAD_H,
        );
        let limit = name_budget(row, false);
        assert!(limit >= 100.0, "三列卡片必须留出可用昵称宽度: {limit}");
        let long = "这是一个超长的玩家昵称十二字符";
        let cut = sketch::truncate_width(long, limit, |text| measure(text, NAME_SIZE));
        let name_w = measure(&cut, NAME_SIZE);
        let acc_text = sketch::acc_percent(100.0);
        let acc_w = measure(&acc_text, ACC_SIZE);
        let acc_left = row.right() - SCORE_W - COL_GAP - acc_w;
        let name_right = name_left(row, false) + name_w;
        assert!(
            acc_w <= ACC_W,
            "100.00% 的实测宽超出预算: {acc_w} > {ACC_W}"
        );
        assert!(
            acc_left - name_right >= 8.0,
            "三列昵称右缘与 100.00% 左缘净距不足: {} (cut={cut:?})",
            acc_left - name_right
        );
        let head = String::from("LEGACY 15.6");
        let top = format!("{TOP_PREFIX}{TOP_ROWS}");
        let head_w = measure(&head, CARD_HEAD_SIZE);
        let top_w = measure(&top, TOP_SIZE);
        assert!(
            head_w + top_w + COL_GAP <= row.width(),
            "三列卡标题栏碰撞: {head_w} + {top_w} + {COL_GAP} > {}",
            row.width()
        );
    }

    #[test]
    fn dan_badge_sits_between_avatar_and_truncated_name_and_vanishes_at_zero() {
        use super::super::layout::{rank_col_widths, RANK_CARD_HEAD_H, RANK_PAD};
        let widths = rank_col_widths(3);
        let card = Rect::from_xywh(MARGIN_X, 0.0, widths[0], 220.0);
        let rect = Rect::from_xywh(
            card.left() + RANK_PAD,
            card.top(),
            card.width() - 2.0 * RANK_PAD,
            RANK_CARD_HEAD_H,
        );
        let long = "这是一个超长的玩家昵称十二字符还要再长一点点";
        let width_of = |text: &str| text.chars().count() as f32 * NAME_SIZE;
        let badged = row("IN", 1, false);
        let plain = SongRankRow {
            dan_level: 0,
            dan_progress: 0,
            ..badged.clone()
        };
        let budget = name_budget(rect, true);
        assert!(
            budget < name_budget(rect, false),
            "课题徽章必须扣减用户名可用宽度"
        );
        let cut = sketch::truncate_width(long, budget, width_of);
        assert!(cut.ends_with('…'), "超长用户名必须被省略号安全截断: {cut}");
        let name_w = width_of(&cut);
        assert!(name_w <= budget, "截断后用户名不得超出预算");
        let badge = dan_rect(rect, &badged).expect("有段位必须绘制课题徽章");
        let avatar_right = rect.left() + AVATAR_GAP + AVATAR;
        assert!(
            badge.left() - avatar_right >= DAN_GAP - 0.01,
            "徽章必须位于头像右侧且留出间距: {}",
            badge.left()
        );
        let name_start = name_left(rect, true);
        assert!(
            name_start - badge.right() >= DAN_GAP - 0.01,
            "徽章必须位于用户名左侧且零重叠: start={name_start} badge_right={}",
            badge.right()
        );
        assert!(
            (badge.center_y() - rect.center_y()).abs() <= 0.5,
            "徽章必须在行内垂直光学居中"
        );
        let acc_left = rect.right() - SCORE_W - COL_GAP - ACC_W;
        assert!(
            name_start + name_w <= acc_left,
            "用户名不得压到准确率列: {} > {acc_left}",
            name_start + name_w
        );
        assert!(dan_rect(rect, &plain).is_none(), "段位 0 不绘制徽章");
        assert!(
            name_left(rect, false) < name_start
                && (name_budget(rect, false) - budget
                    - (name_start - name_left(rect, false)))
                    .abs()
                    < 1.0,
            "段位缺失时用户名必须回到头像右侧，不留空位"
        );
    }
}
