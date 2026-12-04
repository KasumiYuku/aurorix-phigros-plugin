use std::collections::HashMap;
use std::path::Path;
use std::sync::RwLock;

use aurorix_plugin::aurorix_matcher::{
    DifficultySpec, JudgeOptions, LevelSpec, QuerySpec, SongCard, SongIndex,
};

use crate::model::{Chapter, Chart, ConstChange, ExtraChart, Notes, Song};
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

pub struct Catalog {
    songs: Vec<Song>,
    by_id: HashMap<String, usize>,
    chapters: Vec<Chapter>,
    aliases: RwLock<HashMap<String, Vec<String>>>,
    index: SongIndex,
    game_version: i32,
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
        let mut statement = connection
            .prepare(
                "SELECT song_id, difficulty, song_ord, title, composer, illustrator, cover_luma, cover_colors, bpm, bpm_min, bpm_max, length, chapter, version, version_label, original, sp, variant_of, constant, charter, notes_tap, notes_drag, notes_hold, notes_flick, duration, history, audio_url, illurl, wikiurl FROM charts",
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
                ))
            })
            .map_err(|error| CatalogError::Sql(error.to_string()))?;
        for row in rows {
            let row = row.map_err(|error| CatalogError::Sql(error.to_string()))?;
            let (song_id, difficulty, song_ord, title, composer, illustrator, cover_luma, cover_colors, bpm, bpm_min, bpm_max, length, chapter, version, version_label, original, sp, variant_of, constant, charter, tap, drag, hold, flick, duration, history, audio, ill, wiki) = row;
            let difficulty = parse_difficulty(&difficulty);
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
                        bpm: bpm_max as i32,
                        bpm_text: if bpm.is_empty() {
                            if bpm_min == bpm_max {
                                bpm_max.to_string()
                            } else {
                                format!("{bpm_min}~{bpm_max}")
                            }
                        } else {
                            bpm
                        },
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
                        audio_url: audio.unwrap_or_default(),
                        ill_url: ill.unwrap_or_default(),
                        wiki_url: wiki.unwrap_or_default(),
                    });
                    index
                }
            };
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
        let mut statement = connection
            .prepare("SELECT name, display FROM chapters ORDER BY ord")
            .map_err(|error| CatalogError::Sql(error.to_string()))?;
        let chapter_rows = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|error| CatalogError::Sql(error.to_string()))?;
        for row in chapter_rows {
            let (name, display) =
                row.map_err(|error| CatalogError::Sql(error.to_string()))?;
            chapters.push(Chapter {
                name,
                display,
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
            if kind == "chapter" {
                if let Some(chapter) = chapters.iter_mut().find(|item| item.name == target) {
                    chapter.aliases.push(alias);
                }
            } else if let Some(index) = by_id.get(&target) {
                songs[*index].aliases.push(alias);
            }
        }

        songs.sort_by_key(|song| orders.get(&song.id).copied().unwrap_or(0));
        by_id.clear();
        for (position, song) in songs.iter().enumerate() {
            by_id.insert(song.id.clone(), position);
        }
        let index = SongIndex::new(cards_of(&songs, &HashMap::new()));
        let game_version = connection
            .query_row(
                "SELECT value FROM meta WHERE key = 'game_version'",
                [],
                |row| row.get::<_, String>(0),
            )
            .ok()
            .and_then(|value| value.trim().parse::<i32>().ok())
            .unwrap_or(0);
        Ok(Self {
            songs,
            by_id,
            chapters,
            index,
            game_version,
            aliases: RwLock::new(HashMap::new()),
        })
    }

    pub fn songs(&self) -> &[Song] {
        &self.songs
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
        let found = self.index.search(text, &spec(), SEARCH_LIMIT);
        if let Some(hit) = found.outcome.hit() {
            return self
                .song(&hit.id)
                .map_or(SongLookup::Missing, SongLookup::Found);
        }
        let songs: Vec<&Song> = found
            .hits
            .iter()
            .filter_map(|hit| self.song(&hit.id))
            .collect();
        match songs.len() {
            0 => SongLookup::Missing,
            1 => SongLookup::Found(songs[0]),
            total => SongLookup::Candidates {
                query: text.trim().to_string(),
                songs,
                total,
            },
        }
    }

    pub fn judge(&self, guess: &str, target: &str) -> bool {
        self.index
            .judge(guess, target, &spec(), &JudgeOptions::default())
            .is_correct()
    }

    pub fn set_aliases(&self, entries: &[AliasEntry]) {
        let mut overrides: HashMap<String, Vec<String>> = HashMap::new();
        for song in &self.songs {
            let mut names: Vec<String> = song.aliases.clone();
            let mut touched = false;
            for entry in entries.iter().filter(|entry| entry.song_id == song.id) {
                let alias = entry.alias.trim().to_string();
                if alias.is_empty() {
                    continue;
                }
                if entry.removed {
                    let before = names.len();
                    names.retain(|name| name != &alias);
                    touched |= names.len() != before;
                } else if !names.contains(&alias) {
                    names.push(alias);
                    touched = true;
                }
            }
            if touched {
                overrides.insert(song.id.clone(), names);
            }
        }
        let cards = {
            let mut guard = self
                .aliases
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *guard = overrides;
            cards_of(&self.songs, &guard)
        };
        self.index.replace(cards);
    }
}

fn spec() -> QuerySpec {
    QuerySpec::new(DifficultySpec::default(), LevelSpec::new(1, 17))
}

fn cards_of(songs: &[Song], overrides: &HashMap<String, Vec<String>>) -> Vec<SongCard> {
    songs
        .iter()
        .map(|song| {
            let names = overrides.get(&song.id).unwrap_or(&song.aliases);
            SongCard::new(song.id.clone(), song.title.clone()).with_aliases(names.clone())
        })
        .collect()
}

fn parse_difficulty(text: &str) -> Option<crate::model::Difficulty> {
    if text.is_empty() {
        return None;
    }
    crate::model::Difficulty::parse(text)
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
        assert_eq!(catalog.chapter_display("Chapter 5 霓虹灯牌"), "霓虹灯牌");
        let hits = catalog.search("Spasmodic", 8);
        assert!(hits.iter().any(|(hit, score)| hit.id == id && *score >= 0.8));
        match catalog.lookup("痉挛") {
            SongLookup::Found(resolved) => assert_eq!(resolved.id, id),
            _ => panic!("痉挛 应解析到 Spasmodic"),
        }
        assert!(started.elapsed() < std::time::Duration::from_millis(500));
    }

    fn memory_catalog() -> Catalog {
        let connection = rusqlite::Connection::open_in_memory().expect("内存库");
        connection
            .execute_batch(
                "CREATE TABLE charts (song_id TEXT, difficulty TEXT, song_ord INTEGER, title TEXT, composer TEXT, illustrator TEXT, cover_luma INTEGER, cover_colors TEXT, bpm TEXT, bpm_min INTEGER, bpm_max INTEGER, length TEXT, chapter TEXT, version INTEGER, version_label TEXT, original INTEGER, sp INTEGER, variant_of TEXT, constant REAL, charter TEXT, notes_tap INTEGER, notes_drag INTEGER, notes_hold INTEGER, notes_flick INTEGER, duration REAL, history TEXT, audio_url TEXT, illurl TEXT, wikiurl TEXT);
                 CREATE TABLE chapters (name TEXT, display TEXT, ord INTEGER);
                 CREATE TABLE aliases (alias TEXT, kind TEXT, target TEXT, ord INTEGER);
                 CREATE TABLE extra_charts (song_id TEXT, kind TEXT, label TEXT, charter TEXT, notes_tap INTEGER, notes_drag INTEGER, notes_hold INTEGER, notes_flick INTEGER);
                 CREATE TABLE meta (key TEXT, value TEXT);
                 INSERT INTO chapters VALUES ('c1', '第一章', 1);
                 INSERT INTO meta VALUES ('game_version', '1');
                 INSERT INTO charts VALUES ('s1', 'IN', 1, 'Spasmodic', '姜米條', '画师', 0, '', '200', 200, 200, '2:30', 'c1', 1, 'v1', 0, '', '', 15.5, '谱师', 1, 1, 1, 1, 150.0, '[]', NULL, NULL, NULL);
                 INSERT INTO charts VALUES ('s2', 'IN', 2, 'Cthugha', 'BEMANI', '画师', 0, '', '200', 200, 200, '2:00', 'c1', 1, 'v1', 0, '', '', 15.0, '谱师', 1, 1, 1, 1, 120.0, '[]', NULL, NULL, NULL);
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
    fn alias_override_rebuilds_the_index() {
        let catalog = memory_catalog();
        assert!(!catalog.judge("痉挛", "s2"));
        catalog.set_aliases(&[AliasEntry {
            song_id: String::from("s2"),
            alias: String::from("痉挛"),
            removed: false,
            updated_at: 0,
        }]);
        assert!(catalog.judge("痉挛", "s2"));
        assert!(catalog.judge("蝙蝠", "s2"));
    }
}
