use std::path::Path;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use aurorix_render::CanvasKit;

use crate::cards::backdrop;
use crate::cards::{memo, ui_asset};
use crate::limits::ByteCache;

const KEY_BUDGET: u64 = 1 << 20;

const IDLE: Duration = Duration::from_secs(30 * 60);

type Keys = ByteCache<String, Arc<str>>;

fn grade_table() -> &'static OnceLock<Keys> {
    static TABLE: OnceLock<Keys> = OnceLock::new();
    &TABLE
}

fn lookup(
    cache: &'static OnceLock<Keys>,
    tag: &str,
    resolve: impl FnOnce() -> String,
) -> Option<Arc<str>> {
    let table = cache.get_or_init(|| {
        ByteCache::new(KEY_BUDGET, IDLE, |key: &String, value: &Arc<str>| {
            key.len() as u64 + value.len() as u64 + 32
        })
    });
    if let Some(hit) = table.get(tag) {
        return (!hit.is_empty()).then_some(hit);
    }
    let found: Arc<str> = Arc::from(resolve().as_str());
    table.insert(String::from(tag), Arc::clone(&found));
    (!found.is_empty()).then_some(found)
}

pub fn art_key(kit: &CanvasKit<'_>, root: &Path, song_id: &str) -> Option<Arc<str>> {
    backdrop::key_for(kit, root, song_id)
}

pub fn grade_key(root: &Path, grade: &str) -> Option<Arc<str>> {
    let name = memo::grade_name(grade)?;
    lookup(grade_table(), name, || ui_asset(root, name))
}
