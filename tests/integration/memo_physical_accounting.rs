use std::sync::Arc;
use std::time::Duration;

use aurorix_phigros_plugin::limits::ByteCache;
use aurorix_render::{Texture, TextureCache};
use bytes::Bytes;

const IDLE: Duration = Duration::from_secs(60);

const COVER: &str = "assets/ui/bar_avatar_default.png";

const BUDGET: u64 = 64 << 20;

fn cover() -> Arc<Texture> {
    let raw = std::fs::read(COVER).expect("贴图素材必须可读");
    let cache = TextureCache::new(BUDGET);
    cache
        .insert_encoded(COVER, Bytes::from(raw))
        .expect("贴图素材必须能解码")
}

fn table(budget: u64) -> ByteCache<String, Arc<Texture>> {
    ByteCache::new(budget, IDLE, |_: &String, texture: &Arc<Texture>| {
        texture.weight()
    })
}

#[test]
fn texture_weight_is_decoded_plus_encoded_bytes() {
    let texture = cover();
    let (width, height) = texture.dimensions().expect("解码贴图必须带像素");
    let decoded = width as u64 * height as u64 * 4;
    let encoded = texture.len() as u64;
    let expected = decoded + encoded;
    assert_eq!(texture.encoded().len() as u64, encoded);
    assert_eq!(texture.weight(), expected);
    let cache = table(BUDGET);
    cache.insert(String::from("illust"), Arc::clone(&texture));
    let used = cache.weighted_size();
    assert_eq!(used, expected);
    assert!(
        used > decoded,
        "编码源图字节必须计入, 实际 {used} 只覆盖了解码像素 {decoded}"
    );
    println!("weighted_size={used} decoded={decoded} encoded={encoded}");
}

#[test]
fn encoded_only_texture_counts_its_source_bytes() {
    let raw = std::fs::read(COVER).expect("贴图素材必须可读");
    let encoded = raw.len() as u64;
    let cache = TextureCache::new(BUDGET);
    let texture = cache.insert(COVER, Bytes::from(raw)).expect("登记贴图");
    assert_eq!(texture.dimensions(), None);
    assert_eq!(texture.weight(), encoded);
    let sink = table(BUDGET);
    sink.insert(String::from("raw"), texture);
    assert_eq!(sink.weighted_size(), encoded);
    println!("encoded-only weighted_size={encoded}");
}

#[test]
fn texture_table_evicts_strictly_below_the_physical_budget() {
    let texture = cover();
    let weight = texture.weight();
    let budget = weight * 4;
    let cache = table(budget);
    for index in 0..48 {
        cache.insert(format!("cover-{index}"), Arc::clone(&texture));
    }
    let used = cache.weighted_size();
    assert!(used <= budget, "占用 {used} 超过预算 {budget}");
    assert!(cache.entry_count() <= 4, "字节预算只容得下 4 张同尺寸贴图");
    assert!(cache.entry_count() >= 1, "预算内至少保留一张贴图");
    println!(
        "weighted_size={used} / budget={budget} / 条目={}",
        cache.entry_count()
    );
}

#[test]
fn texture_hits_reuse_one_allocation() {
    let texture = cover();
    let cache = table(BUDGET);
    cache.insert(String::from("illust"), Arc::clone(&texture));
    let first = cache.get("illust").expect("首次命中");
    let second = cache.get("illust").expect("再次命中");
    assert!(Arc::ptr_eq(&first, &texture), "命中必须返回同一个 Arc");
    assert!(Arc::ptr_eq(&first, &second));
}

#[test]
fn slice_hits_reuse_one_buffer() {
    let cache: ByteCache<String, Bytes> = ByteCache::new(
        1 << 20,
        IDLE,
        |_: &String, data: &Bytes| data.len() as u64,
    );
    let stored = Bytes::from(vec![3_u8; 1 << 16]);
    cache.insert(String::from("clip"), stored.clone());
    let hit = cache.get("clip").expect("命中切片");
    assert_eq!(hit.len(), stored.len());
    assert_eq!(hit.as_ptr(), stored.as_ptr(), "命中不得复制底层缓冲区");
    println!("hit_ptr_shared={}", hit.as_ptr() == stored.as_ptr());
}
