use std::cell::RefCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use aurorix_render::skia_safe::image::CachingHint;
use aurorix_render::skia_safe::{AlphaType, ColorType, Data, Image, ImageInfo};
use aurorix_render::RenderContext;
use bytes::Bytes;
use fast_image_resize::images::Image as ResizeImage;
use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer};
use futures_util::StreamExt;

use crate::limits::ByteCache;

pub fn baked_budget() -> u64 {
    super::cache_budget(super::BAKED_SHARE)
}

pub fn key_budget() -> u64 {
    super::cache_budget(super::KEY_SHARE)
}

pub const IDLE: Duration = Duration::from_secs(30 * 60);

pub const PARALLEL: usize = 8;

const PROBE_W: i32 = 96;

const BAR_LUMA: f32 = 20.0;

const TIERS: [i32; 2] = [128, 68];

const THUMB_SPEC: (i32, i32) = (682, 360);

const ILLUST_SPEC: (i32, i32) = (2048, 1080);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source<'a> {
    Song(&'a str),
    Chapter(&'a str),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceKey {
    Song(String),
    Chapter(String),
}

impl SourceKey {
    pub fn borrowed(&self) -> Source<'_> {
        match self {
            Self::Song(id) => Source::Song(id),
            Self::Chapter(name) => Source::Chapter(name),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    Cover,
    CoverTop,
    LegacyCover,
    TrimCover,
}

impl Fit {
    fn tag(self) -> &'static str {
        match self {
            Self::Cover => "cover",
            Self::CoverTop => "top",
            Self::LegacyCover => "legacy",
            Self::TrimCover => "trim",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Job {
    pub source: SourceKey,
    pub width: i32,
    pub height: i32,
    pub fit: Fit,
}

impl Job {
    pub fn song(id: &str, width: i32, height: i32, fit: Fit) -> Option<Self> {
        (!id.is_empty()).then(|| Self {
            source: SourceKey::Song(id.to_string()),
            width,
            height,
            fit,
        })
    }

    pub fn chapter(name: &str, width: i32, height: i32, fit: Fit) -> Option<Self> {
        (!name.is_empty()).then(|| Self {
            source: SourceKey::Chapter(name.to_string()),
            width,
            height,
            fit,
        })
    }
}

type Memo = ByteCache<String, Image>;

fn image_bytes(image: &Image) -> u64 {
    image.width().max(0) as u64 * image.height().max(0) as u64 * 4
}

fn table() -> &'static Memo {
    static TABLE: OnceLock<Memo> = OnceLock::new();
    TABLE.get_or_init(|| {
        ByteCache::new(baked_budget(), IDLE, |_: &String, image: &Image| {
            image_bytes(image)
        })
    })
}

fn key_table() -> &'static ByteCache<String, Arc<str>> {
    static TABLE: OnceLock<ByteCache<String, Arc<str>>> = OnceLock::new();
    TABLE.get_or_init(|| {
        ByteCache::new(key_budget(), IDLE, |key: &String, value: &Arc<str>| {
            key.len() as u64 + value.len() as u64 + 32
        })
    })
}

fn tag_of(key: &str, width: i32, height: i32, fit: Fit) -> String {
    format!("{key}|{width}x{height}|{}", fit.tag())
}

fn candidate_keys(
    root: &Path,
    source: Source<'_>,
    width: i32,
    height: i32,
) -> Vec<Arc<str>> {
    match source {
        Source::Chapter(name) => crate::cards::chapter_key(root, name)
            .map(|key| vec![Arc::from(key)])
            .unwrap_or_default(),
        Source::Song(id) => {
            if id.is_empty() || width <= 0 || height <= 0 {
                return Vec::new();
            }
            let mut out: Vec<Arc<str>> = Vec::with_capacity(3);
            if TIERS[0] >= width && TIERS[1] >= height {
                let key = crate::cards::thumb_small_key(root, id);
                if !key.is_empty() && root.join(&key).is_file() {
                    out.push(Arc::from(key));
                }
            }
            if THUMB_SPEC.0 >= width && THUMB_SPEC.1 >= height {
                let key = crate::cards::thumb_key(root, id);
                if !key.is_empty() && root.join(&key).is_file() {
                    out.push(Arc::from(key));
                }
            }
            if ILLUST_SPEC.0 >= width && ILLUST_SPEC.1 >= height {
                let key = crate::cards::illust_key(root, id);
                if !key.is_empty() && root.join(&key).is_file() {
                    out.push(Arc::from(key));
                }
            }
            out
        }
    }
}

fn resolve_key(root: &Path, source: Source<'_>, width: i32, height: i32) -> Option<Arc<str>> {
    let cache_key = match source {
        Source::Song(id) => format!("{}|s|{id}|{width}x{height}", root.display()),
        Source::Chapter(name) => format!("{}|c|{name}|{width}x{height}", root.display()),
    };
    let table = key_table();
    if let Some(hit) = table.get(&cache_key) {
        return (!hit.is_empty()).then_some(hit);
    }
    let found = candidate_keys(root, source, width, height)
        .into_iter()
        .next()
        .unwrap_or_else(|| Arc::from(""));
    table.insert(cache_key, Arc::clone(&found));
    (!found.is_empty()).then_some(found)
}

fn resizer_with<T>(work: impl FnOnce(&mut Resizer) -> T) -> T {
    thread_local! {
        static RESIZER: RefCell<Resizer> = RefCell::new(Resizer::new());
    }
    RESIZER.with(|held| work(&mut held.borrow_mut()))
}

fn decode(
    context: &RenderContext,
    root: &Path,
    key: &str,
) -> Option<(ResizeImage<'static>, i32, i32)> {
    let bytes: Vec<u8> = match context.assets().and_then(|loader| loader.load(key).ok()) {
        Some(data) => data.to_vec(),
        None => std::fs::read(root.join(key)).ok()?,
    };
    let image = Image::from_encoded(Data::new_copy(&bytes))?;
    let (width, height) = (image.width(), image.height());
    if width <= 0 || height <= 0 {
        return None;
    }
    let info = ImageInfo::new(
        (width, height),
        ColorType::BGRA8888,
        AlphaType::Premul,
        None,
    );
    let row = width as usize * 4;
    let mut pixels = vec![0_u8; row * height as usize];
    if !image.read_pixels(&info, &mut pixels, row, (0, 0), CachingHint::Allow) {
        return None;
    }
    let decoded =
        ResizeImage::from_vec_u8(width as u32, height as u32, pixels, PixelType::U8x4).ok()?;
    Some((decoded, width, height))
}

fn cover_box(
    src_w: f32,
    src_h: f32,
    dst_w: f32,
    dst_h: f32,
    focus: f32,
) -> (f64, f64, f64, f64) {
    let scale = (dst_w / src_w).max(dst_h / src_h);
    let crop_w = (dst_w / scale).min(src_w);
    let crop_h = (dst_h / scale).min(src_h);
    let left = ((src_w - crop_w) / 2.0).clamp(0.0, (src_w - crop_w).max(0.0));
    let free = (src_h - crop_h).max(0.0);
    let top = (free * focus.clamp(0.0, 1.0)).clamp(0.0, free);
    (
        left as f64,
        top as f64,
        crop_w.max(1.0) as f64,
        crop_h.max(1.0) as f64,
    )
}

fn trim_rows(source: &ResizeImage<'_>, src_w: i32, src_h: i32) -> (f32, f32) {
    let width = PROBE_W;
    let height = ((src_h as f32 * width as f32 / src_w as f32).round() as i32).max(4);
    let mut probe = ResizeImage::new(width as u32, height as u32, PixelType::U8x4);
    let options = ResizeOptions::new()
        .resize_alg(ResizeAlg::Convolution(FilterType::Mitchell))
        .use_alpha(false);
    if resizer_with(|resizer| resizer.resize(source, &mut probe, &options)).is_err() {
        return (0.0, 1.0);
    }
    let row = width as usize * 4;
    let data = probe.buffer();
    let mut first: Option<i32> = None;
    let mut last: Option<i32> = None;
    for y in 0..height {
        let base = y as usize * row;
        let mut sum = 0.0_f32;
        for x in 0..width as usize {
            let at = base + x * 4;
            sum += 0.299 * f32::from(data[at + 2])
                + 0.587 * f32::from(data[at + 1])
                + 0.114 * f32::from(data[at]);
        }
        if sum / width as f32 > BAR_LUMA {
            if first.is_none() {
                first = Some(y);
            }
            last = Some(y);
        }
    }
    let (Some(first), Some(last)) = (first, last) else {
        return (0.0, 1.0);
    };
    if last + 1 - first < height / 2 {
        return (0.0, 1.0);
    }
    (
        first as f32 / height as f32,
        (last + 1) as f32 / height as f32,
    )
}

fn legacy_relative(
    src_w: f32,
    src_h: f32,
    dst_w: f32,
    dst_h: f32,
) -> (f32, f32, f32, f32) {
    let scale = (src_w / dst_w).max(src_h / dst_h);
    let width = (dst_w * scale).min(src_w);
    let height = (dst_h * scale).min(src_h);
    let left = (src_w - width) / 2.0;
    let top = (src_h - height) / 2.0;
    (left, top, width, height)
}

fn legacy_cover_box(src_w: f32, src_h: f32, dst_w: f32, dst_h: f32) -> (f64, f64, f64, f64) {
    let (left, top, width, height) = legacy_relative(src_w, src_h, dst_w, dst_h);
    (
        left as f64,
        top as f64,
        width.max(1.0) as f64,
        height.max(1.0) as f64,
    )
}

fn fit_crop(
    source: &ResizeImage<'_>,
    src_w: i32,
    src_h: i32,
    dst_w: i32,
    dst_h: i32,
    fit: Fit,
) -> (f64, f64, f64, f64) {
    let dst_wf = dst_w as f32;
    let dst_hf = dst_h as f32;
    let (src_wf, src_hf) = (src_w as f32, src_h as f32);
    match fit {
        Fit::Cover => cover_box(src_wf, src_hf, dst_wf, dst_hf, 0.5),
        Fit::CoverTop => cover_box(src_wf, src_hf, dst_wf, dst_hf, 0.0),
        Fit::LegacyCover => legacy_cover_box(src_wf, src_hf, dst_wf, dst_hf),
        Fit::TrimCover => {
            let (top_frac, bottom_frac) = trim_rows(source, src_w, src_h);
            let top = (top_frac * src_hf).floor().clamp(0.0, (src_h - 1) as f32);
            let bottom = (bottom_frac * src_hf)
                .ceil()
                .clamp(top + 1.0, src_hf);
            let trimmed_h = bottom - top;
            let (left, ty, width, height) =
                legacy_relative(src_wf, trimmed_h, dst_wf, dst_hf);
            (
                left as f64,
                (top + ty) as f64,
                width.max(1.0) as f64,
                height.max(1.0) as f64,
            )
        }
    }
}

fn raster_image(dst: &ResizeImage<'_>, width: i32, height: i32) -> Option<Image> {
    let info = ImageInfo::new(
        (width, height),
        ColorType::BGRA8888,
        AlphaType::Premul,
        None,
    );
    aurorix_render::skia_safe::image::images::raster_from_data(
        &info,
        Data::new_copy(dst.buffer()),
        width as usize * 4,
    )
}

fn build_with_key(
    context: &RenderContext,
    root: &Path,
    source: Source<'_>,
    width: i32,
    height: i32,
    fit: Fit,
    preferred: &str,
) -> Option<Image> {
    let mut keys: Vec<Arc<str>> = vec![Arc::from(preferred)];
    for candidate in candidate_keys(root, source, width, height) {
        if &*candidate != preferred {
            keys.push(candidate);
        }
    }
    for key in keys {
        let Some((decoded, src_w, src_h)) = decode(context, root, &key) else {
            continue;
        };
        if src_w < width || src_h < height {
            continue;
        }
        let (left, top, crop_w, crop_h) =
            fit_crop(&decoded, src_w, src_h, width, height, fit);
        let mut dest = ResizeImage::new(width as u32, height as u32, PixelType::U8x4);
        let options = ResizeOptions::new()
            .resize_alg(ResizeAlg::Convolution(FilterType::Mitchell))
            .use_alpha(false)
            .crop(left, top, crop_w, crop_h);
        if resizer_with(|resizer| resizer.resize(&decoded, &mut dest, &options)).is_err() {
            continue;
        }
        return raster_image(&dest, width, height);
    }
    None
}

pub fn slice(
    context: &RenderContext,
    root: &Path,
    source: Source<'_>,
    width: i32,
    height: i32,
    fit: Fit,
) -> Option<Image> {
    if width <= 0 || height <= 0 {
        return None;
    }
    let key = resolve_key(root, source, width, height)?;
    let tag = tag_of(&key, width, height, fit);
    let table = table();
    if let Some(hit) = table.get(&tag) {
        return Some(hit);
    }
    let image = build_with_key(context, root, source, width, height, fit, &key)?;
    table.insert(tag, image.clone());
    Some(image)
}

pub fn blit(kit: &aurorix_render::CanvasKit<'_>, image: &Image, area: aurorix_render::skia_safe::Rect) {
    let source = aurorix_render::skia_safe::Rect::from_xywh(
        0.0,
        0.0,
        image.width() as f32,
        image.height() as f32,
    );
    crate::cards::sketch::image_part(kit, image, source, area);
}

fn pending(root: &Path, jobs: Vec<Job>) -> Vec<(SourceKey, i32, i32, Fit, Arc<str>, String)> {
    let table = table();
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for job in jobs {
        if job.width <= 0 || job.height <= 0 {
            continue;
        }
        let Some(key) = resolve_key(root, job.source.borrowed(), job.width, job.height) else {
            continue;
        };
        let tag = tag_of(&key, job.width, job.height, job.fit);
        if !seen.insert(tag.clone()) {
            continue;
        }
        if table.contains(&tag) {
            continue;
        }
        out.push((job.source, job.width, job.height, job.fit, key, tag));
    }
    out
}

pub async fn warm(context: Arc<RenderContext>, root: PathBuf, jobs: Vec<Job>) {
    if jobs.is_empty() {
        return;
    }
    let queued = pending(&root, jobs);
    if queued.is_empty() {
        return;
    }
    let tasks = futures_util::stream::iter(queued.into_iter().map(
        move |(source, width, height, fit, key, tag)| {
            let context = Arc::clone(&context);
            let root = root.clone();
            async move {
                let estimated = width.max(0) as u64 * height.max(0) as u64 * 4;
                let job: aurorix_render::RenderJob = Box::new(move |_| {
                    if table().contains(&tag) {
                        return Ok(Bytes::new());
                    }
                    if let Some(image) =
                        build_with_key(&context, &root, source.borrowed(), width, height, fit, &key)
                    {
                        table().insert(tag, image);
                    }
                    Ok(Bytes::new())
                });
                let _ = crate::render::dispatch("phigros-bake", estimated, job).await;
            }
        },
    ))
    .buffer_unordered(PARALLEL);
    tasks.collect::<Vec<()>>().await;
}

pub fn clear_local_caches() -> u64 {
    table().invalidate_all() + key_table().invalidate_all()
}

pub fn reclaim(permille: u64) -> (usize, u64) {
    let scale = permille.min(1000);
    let (images, image_bytes) = table().trim_to(baked_budget() / 1000 * scale);
    let (keys, key_bytes) = key_table().trim_to(key_budget() / 1000 * scale);
    (images + keys, image_bytes.saturating_add(key_bytes))
}

pub fn cached_count() -> u64 {
    table().entry_count()
}

pub fn cached_bytes() -> u64 {
    table().weighted_size()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("phigros-baked-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for folder in ["thumb_s", "thumb", "illust"] {
            std::fs::create_dir_all(dir.join(folder)).expect("dir");
        }
        dir
    }

    #[test]
    fn tier_selection_never_upscales_and_prefers_smallest_sufficient() {
        let root = scratch("tier");
        for folder in ["thumb_s", "thumb", "illust"] {
            std::fs::write(root.join(folder).join("Song.jpg"), b"x").expect("file");
        }
        let tiny = candidate_keys(&root, Source::Song("Song"), 44, 44);
        assert_eq!(tiny.first().map(|key| key.as_ref()), Some("thumb_s/Song.jpg"));
        let strip = candidate_keys(&root, Source::Song("Song"), 140, 90);
        assert_eq!(strip.first().map(|key| key.as_ref()), Some("thumb/Song.jpg"));
        let poster = candidate_keys(&root, Source::Song("Song"), 480, 270);
        assert_eq!(poster.first().map(|key| key.as_ref()), Some("thumb/Song.jpg"));
        let square = candidate_keys(&root, Source::Song("Song"), 74, 74);
        assert_eq!(square.first().map(|key| key.as_ref()), Some("thumb/Song.jpg"));
        let huge = candidate_keys(&root, Source::Song("Song"), 4000, 2000);
        assert!(huge.is_empty(), "超过最大源图尺寸时必须拒绝放大");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn missing_thumb_tier_falls_back_to_illust() {
        let root = scratch("fallback");
        std::fs::write(root.join("illust").join("Song.jpg"), b"x").expect("file");
        let keys = candidate_keys(&root, Source::Song("Song"), 140, 90);
        assert_eq!(keys.first().map(|key| key.as_ref()), Some("illust/Song.jpg"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn warm_jobs_deduplicate_and_skip_cached_tags() {
        let root = scratch("dedup");
        std::fs::write(root.join("thumb").join("Song.jpg"), b"x").expect("file");
        let jobs = vec![
            Job::song("Song", 140, 90, Fit::Cover).expect("job"),
            Job::song("Song", 140, 90, Fit::Cover).expect("job"),
            Job::song("Song", 140, 90, Fit::CoverTop).expect("job"),
        ];
        let queued = pending(&root, jobs);
        assert_eq!(queued.len(), 2, "同源同尺寸同模式必须去重，不同模式不可混淆");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn shared_budget_evicts_and_never_exceeds_limit() {
        let cache: ByteCache<String, Image> =
            ByteCache::new(16 * 1024, IDLE, |_: &String, image: &Image| {
                image_bytes(image)
            });
        let info = ImageInfo::new((32, 32), ColorType::BGRA8888, AlphaType::Premul, None);
        for index in 0..10 {
            let data = Data::new_copy(&vec![0_u8; 32 * 32 * 4]);
            let image = aurorix_render::skia_safe::image::images::raster_from_data(
                &info,
                data,
                32 * 4,
            )
            .expect("raster");
            cache.insert(format!("slice-{index}"), image);
        }
        assert!(
            cache.weighted_size() <= cache.budget(),
            "驱逐后加权字节必须落在预算内"
        );
        assert!(cache.entry_count() < 10, "满载后必须发生驱逐");
    }
}
