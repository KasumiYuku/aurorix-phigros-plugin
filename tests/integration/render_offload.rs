use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use aurorix_phigros_plugin::limits;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn offload_keeps_concurrent_workers_within_the_render_quota() {
    let lanes = limits::parallelism();
    let live = Arc::new(AtomicUsize::new(0));
    let peak = Arc::new(AtomicUsize::new(0));
    let mut tasks = Vec::new();
    for _ in 0..lanes * 4 {
        let live = Arc::clone(&live);
        let peak = Arc::clone(&peak);
        tasks.push(tokio::spawn(async move {
            limits::offload(move || {
                let running = live.fetch_add(1, Ordering::SeqCst) + 1;
                peak.fetch_max(running, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(40));
                live.fetch_sub(1, Ordering::SeqCst);
            })
            .await
        }));
    }
    for task in tasks {
        task.await.expect("任务句柄").expect("阻塞任务");
    }
    let observed = peak.load(Ordering::SeqCst);
    assert!(observed >= 1, "至少有一个任务进入过阻塞池, 实际 {observed}");
    assert!(observed <= lanes, "峰值并发 {observed} 超过渲染额度 {lanes}");
    assert_eq!(live.load(Ordering::SeqCst), 0);
    println!("峰值并发 {observed} / 渲染额度 {lanes}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn offload_keeps_the_async_heartbeat_ticking() {
    let lanes = limits::parallelism();
    let mut tasks = Vec::new();
    for _ in 0..lanes {
        tasks.push(tokio::spawn(async move {
            limits::offload(|| std::thread::sleep(Duration::from_millis(120)))
                .await
                .expect("阻塞任务");
        }));
    }
    let mut heartbeat = tokio::time::interval(Duration::from_millis(10));
    heartbeat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let start = Instant::now();
    let mut ticks = 0_usize;
    while start.elapsed() < Duration::from_millis(200) {
        heartbeat.tick().await;
        ticks += 1;
    }
    println!("20ms 心跳 {ticks} 次 / 200ms, 渲染额度 {lanes}");
    for task in tasks {
        task.await.expect("任务句柄");
    }
    assert!(
        ticks >= 5,
        "心跳 200ms 内只走了 {ticks} 次, 说明运行时被阻塞任务占住了"
    );
}

#[tokio::test]
async fn offload_maps_panics_to_structured_errors_and_releases_the_permit() {
    let lanes = limits::parallelism();
    let crashed = limits::offload(|| -> usize { panic!("模拟画布崩溃") }).await;
    assert!(
        matches!(crashed, Err(aurorix_render::RenderError::Panicked)),
        "panic 必须映射成结构化 Panicked, 实际 {crashed:?}"
    );

    let mut recovered = Vec::new();
    for _ in 0..lanes {
        recovered.push(limits::offload(|| 7_usize).await.expect("许可必须已释放"));
    }
    assert!(recovered.iter().all(|value| *value == 7));

    let mut held = Vec::new();
    for _ in 0..lanes {
        held.push(
            limits::render_permits()
                .acquire()
                .await
                .expect("崩溃后许可必须全部可再取"),
        );
    }
    assert_eq!(held.len(), lanes);
    drop(held);
    println!("panic 后仍能同时持有 {lanes} 个渲染许可");
}
