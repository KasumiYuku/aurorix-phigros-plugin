use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use aurorix_plugin::aurorix_matcher::{
    sanitize_text, JudgeOptions, LevelSpec, Match, QuerySpec, SongCard, SongIndex,
};

use crate::entity_index::EntityIndex;
use crate::model::{Chapter, Chart, ConstChange, Difficulty, ExtraChart, Notes, Song};
use crate::repo::AliasEntry;

#[derive(Debug, thiserror::Error)]
pub enum CatalogError {
    #[error("曲库打不开：{0}")]
    Open(String),
    #[error("曲库读取失败：{0}")]
    Sql(String),
    #[error("曲库为空")]
    Empty,
}

pub const SEARCH_LIMIT: usize = 64;

pub enum SongLookup<'a> {
    Found(&'a Song),
    Candidates {
        query: String,
        songs: Vec<&'a Song>,
        total: usize,
    },
    Missing,
}

pub struct Resolved<'a> {
    pub lookup: SongLookup<'a>,
    pub difficulty: Option<crate::model::Difficulty>,
    pub extra: String,
    pub index: usize,
}

impl Resolved<'_> {
    pub fn conditions(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if let Some(level) = self.difficulty {
            parts.push(level.name().to_string());
        }
        let extra = self.extra.trim().to_ascii_uppercase();
        if !extra.is_empty() && self.difficulty != Some(Difficulty::Sp) {
            parts.push(extra);
        }
        if self.index > 0 {
            parts.push(format!("#{}", self.index));
        }
        match parts.is_empty() {
            true => String::new(),
            false => format!(" {}", parts.join(" ")),
        }
    }
}

#[derive(Default)]
struct Conditions {
    difficulty: Option<Difficulty>,
    extra: String,
    index: usize,
}

impl Conditions {
    fn token(&mut self, token: &str) -> bool {
        if let Some(index) = strip_hash_index(token) {
            if self.index > 0 {
                return false;
            }
            self.index = index;
            return true;
        }
        let Some(level) = Difficulty::parse(token) else {
            return false;
        };
        if level == Difficulty::Sp {
            if !self.extra.is_empty() {
                return false;
            }
            self.extra = String::from("SP");
            return true;
        }
        if self.difficulty.is_some() {
            return false;
        }
        self.difficulty = Some(level);
        true
    }

    fn tokens(&mut self, tokens: &[&str]) -> bool {
        tokens.iter().all(|token| self.token(token))
    }
}

fn strip_hash_index(token: &str) -> Option<usize> {
    let rest = token.strip_prefix('#')?;
    rest.parse::<usize>().ok().filter(|value| *value > 0)
}

fn chapter_columns(connection: &rusqlite::Connection) -> HashSet<String> {
    let mut columns = HashSet::new();
    let Ok(mut statement) = connection.prepare("PRAGMA table_info(chapters)") else {
        return columns;
    };
    let Ok(rows) = statement.query_map([], |row| row.get::<_, String>(1)) else {
        return columns;
    };
    for name in rows.flatten() {
        columns.insert(name);
    }
    columns
}

pub struct Catalog {
    songs: Vec<Song>,
    by_id: HashMap<String, usize>,
    by_id_fold: HashMap<String, usize>,
    chapters: Vec<Chapter>,
    index: SongIndex,
    entities: Arc<EntityIndex>,
    game_version: i32,
    sp_bases: HashMap<String, Vec<String>>,
    sp_variants: HashMap<String, Vec<String>>,
    sp_ids: HashSet<String>,
}

impl Catalog {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, CatalogError> {
        let path = path.as_ref();
        let connection = rusqlite::Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .map_err(|error| CatalogError::Open(error.to_string()))?;
        Self::read(&connection)
    }

    fn read(connection: &rusqlite::Connection) -> Result<Self, CatalogError> {
        let mut orders: HashMap<String, i64> = HashMap::new();
        let mut songs: Vec<Song> = Vec::new();
        let mut by_id: HashMap<String, usize> = HashMap::new();
        let mut sp_ids: HashSet<String> = HashSet::new();
        let mut statement = connection
            .prepare(
                "SELECT song_id, difficulty, song_ord, title, composer, illustrator, cover_luma, cover_colors, bpm, bpm_min, bpm_max, length, chapter, version, version_label, original, sp, variant_of, constant, charter, notes_tap, notes_drag, notes_hold, notes_flick, duration, history, audio_url, illurl, wikiurl, charturl FROM charts",
            )
            .map_err(|error| CatalogError::Sql(error.to_string()))?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, Option<i64>>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, String>(8)?,
                    row.get::<_, i64>(9)?,
                    row.get::<_, i64>(10)?,
                    row.get::<_, String>(11)?,
                    row.get::<_, String>(12)?,
                    row.get::<_, i64>(13)?,
                    row.get::<_, String>(14)?,
                    row.get::<_, i64>(15)?,
                    row.get::<_, String>(16)?,
                    row.get::<_, String>(17)?,
                    row.get::<_, f64>(18)?,
                    row.get::<_, String>(19)?,
                    row.get::<_, Option<i64>>(20)?,
                    row.get::<_, Option<i64>>(21)?,
                    row.get::<_, Option<i64>>(22)?,
                    row.get::<_, Option<i64>>(23)?,
                    row.get::<_, Option<f64>>(24)?,
                    row.get::<_, String>(25)?,
                    row.get::<_, Option<String>>(26)?,
                    row.get::<_, Option<String>>(27)?,
                    row.get::<_, Option<String>>(28)?,
                    row.get::<_, Option<String>>(29)?,
                ))
            })
            .map_err(|error| CatalogError::Sql(error.to_string()))?;
        for row in rows {
            let row = row.map_err(|error| CatalogError::Sql(error.to_string()))?;
            let (song_id, difficulty, song_ord, title, composer, illustrator, cover_luma, cover_colors, bpm, bpm_min, bpm_max, length, chapter, version, version_label, original, sp, variant_of, constant, charter, tap, drag, hold, flick, duration, history, audio, ill, wiki, charturl) = row;
            if difficulty.trim().is_empty() {
                sp_ids.insert(song_id.clone());
            }
            let difficulty = parse_difficulty(&difficulty);
            let raw_bpm = match bpm.is_empty() {
                true => match bpm_min == bpm_max {
                    true => bpm_max.to_string(),
                    false => format!("{bpm_min}~{bpm_max}"),
                },
                false => bpm,
            };
            let bpm_range = crate::domain::bpm::BpmRange::parse(&raw_bpm);
            let bpm_text = match bpm_range {
                Some(_) => raw_bpm,
                None => match bpm_min == bpm_max {
                    true => String::new(),
                    false => {
                        let fallback = format!("{bpm_min}~{bpm_max}");
                        match crate::domain::bpm::BpmRange::parse(&fallback) {
                            Some(_) => fallback,
                            None => String::new(),
                        }
                    }
                },
            };
            let position = match by_id.get(&song_id) {
                Some(index) => *index,
                None => {
                    let index = songs.len();
                    by_id.insert(song_id.clone(), index);
                    orders.insert(song_id.clone(), song_ord);
                    songs.push(Song {
                        id: song_id.clone(),
                        title,
                        composer,
                        illustrator,
                        cover_luma: cover_luma.unwrap_or(0) as i32,
                        cover_colors: cover_colors
                            .split([',', '|'])
                            .filter(|item| !item.is_empty())
                            .map(|item| item.trim().to_string())
                            .collect(),
                        bpm: bpm_range
                            .map(|range| range.max.round() as i32)
                            .unwrap_or(0),
                        bpm_text: bpm_text.clone(),
                        bpm_range,
                        length,
                        chapter,
                        version: version as i32,
                        version_label,
                        original: original != 0,
                        sp,
                        aliases: Vec::new(),
                        charts: std::array::from_fn(|_| Chart::default()),
                        extra: Vec::new(),
                        variant_of,
                        removed: false,
                        audio_url: audio.unwrap_or_default(),
                        ill_url: ill.unwrap_or_default(),
                        wiki_url: wiki.unwrap_or_default(),
                    });
                    index
                }
            };
            if let Some(existing) = songs[position].bpm_range.as_mut() {
                if let Some(extra) = bpm_range {
                    existing.min = existing.min.min(extra.min);
                    existing.max = existing.max.max(extra.max);
                }
            } else {
                songs[position].bpm_range = bpm_range;
            }
            if let Some(difficulty) = difficulty {
                songs[position].charts[difficulty.index()] = Chart {
                    difficulty,
                    constant,
                    charter,
                    notes: Notes {
                        tap: tap.unwrap_or(0) as i32,
                        drag: drag.unwrap_or(0) as i32,
                        hold: hold.unwrap_or(0) as i32,
                        flick: flick.unwrap_or(0) as i32,
                    },
                    duration: duration.unwrap_or(0.0),
                    history: parse_history(&history),
                    chart_url: charturl.unwrap_or_default(),
                };
            }
        }
        if songs.is_empty() {
            return Err(CatalogError::Empty);
        }
        for song in &mut songs {
            song.charts
                .iter_mut()
                .enumerate()
                .for_each(|(index, chart)| {
                    if chart.difficulty.index() != index {
                        chart.difficulty = crate::model::Difficulty::from_index(index)
                            .unwrap_or(crate::model::Difficulty::Ez);
                    }
                });
        }

        let mut statement = connection
            .prepare(
                "SELECT song_id, kind, label, charter, notes_tap, notes_drag, notes_hold, notes_flick FROM extra_charts",
            )
            .map_err(|error| CatalogError::Sql(error.to_string()))?;
        let extra_rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, Option<i64>>(4)?,
                    row.get::<_, Option<i64>>(5)?,
                    row.get::<_, Option<i64>>(6)?,
                    row.get::<_, Option<i64>>(7)?,
                ))
            })
            .map_err(|error| CatalogError::Sql(error.to_string()))?;
        for row in extra_rows {
            let (song_id, kind, label, charter, tap, drag, hold, flick) =
                row.map_err(|error| CatalogError::Sql(error.to_string()))?;
            if let Some(index) = by_id.get(&song_id) {
                songs[*index].extra.push(ExtraChart {
                    kind,
                    label,
                    charter,
                    notes: Notes {
                        tap: tap.unwrap_or(0) as i32,
                        drag: drag.unwrap_or(0) as i32,
                        hold: hold.unwrap_or(0) as i32,
                        flick: flick.unwrap_or(0) as i32,
                    },
                });
            }
        }

        let mut chapters: Vec<Chapter> = Vec::new();
        let columns = chapter_columns(connection);
        let label_expr = match columns.contains("label") {
            true => "label",
            false => "''",
        };
        let category_expr = match columns.contains("category") {
            true => "category",
            false => "''",
        };
        let mut statement = connection
            .prepare(&format!(
                "SELECT name, display, {label_expr}, {category_expr} FROM chapters ORDER BY ord"
            ))
            .map_err(|error| CatalogError::Sql(error.to_string()))?;
        let chapter_rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                ))
            })
            .map_err(|error| CatalogError::Sql(error.to_string()))?;
        for row in chapter_rows {
            let (name, display, label, category) =
                row.map_err(|error| CatalogError::Sql(error.to_string()))?;
            chapters.push(Chapter {
                name,
                display,
                label,
                category,
                aliases: Vec::new(),
            });
        }

        let mut statement = connection
            .prepare("SELECT alias, kind, target FROM aliases ORDER BY ord")
            .map_err(|error| CatalogError::Sql(error.to_string()))?;
        let alias_rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(|error| CatalogError::Sql(error.to_string()))?;
        for row in alias_rows {
            let (alias, kind, target) =
                row.map_err(|error| CatalogError::Sql(error.to_string()))?;
            let alias = sanitize_text(&alias);
            if alias.is_empty() {
                continue;
            }
            if kind == "chapter" {
                if let Some(chapter) = chapters.iter_mut().find(|item| item.name == target) {
                    chapter.aliases.push(alias);
                }
            } else if let Some(index) = by_id.get(&target) {
                songs[*index].aliases.push(alias);
            }
        }

        songs.sort_by_key(|song| orders.get(&song.id).copied().unwrap_or(0));
        let game_version = connection
            .query_row(
                "SELECT value FROM meta WHERE key = 'game_version'",
                [],
                |row| row.get::<_, String>(0),
            )
            .ok()
            .and_then(|value| value.trim().parse::<i32>().ok())
            .unwrap_or(0);
        Ok(Self::assemble(songs, chapters, game_version, sp_ids))
    }

    fn assemble(
        mut songs: Vec<Song>,
        chapters: Vec<Chapter>,
        game_version: i32,
        sp_ids: HashSet<String>,
    ) -> Self {
        let known: HashSet<String> = chapters
            .iter()
            .map(|chapter| chapter.name.clone())
            .collect();
        for song in &mut songs {
            song.removed = !song.sp.trim().is_empty() || !known.contains(&song.chapter);
        }
        let mut by_id: HashMap<String, usize> = HashMap::with_capacity(songs.len());
        let mut by_id_fold: HashMap<String, usize> = HashMap::with_capacity(songs.len());
        for (position, song) in songs.iter().enumerate() {
            by_id.insert(song.id.clone(), position);
            by_id_fold.insert(song.id.to_lowercase(), position);
        }
        let (sp_bases, sp_variants) = sp_links(&songs, &sp_ids);
        let index = SongIndex::new(cards_of(&songs));
        let entities = Arc::new(EntityIndex::from_parts(&songs, &chapters));
        Self {
            songs,
            by_id,
            by_id_fold,
            chapters,
            index,
            entities,
            game_version,
            sp_bases,
            sp_variants,
            sp_ids,
        }
    }

    pub fn songs(&self) -> &[Song] {
        &self.songs
    }

    pub fn entities(&self) -> Arc<EntityIndex> {
        Arc::clone(&self.entities)
    }

    pub fn rks_charts(&self) -> impl Iterator<Item = (&Song, Difficulty, &Chart)> + '_ {
        self.songs
            .iter()
            .filter(|song| song.counts_for_rks())
            .flat_map(|song| {
                Difficulty::playable_all().iter().filter_map(move |difficulty| {
                    song.rks_chart(*difficulty)
                        .map(|chart| (song, *difficulty, chart))
                })
            })
    }

    pub fn game_version(&self) -> i32 {
        self.game_version
    }

    pub fn song(&self, id: &str) -> Option<&Song> {
        self.by_id.get(id).map(|index| &self.songs[*index])
    }

    pub fn chapters(&self) -> &[Chapter] {
        &self.chapters
    }

    pub fn chapter_display(&self, name: &str) -> String {
        self.chapters
            .iter()
            .find(|chapter| chapter.name == name)
            .map(|chapter| chapter.display.clone())
            .unwrap_or_else(|| name.to_string())
    }

    pub fn search(&self, text: &str, limit: usize) -> Vec<(&Song, f32)> {
        self.index
            .search(text, &spec(), limit.max(1))
            .hits
            .into_iter()
            .filter_map(|hit| self.song(&hit.id).map(|song| (song, hit.score)))
            .collect()
    }

    pub fn lookup(&self, text: &str) -> SongLookup<'_> {
        self.resolve(text).lookup
    }

    pub fn resolve<'a>(&'a self, raw: &str) -> Resolved<'a> {
        let trimmed = raw.trim();
        if let Some((song, cond)) = self.id_match(trimmed) {
            return Resolved {
                lookup: SongLookup::Found(song),
                difficulty: cond.difficulty,
                extra: cond.extra,
                index: cond.index,
            };
        }
        let exact = self.exact_songs(trimmed);
        if !exact.is_empty() {
            return Resolved {
                lookup: self.pack(trimmed, exact),
                difficulty: None,
                extra: String::new(),
                index: 0,
            };
        }
        let query = crate::domain::filter::parse_song(trimmed).unwrap_or_default();
        let extra = query.extra.clone();
        if !extra.is_empty() && query.text.trim() != trimmed {
            let bases = self.exact_songs(query.text.trim());
            if !bases.is_empty() {
                let targets = self.sp_targets(bases);
                let swapped = targets.iter().any(|song| self.is_sp_variant(&song.id));
                return Resolved {
                    lookup: self.pack(trimmed, targets),
                    difficulty: None,
                    extra: match swapped {
                        true => String::new(),
                        false => extra,
                    },
                    index: query.index,
                };
            }
        }
        let candidates = split_candidates(&query.text);
        let fallback_level = candidates.first().and_then(|(_, level)| *level);
        for (base, level) in candidates {
            let bases = self.exact_songs(&base);
            if bases.is_empty() {
                continue;
            }
            let picked = match level == Some(Difficulty::Sp) {
                true => self.sp_targets(bases),
                false => bases,
            };
            let swapped = level == Some(Difficulty::Sp)
                && picked.iter().any(|song| self.is_sp_variant(&song.id));
            return Resolved {
                lookup: self.pack(trimmed, picked),
                difficulty: match swapped {
                    true => None,
                    false => level,
                },
                extra: match swapped {
                    true => String::new(),
                    false => extra,
                },
                index: query.index,
            };
        }
        let (search_text, level) = match standard_split(&query.text) {
            Some((base, level)) => (base, Some(level)),
            None => (trimmed.to_string(), fallback_level),
        };
        let songs = self.search_songs(&search_text);
        Resolved {
            lookup: self.pack(trimmed, songs),
            difficulty: level,
            extra,
            index: query.index,
        }
    }

    pub fn sp_variants_of(&self, id: &str) -> &[String] {
        self.sp_variants
            .get(id)
            .map(|items| items.as_slice())
            .unwrap_or(&[])
    }

    pub fn sp_bases_of(&self, id: &str) -> &[String] {
        self.sp_bases
            .get(id)
            .map(|items| items.as_slice())
            .unwrap_or(&[])
    }

    pub fn sp_chart<'a>(&self, song: &'a Song) -> Option<&'a Chart> {
        self.sp_ids
            .contains(&song.id)
            .then(|| &song.charts[Difficulty::Sp.index()])
    }

    fn is_sp_variant(&self, id: &str) -> bool {
        !self.sp_bases_of(id).is_empty()
    }

    fn id_song(&self, text: &str) -> Option<&Song> {
        let key = text.trim();
        if key.is_empty() {
            return None;
        }
        if let Some(index) = self.by_id.get(key) {
            return Some(&self.songs[*index]);
        }
        self.by_id_fold
            .get(&key.to_lowercase())
            .map(|index| &self.songs[*index])
    }

    fn id_match(&self, trimmed: &str) -> Option<(&Song, Conditions)> {
        if let Some(song) = self.id_song(trimmed) {
            return Some((song, Conditions::default()));
        }
        let tokens: Vec<&str> = trimmed.split_whitespace().collect();
        if tokens.len() < 2 {
            return None;
        }
        for split in (1..tokens.len()).rev() {
            let head = tokens[..split].join(" ");
            let Some(song) = self.id_song(&head) else {
                continue;
            };
            let mut cond = Conditions::default();
            if cond.tokens(&tokens[split..]) {
                return Some((song, cond));
            }
        }
        for split in 1..tokens.len() {
            let tail = tokens[split..].join(" ");
            let Some(song) = self.id_song(&tail) else {
                continue;
            };
            let mut cond = Conditions::default();
            if cond.tokens(&tokens[..split]) {
                return Some((song, cond));
            }
        }
        let last = tokens[tokens.len() - 1];
        for (at, _) in last.char_indices().rev() {
            if at == 0 {
                continue;
            }
            let suffix = &last[at..];
            let Some(level) = Difficulty::parse(suffix) else {
                continue;
            };
            if suffix.eq_ignore_ascii_case("ly")
                && last[..at]
                    .chars()
                    .next_back()
                    .is_some_and(|ch| ch.is_ascii_alphanumeric())
            {
                continue;
            }
            let head = match tokens.len() {
                1 => last[..at].to_string(),
                _ => format!("{} {}", tokens[..tokens.len() - 1].join(" "), &last[..at]),
            };
            if head.trim().is_empty() {
                continue;
            }
            let Some(song) = self.id_song(&head) else {
                continue;
            };
            let mut cond = Conditions::default();
            let token = match level {
                Difficulty::Sp => String::from("sp"),
                other => String::from(other.name()),
            };
            if cond.token(&token) {
                return Some((song, cond));
            }
        }
        None
    }

    fn exact_songs(&self, text: &str) -> Vec<&Song> {
        self.index
            .exact(text, usize::MAX)
            .iter()
            .filter_map(|hit| self.song(&hit.id))
            .collect()
    }

    fn pack<'a>(&'a self, query: &str, songs: Vec<&'a Song>) -> SongLookup<'a> {
        match songs.len() {
            0 => SongLookup::Missing,
            1 => SongLookup::Found(songs[0]),
            total => SongLookup::Candidates {
                query: query.trim().to_string(),
                songs,
                total,
            },
        }
    }

    fn sp_targets<'a>(&'a self, bases: Vec<&'a Song>) -> Vec<&'a Song> {
        let mut out: Vec<&'a Song> = Vec::new();
        for base in bases {
            let children = self.sp_variants_of(&base.id);
            if children.is_empty() {
                push_song(&mut out, base);
                continue;
            }
            for id in children {
                if let Some(song) = self.song(id) {
                    push_song(&mut out, song);
                }
            }
        }
        out
    }

    fn search_songs(&self, text: &str) -> Vec<&Song> {
        let found = self.index.search(text, &spec(), SEARCH_LIMIT);
        let picked: Vec<&str> = match &found.outcome {
            Match::Exact(hit) | Match::AutoSelected(hit) => vec![hit.id.as_str()],
            Match::Ambiguous { hits, .. } | Match::Suggested { hits, .. } => {
                hits.iter().map(|hit| hit.id.as_str()).collect()
            }
            Match::NotFound { .. } => Vec::new(),
        };
        picked.iter().filter_map(|id| self.song(id)).collect()
    }

    pub fn judge(&self, guess: &str, target: &str) -> bool {
        let trimmed = guess.trim();
        let exact = self.exact_songs(trimmed);
        if !exact.is_empty() {
            return exact.iter().any(|song| self.accepts(&song.id, target));
        }
        let query = crate::domain::filter::parse_song(trimmed).unwrap_or_default();
        let mut candidates: Vec<(String, bool)> = Vec::new();
        if !query.extra.is_empty() && query.text.trim() != trimmed {
            candidates.push((query.text.trim().to_string(), true));
        }
        for (base, level) in split_candidates(&query.text) {
            candidates.push((base, level == Some(Difficulty::Sp)));
        }
        for (base, sp) in candidates {
            let bases = self.exact_songs(&base);
            if bases.is_empty() {
                continue;
            }
            let picked = match sp {
                true => self.sp_targets(bases),
                false => bases,
            };
            return picked
                .iter()
                .any(|song| self.accepts(&song.id, target));
        }
        self.index
            .judge(guess, target, &spec(), &JudgeOptions::default())
            .is_correct()
    }

    fn accepts(&self, hit: &str, target: &str) -> bool {
        if hit.eq_ignore_ascii_case(target) {
            return true;
        }
        self.sp_bases_of(target)
            .iter()
            .any(|base| base.eq_ignore_ascii_case(hit))
    }

    pub fn with_aliases(&self, entries: &[AliasEntry]) -> Self {
        let mut songs = self.songs.clone();
        for song in &mut songs {
            for entry in entries.iter().filter(|entry| entry.song_id == song.id) {
                let alias = sanitize_text(&entry.alias);
                if alias.is_empty() {
                    continue;
                }
                if entry.removed {
                    song.aliases.retain(|name| name.as_str() != alias.as_str());
                } else if !song.aliases.iter().any(|name| name == &alias) {
                    song.aliases.push(alias);
                }
            }
        }
        Self::assemble(songs, self.chapters.clone(), self.game_version, self.sp_ids.clone())
    }
}

fn spec() -> QuerySpec {
    QuerySpec::new(crate::model::difficulty_spec().clone(), LevelSpec::new(1, 17))
}

fn cards_of(songs: &[Song]) -> Vec<SongCard> {
    songs
        .iter()
        .map(|song| {
            SongCard::new(song.id.clone(), song.title.clone()).with_aliases(song.aliases.clone())
        })
        .collect()
}

fn parse_difficulty(text: &str) -> Option<Difficulty> {
    if text.trim().is_empty() {
        return Some(Difficulty::Sp);
    }
    Difficulty::parse(text)
}

fn push_song<'a>(out: &mut Vec<&'a Song>, song: &'a Song) {
    if !out.iter().any(|item| item.id == song.id) {
        out.push(song);
    }
}

fn plain_key(text: &str) -> String {
    text.chars()
        .filter(|ch| ch.is_alphanumeric())
        .flat_map(|ch| ch.to_lowercase())
        .collect()
}

const GLUED_MAX: usize = 8;

const SP_BASE_MIN_RUNES: usize = 4;

const STANDARD_DIFFICULTY_SUFFIXES: [(&str, Difficulty); 6] = [
    ("ez", Difficulty::Ez),
    ("hd", Difficulty::Hd),
    ("in", Difficulty::In),
    ("at", Difficulty::At),
    ("legacy", Difficulty::Legacy),
    ("ly", Difficulty::Legacy),
];

fn ly_glued_allowed(chars: &[char], suffix_len: usize) -> bool {
    let suffix: String = chars[chars.len() - suffix_len..].iter().collect();
    if !suffix.eq_ignore_ascii_case("ly") {
        return true;
    }
    chars
        .len()
        .checked_sub(suffix_len + 1)
        .and_then(|index| chars.get(index))
        .is_some_and(|ch| !ch.is_ascii_alphanumeric())
}

fn standard_token(token: &str) -> Option<Difficulty> {
    let key = token.trim().to_ascii_lowercase();
    STANDARD_DIFFICULTY_SUFFIXES
        .iter()
        .find(|(name, _)| *name == key)
        .map(|(_, level)| *level)
}

fn standard_split(text: &str) -> Option<(String, Difficulty)> {
    let trimmed = text.trim();
    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    if tokens.len() >= 2 {
        if let Some(level) = standard_token(tokens[tokens.len() - 1]) {
            return Some((tokens[..tokens.len() - 1].join(" "), level));
        }
        if let Some(level) = standard_token(tokens[0]) {
            return Some((tokens[1..].join(" "), level));
        }
    }
    let last = tokens.last().copied()?;
    let chars: Vec<char> = last.chars().collect();
    let limit = chars.len().saturating_sub(1).min(GLUED_MAX);
    for length in 1..=limit {
        if !ly_glued_allowed(&chars, length) {
            continue;
        }
        let suffix: String = chars[chars.len() - length..].iter().collect();
        let Some(level) = standard_token(&suffix) else {
            continue;
        };
        let head: String = chars[..chars.len() - length].iter().collect();
        if head.trim().is_empty() {
            continue;
        }
        let mut base = tokens[..tokens.len() - 1].join(" ");
        if !base.is_empty() {
            base.push(' ');
        }
        base.push_str(&head);
        return Some((base, level));
    }
    None
}

fn split_candidates(text: &str) -> Vec<(String, Option<Difficulty>)> {
    let mut out: Vec<(String, Option<Difficulty>)> = Vec::new();
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return out;
    }
    if let Some((base, level)) = bracket_tail(trimmed) {
        out.push((base, Some(level)));
    }
    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    if tokens.len() >= 2 {
        if let Some(level) = Difficulty::parse(tokens[tokens.len() - 1]) {
            out.push((tokens[..tokens.len() - 1].join(" "), Some(level)));
        }
        if let Some(level) = Difficulty::parse(tokens[0]) {
            out.push((tokens[1..].join(" "), Some(level)));
        }
    }
    let last = tokens[tokens.len() - 1];
    if let Some((head, level)) = glued_tail(last) {
        let mut base = tokens[..tokens.len() - 1].join(" ");
        if !base.is_empty() {
            base.push(' ');
        }
        base.push_str(&head);
        out.push((base, Some(level)));
    }
    out
}

fn glued_tail(token: &str) -> Option<(String, Difficulty)> {
    let chars: Vec<char> = token.chars().collect();
    if chars.len() < 2 {
        return None;
    }
    let limit = chars.len().saturating_sub(1).min(GLUED_MAX);
    for length in 1..=limit {
        if !ly_glued_allowed(&chars, length) {
            continue;
        }
        let suffix: String = chars[chars.len() - length..].iter().collect();
        let Some(level) = Difficulty::parse(&suffix) else {
            continue;
        };
        let head: String = chars[..chars.len() - length].iter().collect();
        if head.trim().is_empty() {
            continue;
        }
        return Some((head, level));
    }
    None
}

fn bracket_tail(text: &str) -> Option<(String, Difficulty)> {
    let (close, open) = match text.chars().last()? {
        ')' => (')', '('),
        '）' => ('）', '（'),
        ']' => (']', '['),
        '】' => ('】', '【'),
        _ => return None,
    };
    let inner_end = text.len() - close.len_utf8();
    let open_at = text[..inner_end].rfind(open)?;
    let level = Difficulty::parse(&text[open_at + open.len_utf8()..inner_end])?;
    let base = text[..open_at].trim_end();
    match base.is_empty() {
        true => None,
        false => Some((base.to_string(), level)),
    }
}

fn sp_links(
    songs: &[Song],
    sp_ids: &HashSet<String>,
) -> (HashMap<String, Vec<String>>, HashMap<String, Vec<String>>) {
    let mut bases: HashMap<String, Vec<String>> = HashMap::new();
    let mut variants: HashMap<String, Vec<String>> = HashMap::new();
    let plain: Vec<String> = songs.iter().map(|song| plain_key(&song.title)).collect();
    for (index, song) in songs.iter().enumerate() {
        if !song.variant() && !sp_ids.contains(&song.id) {
            continue;
        }
        let mut linked: Vec<String> = Vec::new();
        if song.variant() {
            linked.push(song.variant_of.clone());
        }
        let own = plain[index].as_str();
        if own.chars().count() >= SP_BASE_MIN_RUNES {
            for (other, text) in plain.iter().enumerate() {
                if other == index || text.chars().count() < SP_BASE_MIN_RUNES {
                    continue;
                }
                if own.contains(text.as_str()) {
                    linked.push(songs[other].id.clone());
                }
            }
        }
        linked.sort();
        linked.dedup();
        for base in linked {
            variants.entry(base.clone()).or_default().push(song.id.clone());
            bases.entry(song.id.clone()).or_default().push(base);
        }
    }
    for list in variants.values_mut() {
        list.sort();
        list.dedup();
    }
    for list in bases.values_mut() {
        list.sort();
        list.dedup();
    }
    (bases, variants)
}

fn parse_history(raw: &str) -> Vec<ConstChange> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "null" {
        return Vec::new();
    }
    let Ok(value) = serde_json::from_str::<serde_json::Value>(trimmed) else {
        return Vec::new();
    };
    let mut result = Vec::new();
    if let Some(items) = value.as_array() {
        for item in items {
            let version = item
                .get("version")
                .or_else(|| item.get("v"))
                .and_then(|inner| inner.as_i64())
                .unwrap_or(0) as i32;
            let from = item
                .get("from")
                .or_else(|| item.get("old"))
                .and_then(|inner| inner.as_f64())
                .unwrap_or(0.0);
            let to = item
                .get("to")
                .or_else(|| item.get("new"))
                .and_then(|inner| inner.as_f64())
                .unwrap_or(0.0);
            let version_label = item
                .get("versionLabel")
                .or_else(|| item.get("label"))
                .and_then(|inner| inner.as_str())
                .unwrap_or("")
                .to_string();
            result.push(ConstChange {
                version,
                version_label,
                from,
                to,
            });
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurorix_plugin::aurorix_matcher::fold_key;

    #[test]
    fn folding_drops_go_separators_and_case() {
        assert_eq!(fold_key("Spas-Modic_1.0"), "spasmodic10");
        assert_eq!(fold_key("  Stasis\t"), "stasis");
        assert_eq!(fold_key("ＡＢ"), "ab");
    }

    fn real_catalog() -> Option<Catalog> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let primary = root.join("assets/data/phi.db");
        let sibling = root.join("assets/../data/phi.db");
        let path = if primary.exists() { primary } else { sibling };
        Catalog::open(path).ok()
    }

    #[test]
    fn real_phi_db_reads_songs_chapters_and_alias() {
        let started = std::time::Instant::now();
        let Some(catalog) = real_catalog() else {
            return;
        };
        assert_eq!(catalog.songs().len(), 349);
        assert_eq!(catalog.chapters().len(), 35);
        let id = "Spasmodic.姜米條颶風元力上人.0";
        let song = catalog.song(id).unwrap();
        assert_eq!(song.title, "Spasmodic");
        assert_eq!(song.composer, "姜米條☆颶風 ~ ♫元力上人♫");
        assert_eq!(song.chapter, "Chapter 5 霓虹灯牌");
        assert_eq!(song.charts[0].constant, 8.2);
        assert_eq!(song.charts[1].constant, 12.9);
        assert_eq!(song.charts[2].constant, 15.5);
        assert_eq!(song.charts[3].constant, 16.7);
        assert_eq!(song.charts[2].notes.combo(), 747 + 495 + 119 + 28);
        assert_eq!(song.charts[2].duration, 150.0);
        assert_eq!(song.charts[2].charter, "無極☆雷鳴 ~ ♫死の序曲♫");
        assert!(song.charts[2].chart_url.starts_with("https://p.qlogo.cn/"));
        let aleph = catalog.song("Aleph0.LeaF.0").expect("Aleph-0");
        let legacy = crate::cmd_song::pick_chart(
            aleph,
            catalog.sp_chart(aleph),
            Some(Difficulty::Legacy),
        );
        assert!(
            legacy.is_some_and(|(level, chart)| level == Difficulty::Legacy && chart.chart_url.is_empty()),
            "Aleph-0 的 LEGACY 谱面缺 charturl 时不得伪造链接"
        );
        assert!(
            crate::cmd_song::chart_preview(aleph, Difficulty::Legacy, &aleph.charts[Difficulty::Legacy.index()]).is_err(),
            "缺 charturl 必须返回友好错误"
        );
        assert_eq!(catalog.chapter_display("Chapter 5 霓虹灯牌"), "霓虹灯牌");
        let hits = catalog.search("Spasmodic", 8);
        assert!(hits.iter().any(|(hit, score)| hit.id == id && *score >= 0.8));
        match catalog.lookup("痉挛") {
            SongLookup::Found(resolved) => assert_eq!(resolved.id, id),
            _ => panic!("痉挛 应解析到 Spasmodic"),
        }
        let elapsed = started.elapsed();
        assert!(
            elapsed < std::time::Duration::from_millis(1_500),
            "曲库打开耗时 {} ms",
            elapsed.as_millis()
        );
    }

    #[test]
    fn real_phi_db_records_native_chapter_labels_and_order() {
        let Some(catalog) = real_catalog() else {
            return;
        };
        let chapters = catalog.chapters();
        let find = |display: &str| {
            chapters
                .iter()
                .find(|chapter| chapter.display == display)
                .unwrap_or_else(|| panic!("缺章节 {display}"))
        };
        let single = find("单曲 精选集");
        assert!(single.label.is_empty(), "单曲精选集无原生章标: {}", single.label);
        assert_eq!(single.category, "single");
        let legacy = find("过去的章节");
        assert!(legacy.label.is_empty(), "过去的章节无原生章标: {}", legacy.label);
        assert_eq!(legacy.category, "legacy");
        let neon = find("霓虹灯牌");
        assert_eq!(neon.label, "第五章");
        assert_eq!(neon.category, "main");
        let vault = find("穹顶孤舟");
        assert_eq!(vault.label, "第九章");
        assert!(!vault.label.contains("第7章") && !vault.label.contains("第 7 章"));
        let side = find("忘忧宫");
        assert_eq!(side.label, "支线章节一");
        assert_eq!(side.category, "side");
        let vivid = find("vivid/stasis 精选集");
        assert_eq!(vivid.label, "额外章节");
        assert_eq!(vivid.category, "extra");
        let camellia = find("极星卫");
        assert_eq!(camellia.label, "外传章节");
        assert_eq!(camellia.category, "extra_story");
        assert_eq!(chapters[0].display, "单曲 精选集");
        assert_eq!(chapters[1].display, "过去的章节");
        assert_eq!(chapters[2].display, "霓虹灯牌");
        assert_eq!(
            chapters.last().map(|chapter| chapter.display.as_str()),
            Some("Rising Sun Traxx 精选集")
        );
        for chapter in chapters {
            match chapter.category.as_str() {
                "main" => assert!(chapter.label.starts_with('第')),
                "side" => assert!(chapter.label.starts_with("支线章节")),
                "extra" => assert_eq!(chapter.label, "额外章节"),
                "extra_story" => assert_eq!(chapter.label, "外传章节"),
                "single" | "legacy" => assert!(chapter.label.is_empty()),
                other => panic!("未知章节大类 {other}: {}", chapter.name),
            }
        }
    }

    #[test]
    fn every_real_bpm_text_parses_into_a_range() {
        let Some(catalog) = real_catalog() else {
            return;
        };
        let mut ranged = 0usize;
        let mut unknown = 0usize;
        for song in catalog.songs() {
            match song.bpm_range {
                Some(range) => {
                    assert!(range.min > 0.0 && range.max >= range.min, "{}", song.title);
                    if range.max - range.min > 1e-9 {
                        ranged += 1;
                    }
                }
                None => {
                    assert!(
                        song.bpm_text.trim().is_empty(),
                        "{} 的 BPM 文本「{}」必须能解析",
                        song.title,
                        song.bpm_text
                    );
                    assert_eq!(song.bpm, 0, "{} 缺 BPM 时不得伪造数值", song.title);
                    unknown += 1;
                }
            }
        }
        let mut names: Vec<String> = catalog
            .songs()
            .iter()
            .filter(|song| song.bpm_range.is_some_and(|range| range.max - range.min > 1e-9))
            .map(|song| format!("{} ({})", song.title, song.bpm_text))
            .collect();
        names.sort();
        assert_eq!(names.len(), 9, "变速曲清单必须与真实曲库一致: {names:?}");
        assert_eq!(ranged, 9, "真实曲库的变速曲数量必须被全覆盖: {ranged}");
        assert!((1..=12).contains(&unknown), "只有缺失 BPM 的曲目允许为空: {unknown}");
        let nhelv = catalog
            .songs()
            .iter()
            .find(|song| song.title == "Nhelv")
            .expect("Nhelv");
        assert_eq!(nhelv.bpm, 175, "小数 BPM 不得再被整数列吞成 0");
        assert!(nhelv.bpm_range.is_some());
        let aleph = catalog
            .songs()
            .iter()
            .find(|song| song.title == "Aleph-0")
            .expect("Aleph-0");
        let range = aleph.bpm_range.expect("Aleph-0 必须解析成区间");
        assert_eq!((range.min, range.max), (35.0, 400.0));
        assert!(range.overlaps(&crate::domain::span::Span::equal_to(150.0)));
    }

    fn memory_catalog() -> Catalog {
        let connection = rusqlite::Connection::open_in_memory().expect("内存库");
        connection
            .execute_batch(
                "CREATE TABLE charts (song_id TEXT, difficulty TEXT, song_ord INTEGER, title TEXT, composer TEXT, illustrator TEXT, cover_luma INTEGER, cover_colors TEXT, bpm TEXT, bpm_min INTEGER, bpm_max INTEGER, length TEXT, chapter TEXT, version INTEGER, version_label TEXT, original INTEGER, sp INTEGER, variant_of TEXT, constant REAL, charter TEXT, notes_tap INTEGER, notes_drag INTEGER, notes_hold INTEGER, notes_flick INTEGER, duration REAL, history TEXT, audio_url TEXT, illurl TEXT, wikiurl TEXT, charturl TEXT);
                 CREATE TABLE chapters (name TEXT, display TEXT, ord INTEGER);
                 CREATE TABLE aliases (alias TEXT, kind TEXT, target TEXT, ord INTEGER);
                 CREATE TABLE extra_charts (song_id TEXT, kind TEXT, label TEXT, charter TEXT, notes_tap INTEGER, notes_drag INTEGER, notes_hold INTEGER, notes_flick INTEGER);
                 CREATE TABLE meta (key TEXT, value TEXT);
                 INSERT INTO chapters VALUES ('c1', '第一章', 1);
                 INSERT INTO meta VALUES ('game_version', '1');
                 INSERT INTO charts VALUES ('s1', 'IN', 1, 'Spasmodic', '姜米條', '画师', 0, '', '200', 200, 200, '2:30', 'c1', 1, 'v1', 0, '', '', 15.5, '谱师', 1, 1, 1, 1, 150.0, '[]', NULL, NULL, NULL, NULL);
                 INSERT INTO charts VALUES ('s2', 'IN', 2, 'Cthugha', 'BEMANI', '画师', 0, '', '200', 200, 200, '2:00', 'c1', 1, 'v1', 0, '', '', 15.0, '谱师', 1, 1, 1, 1, 120.0, '[]', NULL, NULL, NULL, NULL);
                 INSERT INTO aliases VALUES ('痉挛', 'song', 's1', 1);
                 INSERT INTO aliases VALUES ('蝙蝠', 'song', 's2', 2);",
            )
            .expect("建库");
        Catalog::read(&connection).expect("读库")
    }

    fn found_id<'a>(catalog: &'a Catalog, text: &str) -> Option<&'a str> {
        match catalog.lookup(text) {
            SongLookup::Found(song) => Some(song.id.as_str()),
            SongLookup::Candidates { .. } => Some("ambiguous"),
            SongLookup::Missing => None,
        }
    }

    #[test]
    fn lookup_and_judge_share_one_engine() {
        let catalog = memory_catalog();
        assert_eq!(found_id(&catalog, "痉挛"), Some("s1"));
        assert_eq!(found_id(&catalog, "spasmodic"), Some("s1"));
        assert_eq!(found_id(&catalog, "SPASMODIC"), Some("s1"));
        assert_eq!(found_id(&catalog, "zzzz"), None);
        assert!(catalog.judge("痉挛", "s1"));
        assert!(catalog.judge("spas", "s1"));
        assert!(!catalog.judge("s", "s1"));
        assert!(!catalog.judge("spasmodic", "s2"));
    }

    #[test]
    fn alias_overlay_builds_a_fresh_catalog() {
        let catalog = memory_catalog();
        assert!(!catalog.judge("痉挛", "s2"));
        let merged = catalog.with_aliases(&[AliasEntry {
            song_id: String::from("s2"),
            alias: String::from("痉挛"),
            removed: false,
            updated_at: 0,
        }]);
        assert!(merged.judge("痉挛", "s2"));
        assert!(merged.judge("蝙蝠", "s2"));
        assert!(!catalog.judge("痉挛", "s2"));
    }

    #[test]
    fn entities_belong_to_the_catalog_they_were_built_from() {
        let catalog = memory_catalog();
        let first = catalog.entities();
        assert!(Arc::ptr_eq(&first, &catalog.entities()));
        assert_eq!(first.stats().songs, 2);
        let merged = catalog.with_aliases(&[AliasEntry {
            song_id: String::from("s2"),
            alias: String::from("痉挛"),
            removed: false,
            updated_at: 0,
        }]);
        let second = merged.entities();
        assert!(!Arc::ptr_eq(&first, &second));
        assert_eq!(first.title("痉挛").total(), 1);
        assert_eq!(second.title("痉挛").total(), 2);
    }

    fn variant_catalog() -> Catalog {
        let connection = rusqlite::Connection::open_in_memory().expect("内存库");
        connection
            .execute_batch(
                "CREATE TABLE charts (song_id TEXT, difficulty TEXT, song_ord INTEGER, title TEXT, composer TEXT, illustrator TEXT, cover_luma INTEGER, cover_colors TEXT, bpm TEXT, bpm_min INTEGER, bpm_max INTEGER, length TEXT, chapter TEXT, version INTEGER, version_label TEXT, original INTEGER, sp TEXT, variant_of TEXT, constant REAL, charter TEXT, notes_tap INTEGER, notes_drag INTEGER, notes_hold INTEGER, notes_flick INTEGER, duration REAL, history TEXT, audio_url TEXT, illurl TEXT, wikiurl TEXT, charturl TEXT);
                 CREATE TABLE chapters (name TEXT, display TEXT, ord INTEGER);
                 CREATE TABLE aliases (alias TEXT, kind TEXT, target TEXT, ord INTEGER);
                 CREATE TABLE extra_charts (song_id TEXT, kind TEXT, label TEXT, charter TEXT, notes_tap INTEGER, notes_drag INTEGER, notes_hold INTEGER, notes_flick INTEGER);
                 CREATE TABLE meta (key TEXT, value TEXT);
                 INSERT INTO chapters VALUES ('c1', '第一章', 1);
                 INSERT INTO meta VALUES ('game_version', '1');
                 INSERT INTO charts VALUES ('base', 'IN', 1, 'Winter ↑cube↓', 'NceS', '画师', 0, '', '180', 180, 180, '2:00', 'c1', 1, 'v1', 0, '', '', 14.0, '谱师', 1, 1, 1, 1, 100.0, '[]', NULL, NULL, NULL, NULL);
                 INSERT INTO charts VALUES ('sp', '', 2, 'Winter♂cube', 'NceS', '画师', 0, '', '180', 180, 180, '2:00', 'c1', 1, 'v1', 0, '愚人节', '', 0.0, '谱师', 1, 1, 1, 1, 100.0, '[]', NULL, NULL, NULL, NULL);
                 INSERT INTO charts VALUES ('crisp', 'IN', 3, 'Crisp', 'A', '画师', 0, '', '180', 180, 180, '2:00', 'c1', 1, 'v1', 0, '', '', 12.0, '谱师', 1, 1, 1, 1, 100.0, '[]', NULL, NULL, NULL, NULL);
                 INSERT INTO charts VALUES ('am1', 'IN', 4, 'Another Me', 'KALPA', '画师', 0, '', '180', 180, 180, '2:00', 'c1', 1, 'v1', 0, '', '', 15.6, '谱师', 1, 1, 1, 1, 100.0, '[]', NULL, NULL, NULL, NULL);
                 INSERT INTO charts VALUES ('am2', 'IN', 5, 'Another Me', 'Rising', '画师', 0, '', '180', 180, 180, '2:00', 'c1', 1, 'v1', 0, '', '', 13.6, '谱师', 1, 1, 1, 1, 100.0, '[]', NULL, NULL, NULL, NULL);
                 INSERT INTO aliases VALUES ('冬天方块', 'song', 'base', 1);
                 INSERT INTO aliases VALUES ('世另我', 'song', 'am1', 2);
                 INSERT INTO aliases VALUES ('世另我', 'song', 'am2', 3);",
            )
            .expect("建库");
        Catalog::read(&connection).expect("读库")
    }

    #[test]
    fn sp_variants_and_shared_aliases_share_the_resolver() {
        let catalog = variant_catalog();
        assert_eq!(found_id(&catalog, "冬天方块"), Some("base"));
        assert_eq!(found_id(&catalog, "冬天方块sp"), Some("sp"));
        assert_eq!(found_id(&catalog, "冬天方块 sp"), Some("sp"));
        assert_eq!(found_id(&catalog, "Crisp"), Some("crisp"));
        assert_eq!(found_id(&catalog, "Crisp sp"), Some("crisp"));
        for text in ["another me", "世另我"] {
            let SongLookup::Candidates { songs, total, .. } = catalog.lookup(text) else {
                panic!("{text} 必须给出两首候选");
            };
            let mut ids: Vec<&str> = songs.iter().map(|song| song.id.as_str()).collect();
            ids.sort_unstable();
            assert_eq!((ids, total), (vec!["am1", "am2"], 2));
            assert!(catalog.judge(text, "am1"));
            assert!(catalog.judge(text, "am2"));
        }
        assert!(catalog.judge("冬天方块", "sp"));
        assert!(catalog.judge("冬天方块sp", "sp"));
        assert!(catalog.judge("冬天方块", "base"));
        assert!(!catalog.judge("冬天方块sp", "base"));
    }

    #[test]
    fn another_me_returns_only_the_two_exact_songs() {
        let Some(catalog) = real_catalog() else {
            return;
        };
        let SongLookup::Candidates { songs, total, .. } = catalog.lookup("another me") else {
            panic!("another me 必须给出两首同名候选");
        };
        let mut ids: Vec<String> = songs.iter().map(|song| song.id.clone()).collect();
        ids.sort();
        assert_eq!(total, 2);
        assert_eq!(ids, vec!["AnotherMe.DAAN.0", "AnotherMe.NeutralMoon.0"]);
        let resolved = catalog.resolve("another me IN");
        assert_eq!(resolved.difficulty, Some(Difficulty::In));
        assert_eq!(resolved.conditions(), " IN");
        match &resolved.lookup {
            SongLookup::Candidates { songs, .. } => assert_eq!(songs.len(), 2),
            _ => panic!("带难度的 another me 仍只能落在这两首"),
        }
        let refill = crate::domain::pick::fill_command("p chart ", " IN", songs[0]);
        assert_eq!(refill, format!("p chart {} IN", songs[0].id));
        let again = catalog.resolve(refill.trim_start_matches("p chart "));
        assert_eq!(again.difficulty, Some(Difficulty::In), "{refill}");
        assert_eq!(again.conditions(), " IN", "{refill}");
        match again.lookup {
            SongLookup::Found(song) => assert_eq!(song.id, songs[0].id, "{refill}"),
            _ => panic!("候选回填后应唯一命中: {refill}"),
        }
        assert!(catalog.judge("another me", "AnotherMe.DAAN.0"));
        assert!(catalog.judge("another me", "AnotherMe.NeutralMoon.0"));
    }

    #[test]
    fn song_id_refill_round_trips_and_keeps_user_conditions() {
        let Some(catalog) = real_catalog() else {
            return;
        };
        let cases = [
            ("chart", "another me in"),
            ("ill", "retribution ez"),
            ("song", "another me at"),
            ("score", "another me in"),
            ("alias", "another me sp"),
            ("play", "retribution ez"),
            ("his", "another me in #2"),
        ];
        for (command, input) in cases {
            let resolved = catalog.resolve(input);
            let SongLookup::Candidates { songs, total, .. } = &resolved.lookup else {
                panic!("{command} {input} 必须进入候选");
            };
            let prefix = format!("p {command} ");
            let suffix = resolved.conditions();
            let markdown = crate::domain::pick::pick_markdown_with(
                input, &prefix, &suffix, songs, *total,
            );
            assert!(markdown.contains(input.trim()), "{command} 提示丢空格: {markdown}");
            for song in songs {
                let fill = crate::domain::pick::fill_command(&prefix, &suffix, song);
                assert_eq!(fill, format!("{prefix}{}{suffix}", song.id));
                let again = catalog.resolve(fill.trim_start_matches(&prefix));
                assert_eq!(again.conditions(), suffix, "{command}: {fill}");
                match again.lookup {
                    SongLookup::Found(hit) => assert_eq!(hit.id, song.id, "{command}: {fill}"),
                    _ => panic!("{command} 回填后必须一步锁定: {fill}"),
                }
            }
        }
        let spaced = "Retribution(2024 April Fools' Day).0";
        let lower = format!("{} ez", spaced.to_lowercase());
        let resolved = catalog.resolve(&lower);
        assert_eq!(resolved.conditions(), " EZ");
        match resolved.lookup {
            SongLookup::Found(song) => assert_eq!(song.id, spaced),
            _ => panic!("大小写无关 song_id 必须直达唯一曲目: {lower}"),
        }
    }

    #[test]
    fn sp_and_legacy_forms_resolve_and_judge() {
        let Some(catalog) = real_catalog() else {
            return;
        };
        for text in ["报应SP", "报应 sp", "retributionsp", "retribution sp"] {
            assert_eq!(
                found_id(&catalog, text),
                Some("RetributionCycleofRedemption.ArdolfvsDaily天利.0"),
                "{text} 必须命中报应 SP"
            );
        }
        assert_eq!(found_id(&catalog, "报应"), Some("Retribution.nmyKryexe.0"));
        assert_eq!(
            found_id(&catalog, "冬天方块"),
            Some("Wintercube.CtymaxfeatNceS.0")
        );
        for text in ["冬天方块sp", "winter cube sp", "冬方块SP", "Winter♂cube"] {
            assert_eq!(found_id(&catalog, text), Some("Winter♂cube.0"), "{text} 必须命中愚人节 SP");
        }
        assert_eq!(found_id(&catalog, "痉挛 sp"), Some("Spasmodic(Haocore Mix).0"));
        assert_eq!(found_id(&catalog, "aleph-0 legacy"), Some("Aleph0.LeaF.0"));
        assert_eq!(
            catalog.resolve("aleph-0 legacy").difficulty,
            Some(Difficulty::Legacy)
        );
        assert!(catalog.judge("冬天方块", "Winter♂cube.0"));
        assert!(catalog.judge("冬天方块sp", "Winter♂cube.0"));
        assert!(catalog.judge("winter cube sp", "Winter♂cube.0"));
        assert!(catalog.judge("报应", "Retribution(2024 April Fools' Day).0"));
        assert!(catalog.judge("报应SP", "RetributionCycleofRedemption.ArdolfvsDaily天利.0"));
        assert!(catalog.judge("aleph-0 legacy", "Aleph0.LeaF.0"));
    }

    #[test]
    fn real_phi_db_aliases_allow_shared_and_are_clean() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let primary = root.join("assets/data/phi.db");
        let path = match primary.exists() {
            true => primary,
            false => root.join("assets/../data/phi.db"),
        };
        let Ok(connection) = rusqlite::Connection::open_with_flags(
            &path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        ) else {
            return;
        };
        let empty: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM aliases WHERE TRIM(alias) = ''",
                [],
                |row| row.get(0),
            )
            .expect("空别名计数");
        assert_eq!(empty, 0, "aliases 不得有空别名");
        let shared: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM (SELECT alias FROM aliases WHERE kind='song' GROUP BY alias HAVING COUNT(*) > 1)",
                [],
                |row| row.get(0),
            )
            .expect("共享别名计数");
        assert!(shared >= 20, "跨曲共享别名必须保留: {shared}");
        let total: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM aliases WHERE kind='song'",
                [],
                |row| row.get(0),
            )
            .expect("曲目别名计数");
        assert!(total >= 2328, "上游 nicklist 并集后曲目别名不得少于 2328: {total}");
        let catalog = Catalog::open(&path).expect("真实曲库");
        assert_eq!(
            catalog.sp_variants_of("Wintercube.CtymaxfeatNceS.0"),
            [String::from("Winter♂cube.0")]
        );
        assert_eq!(catalog.sp_variants_of("Retribution.nmyKryexe.0").len(), 2);
        assert_eq!(catalog.sp_bases_of("Winter♂cube.0"), [String::from("Wintercube.CtymaxfeatNceS.0")]);
        assert!(catalog.judge("领土战争", "テリトリーバトル.0"));
        assert!(catalog.judge("牢领", "テリトリーバトル.0"));
    }

    fn hit_ids(catalog: &Catalog, text: &str) -> Vec<String> {
        let mut ids: Vec<String> = match catalog.resolve(text).lookup {
            SongLookup::Found(song) => vec![song.id.clone()],
            SongLookup::Candidates { songs, .. } => {
                songs.iter().map(|song| song.id.clone()).collect()
            }
            SongLookup::Missing => Vec::new(),
        };
        ids.sort();
        ids
    }

    #[test]
    fn fuzzy_title_keeps_standard_difficulty_suffix() {
        assert_eq!(
            standard_split("distor in"),
            Some((String::from("distor"), Difficulty::In))
        );
        assert_eq!(
            standard_split("at distor"),
            Some((String::from("distor"), Difficulty::At))
        );
        assert_eq!(
            standard_split("chronoslegacy"),
            Some((String::from("chronos"), Difficulty::Legacy))
        );
        assert_eq!(
            standard_split("aleph ly"),
            Some((String::from("aleph"), Difficulty::Legacy))
        );
        assert_eq!(standard_split("only"), None, "only 不是 LEGACY 后缀");
        assert_eq!(standard_split("lovely"), None, "lovely 不是 LEGACY 后缀");
        assert_eq!(standard_split("another me"), None, "another 不是标准难度后缀");
        assert_eq!(standard_split("another distor"), None, "another 绝不能被剥成 AT");
        assert_eq!(standard_split("Message sp"), None, "sp 走变体分支, 不走标准难度后缀");
        let Some(catalog) = real_catalog() else {
            return;
        };
        for (text, difficulty, id) in [
            ("distor in", Difficulty::In, "DistortedFate.Sakuzyo.0"),
            ("distor at", Difficulty::At, "DistortedFate.Sakuzyo.0"),
            ("chronos hd", Difficulty::Hd, "ChronosCollapseLaCampanella.SunsetRay.0"),
            ("rrhar at", Difficulty::At, "Rrharil.TeamGrimoire.0"),
            ("aleph legacy", Difficulty::Legacy, "Aleph0.LeaF.0"),
            ("aleph ly", Difficulty::Legacy, "Aleph0.LeaF.0"),
        ] {
            let resolved = catalog.resolve(text);
            assert_eq!(resolved.difficulty, Some(difficulty), "{text} 丢失显式难度");
            let ids = hit_ids(&catalog, text);
            assert!(ids.iter().any(|hit| hit == id), "{text} 必须命中 {id}, 实际 {ids:?}");
        }
        for text in ["only", "lovely"] {
            assert_ne!(
                catalog.resolve(text).difficulty,
                Some(Difficulty::Legacy),
                "{text} 不得被剥成 LEGACY"
            );
        }
        let mixed = hit_ids(&catalog, "distor in");
        assert!(
            mixed.iter().all(|id| !id.to_lowercase().contains("in.")),
            "难度词不得混进曲名检索: {mixed:?}"
        );
    }

    #[test]
    fn real_phi_db_sp_links_only_bind_true_variants() {
        let Some(catalog) = real_catalog() else {
            return;
        };
        let mut pairs: std::collections::BTreeSet<(String, String)> =
            std::collections::BTreeSet::new();
        println!("sp_links 全量映射:");
        for song in catalog.songs() {
            for variant in catalog.sp_variants_of(&song.id) {
                let title = catalog
                    .song(variant)
                    .map(|item| item.title.clone())
                    .unwrap_or_default();
                println!("  {} -> {}", song.title, title);
                pairs.insert((song.title.clone(), title));
            }
        }
        assert_eq!(pairs.len(), 14);
        let expected: std::collections::BTreeSet<(String, String)> = [
            ("Burn", "Burn(Haocore Mix)"),
            ("Crave Wave", "Crave Wave(2024 April Fools' Day)"),
            ("DESTRUCTION 3,2,1", "DESTRUCTION 3,2,1(2024 April Fools' Day)"),
            ("Distorted Fate", "Distorted Fate(2024 April Fools' Day)"),
            ("Dlyrotz", "Dlyrotz -SUPER ULTIMATE AMAZING AWESOME PRO MAX EXTRA REMIX-"),
            ("Luminescence", "Luminescence(2024 April Fools' Day)"),
            ("Retribution", "Retribution(2024 April Fools' Day)"),
            ("Retribution", "Revisit(2024 April Fools' Day)"),
            ("SIGMA", "Sigma (Haocore Mix) ~ 105秒の伝説 ~"),
            ("SIGMA", "Sigma (Haocore Mix) ~ Regrets of The Yellow Tulip ~"),
            ("Spasmodic", "Spasmodic(Haocore Mix)"),
            ("The Chariot ~REVIIVAL~", "The Chariot ~REVIIVAL~(2024 April Fools' Day)"),
            ("Winter ↑cube↓", "Winter♂cube"),
            ("雪降り、メリクリ", "今年も「雪降り、メリクリ」目指して頑張ります！！"),
        ]
        .into_iter()
        .map(|(base, variant)| (String::from(base), String::from(variant)))
        .collect();
        assert_eq!(pairs, expected, "sp_links 映射清单发生变化, 需确认不是短名子串误绑");
        for song in catalog.songs() {
            let base = plain_key(&song.title);
            assert!(
                catalog.sp_variants_of(&song.id).is_empty()
                    || base.chars().count() >= SP_BASE_MIN_RUNES,
                "过短的基名会误绑变体: {} ({base})",
                song.title
            );
        }
    }

    #[test]
    fn pure_symbol_aliases_resolve_exact_and_fullwidth() {
        let Some(catalog) = real_catalog() else {
            return;
        };
        let target = "ERABYECONNEC10N.かめりあ.0";
        for query in ["+++", "＋＋＋"] {
            match catalog.resolve(query).lookup {
                SongLookup::Found(song) => assert_eq!(song.id, target, "{query}"),
                _ => panic!("{query} 必须命中 {target}"),
            }
            assert_eq!(found_id(&catalog, query), Some(target));
            assert!(catalog.judge(query, target));
        }
        let resolved = catalog.resolve("+++ at");
        assert_eq!(resolved.difficulty, Some(Difficulty::At));
        match resolved.lookup {
            SongLookup::Found(song) => assert_eq!(song.id, target),
            _ => panic!("带难度后缀的 +++ 必须命中"),
        }
        let song = catalog.song(target).expect("目标曲目");
        assert!(song.aliases.iter().any(|alias| alias == "+++"));
        assert!(song.aliases.iter().any(|alias| alias == "＋＋＋"));
    }

    #[test]
    fn pure_symbol_alias_index_handles_generic_symbols_and_empty_input() {
        let catalog = memory_catalog().with_aliases(&[
            AliasEntry {
                song_id: String::from("s2"),
                alias: String::from("???"),
                removed: false,
                updated_at: 0,
            },
            AliasEntry {
                song_id: String::from("s2"),
                alias: String::from("..."),
                removed: false,
                updated_at: 0,
            },
            AliasEntry {
                song_id: String::from("s2"),
                alias: String::from("∞"),
                removed: false,
                updated_at: 0,
            },
        ]);
        assert_eq!(found_id(&catalog, "???"), Some("s2"));
        assert_eq!(found_id(&catalog, "..."), Some("s2"));
        assert_eq!(found_id(&catalog, "∞"), Some("s2"));
        assert_eq!(found_id(&catalog, "??"), Some("s2"));
        assert_eq!(found_id(&catalog, ""), None);
        assert_eq!(found_id(&catalog, "   "), None);
    }

    #[test]
    fn symbol_queries_keep_existing_fuzzy_matches() {
        let Some(catalog) = real_catalog() else {
            return;
        };
        let target = "ERABYECONNEC10N.かめりあ.0";
        for query in ["terabyte", "字节"] {
            match catalog.resolve(query).lookup {
                SongLookup::Found(song) => assert_eq!(song.id, target, "{query}"),
                _ => panic!("{query} 必须命中 {target}"),
            }
            let hits = catalog.search(query, 8);
            assert_eq!(
                hits.first().map(|(song, _)| song.id.as_str()),
                Some(target),
                "{query}"
            );
        }
    }

    #[test]
    fn alias_overlay_sanitizes_control_newlines() {
        let catalog = memory_catalog().with_aliases(&[AliasEntry {
            song_id: String::from("s1"),
            alias: String::from("我文档不见了\r\n我电脑蓝屏了"),
            removed: false,
            updated_at: 0,
        }]);
        let song = catalog.song("s1").expect("曲目");
        assert!(song
            .aliases
            .iter()
            .any(|alias| alias == "我文档不见了 我电脑蓝屏了"));
        assert!(!song
            .aliases
            .iter()
            .any(|alias| alias.contains(['\r', '\n'])));
        assert_eq!(found_id(&catalog, "我文档不见了 我电脑蓝屏了"), Some("s1"));
    }
}
