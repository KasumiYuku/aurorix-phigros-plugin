use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use aurorix_phigros_plugin::cache;
use aurorix_phigros_plugin::cmd_games::Game;
use moka::future::Cache;

const CALLERS: usize = 32;

const LOAD_DELAY: Duration = Duration::from_millis(30);

const CAPACITY: u64 = 64;

fn cache() -> Cache<String, usize> {
    Cache::builder()
        .max_capacity(CAPACITY)
        .time_to_idle(Duration::from_secs(30))
        .build()
}

fn capacity_of<K, V>(cache: &Cache<K, V>) -> Option<u64> {
    cache.policy().max_capacity()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn thirty_two_readers_share_one_loader() {
    let cache = cache();
    let loads = Arc::new(AtomicUsize::new(0));
    let mut handles = Vec::new();
    for _ in 0..CALLERS {
        let cache = cache.clone();
        let loads = Arc::clone(&loads);
        handles.push(tokio::spawn(async move {
            cache
                .try_get_with(String::from("hot"), async move {
                    loads.fetch_add(1, Ordering::SeqCst);
                    tokio::time::sleep(LOAD_DELAY).await;
                    Ok::<usize, &'static str>(7)
                })
                .await
        }));
    }
    let mut values = Vec::new();
    for handle in handles {
        values.push(handle.await.expect("任务不应崩溃").expect("加载应当成功"));
    }
    assert_eq!(loads.load(Ordering::SeqCst), 1);
    assert_eq!(values, vec![7usize; CALLERS]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn failures_reach_every_caller_but_never_enter_the_cache() {
    let cache = cache();
    let loads = Arc::new(AtomicUsize::new(0));
    let mut handles = Vec::new();
    for _ in 0..CALLERS {
        let cache = cache.clone();
        let loads = Arc::clone(&loads);
        handles.push(tokio::spawn(async move {
            cache
                .try_get_with(String::from("broken"), async move {
                    loads.fetch_add(1, Ordering::SeqCst);
                    tokio::time::sleep(LOAD_DELAY).await;
                    Err::<usize, &'static str>("boom")
                })
                .await
        }));
    }
    for handle in handles {
        let outcome = handle.await.expect("任务不应崩溃");
        assert_eq!(*outcome.expect_err("加载应当失败"), "boom");
    }
    assert_eq!(loads.load(Ordering::SeqCst), 1);
    let retry = Arc::clone(&loads);
    let value = cache
        .try_get_with(String::from("broken"), async move {
            retry.fetch_add(1, Ordering::SeqCst);
            Ok::<usize, &'static str>(9)
        })
        .await
        .expect("失败不应污染缓存");
    assert_eq!(value, 9);
    assert_eq!(loads.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn hard_capacity_is_enforced() {
    let cache: Cache<u64, u64> = Cache::builder().max_capacity(CAPACITY).build();
    for key in 0..CAPACITY * 3 {
        cache.insert(key, key).await;
    }
    cache.run_pending_tasks().await;
    let count = cache.entry_count();
    assert!(count <= CAPACITY, "entry_count {count} 超过上限 {CAPACITY}");
}

#[tokio::test]
async fn invalidate_sends_the_next_reader_back_to_the_loader() {
    let cache = cache();
    let loads = Arc::new(AtomicUsize::new(0));
    let read = || {
        let cache = cache.clone();
        let loads = Arc::clone(&loads);
        async move {
            cache
                .try_get_with(String::from("dirty"), async move {
                    let seen = loads.fetch_add(1, Ordering::SeqCst) + 1;
                    Ok::<usize, &'static str>(seen)
                })
                .await
                .expect("加载应当成功")
        }
    };
    let first = read().await;
    let second = read().await;
    assert_eq!(first, 1);
    assert_eq!(second, 1);
    assert_eq!(loads.load(Ordering::SeqCst), 1);
    cache.invalidate("dirty").await;
    let third = read().await;
    assert_eq!(third, 2);
    assert_eq!(loads.load(Ordering::SeqCst), 2);
}

#[test]
fn every_shipped_cache_declares_a_hard_capacity() {
    assert_eq!(capacity_of(cache::logins()), Some(cache::LOGIN_CAPACITY));
    assert_eq!(capacity_of(cache::probes()), Some(cache::PROBE_CAPACITY));
    for game in Game::ALL {
        assert_eq!(capacity_of(cache::rounds(game)), Some(cache::ROUND_CAPACITY));
    }
    assert_eq!(
        capacity_of(cache::video_hits()),
        Some(cache::VIDEO_HITS_CAPACITY)
    );
    assert_eq!(
        capacity_of(cache::history_commits()),
        Some(cache::HISTORY_CAPACITY)
    );
    assert_eq!(capacity_of(cache::reloads()), Some(cache::RELOAD_CAPACITY));
}
