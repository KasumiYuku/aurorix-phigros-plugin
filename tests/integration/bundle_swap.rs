use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use aurorix_phigros_plugin::bundle::CatalogSnapshot;
use aurorix_phigros_plugin::domain::catalog::Catalog;
use aurorix_phigros_plugin::repo::AliasEntry;

const READERS: usize = 8;

const ROUNDS: u64 = 4;

fn catalog_path() -> Option<PathBuf> {
    let root = aurorix_phigros_plugin::assets_root();
    let mut candidates: Vec<PathBuf> = vec![root.join("data").join("phi.db")];
    if let Ok(real) = root.canonicalize() {
        candidates.push(real.join("data").join("phi.db"));
        if let Some(parent) = real.parent() {
            candidates.push(parent.join("data").join("phi.db"));
        }
    }
    candidates.into_iter().find(|path| path.is_file())
}

fn probe(version: u64) -> String {
    format!("probe-{version}")
}

fn tagged(catalog: &Catalog, song_id: &str, version: u64) -> Catalog {
    catalog.with_aliases(&[AliasEntry {
        song_id: song_id.to_string(),
        alias: probe(version),
        removed: false,
        updated_at: version as i64,
    }])
}

fn labelled(catalog: &Catalog, song_id: &str, version: u64) -> bool {
    catalog
        .song(song_id)
        .map(|song| song.aliases.iter().any(|name| name == &probe(version)))
        .unwrap_or(false)
}

#[test]
fn concurrent_readers_never_observe_a_torn_bundle() {
    let Some(path) = catalog_path() else {
        return;
    };
    let Ok(base) = Catalog::open(path) else {
        return;
    };
    let expected = base.songs().len();
    let target = base
        .songs()
        .first()
        .map(|song| song.id.clone())
        .expect("曲库非空");
    let snapshot = Arc::new(CatalogSnapshot::new(base));
    let pinned = snapshot.owned();
    assert_eq!(pinned.version, 1);
    assert_eq!(Arc::strong_count(&pinned), 2);

    let stop = Arc::new(AtomicBool::new(false));
    let reads = Arc::new(AtomicU64::new(0));
    let mut handles = Vec::with_capacity(READERS);
    for _ in 0..READERS {
        let snapshot = Arc::clone(&snapshot);
        let stop = Arc::clone(&stop);
        let reads = Arc::clone(&reads);
        let target = target.clone();
        handles.push(thread::spawn(move || {
            let mut seen = 0_u64;
            let mut local = 0_u64;
            while !stop.load(Ordering::Acquire) {
                let bundle = snapshot.bundle();
                let version = bundle.version;
                assert!(version >= seen, "版本回退：{version} < {seen}");
                seen = version;
                assert_eq!(bundle.catalog.songs().len(), expected);
                assert_eq!(bundle.entities.stats().songs, bundle.catalog.songs().len());
                assert!(Arc::ptr_eq(&bundle.entities, &bundle.catalog.entities()));
                assert_eq!(
                    labelled(&bundle.catalog, &target, version),
                    version > 1,
                    "版本 {version} 的目录不是它自己的数据"
                );
                assert!(
                    !labelled(&bundle.catalog, &target, version + 1),
                    "版本 {version} 提前看到了新版本的目录"
                );
                if version > 1 {
                    assert!(
                        bundle.entities.title(&probe(version)).total() >= 1,
                        "版本 {version} 的倒排与目录撕裂"
                    );
                }
                local += 1;
            }
            reads.fetch_add(local, Ordering::Relaxed);
            local
        }));
    }

    let mut versions = Vec::with_capacity(ROUNDS as usize);
    for round in 2..=ROUNDS {
        let current = snapshot.bundle();
        let version = snapshot.store(tagged(&current.catalog, &target, round));
        assert_eq!(version, round);
        assert_eq!(snapshot.bundle().version, version);
        assert_eq!(snapshot.bundle().catalog.songs().len(), expected);
        versions.push(version);
        thread::sleep(Duration::from_millis(25));
    }

    stop.store(true, Ordering::Release);
    let mut total = 0_u64;
    for handle in handles {
        total += handle.join().expect("读线程");
    }
    assert_eq!(versions, vec![2, 3, 4]);
    assert_eq!(total, reads.load(Ordering::Relaxed));
    assert!(total >= READERS as u64);

    let latest = snapshot.bundle();
    assert_eq!(latest.version, ROUNDS);
    assert_eq!(latest.entities.stats().songs, expected);
    assert!(labelled(&latest.catalog, &target, ROUNDS));
    assert!(!labelled(&latest.catalog, &target, ROUNDS + 1));
    assert!(latest.entities.title(&probe(ROUNDS)).total() >= 1);
    drop(latest);

    let mut released = false;
    for _ in 0..512 {
        if Arc::strong_count(&pinned) == 1 {
            released = true;
            break;
        }
        drop(snapshot.bundle());
        thread::yield_now();
    }
    assert!(released, "旧 bundle 未释放");
}
