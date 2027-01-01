use std::hash::Hash;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use aurorix_render::RenderError;
use tokio::sync::{Semaphore, SemaphorePermit};

const FALLBACK_PARALLELISM: usize = 4;

pub fn parallelism() -> usize {
    std::thread::available_parallelism()
        .map(|count| count.get())
        .unwrap_or(FALLBACK_PARALLELISM)
        .max(1)
}

static RENDER: OnceLock<Semaphore> = OnceLock::new();

static DECODE: OnceLock<Semaphore> = OnceLock::new();

pub fn render_permits() -> &'static Semaphore {
    RENDER.get_or_init(|| Semaphore::new(parallelism()))
}

pub fn decode_permits() -> &'static Semaphore {
    DECODE.get_or_init(|| Semaphore::new(parallelism().saturating_mul(2)))
}

pub async fn acquire(permits: &'static Semaphore) -> Result<SemaphorePermit<'static>, String> {
    permits
        .acquire()
        .await
        .map_err(|error| format!("并发许可不可用：{error}"))
}

pub async fn offload<T, F>(work: F) -> Result<T, RenderError>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    let permit = render_permits()
        .acquire()
        .await
        .map_err(|_| RenderError::Shutdown)?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        work()
    })
    .await
    .map_err(join_failure)
}

fn join_failure(error: tokio::task::JoinError) -> RenderError {
    match error.is_cancelled() {
        true => RenderError::Cancelled,
        false => RenderError::Panicked,
    }
}

type Weigher<K, V> = Arc<dyn Fn(&K, &V) -> u64 + Send + Sync>;

pub struct ByteCache<K, V> {
    budget: u64,
    weigher: Weigher<K, V>,
    inner: moka::sync::Cache<K, V>,
}

impl<K, V> ByteCache<K, V>
where
    K: Eq + Hash + Clone + Send + Sync + 'static,
    V: Clone + Send + Sync + 'static,
{
    pub fn new<W>(budget: u64, idle: Duration, weigher: W) -> Self
    where
        W: Fn(&K, &V) -> u64 + Send + Sync + 'static,
    {
        let weigher: Weigher<K, V> = Arc::new(weigher);
        let weighing = Arc::clone(&weigher);
        Self {
            budget,
            weigher,
            inner: moka::sync::Cache::builder()
                .max_capacity(budget)
                .time_to_idle(idle)
                .weigher(move |key: &K, value: &V| weigh(weighing(key, value)))
                .build(),
        }
    }

    pub fn budget(&self) -> u64 {
        self.budget
    }

    pub fn get<Q>(&self, key: &Q) -> Option<V>
    where
        K: std::borrow::Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        self.inner.get(key)
    }

    pub fn insert(&self, key: K, value: V) {
        self.inner.insert(key, value);
    }

    pub fn contains<Q>(&self, key: &Q) -> bool
    where
        K: std::borrow::Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        self.inner.contains_key(key)
    }

    pub fn entry_count(&self) -> u64 {
        self.inner.entry_count()
    }

    pub fn weighted_size(&self) -> u64 {
        self.inner.run_pending_tasks();
        self.inner.weighted_size()
    }

    pub fn invalidate_all(&self) -> u64 {
        let cleared = self.inner.entry_count();
        self.inner.invalidate_all();
        self.inner.run_pending_tasks();
        cleared
    }

    pub fn trim_to(&self, target_bytes: u64) -> (usize, u64) {
        self.inner.run_pending_tasks();
        let mut pending = self.inner.weighted_size();
        if pending <= target_bytes {
            return (0, 0);
        }
        let mut entries = 0usize;
        let mut freed = 0u64;
        for (key, value) in self.inner.iter() {
            if pending <= target_bytes {
                break;
            }
            let held = (self.weigher)(&key, &value);
            pending = pending.saturating_sub(held);
            self.inner.invalidate(key.as_ref());
            entries += 1;
            freed = freed.saturating_add(held);
        }
        self.inner.run_pending_tasks();
        (entries, freed)
    }
}

fn weigh(bytes: u64) -> u32 {
    u32::try_from(bytes).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parallelism_is_never_zero() {
        assert!(parallelism() >= 1);
        assert!(render_permits().available_permits() >= 1);
        assert!(decode_permits().available_permits() >= 2);
    }

    #[tokio::test]
    async fn acquire_takes_and_returns_a_permit() {
        let before = decode_permits().available_permits();
        let permit = acquire(decode_permits()).await.expect("许可");
        assert_eq!(decode_permits().available_permits(), before - 1);
        drop(permit);
        assert_eq!(decode_permits().available_permits(), before);
    }

    #[tokio::test]
    async fn offload_runs_work_on_a_blocking_thread() {
        let caller = std::thread::current().id();
        let worker = offload(|| std::thread::current().id()).await.expect("任务");
        assert_ne!(caller, worker);
    }

    #[test]
    fn byte_cache_keeps_weight_under_budget() {
        let cache: ByteCache<String, Vec<u8>> = ByteCache::new(
            1024,
            Duration::from_secs(60),
            |_: &String, value: &Vec<u8>| value.len() as u64,
        );
        for index in 0..8 {
            cache.insert(format!("k{index}"), vec![0_u8; 512]);
        }
        assert!(cache.weighted_size() <= cache.budget());
        assert!(cache.entry_count() < 8);
    }

}
