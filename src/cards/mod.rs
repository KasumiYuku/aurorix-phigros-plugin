use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use aurorix_plugin::RenderCard;
use aurorix_render::{CanvasKit, RenderContext, RenderRequest, Texture};
use bytes::Bytes;
use futures_util::StreamExt;

pub mod ahv;
pub mod b30;
pub mod backdrop;
pub mod baked;
pub mod chapter;
pub mod chapterdetail;
pub mod grade_bar;
pub mod guess;
pub mod list;
pub mod memo;
pub mod overview;
pub mod panel;
pub mod player;
pub mod player_hud;
pub mod score;
pub mod search;
mod search_table;
pub mod settlement;
pub mod sketch;
pub mod song;
pub mod songinfo;
pub mod songselect;
pub mod stats;
pub mod suggest;
pub mod sync;
pub mod table;
pub mod trend;

pub const CARD_WIDTH: i32 = 1046;

pub const ILLUST_DIR: &str = "illust";

pub const BLUR_DIR: &str = "blur";

pub const THUMB_DIR: &str = "thumb";

pub const THUMB_SMALL_DIR: &str = "thumb_s";

pub const AVATAR_DIR: &str = "avatar";

pub const UI_DIR: &str = "ui";

pub const FONT_DIR: &str = "font";

pub const CHAPTER_DIR: &str = "chapter";

pub const SONG_DETAIL_LABEL: &str = "曲目详情";

#[derive(Debug, Default, serde::Deserialize)]
struct UiEntry {
    #[serde(default)]
    file: String,
}

#[derive(Debug, Default, serde::Deserialize)]
struct FontEntry {
    #[serde(default)]
    file: String,
}

#[derive(Debug, Default, serde::Deserialize)]
pub struct Manifest {
    #[serde(default)]
    illust: HashMap<String, String>,
    #[serde(default)]
    blur: HashMap<String, String>,
    #[serde(default)]
    avatar: HashMap<String, String>,
    #[serde(default)]
    chapter: HashMap<String, String>,
    #[serde(default)]
    ui: HashMap<String, UiEntry>,
    #[serde(default)]
    font: HashMap<String, FontEntry>,
}

static MANIFEST_TABLE: OnceLock<Mutex<HashMap<String, Arc<Manifest>>>> = OnceLock::new();

fn manifest_table_lock() -> MutexGuard<'static, HashMap<String, Arc<Manifest>>> {
    MANIFEST_TABLE
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn load_manifest(root: &Path) -> Arc<Manifest> {
    let key = root.to_string_lossy().to_string();
    if let Some(hit) = manifest_table_lock().get(&key).cloned() {
        return hit;
    }
    let loaded = std::fs::read_to_string(root.join("manifest.json"))
        .ok()
        .and_then(|raw| serde_json::from_str::<Manifest>(&raw).ok())
        .unwrap_or_default();
    let fresh = Arc::new(loaded);
    let mut table = manifest_table_lock();
    table
        .entry(key)
        .or_insert_with(|| Arc::clone(&fresh))
        .clone()
}

pub fn convention_key(dir: &str, name: &str, ext: &str) -> String {
    format!("{dir}/{name}.{ext}")
}

pub fn swap_extension(key: &str) -> Option<String> {
    if let Some(stem) = key.strip_suffix(".jpg") {
        return Some(format!("{stem}.png"));
    }
    if let Some(stem) = key.strip_suffix(".png") {
        return Some(format!("{stem}.jpg"));
    }
    None
}

pub fn locate(root: &Path, key: &str) -> String {
    let (dir, name) = match key.split_once('/') {
        Some((kind, name)) => (kind, name),
        None => (key, ""),
    };
    let manifest = load_manifest(root);
    let mut relative = match dir {
        ILLUST_DIR => manifest.illust.get(name).cloned().unwrap_or_default(),
        BLUR_DIR => manifest.blur.get(name).cloned().unwrap_or_default(),
        AVATAR_DIR => manifest.avatar.get(name).cloned().unwrap_or_default(),
        CHAPTER_DIR => manifest.chapter.get(name).cloned().unwrap_or_default(),
        UI_DIR => manifest
            .ui
            .get(name)
            .map(|item| item.file.clone())
            .unwrap_or_default(),
        _ => String::new(),
    };
    if relative.is_empty() {
        relative = convention_key(dir, name, "jpg");
    }
    if root.join(&relative).is_file() {
        return relative;
    }
    if let Some(alt) = swap_extension(&relative) {
        if root.join(&alt).is_file() {
            return alt;
        }
    }
    relative
}

pub fn chapter_key(root: &Path, name: &str) -> Option<String> {
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    let manifest = load_manifest(root);
    if let Some(relative) = manifest.chapter.get(name) {
        if !relative.is_empty() && root.join(relative).is_file() {
            return Some(relative.clone());
        }
    }
    let sanitized = name.replace(['/', '\\'], "");
    for candidate in [name, sanitized.as_str()] {
        for ext in ["jpg", "png", "jpeg", "webp"] {
            let relative = format!("{CHAPTER_DIR}/{candidate}.{ext}");
            if root.join(&relative).is_file() {
                return Some(relative);
            }
        }
    }
    None
}

pub fn illust_key(root: &Path, id: &str) -> String {
    locate(root, &format!("{ILLUST_DIR}/{id}"))
}

pub fn blur_key(root: &Path, id: &str) -> String {
    locate(root, &format!("{BLUR_DIR}/{id}"))
}

pub fn thumb_key(root: &Path, id: &str) -> String {
    locate(root, &format!("{THUMB_DIR}/{id}"))
}

pub fn thumb_small_key(root: &Path, id: &str) -> String {
    locate(root, &format!("{THUMB_SMALL_DIR}/{id}"))
}

pub fn avatar_asset(root: &Path, name: &str) -> String {
    locate(root, &format!("{AVATAR_DIR}/{name}"))
}

pub fn avatar_keys(root: &Path, chosen: &str) -> Vec<String> {
    let mut keys = Vec::with_capacity(2);
    let name = chosen.trim();
    if !name.is_empty() {
        let key = avatar_asset(root, name);
        if root.join(&key).is_file() {
            keys.push(key);
        }
    }
    keys.push(ui_asset(root, memo::DEFAULT_AVATAR));
    keys
}

pub fn avatar_texture(kit: &CanvasKit<'_>, root: &Path, chosen: &str) -> Option<Arc<Texture>> {
    avatar_keys(root, chosen).into_iter().find_map(|key| {
        let texture = memo::texture(kit, &key)?;
        texture.image()?;
        Some(texture)
    })
}

pub async fn warm_avatars(context: Arc<RenderContext>, root: PathBuf, avatars: Vec<String>) {
    let mut keys: Vec<String> = Vec::with_capacity(avatars.len() + 1);
    for name in &avatars {
        for key in avatar_keys(&root, name) {
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
    }
    keys.retain(|key| !context.textures().contains(key));
    if keys.is_empty() {
        return;
    }
    let tasks = futures_util::stream::iter(keys.into_iter().map(move |key| {
        let context = Arc::clone(&context);
        async move {
            const AVATAR_ESTIMATED_BYTES: u64 = 256 << 10;
            let job: aurorix_render::RenderJob = Box::new(move |_| {
                let _ = context.asset(&key);
                Ok(Bytes::new())
            });
            let _ = crate::render::dispatch("phigros-avatar", AVATAR_ESTIMATED_BYTES, job).await;
        }
    }))
    .buffer_unordered(4);
    tasks.collect::<Vec<()>>().await;
}

pub fn ui_asset(root: &Path, name: &str) -> String {
    locate(root, &format!("{UI_DIR}/{name}"))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontItem {
    pub name: String,
    pub path: PathBuf,
}

pub fn font_list(root: &Path) -> Vec<FontItem> {
    let manifest = load_manifest(root);
    let mut out: Vec<FontItem> = Vec::new();
    if !manifest.font.is_empty() {
        for (name, item) in manifest.font.iter() {
            let path = root.join(&item.file);
            if item.file.is_empty() || !path.is_file() {
                continue;
            }
            out.push(FontItem {
                name: name.clone(),
                path,
            });
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        return out;
    }
    let Ok(entries) = std::fs::read_dir(root.join(FONT_DIR)) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let extension = path
            .extension()
            .map(|value| value.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        if !matches!(extension.as_str(), "ttf" | "otf" | "ttc") {
            continue;
        }
        let Some(stem) = path.file_stem() else {
            continue;
        };
        out.push(FontItem {
            name: stem.to_string_lossy().to_string(),
            path,
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

pub fn register_fonts(root: &Path) -> usize {
    let mut registered = 0;
    for item in font_list(root) {
        if aurorix_render::has_font_family(&item.name) {
            continue;
        }
        let Ok(bytes) = std::fs::read(&item.path) else {
            continue;
        };
        if aurorix_render::register_font_family(&item.name, bytes, None).is_ok() {
            registered += 1;
        }
    }
    registered
}

pub const MAX_OUTPUT_WIDTH: i32 = 2160;

pub const MAX_OUTPUT_PIXELS: f64 = 34_000_000.0;

pub const QUALITY_CARD: u8 = 92;

pub const QUALITY_MID: u8 = 90;

pub const QUALITY_LONG: u8 = 88;

pub fn device_scale(width: i32, height: i32) -> f32 {
    let width = width.max(1);
    let height = height.max(1);
    let base = device_scale_base(width, height);
    aurorix_render::safe_render_scale(width as f32, height as f32, base)
}

fn device_scale_base(width: i32, height: i32) -> f32 {
    let by_width = MAX_OUTPUT_WIDTH as f32 / width as f32;
    let by_pixels = (MAX_OUTPUT_PIXELS / (width as f64 * height as f64)).sqrt() as f32;
    by_width.min(by_pixels).clamp(0.6, 1.0)
}

pub fn device_size(width: i32, height: i32) -> (i32, i32) {
    let factor = device_scale(width, height);
    if (factor - 1.0).abs() < 1e-4 {
        return (width.max(1), height.max(1));
    }
    (
        ((width as f32 * factor).round() as i32).max(1),
        ((height as f32 * factor).round() as i32).max(1),
    )
}

pub fn quality_for(width: i32, height: i32) -> u8 {
    let pixels = width.max(1) as f64 * height.max(1) as f64;
    if pixels <= 6_000_000.0 {
        QUALITY_CARD
    } else if pixels <= 10_000_000.0 {
        QUALITY_MID
    } else {
        QUALITY_LONG
    }
}

pub fn with_device_scale(
    kit: &aurorix_render::CanvasKit<'_>,
    width: i32,
    height: i32,
    body: impl FnOnce(),
) {
    let factor = device_scale(width, height);
    if (factor - 1.0).abs() < 1e-4 {
        body();
        return;
    }
    let canvas = kit.canvas();
    canvas.save();
    canvas.scale((factor, factor));
    body();
    canvas.restore();
}

pub fn card_request(width: i32, height: i32) -> RenderRequest {
    let (out_width, out_height) = device_size(width, height);
    RenderRequest::new(out_width, out_height)
        .with_quality(quality_for(out_width, out_height))
        .with_chroma444(true)
}

pub fn render_request(req: &songinfo::SongInfoRequest) -> RenderRequest {
    let (width, height) = songinfo::canvas_size(req);
    card_request(width, height)
}

pub(crate) const IMAGE_SHARE: u64 = 64;
pub(crate) const BAKED_SHARE: u64 = 31;
pub(crate) const KEY_SHARE: u64 = 5;

pub(crate) fn cache_budget(share: u64) -> u64 {
    aurorix_render::plan::plugin_budget(aurorix_render::plan::PLUGIN_PHIGROS_SHARE) * share / 100
}

pub fn reclaim(permille: u64) -> aurorix_render::memory::CacheReclaim {
    let (memo_entries, memo_bytes) = memo::reclaim(permille);
    let (baked_entries, baked_bytes) = baked::reclaim(permille);
    aurorix_render::memory::CacheReclaim {
        entries: memo_entries + baked_entries,
        bytes: memo_bytes.saturating_add(baked_bytes),
    }
}

pub fn trim_under_pressure() -> u64 {
    if !aurorix_render::pressure().is_high() {
        return 0;
    }
    reclaim(aurorix_render::memory::TARGET_EMERGENCY_PERMILLE).entries as u64
}

#[cfg(test)]
pub async fn render_offloaded<F>(
    context: &Arc<RenderContext>,
    request: RenderRequest,
    painter: F,
) -> Result<Bytes, aurorix_render::RenderError>
where
    F: FnOnce(&aurorix_render::skia_safe::Canvas, &RenderContext) + Send + 'static,
{
    crate::render::ensure_test_scheduler();
    let context = Arc::clone(context);
    crate::render::dispatch(
        "phigros",
        request.estimated_bytes(),
        Box::new(move |_| context.draw(request, painter)),
    )
    .await
}

pub fn songinfo_card(root: &Path, req: &songinfo::SongInfoRequest) -> RenderCard {
    let (width, height) = songinfo::canvas_size(req);
    let request = card_request(width, height);
    let root = root.to_path_buf();
    let owned = req.clone();
    RenderCard::new(request, SONG_DETAIL_LABEL, move |kit| {
        with_device_scale(kit, width, height, || songinfo::draw(kit, &root, &owned));
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(all(test, feature = "visual-tests"))]
    use std::time::Instant;
    #[test]
    fn asset_kinds_match_directories() {
        let root = crate::assets_root();
        let ui = ui_asset(&root, "grade_phi");
        assert_eq!(ui, "ui/grade_phi.png");
        assert!(root.join(&ui).is_file());
        let avatar = avatar_asset(&root, "Introduction");
        assert!(avatar.starts_with("avatar/"));
        assert!(root.join(&avatar).is_file());
    }

    #[test]
    fn mobile_safe_policy_keeps_short_canvas_and_caps_long_canvas() {
        assert_eq!(device_scale(1680, 1900), 1.0, "安全短图保持 1.0");
        assert_eq!(device_size(1440, 1400), (1440, 1400), "1440 宽短图输出不变");
        assert_eq!(device_scale(1680, 3200), 1.0, "未越过高度安全线保持 1.0");
        let tall = device_scale(1680, 4000);
        assert!((tall - 1540.0 / 1680.0).abs() < 1e-6, "1680 长图按 1540 宽封顶");
        let (w, h) = device_size(1680, 4000);
        assert!(w <= 1540, "长图输出宽不得超过 1540，实际 {w}");
        assert!(h < 4000);
        let extreme = device_scale(1680, 8000);
        assert!((extreme - 1540.0 / 1680.0).abs() < 1e-6, "长图按 1540 宽封顶");
        let (ew, eh) = device_size(1680, 8000);
        assert!(ew <= 1540 && eh <= 16_000, "长图受 1540 宽与 16000 高约束，实际 {ew}x{eh}");
        let vertical = device_scale(1000, 20_000);
        assert!((vertical - 0.8).abs() < 1e-6, "极端高度触发 16000 上限");
    }

    #[test]
    fn avatar_keys_prefer_real_avatar_and_fall_back_to_default() {
        let root = crate::assets_root();
        let keys = avatar_keys(&root, "Introduction");
        let default = ui_asset(&root, memo::DEFAULT_AVATAR);
        assert_eq!(
            keys.first().map(String::as_str),
            Some("avatar/Introduction.png")
        );
        assert_ne!(keys[0], default, "有效头像必须命中真实头像而不是默认图");
        assert!(root.join(&keys[0]).is_file());
        assert_eq!(
            keys.last(),
            Some(&default),
            "真实头像之后必须保留默认图兜底"
        );
        assert_eq!(
            avatar_keys(&root, "definitely-missing-avatar"),
            vec![default.clone()],
            "资源缺失时只回退默认头像"
        );
        assert_eq!(avatar_keys(&root, "  "), vec![default]);
    }

    #[test]
    fn convention_key_and_swap_extension_agree() {
        assert_eq!(
            convention_key("illust", "Glaciaxion", "jpg"),
            "illust/Glaciaxion.jpg"
        );
        assert_eq!(
            convention_key("thumb_s", "Glaciaxion", "jpg"),
            "thumb_s/Glaciaxion.jpg"
        );
        assert_eq!(swap_extension("ui/a.png").as_deref(), Some("ui/a.jpg"));
        assert_eq!(swap_extension("blur/a.jpg").as_deref(), Some("blur/a.png"));
        assert_eq!(swap_extension("blur/a.jpeg"), None);
    }

    #[test]
    fn missing_manifest_falls_back_to_convention() {
        let root = Path::new("/nonexistent-phigros-root");
        assert_eq!(blur_key(root, "Song"), "blur/Song.jpg");
        assert_eq!(thumb_small_key(root, "Song"), "thumb_s/Song.jpg");
        assert_eq!(font_list(root).len(), 0);
    }

    #[test]
    fn real_phi_db_chapters_all_resolve_to_native_cover() {
        let root = crate::assets_root();
        let primary = root.join("data/phi.db");
        let db = match primary.exists() {
            true => primary,
            false => root.join("../data/phi.db"),
        };
        let Ok(catalog) = crate::domain::catalog::Catalog::open(db) else {
            return;
        };
        let vivid = catalog
            .chapters()
            .iter()
            .find(|chapter| chapter.name.contains("vivid/stasis"))
            .expect("曲库必须包含 vivid/stasis 章节");
        assert_eq!(
            chapter_key(&root, &vivid.name).as_deref(),
            Some("chapter/Chapter EX-vividstasis 精选集.jpg"),
            "vivid/stasis 必须命中官方章节封面而不是首歌曲绘"
        );
        for chapter in catalog.chapters() {
            let key = chapter_key(&root, &chapter.name)
                .unwrap_or_else(|| panic!("章节 {} 缺原生封面", chapter.name));
            assert!(
                root.join(&key).is_file(),
                "章节 {} 封面文件不存在: {key}",
                chapter.name
            );
        }
    }

    #[cfg(all(test, feature = "visual-tests"))]
    fn rss_kb() -> u64 {
        std::fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|text| {
                text.lines()
                    .find(|line| line.starts_with("VmRSS:"))
                    .map(str::to_string)
            })
            .and_then(|line| line.split_whitespace().nth(1)?.parse().ok())
            .unwrap_or(0)
    }

    #[cfg(all(test, feature = "visual-tests"))]
    fn bench_player() -> player::Player {
        player::Player {
            has_player: true,
            name: String::from("Okamikko"),
            avatar: String::from("avatar_1"),
            rank: 3,
            rank_level: 4,
            rks: 16.1234,
        }
    }

    #[cfg(all(test, feature = "visual-tests"))]
    fn bench_library(path: &Path) -> Option<Vec<crate::model::Song>> {
        let catalog = crate::domain::catalog::Catalog::open(path).ok()?;
        let songs: Vec<crate::model::Song> = catalog.songs().iter().take(200).cloned().collect();
        (songs.len() == 200).then_some(songs)
    }

    #[cfg(all(test, feature = "visual-tests"))]
    fn list_page(songs: &[crate::model::Song], page: usize) -> list::Request {
        let rows = (0..20)
            .map(|index| {
                let song = &songs[(page * 20 + index) % songs.len()];
                let chart = &song.charts[2];
                list::Row {
                    song_id: song.id.clone(),
                    title: song.title.clone(),
                    difficulty: String::from("IN"),
                    constant: chart.constant,
                    has_constant: chart.known(),
                    score: 1_000_000 - index as i32 * 1000,
                    acc: 100.0 - index as f64 * 0.1,
                    grade: String::from("V"),
                    rating: chart.constant,
                    rank: index as i32 + 1,
                    push: None,
                }
            })
            .collect();
        list::Request {
            player: bench_player(),
            title: format!("定数表 · 第 {} 页", page + 1),
            note: String::from("200 首基准"),
            backdrop: songs[(page * 20) % songs.len()].id.clone(),
            sections: list::model::group(rows, list::Grouping::Constant),
        }
    }

    #[cfg(all(test, feature = "visual-tests"))]
    fn table_page(songs: &[crate::model::Song], page: usize) -> table::TableRequest {
        let order = [
            crate::model::Difficulty::Ez,
            crate::model::Difficulty::Hd,
            crate::model::Difficulty::In,
            crate::model::Difficulty::At,
            crate::model::Difficulty::Sp,
            crate::model::Difficulty::Legacy,
        ];
        let bands = (0..5)
            .map(|section| {
                let charts = (0..8)
                    .map(|row| {
                        let song = &songs[(page * 40 + section * 8 + row) % songs.len()];
                        let difficulty = order[row % order.len()];
                        let chart = &song.charts[difficulty.index()];
                        let special = matches!(
                            difficulty,
                            crate::model::Difficulty::Sp | crate::model::Difficulty::Legacy
                        );
                        table::TableChart {
                            song_id: song.id.clone(),
                            title: song.title.clone(),
                            composer: song.composer.clone(),
                            difficulty,
                            constant: if special { 0.0 } else { chart.constant },
                            known: !special && chart.known(),
                        }
                    })
                    .collect();
                table::TableBand {
                    label: if section == 0 && page % 2 == 1 {
                        String::from("SP")
                    } else {
                        format!("{:.1}", 15.9 - (page * 5 + section) as f64 * 0.1)
                    },
                    charts,
                }
            })
            .collect();
        table::TableRequest {
            mode: table::TableMode::Charts,
            title: String::from(table::TABLE_TITLE),
            subtitle: String::from("全部谱面"),
            player: player::Player::default(),
            backdrop: songs[(page * 40) % songs.len()].id.clone(),
            matched: 40,
            total: 40,
            bands,
            songs: Vec::new(),
            note: format!("200 首基准 · 第 {} 页", page + 1),
        }
    }

    #[cfg(all(test, feature = "visual-tests"))]
    fn search_page(songs: &[crate::model::Song], page: usize) -> search::SearchRequest {
        let labels = ["EZ", "HD", "IN", "AT"];
        let rows = (0..20)
            .map(|row| {
                let song = &songs[(page * 20 + row) % songs.len()];
                search::SearchRow {
                    song_id: song.id.clone(),
                    title: song.title.clone(),
                    composer: song.composer.clone(),
                    group: format!("{:.1}", song.charts[2].constant),
                    levels: song
                        .charts
                        .iter()
                        .take(4)
                        .enumerate()
                        .map(|(index, chart)| search::SearchLevel {
                            diff: String::from(labels[index]),
                            const_text: if chart.known() {
                                format!("{:.1}", chart.constant)
                            } else {
                                String::from("-")
                            },
                            active: chart.known(),
                        })
                        .collect(),
                }
            })
            .collect();
        search::SearchRequest {
            head: String::from("SEARCH"),
            note: format!("200 首基准 · 第 {} 页", page + 1),
            backdrop: songs[(page * 20) % songs.len()].id.clone(),
            rows,
        }
    }

    #[cfg(all(test, feature = "visual-tests"))]
    async fn render_page<F>(
        context: &Arc<aurorix_render::RenderContext>,
        width: i32,
        height: i32,
        body: F,
    ) where
        F: FnOnce(&aurorix_render::CanvasKit<'_>) + Send + 'static,
    {
        let request = card_request(width, height);
        render_offloaded(context, request, move |canvas, kit_context| {
            let kit =
                aurorix_render::CanvasKit::with_chain(canvas, kit_context, sketch::font_chain());
            with_device_scale(&kit, width, height, || body(&kit));
        })
        .await
        .expect("渲染失败");
    }

    #[cfg(all(test, feature = "visual-tests"))]
    fn bench_report(name: &str, frames: &[f64], pages: usize) {
        let cold = frames[0];
        let mut hot: Vec<f64> = frames[pages..].to_vec();
        hot.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let min = hot.first().copied().unwrap_or(0.0);
        let max = hot.last().copied().unwrap_or(0.0);
        let median = hot[hot.len() / 2];
        let total: f64 = hot.iter().sum();
        println!(
            "{name}: {pages} 页 × 3 轮 | 冷 {cold:.0}ms | 热 min {min:.0} / 中位 {median:.0} / max {max:.0}ms | 热均 {:+.0}ms | 热合计 {total:.0}ms",
            total / hot.len().max(1) as f64
        );
    }

    #[cfg(all(test, feature = "visual-tests"))]
    #[tokio::test]
    async fn bench_pages_200_songs() {
        let root = crate::assets_root();
        register_fonts(&root);
        let db = root.join("../data/phi.db");
        let Some(songs) = bench_library(&db) else {
            println!("跳过: 曲库不足 200 首 ({})", db.display());
            return;
        };
        let assets = std::sync::Arc::new(crate::assets_in(&root));
        let context = aurorix_render::RenderContext::new(
            aurorix_render::SkiaBackend::handle(),
            64,
            512 * 1024 * 1024,
        )
        .with_asset_loader(assets.loader());

        let list_pages: Vec<list::Request> = (0..10).map(|page| list_page(&songs, page)).collect();
        let table_pages: Vec<table::TableRequest> =
            (0..5).map(|page| table_page(&songs, page)).collect();
        let search_pages: Vec<search::SearchRequest> =
            (0..10).map(|page| search_page(&songs, page)).collect();
        let mut list_ms = Vec::new();
        let mut table_ms = Vec::new();
        let mut search_ms = Vec::new();
        let rss_start = rss_kb();
        for _ in 0..3 {
            for request in &list_pages {
                let (width, height) = list::canvas_size(request);
                let owned_root = root.clone();
                let owned = request.clone();
                let start = Instant::now();
                render_page(&context, width, height, move |kit| {
                    list::draw(kit, &owned_root, &owned)
                })
                .await;
                list_ms.push(start.elapsed().as_secs_f64() * 1000.0);
            }
            for request in &table_pages {
                let (width, height) = table::canvas_size(request);
                let owned_root = root.clone();
                let owned = request.clone();
                let start = Instant::now();
                render_page(&context, width, height, move |kit| {
                    table::draw(kit, &owned_root, &owned)
                })
                .await;
                table_ms.push(start.elapsed().as_secs_f64() * 1000.0);
            }
            for request in &search_pages {
                let (width, height) = search::canvas_size(request);
                let owned_root = root.clone();
                let owned = request.clone();
                let start = Instant::now();
                render_page(&context, width, height, move |kit| {
                    search::draw(kit, &owned_root, &owned)
                })
                .await;
                search_ms.push(start.elapsed().as_secs_f64() * 1000.0);
            }
        }
        bench_report("list", &list_ms, list_pages.len());
        bench_report("table", &table_ms, table_pages.len());
        bench_report("search", &search_ms, search_pages.len());
        println!("RSS {rss_start} → {} KB", rss_kb());
    }

    #[cfg(all(test, feature = "visual-tests"))]
    async fn budget_report<B>(
        context: &Arc<aurorix_render::RenderContext>,
        name: &str,
        width: i32,
        height: i32,
        rounds: usize,
        body: B,
    ) where
        B: Fn(&aurorix_render::CanvasKit<'_>) + Send + Sync + 'static,
    {
        let body = Arc::new(body);
        let mut frames = Vec::new();
        let mut bytes = 0usize;
        let mut dims = (0, 0);
        for _ in 0..rounds {
            let request = card_request(width, height);
            dims = (request.width, request.height);
            let start = Instant::now();
            let painter = Arc::clone(&body);
            let out = render_offloaded(context, request, move |canvas, kit_context| {
                let kit = aurorix_render::CanvasKit::with_chain(
                    canvas,
                    kit_context,
                    sketch::font_chain(),
                );
                with_device_scale(&kit, width, height, || painter(&kit));
            })
            .await
            .expect("渲染失败");
            frames.push(start.elapsed().as_secs_f64() * 1000.0);
            bytes = out.len();
        }
        let quality = quality_for(dims.0, dims.1);
        println!(
            "{name}: {}x{} q{quality} {:.2}MB | {:.0} / {:.0} / {:.0} ms",
            dims.0,
            dims.1,
            bytes as f64 / (1024.0 * 1024.0),
            frames[0],
            frames[frames.len() / 2],
            frames[frames.len() - 1]
        );
    }

    #[cfg(all(test, feature = "visual-tests"))]
    #[tokio::test]
    async fn bench_render_budget() {
        let root = crate::assets_root();
        register_fonts(&root);
        let db = root.join("../data/phi.db");
        let Some(songs) = bench_library(&db) else {
            println!("跳过: 曲库不足 200 首 ({})", db.display());
            return;
        };
        let assets = std::sync::Arc::new(crate::assets_in(&root));
        let context = aurorix_render::RenderContext::new(
            aurorix_render::SkiaBackend::handle(),
            64,
            512 * 1024 * 1024,
        )
        .with_asset_loader(assets.loader());
        let first = list_page(&songs, 0);
        let source: Vec<list::Row> = first
            .sections
            .iter()
            .flat_map(|section| section.items.iter().cloned())
            .collect();
        let long = list::Request {
            sections: list::model::group(
                (0..200)
                    .map(|index| source[index % source.len()].clone())
                    .collect(),
                list::Grouping::Flat,
            ),
            ..first.clone()
        };
        let longer = list::Request {
            sections: list::model::group(
                (0..300)
                    .map(|index| source[index % source.len()].clone())
                    .collect(),
                list::Grouping::Flat,
            ),
            ..first.clone()
        };
        let table_req = table_page(&songs, 0);
        let table_charts: Vec<table::TableChart> = table_req
            .bands
            .iter()
            .flat_map(|band| band.charts.iter().cloned())
            .collect();
        let table_long = table::TableRequest {
            bands: (0..6)
                .map(|index| table::TableBand {
                    label: format!("{:.1}", 16.0 - index as f64 * 0.1),
                    charts: (0..50)
                        .map(|slot| table_charts[(index * 50 + slot) % table_charts.len()].clone())
                        .collect(),
                })
                .collect(),
            matched: 300,
            total: 300,
            ..table_req.clone()
        };
        let search_req = search_page(&songs, 0);
        let search_long = search::SearchRequest {
            rows: (0..300)
                .map(|index| search_req.rows[index % search_req.rows.len()].clone())
                .collect(),
            ..search_req.clone()
        };
        let bare = list::Request {
            sections: Vec::new(),
            ..first.clone()
        };
        for (name, request) in [
            ("list-0", &bare),
            ("list-20", &first),
            ("list-200", &long),
            ("list-300", &longer),
        ] {
            let (width, height) = list::canvas_size(request);
            let owned_root = root.clone();
            let owned = request.clone();
            budget_report(&context, name, width, height, 3, move |kit| {
                list::draw(kit, &owned_root, &owned)
            })
            .await;
        }
        let (width, height) = table::canvas_size(&table_req);
        let owned_root = root.clone();
        let owned = table_req.clone();
        budget_report(&context, "table", width, height, 3, move |kit| {
            table::draw(kit, &owned_root, &owned)
        })
        .await;
        let (width, height) = table::canvas_size(&table_long);
        let owned_root = root.clone();
        let owned = table_long.clone();
        budget_report(&context, "table-300", width, height, 3, move |kit| {
            table::draw(kit, &owned_root, &owned)
        })
        .await;
        let (width, height) = search::canvas_size(&search_long);
        let owned_root = root.clone();
        let owned = search_long.clone();
        budget_report(&context, "search-300", width, height, 3, move |kit| {
            search::draw(kit, &owned_root, &owned)
        })
        .await;
        let (width, height) = table::canvas_size(&table_long);
        let owned_root = root.clone();
        let owned = table_long.clone();
        let png = render_offloaded(
            &context,
            card_request(width, height).with_format(aurorix_render::RenderFormat::Png),
            move |canvas, kit_context| {
                let kit = aurorix_render::CanvasKit::with_chain(
                    canvas,
                    kit_context,
                    sketch::font_chain(),
                );
                with_device_scale(&kit, width, height, || {
                    table::draw(&kit, &owned_root, &owned)
                });
            },
        )
        .await
        .expect("渲染失败");
        std::fs::write("/tmp/phigros-table300-preview.png", &png).expect("写出 PNG");
        let (width, height) = search::canvas_size(&search_long);
        let owned_root = root.clone();
        let owned = search_long.clone();
        let png = render_offloaded(
            &context,
            card_request(width, height).with_format(aurorix_render::RenderFormat::Png),
            move |canvas, kit_context| {
                let kit = aurorix_render::CanvasKit::with_chain(
                    canvas,
                    kit_context,
                    sketch::font_chain(),
                );
                with_device_scale(&kit, width, height, || {
                    search::draw(&kit, &owned_root, &owned)
                });
            },
        )
        .await
        .expect("渲染失败");
        std::fs::write("/tmp/phigros-search300-preview.png", &png).expect("写出 PNG");
        let (width, height) = list::canvas_size(&long);
        let owned_root = root.clone();
        let owned = long.clone();
        let png = render_offloaded(
            &context,
            card_request(width, height).with_format(aurorix_render::RenderFormat::Png),
            move |canvas, kit_context| {
                let kit = aurorix_render::CanvasKit::with_chain(
                    canvas,
                    kit_context,
                    sketch::font_chain(),
                );
                with_device_scale(&kit, width, height, || {
                    list::draw(&kit, &owned_root, &owned)
                });
            },
        )
        .await
        .expect("渲染失败");
        std::fs::write("/tmp/phigros-list200-preview.png", &png).expect("写出 PNG");
        let (sw, sh) = search::canvas_size(&search_req);
        let owned_root = root.clone();
        let owned = search_req.clone();
        let spng = render_offloaded(
            &context,
            card_request(sw, sh).with_format(aurorix_render::RenderFormat::Png),
            move |canvas, kit_context| {
                let kit = aurorix_render::CanvasKit::with_chain(
                    canvas,
                    kit_context,
                    sketch::font_chain(),
                );
                with_device_scale(&kit, sw, sh, || search::draw(&kit, &owned_root, &owned));
            },
        )
        .await
        .expect("渲染失败");
        std::fs::write("/tmp/phigros-search-preview.png", &spng).expect("写出 PNG");
        for (name, source) in [
            ("/tmp/phigros-list20-preview.png", &first),
            ("/tmp/phigros-list300-preview.png", &longer),
        ] {
            let (width, height) = list::canvas_size(source);
            let owned_root = root.clone();
            let owned = source.clone();
            let png = render_offloaded(
                &context,
                card_request(width, height).with_format(aurorix_render::RenderFormat::Png),
                move |canvas, kit_context| {
                    let kit = aurorix_render::CanvasKit::with_chain(
                        canvas,
                        kit_context,
                        sketch::font_chain(),
                    );
                    with_device_scale(&kit, width, height, || {
                        list::draw(&kit, &owned_root, &owned)
                    });
                },
            )
            .await
            .expect("渲染失败");
            std::fs::write(name, &png).expect("写出 PNG");
        }
        let (width, height) = table::canvas_size(&table_req);
        let owned_root = root.clone();
        let owned = table_req.clone();
        let png = render_offloaded(
            &context,
            card_request(width, height).with_format(aurorix_render::RenderFormat::Png),
            move |canvas, kit_context| {
                let kit = aurorix_render::CanvasKit::with_chain(
                    canvas,
                    kit_context,
                    sketch::font_chain(),
                );
                with_device_scale(&kit, width, height, || {
                    table::draw(&kit, &owned_root, &owned)
                });
            },
        )
        .await
        .expect("渲染失败");
        std::fs::write("/tmp/phigros-table-preview.png", &png).expect("写出 PNG");
        let (width, height) = search::canvas_size(&search_req);
        let owned_root = root.clone();
        let owned = search_req.clone();
        budget_report(&context, "search", width, height, 3, move |kit| {
            search::draw(kit, &owned_root, &owned)
        })
        .await;
    }
}
