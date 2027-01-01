use std::sync::OnceLock;
use std::time::Duration;

use aurorix_render::skia_safe::{surfaces, Color, Image, ImageInfo, Paint, Rect};
use aurorix_render::CanvasKit;

use crate::cards::sketch;
use crate::limits::ByteCache;

const TILE_BUDGET: u64 = 64 << 20;

const JACKET_BUDGET: u64 = 32 << 20;

const IDLE: Duration = Duration::from_secs(30 * 60);

pub const JACKET_BUCKETS: [i32; 2] = [360, 640];

pub type Memo = ByteCache<String, Image>;

pub fn zoom(_kit: &CanvasKit<'_>) -> f32 {
    1.0
}

fn tile_bytes(image: &Image) -> u64 {
    image.width().max(0) as u64 * image.height().max(0) as u64 * 4
}

fn cached(
    cell: &'static OnceLock<Memo>,
    budget: u64,
    tag: &str,
    build: impl FnOnce() -> Option<Image>,
) -> Option<Image> {
    let table = cell.get_or_init(|| {
        ByteCache::new(budget, IDLE, |_: &String, image: &Image| {
            tile_bytes(image)
        })
    });
    if let Some(hit) = table.get(tag) {
        return Some(hit);
    }
    let image = build()?;
    table.insert(String::from(tag), image.clone());
    Some(image)
}

pub fn raster<F>(kit: &CanvasKit<'_>, width: i32, height: i32, zoom: f32, draw: F) -> Option<Image>
where
    F: FnOnce(&CanvasKit<'_>) -> bool,
{
    if width <= 0 || height <= 0 {
        return None;
    }
    let info = ImageInfo::new_n32_premul((width, height), None);
    let mut surface = surfaces::raster(&info, None, None)?;
    surface.canvas().clear(Color::TRANSPARENT);
    surface.canvas().scale((zoom, zoom));
    let inner = CanvasKit::with_chain(surface.canvas(), kit.context(), sketch::font_chain());
    if !draw(&inner) {
        return None;
    }
    Some(surface.image_snapshot())
}

pub fn sheet<F>(
    kit: &CanvasKit<'_>,
    cell: &'static OnceLock<Memo>,
    tag: &str,
    width: f32,
    height: f32,
    draw: F,
) -> Option<Image>
where
    F: FnOnce(&CanvasKit<'_>) -> bool,
{
    let zoom = zoom(kit);
    let device_w = (width * zoom).round() as i32;
    let device_h = (height * zoom).round() as i32;
    if device_w <= 0 || device_h <= 0 {
        return None;
    }
    cached(cell, TILE_BUDGET, tag, || {
        raster(kit, device_w, device_h, zoom, draw)
    })
}

pub fn jacket_width(need: i32) -> i32 {
    let need = need.max(1);
    JACKET_BUCKETS
        .iter()
        .copied()
        .find(|bucket| *bucket >= need)
        .unwrap_or(JACKET_BUCKETS[JACKET_BUCKETS.len() - 1])
        .max(need)
}

pub fn jacket(kit: &CanvasKit<'_>, key: &str, need_w: i32) -> Option<Image> {
    static JACKET_MEMO: OnceLock<Memo> = OnceLock::new();
    let bucket = jacket_width(need_w);
    let tag = format!("{key}|{bucket}");
    cached(&JACKET_MEMO, JACKET_BUDGET, &tag, || shrink(kit, key, bucket))
}

fn shrink(kit: &CanvasKit<'_>, key: &str, bucket: i32) -> Option<Image> {
    let texture = kit.asset(key).ok()?;
    let image = texture.image()?;
    let (width, height) = (image.width(), image.height());
    if width <= 0 || height <= 0 {
        return None;
    }
    let target_w = width.min(bucket);
    let target_h = ((height as f32 * target_w as f32 / width as f32).round() as i32).max(1);
    if target_w == width && target_h == height {
        return Some(image.clone());
    }
    let mut surface = surfaces::raster_n32_premul((target_w, target_h))?;
    let dest = Rect::from_xywh(0.0, 0.0, target_w as f32, target_h as f32);
    surface.canvas().draw_image_rect_with_sampling_options(
        image,
        None,
        dest,
        aurorix_render::sampling_cubic(),
        &Paint::default(),
    );
    Some(surface.image_snapshot())
}

pub fn paste(kit: &CanvasKit<'_>, image: &Image, area: Rect) {
    kit.image_rect_with_sampling(image, area, aurorix_render::sampling_nearest());
}
