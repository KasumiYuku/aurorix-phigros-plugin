use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use aurorix_phigros_plugin::bundle::LazyCatalog;
use aurorix_phigros_plugin::webui::{Method, WebuiRequest, WebuiService};
use tokio::time::{interval, MissedTickBehavior};

const REQUESTS: usize = 16;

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

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn cold_start_opens_the_catalog_once_and_keeps_the_worker_free() {
    let Some(path) = catalog_path() else {
        return;
    };
    let lazy = Arc::new(LazyCatalog::new(path));
    let ticks = Arc::new(AtomicUsize::new(0));
    let max_gap = Arc::new(AtomicU64::new(0));
    let heartbeat = {
        let ticks = Arc::clone(&ticks);
        let max_gap = Arc::clone(&max_gap);
        tokio::spawn(async move {
            let mut ticker = interval(Duration::from_millis(10));
            ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
            let mut last = Instant::now();
            loop {
                ticker.tick().await;
                let now = Instant::now();
                let gap = now.saturating_duration_since(last).as_millis() as u64;
                max_gap.fetch_max(gap, Ordering::SeqCst);
                last = now;
                ticks.fetch_add(1, Ordering::SeqCst);
            }
        })
    };
    tokio::time::sleep(Duration::from_millis(5)).await;

    let started = Instant::now();
    let mut handles = Vec::with_capacity(REQUESTS);
    for _ in 0..REQUESTS {
        let lazy = Arc::clone(&lazy);
        handles.push(tokio::spawn(async move {
            lazy.bundle().await.expect("冷启动应当成功").version
        }));
    }
    let mut versions = Vec::with_capacity(REQUESTS);
    for handle in handles {
        versions.push(handle.await.expect("请求任务"));
    }
    let elapsed = started.elapsed();
    heartbeat.abort();

    assert_eq!(
        lazy.open_count(),
        1,
        "{REQUESTS} 个并发请求只允许打开一次曲库"
    );
    assert!(versions.iter().all(|version| *version == 1));
    let elapsed_ms = elapsed.as_millis() as u64;
    let ticks = ticks.load(Ordering::SeqCst) as u64;
    assert!(
        ticks * 20 >= elapsed_ms,
        "初始化 {elapsed_ms}ms 期间心跳只有 {ticks} 次, 事件循环被阻塞"
    );
    assert!(
        max_gap.load(Ordering::SeqCst) <= 250,
        "心跳最大间隔 {}ms 说明 worker 被长任务占住",
        max_gap.load(Ordering::SeqCst)
    );
    assert!(lazy.current().expect("热快照").version == 1);
}

#[tokio::test]
async fn reload_swaps_the_snapshot_without_tearing_old_reads() {
    let Some(path) = catalog_path() else {
        return;
    };
    let lazy = Arc::new(LazyCatalog::new(path));
    let first = lazy.bundle().await.expect("冷启动应当成功");
    assert_eq!(first.version, 1);
    let songs = first.catalog.songs().len();
    assert!(songs > 0);
    assert_eq!(first.entities.stats().songs, songs);
    let held = Arc::clone(&first);

    let version = lazy.reload().await.expect("重载应当成功");
    assert_eq!(version, 2);
    assert_eq!(lazy.open_count(), 2);

    let latest = lazy.bundle().await.expect("重载后可读");
    assert_eq!(latest.version, 2);
    assert_eq!(latest.catalog.songs().len(), songs);
    assert_eq!(latest.entities.stats().songs, songs);
    assert!(!Arc::ptr_eq(&held, &latest));
    assert_eq!(lazy.current().expect("热快照").version, 2);

    assert_eq!(held.version, 1);
    assert_eq!(held.catalog.songs().len(), songs);
    assert_eq!(held.entities.stats().songs, songs);
    assert_eq!(Arc::strong_count(&held), 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn detached_requests_share_a_single_catalog_snapshot() {
    let Some(path) = catalog_path() else {
        return;
    };
    let service = Arc::new(WebuiService::with_catalog_path(&path));
    let mut handles = Vec::with_capacity(REQUESTS);
    for _ in 0..REQUESTS {
        let service = Arc::clone(&service);
        handles.push(tokio::spawn(async move {
            service
                .route_async(&WebuiRequest::new(Method::Get, "/api/health"))
                .await
        }));
    }
    for handle in handles {
        let response = handle.await.expect("请求任务");
        assert_eq!(response.status, 200);
        assert!(response.json.contains("\"catalog\":true"), "{}", response.json);
    }
    let first = service.catalog().await.expect("曲库就绪");
    let second = service.catalog().await.expect("曲库就绪");
    assert!(Arc::ptr_eq(&first, &second), "每次请求都必须读同一份快照");

    let reload = service
        .route_async(&WebuiRequest::new(Method::Post, "/api/catalog/reload"))
        .await;
    assert_eq!(reload.status, 200, "{}", reload.json);
    let reloaded = service.catalog().await.expect("重载后可读");
    assert_eq!(reloaded.songs().len(), first.songs().len());
    assert!(!Arc::ptr_eq(&reloaded, &first), "重载必须换出新的快照");
    assert_eq!(
        service
            .route_async(&WebuiRequest::new(Method::Get, "/api/overview"))
            .await
            .status,
        200
    );
}
