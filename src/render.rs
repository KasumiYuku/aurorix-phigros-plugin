use std::sync::{Arc, OnceLock};

use aurorix_render::{
    AssetLoader, RenderContext, RenderError, RenderJob, RenderScheduler, RenderTask,
};
use bytes::Bytes;

static SCHEDULER: OnceLock<Arc<RenderScheduler>> = OnceLock::new();

pub fn install(scheduler: Arc<RenderScheduler>) {
    let _ = SCHEDULER.set(scheduler);
}

#[must_use]
pub fn global() -> Option<Arc<RenderScheduler>> {
    SCHEDULER.get().cloned()
}

#[must_use]
pub fn context(loader: Arc<dyn AssetLoader>) -> Option<Arc<RenderContext>> {
    global().map(|scheduler| scheduler.context().with_asset_loader(loader))
}

pub async fn dispatch(
    label: &'static str,
    estimated_bytes: u64,
    job: RenderJob,
) -> Result<Bytes, RenderError> {
    let scheduler = global().ok_or(RenderError::Shutdown)?;
    let task = RenderTask::new(label).with_estimated_bytes(estimated_bytes);
    let output = scheduler.submit(task, job).await?.wait().await?;
    crate::cards::trim_under_pressure();
    Ok(output.bytes)
}

#[cfg(test)]
pub fn ensure_test_scheduler() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        install(aurorix_render::RenderScheduler::new(
            aurorix_render::SchedulerConfig::default(),
            aurorix_render::SkiaBackend::handle(),
        ));
    });
}
