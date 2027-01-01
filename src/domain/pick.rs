use crate::model::{Difficulty, PlayRecord, Song};

pub const PICK_ROWS: usize = 10;

pub fn pick_score_difficulty(
    song: &Song,
    records: &[PlayRecord],
    explicit: Option<Difficulty>,
) -> Option<Difficulty> {
    if let Some(level) = explicit {
        if !level.valid() {
            return None;
        }
        if level == Difficulty::Sp {
            return Some(level);
        }
        return song.chart(level).map(|_| level);
    }
    for level in [
        Difficulty::At,
        Difficulty::In,
        Difficulty::Hd,
        Difficulty::Ez,
    ] {
        if song.chart(level).is_none() {
            continue;
        }
        if records
            .iter()
            .any(|record| record.difficulty == level && record.song_id == song.id)
        {
            return Some(level);
        }
    }
    if song.chart(Difficulty::In).is_some() {
        return Some(Difficulty::In);
    }
    song.difficulties().last().copied()
}

pub fn fill_command(prefix: &str, suffix: &str, song: &Song) -> String {
    format!("{prefix}{}{suffix}", song.id)
}

fn dash(text: &str) -> String {
    if text.trim().is_empty() {
        return String::from("-");
    }
    text.to_string()
}

pub fn pick_markdown(
    query: &str,
    prefix: &str,
    candidates: &[&Song],
    total: usize,
) -> String {
    pick_markdown_with(query, prefix, "", candidates, total)
}

pub fn pick_markdown_with(
    query: &str,
    prefix: &str,
    suffix: &str,
    candidates: &[&Song],
    total: usize,
) -> String {
    let mut rows = String::new();
    for (index, song) in candidates.iter().take(PICK_ROWS).enumerate() {
        let label = format!(
            "{} · {} · {}",
            song.title,
            dash(&song.composer),
            dash(&song.chapter)
        );
        let command = fill_command(prefix, suffix, song);
        rows.push_str(&format!(
            "> {}. {}\n\n",
            index + 1,
            aurorix_template::build_inline_command(&command, &label, false)
        ));
    }
    format!(
        "\n# 检索到多首曲目: {shown}\n\n{rows}共 {total} 首匹配 · 点击上方蓝色文字进行选择",
        shown = query.trim()
    )
}
