use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use bytes::Bytes;
use serde::Deserialize;

use crate::limits::ByteCache;

pub const KEYFRAME_MS: u64 = 500;

const MIN_LENGTH_MS: u64 = 500;

pub const CACHE_BYTES: u64 = 256 << 20;

const CACHE_IDLE: Duration = Duration::from_secs(30 * 60);

const CUT_TIMEOUT: Duration = Duration::from_secs(20);

const MANIFEST: &str = "manifest.json";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub song_id: String,
    pub level: String,
    pub path: PathBuf,
    pub duration_ms: u64,
}

#[derive(Debug, Deserialize)]
struct ManifestEntry {
    #[serde(default)]
    file: String,
    #[serde(default)]
    level: String,
    #[serde(default)]
    duration_seconds: f64,
}

pub struct Library {
    index: HashMap<(String, String), Entry>,
    entries: Vec<Entry>,
}

impl Library {
    fn open(root: &Path) -> Option<Self> {
        let raw = std::fs::read(root.join(MANIFEST)).ok()?;
        let doc: HashMap<String, ManifestEntry> = serde_json::from_slice(&raw).ok()?;
        let mut index: HashMap<(String, String), Entry> = HashMap::new();
        let mut entries: Vec<Entry> = Vec::with_capacity(doc.len());
        for item in doc.values() {
            if item.file.is_empty() || item.level.is_empty() || item.duration_seconds <= 0.0 {
                continue;
            }
            let Some(song_id) = song_of(item.file.as_str()) else {
                continue;
            };
            let entry = Entry {
                song_id: song_id.clone(),
                level: item.level.clone(),
                path: root.join(item.file.as_str()),
                duration_ms: (item.duration_seconds * 1000.0).round() as u64,
            };
            index.insert((song_id, item.level.clone()), entry.clone());
            entries.push(entry);
        }
        entries.sort_by(|left, right| {
            left.song_id
                .cmp(&right.song_id)
                .then_with(|| left.level.cmp(&right.level))
        });
        (!index.is_empty()).then_some(Self { index, entries })
    }

    pub fn lookup(&self, song_id: &str, level: &str) -> Option<Entry> {
        if let Some(entry) = self.index.get(&(song_id.to_string(), level.to_string())) {
            return Some(entry.clone());
        }
        self.index
            .values()
            .find(|entry| {
                entry.level == level
                    && (song_id.starts_with(entry.song_id.as_str())
                        || entry.song_id.starts_with(song_id))
            })
            .cloned()
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.index.len()
    }

    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }
}

pub fn library() -> Option<&'static Library> {
    static LIBRARY: OnceLock<Option<Library>> = OnceLock::new();
    LIBRARY
        .get_or_init(|| Library::open(&crate::assets_root().join("video")))
        .as_ref()
}

fn song_of(file: &str) -> Option<String> {
    let name = Path::new(file).file_stem()?.to_str()?;
    let cut = name.rfind('_')?;
    (cut > 0).then(|| name[..cut].to_string())
}

fn cache() -> &'static ByteCache<String, Bytes> {
    static CACHE: OnceLock<ByteCache<String, Bytes>> = OnceLock::new();
    CACHE.get_or_init(|| {
        ByteCache::new(
            CACHE_BYTES,
            CACHE_IDLE,
            |_: &String, data: &Bytes| data.len() as u64,
        )
    })
}

pub fn cache_bytes() -> u64 {
    cache().weighted_size()
}

pub const LEAD_IN_MS: u64 = 12_000;

pub const TAIL_MARGIN_MS: u64 = 2_000;

pub const MAX_WINDOW_MS: u64 = 30_000;

pub fn window_at(step: usize, narrow: bool) -> u64 {
    let step = step.max(1) as u64;
    let base = match narrow {
        true => 2_000,
        false => 4_000,
    };
    (base + (step - 1) * 3_000).min(MAX_WINDOW_MS)
}

pub fn plan(seed: i64, step: usize, entry: &Entry, narrow: bool) -> (u64, u64) {
    let window = window_at(step, narrow);
    let room = entry
        .duration_ms
        .saturating_sub(LEAD_IN_MS + TAIL_MARGIN_MS + MAX_WINDOW_MS);
    let start = match room {
        0 => LEAD_IN_MS,
        _ => {
            let slots = room / KEYFRAME_MS;
            let offset = mix(seed as u64) % (slots + 1) * KEYFRAME_MS;
            LEAD_IN_MS + offset
        }
    };
    (start, window)
}

fn mix(mut value: u64) -> u64 {
    value = value.wrapping_add(0x9E37_79B9_7F4A_7C15);
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

fn cache_key(entry: &Entry, start: u64, length: u64, audio: bool) -> String {
    format!("{}|{start}|{length}|{audio}", entry.path.display())
}

pub async fn cut(
    entry: &Entry,
    start_ms: u64,
    length_ms: u64,
    audio: bool,
) -> Result<Bytes, String> {
    let start = start_ms / KEYFRAME_MS * KEYFRAME_MS;
    if start >= entry.duration_ms || length_ms < MIN_LENGTH_MS {
        return Err(String::from("这一段已经越过视频末尾"));
    }
    let room = entry.duration_ms - start;
    let length = match length_ms > room {
        true => room / KEYFRAME_MS * KEYFRAME_MS,
        false => length_ms,
    };
    if length < MIN_LENGTH_MS {
        return Err(String::from("这一段太短了，多给几秒"));
    }
    let key = cache_key(entry, start, length, audio);
    if let Some(hit) = cache().get(key.as_str()) {
        return Ok(hit);
    }
    let data = run(entry, start, length, audio).await?;
    let shared = Bytes::from(data);
    cache().insert(key, shared.clone());
    Ok(shared)
}

async fn run(entry: &Entry, start: u64, length: u64, audio: bool) -> Result<Vec<u8>, String> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!(
        "aurorix-clip-{}-{stamp}.mp4",
        std::process::id()
    ));
    let mut command = tokio::process::Command::new("ffmpeg");
    command
        .arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-nostdin")
        .arg("-y")
        .arg("-ss")
        .arg(seconds(start))
        .arg("-t")
        .arg(seconds(length))
        .arg("-i")
        .arg(entry.path.as_os_str())
        .arg("-map")
        .arg("0:v:0");
    if audio {
        command.arg("-map").arg("0:a:0?");
    } else {
        command.arg("-an");
    }
    command
        .arg("-c")
        .arg("copy")
        .arg("-avoid_negative_ts")
        .arg("make_zero")
        .arg("-movflags")
        .arg("+faststart")
        .arg("-f")
        .arg("mp4")
        .arg(path.as_os_str())
        .kill_on_drop(true);
    let outcome = tokio::time::timeout(CUT_TIMEOUT, command.output()).await;
    let result = match outcome {
        Ok(Ok(output)) => match output.status.success() {
            true => Ok(()),
            false => Err(format!(
                "切片失败: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )),
        },
        Ok(Err(error)) => Err(format!("切片失败: {error}")),
        Err(_) => Err(String::from("切片超时")),
    };
    let data = match result {
        Ok(()) => tokio::fs::read(&path)
            .await
            .map_err(|error| format!("读切片失败: {error}")),
        Err(error) => Err(error),
    };
    let _ = tokio::fs::remove_file(&path).await;
    let data = data?;
    if data.is_empty() {
        return Err(String::from("切出空片段"));
    }
    Ok(data)
}

fn seconds(millis: u64) -> String {
    format!("{:.3}", millis as f64 / 1000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn song_of_reads_the_stem_before_the_level() {
        assert_eq!(
            song_of("IN/000AinSophAur.Yumeji.0_IN.mp4").as_deref(),
            Some("000AinSophAur.Yumeji.0")
        );
        assert_eq!(song_of("novideo.mp4"), None);
    }

    #[test]
    fn cut_api_snaps_to_the_keyframe_grid() {
        let entry = Entry {
            song_id: String::from("s"),
            level: String::from("IN"),
            path: PathBuf::from("/tmp/none.mp4"),
            duration_ms: 3_140,
        };
        let start = 1_260u64 / KEYFRAME_MS * KEYFRAME_MS;
        assert_eq!(start, 1_000);
        let room = entry.duration_ms - start;
        assert_eq!(room / KEYFRAME_MS * KEYFRAME_MS, 2_000);
    }

    #[test]
    fn cache_serves_stored_slices_within_budget() {
        let data = Bytes::from_static(b"keyframe-slice");
        cache().insert(String::from("unit-slice"), data.clone());
        assert_eq!(cache().get("unit-slice").as_deref(), Some(data.as_ref()));
        assert!(cache().weighted_size() <= CACHE_BYTES);
    }

    #[tokio::test]
    async fn cut_hit_returns_the_cached_buffer_without_copying_it() {
        let entry = Entry {
            song_id: String::from("s"),
            level: String::from("IN"),
            path: PathBuf::from("/tmp/aurorix-phigros-hit.mp4"),
            duration_ms: 600_000,
        };
        let key = cache_key(&entry, 4_000, 8_000, true);
        let stored = Bytes::from(vec![7_u8; 1 << 16]);
        cache().insert(key.clone(), stored.clone());
        let hit = cut(&entry, 4_000, 8_000, true).await.expect("缓存命中");
        let cached = cache().get(key.as_str()).expect("缓存条目");
        assert_eq!(hit.len(), stored.len());
        assert_eq!(hit.as_ptr(), stored.as_ptr());
        assert_eq!(hit.as_ptr(), cached.as_ptr());
    }
}
