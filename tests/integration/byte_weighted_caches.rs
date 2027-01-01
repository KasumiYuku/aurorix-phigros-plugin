use std::time::Duration;

use aurorix_phigros_plugin::cards::memo;
use aurorix_phigros_plugin::limits::ByteCache;
use aurorix_phigros_plugin::videoclip;

const IDLE: Duration = Duration::from_secs(60);

fn raster_bytes(width: i32, height: i32) -> u64 {
    width.max(0) as u64 * height.max(0) as u64 * 4
}

fn image_table() -> ByteCache<String, u64> {
    ByteCache::new(
        raster_bytes(512, 512) * 4,
        IDLE,
        |_: &String, weight: &u64| *weight,
    )
}

fn clip_table() -> ByteCache<String, Vec<u8>> {
    ByteCache::new(
        videoclip::CACHE_BYTES / 64,
        IDLE,
        |_: &String, data: &Vec<u8>| data.len() as u64,
    )
}

#[test]
fn image_table_evicts_past_the_byte_budget() {
    let table = image_table();
    let face = raster_bytes(512, 512);
    for index in 0..64 {
        table.insert(format!("avatar-{index}"), face);
    }
    let used = table.weighted_size();
    assert!(
        used <= table.budget(),
        "头像占用 {used} 超过预算 {}",
        table.budget()
    );
    assert!(table.entry_count() < 64);
    println!(
        "image 表 weighted_size={used} / budget={} / 条目={}",
        table.budget(),
        table.entry_count()
    );
}

#[test]
fn hot_entries_survive_while_cold_ones_fall_out() {
    let table = image_table();
    let block = table.budget() / 4;
    table.insert(String::from("hot"), block);
    for index in 0..16 {
        assert_eq!(table.get("hot"), Some(block), "热条目必须命中");
        table.insert(format!("cold-{index}"), block);
    }
    let used = table.weighted_size();
    assert!(used <= table.budget(), "占用 {used} 超过预算");
    assert_eq!(table.get("hot"), Some(block), "热条目必须保留");
    let survivors = (0..16)
        .filter(|index| table.get(format!("cold-{index}").as_str()).is_some())
        .count();
    assert!(survivors < 16, "冷条目必须被回收, 实际存活 {survivors}");
    println!(
        "hot/cold weighted_size={used} / budget={} / 存活冷条目={survivors}",
        table.budget()
    );
}

#[test]
fn clip_table_evicts_by_bytes_not_by_count() {
    let table = clip_table();
    let slice = vec![0_u8; 1 << 20];
    for index in 0..16 {
        table.insert(format!("clip-{index}"), slice.clone());
    }
    let used = table.weighted_size();
    assert!(
        used <= table.budget(),
        "切片占用 {used} 超过预算 {}",
        table.budget()
    );
    assert!(table.entry_count() <= 4, "字节预算只容得下 4 段 1 MiB 切片");
    println!(
        "clip 表 weighted_size={used} / budget={} / 条目={}",
        table.budget(),
        table.entry_count()
    );
}

#[test]
fn live_caches_report_usage_inside_their_budgets() {
    assert!(memo::image_bytes() <= memo::image_budget());
    assert!(videoclip::cache_bytes() <= videoclip::CACHE_BYTES);
    println!(
        "live 图片={} / {} 切片={} / {}",
        memo::image_bytes(),
        memo::image_budget(),
        videoclip::cache_bytes(),
        videoclip::CACHE_BYTES
    );
}
