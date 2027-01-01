use chrono::{DateTime, Datelike, Local, Utc};

use crate::model::Scored;

use super::model::{
    CardBadge, SceneKind, Section, SectionKind, SyncRequest, SyncScene, SyncSummary,
};

pub const SEPARATOR: &str = " · ";

pub const TITLE_FIRST: &str = "已接入存档";

pub const TITLE_UPDATED: &str = "存档同步完成";

pub const SYNC_PREFIX: &str = "SYNC ";

pub const SAVE_PREFIX: &str = "SAVE ";

pub const VERDICT_IMPORT_PREFIX: &str = "共导入 ";

pub const VERDICT_IMPORT_SUFFIX: &str = " 条";

pub const VERDICT_ADDED: &str = "新增 ";

pub const VERDICT_IMPROVED: &str = "推分 ";

pub const EMPTY_LINE: &str = "暂无新成绩变动";

pub const EMPTY_TITLE: &str = "暂无历史同步变动";

pub const EMPTY_NOTE: &str = "打歌并同步后，这里会按日期展示新增与推分记录";

pub const EMPTY_FOOTER: &str = "历史成绩变动会保留在后续同步中";

pub const DASH: &str = "—";

pub const TITLE_UPDATE_CHANGED: &str = "本次同步";

pub const UP_PREFIX: &str = "UP ";

pub const NEW_LABEL: &str = "NEW";

pub const COUNT_PREFIX: &str = "共 ";

pub const COUNT_SUFFIX: &str = " 条";

pub fn badge_text(badge: &CardBadge) -> String {
    match badge {
        CardBadge::Rank(place) => format!("#{place:02}"),
        CardBadge::PhiRank(place) => format!("φ{place}"),
        CardBadge::New => String::from(NEW_LABEL),
        CardBadge::Up(delta) => {
            format!("{UP_PREFIX}{:+}", delta.score)
        }
        CardBadge::Plain => String::new(),
    }
}

pub fn signed_percent(value: f64) -> String {
    let text = format!("{value:.2}");
    if value >= 0.0 {
        return format!("+{text}%");
    }
    format!("{text}%")
}

pub fn stamp_text(t: DateTime<Utc>) -> String {
    t.with_timezone(&Local).format("%Y-%m-%d %H:%M").to_string()
}

pub fn short_stamp(t: DateTime<Utc>, reference: Option<DateTime<Utc>>) -> String {
    let local = t.with_timezone(&Local);
    match reference {
        Some(other) if other.with_timezone(&Local).year() != local.year() => {
            local.format("%Y-%m-%d %H:%M").to_string()
        }
        _ => local.format("%m-%d %H:%M").to_string(),
    }
}

pub fn head_title(req: &SyncRequest) -> &'static str {
    match req.scene_kind() {
        SceneKind::Adopt => TITLE_FIRST,
        SceneKind::Update => TITLE_UPDATED,
    }
}

pub fn verdict_text(req: &SyncRequest) -> String {
    if req.scene_kind() == SceneKind::Adopt {
        return format!(
            "{VERDICT_IMPORT_PREFIX}{}{VERDICT_IMPORT_SUFFIX}",
            req.summary.total
        );
    }
    if req.summary.new == 0 && req.summary.up == 0 {
        return String::from(EMPTY_LINE);
    }
    let mut parts: Vec<String> = Vec::with_capacity(2);
    if req.summary.new > 0 {
        parts.push(format!("{VERDICT_ADDED}{}", req.summary.new));
    }
    if req.summary.up > 0 {
        parts.push(format!("{VERDICT_IMPROVED}{}", req.summary.up));
    }
    parts.join(SEPARATOR)
}

pub fn head_note(req: &SyncRequest) -> String {
    let sync = match req.at {
        Some(at) => stamp_text(at),
        None => String::from(DASH),
    };
    let save = match req.save_modified {
        Some(at) => short_stamp(at, req.at),
        None => String::from(DASH),
    };
    format!(
        "{SYNC_PREFIX}{sync}{SEPARATOR}{SAVE_PREFIX}{save}{SEPARATOR}{}",
        verdict_text(req)
    )
}

pub fn section_title(section: &Section) -> String {
    match section.kind {
        SectionKind::Delta => String::from(TITLE_UPDATE_CHANGED),
        SectionKind::History => match section.at {
            Some(at) => stamp_text(at),
            None => String::from(DASH),
        },
    }
}

pub fn section_count(section: &Section) -> String {
    match section.kind {
        SectionKind::Delta => format!(
            "{VERDICT_ADDED}{}{SEPARATOR}{VERDICT_IMPROVED}{}",
            section.counts.new, section.counts.up
        ),
        SectionKind::History => format!(
            "{}{}{}",
            COUNT_PREFIX, section.counts.total, COUNT_SUFFIX
        ),
    }
}

pub fn summarize(scene: &SyncScene, scored: &[Scored]) -> SyncSummary {
    let mut summary = SyncSummary {
        total: scored.len() as i32,
        ..SyncSummary::default()
    };
    for section in scene.sections() {
        summary.new += section.counts.new;
        summary.up += section.counts.up;
        summary.shown += section.items.len() as u32;
    }
    summary
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::sync::model::AdoptView;

    #[test]
    fn badge_text_keeps_signs_and_padding() {
        assert_eq!(badge_text(&CardBadge::Rank(2)), "#02");
        assert_eq!(badge_text(&CardBadge::PhiRank(3)), "φ3");
        assert_eq!(badge_text(&CardBadge::New), NEW_LABEL);
        assert_eq!(
            badge_text(&CardBadge::Up(crate::cards::sync::model::ScoreDelta {
                score: 12_450,
                acc_milli: 18,
                rks: 0.01
            })),
            "UP +12450"
        );
    }

    #[test]
    fn head_and_verdict_lines_follow_the_request() {
        let mut first = SyncRequest {
            scene: SyncScene::Adopt(AdoptView::default()),
            ..SyncRequest::default()
        };
        first.summary.total = 349;
        assert_eq!(head_title(&first), TITLE_FIRST);
        assert_eq!(verdict_text(&first), "共导入 349 条");
        let idle = SyncRequest::default();
        assert_eq!(head_title(&idle), TITLE_UPDATED);
        assert_eq!(verdict_text(&idle), EMPTY_LINE);
        let mut changed = SyncRequest::default();
        changed.summary.new = 2;
        changed.summary.up = 3;
        assert_eq!(verdict_text(&changed), "新增 2 · 推分 3");
        assert!(head_note(&first).starts_with("SYNC "));
        assert!(head_note(&first).ends_with("共导入 349 条"));
    }
}
