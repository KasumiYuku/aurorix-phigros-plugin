use std::sync::Arc;

use aurorix_phigros_plugin::cards::baked;
use aurorix_render::{RenderScheduler, SchedulerConfig, SkiaBackend};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn baked_warm_dispatches_through_the_shared_scheduler() {
    let scheduler = RenderScheduler::new(SchedulerConfig::default(), SkiaBackend::handle());
    aurorix_phigros_plugin::render::install(Arc::clone(&scheduler));
    let root = aurorix_phigros_plugin::assets_root();
    let assets = Arc::new(aurorix_phigros_plugin::assets_in(&root));
    let context = aurorix_phigros_plugin::render::context(assets.loader()).expect("渲染上下文");
    let before = baked::cached_bytes();
    let job = baked::Job::song("000AinSophAur.Yumeji.0", 128, 68, baked::Fit::Cover)
        .expect("烘焙任务");
    baked::warm(context, root, vec![job]).await;
    assert!(
        baked::cached_bytes() > before,
        "真实素材必须完成解码与缩放并进入缓存"
    );
    let metrics = scheduler.metrics();
    assert!(
        metrics.submitted >= 1 && metrics.completed >= 1 && metrics.failed == 0,
        "共享调度器必须命中: submitted={} completed={} failed={}",
        metrics.submitted,
        metrics.completed,
        metrics.failed
    );
}
