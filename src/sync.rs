use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::future::Future;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use aurorix_plugin::Outgoing;
use tokio::sync::watch;

use crate::backend::error::Kind;
use crate::service::ProbeEntry;

pub const AUTO_BUDGET_FLOOR_MS: i64 = 500;

pub const PROBE_FAIL_SECONDS: i64 = 12;

pub const EXPLICIT_COOLDOWN_SECONDS: i64 = 8;

pub const HINT_SYNCING: &str =
    "云端存档同步耗时较长，后台仍在同步；本次暂用上次同步数据，稍后重查即最新";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SyncFailure {
    Token,
    Session,
    RateLimited,
    Network,
    Stale,
    Other(String),
}

impl SyncFailure {
    pub fn from_kind(kind: Kind, message: &str) -> Self {
        match kind {
            Kind::TokenInvalid => Self::Token,
            Kind::SessionExpired => Self::Session,
            Kind::RateLimited => Self::RateLimited,
            Kind::Timeout | Kind::Network | Kind::UpstreamStatus | Kind::ServiceDown => {
                Self::Network
            }
            _ => Self::Other(message.to_string()),
        }
    }

    pub fn reason(&self) -> String {
        match self {
            Self::Token => String::from("云端凭据已失效，请重新 /p bind"),
            Self::Session => String::from("云端登录会话已过期，请重新 /p login"),
            Self::RateLimited => String::from("云端限流了"),
            Self::Network => String::from("云端暂时不可达"),
            Self::Stale => String::from("云端存档比本地更旧，已跳过覆盖"),
            Self::Other(message) => format!("云端同步失败：{message}"),
        }
    }

    pub fn hint(&self) -> String {
        match self {
            Self::Stale => format!("{}，本地数据未改动", self.reason()),
            _ => format!("{}，当前展示上次同步数据，稍后重查即最新", self.reason()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProbeKind {
    Unchanged,
    Changed,
    Failed,
}

pub fn probe_due(entry: Option<ProbeEntry>, now: i64) -> bool {
    match entry {
        Some(entry) if entry.interval > 0 => now >= entry.at + entry.interval,
        _ => true,
    }
}

pub fn next_probe_interval(_entry: Option<ProbeEntry>, kind: ProbeKind) -> i64 {
    match kind {
        ProbeKind::Failed => PROBE_FAIL_SECONDS,
        ProbeKind::Unchanged | ProbeKind::Changed => 0,
    }
}

pub fn should_pull(
    probe_object_id: &str,
    probe_modified_at: i64,
    local_object_id: &str,
    local_modified_at: i64,
) -> bool {
    probe_modified_at <= 0
        || probe_object_id.trim().is_empty()
        || probe_object_id != local_object_id
        || probe_modified_at != local_modified_at
}

pub fn is_stale_archive(
    existing_object: &str,
    existing_modified_at: i64,
    object_id: &str,
    modified_at: i64,
) -> bool {
    !existing_object.is_empty()
        && existing_object == object_id
        && existing_modified_at > 0
        && modified_at > 0
        && modified_at < existing_modified_at
}

pub fn auto_wait(last_sync_at: i64, now: i64, interval: i64) -> i64 {
    if interval <= 0 || last_sync_at <= 0 {
        return 0;
    }
    (last_sync_at + interval - now).max(0)
}

pub fn explicit_wait(last: Option<i64>, now: i64, cooldown: i64) -> i64 {
    match last {
        Some(at) if cooldown > 0 => (at + cooldown - now).max(0),
        _ => 0,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FreshCheck {
    pub enabled: bool,
    pub last_sync_at: i64,
    pub now: i64,
    pub interval: i64,
    pub probe: Option<ProbeEntry>,
    pub budget_ms: i64,
}

impl FreshCheck {
    pub fn due(&self) -> bool {
        self.enabled
            && auto_wait(self.last_sync_at, self.now, self.interval) <= 0
            && probe_due(self.probe, self.now)
    }

    pub fn budget(&self) -> Duration {
        if self.budget_ms <= 0 {
            return Duration::ZERO;
        }
        Duration::from_millis(self.budget_ms.max(AUTO_BUDGET_FLOOR_MS) as u64)
    }
}

pub enum AutoOutcome<T> {
    Skipped,
    Pending,
    Done(Arc<T>),
}

pub async fn auto_sync<T, F, Fut>(
    flights: &Arc<Singleflight<T>>,
    key: &str,
    check: FreshCheck,
    make: F,
) -> AutoOutcome<T>
where
    T: Send + Sync + 'static,
    F: FnOnce() -> Fut + Send + 'static,
    Fut: Future<Output = T> + Send + 'static,
{
    if !check.due() {
        return AutoOutcome::Skipped;
    }
    match flights.join_timeout(key, make, check.budget()).await {
        Waited::Ready(value) => AutoOutcome::Done(value),
        Waited::Pending => AutoOutcome::Pending,
    }
}

pub struct Singleflight<T> {
    next_id: AtomicU64,
    slots: Mutex<HashMap<String, Slot<T>>>,
}

struct Slot<T> {
    id: u64,
    rx: watch::Receiver<Option<Arc<T>>>,
}

pub enum Waited<T> {
    Ready(Arc<T>),
    Pending,
}

impl<T: Send + Sync + 'static> Default for Singleflight<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Send + Sync + 'static> Singleflight<T> {
    pub fn new() -> Self {
        Self {
            next_id: AtomicU64::new(1),
            slots: Mutex::new(HashMap::new()),
        }
    }

    pub fn inflight(&self) -> usize {
        self.slots
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .len()
    }

    fn subscribe<F, Fut>(self: &Arc<Self>, key: &str, make: F) -> watch::Receiver<Option<Arc<T>>>
    where
        F: FnOnce() -> Fut + Send + 'static,
        Fut: Future<Output = T> + Send + 'static,
    {
        let mut slots = self
            .slots
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(slot) = slots.get(key) {
            return slot.rx.clone();
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = watch::channel(None);
        slots.insert(
            key.to_string(),
            Slot {
                id,
                rx: rx.clone(),
            },
        );
        drop(slots);
        let hub = Arc::clone(self);
        let owned = key.to_string();
        tokio::spawn(async move {
            let value = Arc::new(make().await);
            let _ = tx.send(Some(Arc::clone(&value)));
            let mut slots = hub
                .slots
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if slots.get(&owned).is_some_and(|slot| slot.id == id) {
                slots.remove(&owned);
            }
        });
        rx
    }

    pub async fn join<F, Fut>(self: &Arc<Self>, key: &str, make: F) -> Option<Arc<T>>
    where
        F: FnOnce() -> Fut + Send + 'static,
        Fut: Future<Output = T> + Send + 'static,
    {
        let mut rx = self.subscribe(key, make);
        wait_value(&mut rx).await
    }

    pub async fn join_timeout<F, Fut>(
        self: &Arc<Self>,
        key: &str,
        make: F,
        budget: Duration,
    ) -> Waited<T>
    where
        F: FnOnce() -> Fut + Send + 'static,
        Fut: Future<Output = T> + Send + 'static,
    {
        let mut rx = self.subscribe(key, make);
        match tokio::time::timeout(budget, wait_value(&mut rx)).await {
            Ok(Some(value)) => Waited::Ready(value),
            _ => Waited::Pending,
        }
    }
}

async fn wait_value<T>(rx: &mut watch::Receiver<Option<Arc<T>>>) -> Option<Arc<T>> {
    loop {
        if let Some(value) = rx.borrow().clone() {
            return Some(value);
        }
        if rx.changed().await.is_err() {
            return None;
        }
    }
}

tokio::task_local! {
    static NOTE: RefCell<Option<String>>;
    static LOCAL: ();
    static FRESH: Cell<bool>;
}

pub async fn scoped<F: Future>(future: F) -> F::Output {
    NOTE.scope(
        RefCell::new(None),
        FRESH.scope(Cell::new(false), future),
    )
    .await
}

pub async fn local_only<F: Future>(future: F) -> F::Output {
    LOCAL.scope((), future).await
}

pub fn is_local_only() -> bool {
    LOCAL.try_with(|_| ()).is_ok()
}

pub fn claim_fresh() -> bool {
    FRESH.try_with(|done| !done.replace(true)).unwrap_or(true)
}

pub fn set_note(message: &str) {
    let _ = NOTE.try_with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            *slot = Some(message.to_string());
        }
    });
}

pub fn take_note() -> Option<String> {
    NOTE.try_with(|slot| slot.borrow_mut().take())
        .ok()
        .flatten()
}

pub fn attach(out: Outgoing) -> Outgoing {
    match take_note() {
        Some(note) => out.text(format!("\n\n> {note}")),
        None => out,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::time::Instant;

    use super::*;

    fn entry(interval: i64) -> ProbeEntry {
        ProbeEntry { at: 100, interval }
    }

    #[test]
    fn unchanged_probe_never_holds_back_a_post_cooldown_query() {
        assert_eq!(next_probe_interval(None, ProbeKind::Unchanged), 0);
        assert_eq!(next_probe_interval(Some(entry(300)), ProbeKind::Unchanged), 0);
        assert_eq!(next_probe_interval(Some(entry(300)), ProbeKind::Changed), 0);
        let check = FreshCheck {
            enabled: true,
            last_sync_at: 1_000,
            now: 1_061,
            interval: 60,
            probe: Some(ProbeEntry {
                at: 1_060,
                interval: 0,
            }),
            budget_ms: 3_500,
        };
        assert!(check.due(), "冷却已过时未变化探针不得继续挡住查询");
    }

    #[test]
    fn failure_never_triggers_a_long_probe_backoff() {
        for previous in [None, Some(entry(10)), Some(entry(300))] {
            let next = next_probe_interval(previous, ProbeKind::Failed);
            assert_eq!(next, PROBE_FAIL_SECONDS);
            assert!(
                next <= 15,
                "失败后的重试保护必须很短，绝不能退避到分钟级: {next}"
            );
        }
    }

    #[test]
    fn unknown_timestamp_or_changed_object_forces_a_pull() {
        assert!(should_pull("", 0, "", 0));
        assert!(should_pull("latest", 0, "", 0));
        assert!(should_pull("", 1_700_000_000, "old", 1_700_000_000));
        assert!(should_pull("latest", 1_700_000_000, "old", 1_700_000_000));
        assert!(should_pull("latest", 1_700_000_010, "latest", 1_700_000_000));
        assert!(!should_pull("latest", 1_700_000_000, "latest", 1_700_000_000));
    }

    #[test]
    fn stale_archive_only_applies_to_the_same_object() {
        assert!(is_stale_archive("obj", 1_000, "obj", 999));
        assert!(!is_stale_archive("obj", 1_000, "obj", 1_000));
        assert!(!is_stale_archive("obj", 1_000, "obj", 1_001));
        assert!(!is_stale_archive("obj", 1_000, "other", 1));
        assert!(!is_stale_archive("", 1_000, "obj", 1));
        assert!(!is_stale_archive("obj", 0, "obj", 1));
        assert!(!is_stale_archive("obj", 1_000, "obj", 0));
    }

    #[test]
    fn explicit_cooldown_is_short_and_visible() {
        assert_eq!(explicit_wait(None, 1_000, EXPLICIT_COOLDOWN_SECONDS), 0);
        assert_eq!(explicit_wait(Some(1_000), 1_002, 8), 6);
        assert_eq!(explicit_wait(Some(1_000), 1_008, 8), 0);
        assert_eq!(explicit_wait(Some(1_000), 1_100, 8), 0);
        assert!(
            explicit_wait(Some(1_000), 1_000, EXPLICIT_COOLDOWN_SECONDS) <= 10,
            "显式更新冷却必须远短于自动冷却"
        );
    }

    #[test]
    fn explicit_update_is_never_swallowed_by_the_auto_interval() {
        let now = 10_000;
        let last_sync = now - 5;
        assert!(auto_wait(last_sync, now, 60) > 0, "自动查询仍受 60s 冷却保护");
        assert_eq!(
            explicit_wait(Some(now - 20), now, EXPLICIT_COOLDOWN_SECONDS),
            0,
            "显式更新只受极短防连点冷却限制，不被自动冷却吞掉"
        );
        assert_eq!(auto_wait(0, now, 60), 0, "从未同步过的账号不受自动冷却");
    }

    struct MockRemote {
        last_sync_at: Mutex<i64>,
        score: Mutex<i64>,
        pulls: AtomicUsize,
        fail: AtomicBool,
    }

    impl MockRemote {
        fn new(last_sync_at: i64, score: i64) -> Self {
            Self {
                last_sync_at: Mutex::new(last_sync_at),
                score: Mutex::new(score),
                pulls: AtomicUsize::new(0),
                fail: AtomicBool::new(false),
            }
        }

        fn last_sync_at(&self) -> i64 {
            *self
                .last_sync_at
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
        }

        fn score(&self) -> i64 {
            *self
                .score
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
        }

        fn commit(&self, now: i64, score: i64) {
            *self
                .last_sync_at
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = now;
            *self
                .score
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = score;
        }
    }

    fn check_at(
        remote: &MockRemote,
        now: i64,
        probe: Option<ProbeEntry>,
        budget_ms: i64,
    ) -> FreshCheck {
        FreshCheck {
            enabled: true,
            last_sync_at: remote.last_sync_at(),
            now,
            interval: 60,
            probe,
            budget_ms,
        }
    }

    #[tokio::test]
    async fn post_cooldown_b30_b50_query_waits_for_pull_and_returns_new_score() {
        let flights = Arc::new(Singleflight::new());
        let remote = Arc::new(MockRemote::new(1_000, 90));
        let check = check_at(&remote, 1_061, None, 3_500);
        let state = Arc::clone(&remote);
        let outcome = auto_sync(&flights, "u-board", check, move || {
            let state = Arc::clone(&state);
            async move {
                state.pulls.fetch_add(1, Ordering::SeqCst);
                tokio::time::sleep(Duration::from_millis(25)).await;
                state.commit(1_061, 98);
                Ok::<i64, SyncFailure>(98)
            }
        })
        .await;
        let AutoOutcome::Done(result) = outcome else {
            panic!("过冷却后必须等待拉取落库完成");
        };
        assert_eq!(result.as_ref().clone(), Ok(98));
        assert_eq!(remote.pulls.load(Ordering::SeqCst), 1);
        assert_eq!(remote.score(), 98, "下游读取的必须是落库后的新成绩");
        assert_eq!(remote.last_sync_at(), 1_061);
    }

    #[tokio::test]
    async fn cooldown_period_reads_local_scores_without_touching_taptap() {
        let flights = Arc::new(Singleflight::new());
        let remote = Arc::new(MockRemote::new(1_040, 90));
        let check = check_at(&remote, 1_060, None, 3_500);
        let state = Arc::clone(&remote);
        let outcome = auto_sync(&flights, "u-board", check, move || {
            let state = Arc::clone(&state);
            async move {
                state.pulls.fetch_add(1, Ordering::SeqCst);
                Ok::<i64, SyncFailure>(98)
            }
        })
        .await;
        assert!(matches!(outcome, AutoOutcome::Skipped));
        assert_eq!(remote.pulls.load(Ordering::SeqCst), 0);
        assert_eq!(remote.score(), 90);
        assert_eq!(flights.inflight(), 0);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn same_user_concurrent_board_queries_share_one_post_cooldown_pull() {
        let flights = Arc::new(Singleflight::new());
        let remote = Arc::new(MockRemote::new(1_000, 90));
        let barrier = Arc::new(tokio::sync::Barrier::new(2));
        let mut tasks = Vec::new();
        for _ in 0..2 {
            let flights = Arc::clone(&flights);
            let remote = Arc::clone(&remote);
            let barrier = Arc::clone(&barrier);
            tasks.push(tokio::spawn(async move {
                barrier.wait().await;
                let check = check_at(&remote, 1_061, None, 3_500);
                let state = Arc::clone(&remote);
                let outcome = auto_sync(&flights, "u-board", check, move || {
                    let state = Arc::clone(&state);
                    async move {
                        state.pulls.fetch_add(1, Ordering::SeqCst);
                        tokio::time::sleep(Duration::from_millis(40)).await;
                        state.commit(1_061, 98);
                        Ok::<i64, SyncFailure>(98)
                    }
                })
                .await;
                let AutoOutcome::Done(result) = outcome else {
                    return None;
                };
                Some((result.as_ref().clone(), remote.score()))
            }));
        }
        for task in tasks {
            let Some((result, score)) = task.await.expect("查询不得 panic") else {
                panic!("并发查询必须共同等到拉取完成");
            };
            assert_eq!(result, Ok(98));
            assert_eq!(score, 98);
        }
        assert_eq!(remote.pulls.load(Ordering::SeqCst), 1);
        assert_eq!(flights.inflight(), 0);
    }

    #[tokio::test]
    async fn failed_pull_degrades_to_local_and_only_backs_off_briefly() {
        let flights = Arc::new(Singleflight::new());
        let remote = Arc::new(MockRemote::new(1_000, 90));
        remote.fail.store(true, Ordering::SeqCst);
        let check = check_at(&remote, 1_061, None, 3_500);
        let state = Arc::clone(&remote);
        let outcome = auto_sync(&flights, "u-board", check, move || {
            let state = Arc::clone(&state);
            async move {
                state.pulls.fetch_add(1, Ordering::SeqCst);
                tokio::time::sleep(Duration::from_millis(20)).await;
                if state.fail.load(Ordering::SeqCst) {
                    return Err(SyncFailure::Network);
                }
                state.commit(1_073, 98);
                Ok(98)
            }
        })
        .await;
        let AutoOutcome::Done(result) = outcome else {
            panic!("失败也要返回可降级的结果");
        };
        assert_eq!(result.as_ref().clone(), Err(SyncFailure::Network));
        assert_eq!(remote.score(), 90);
        assert_eq!(remote.last_sync_at(), 1_000, "失败不得写入成功冷却时间");
        let failed_interval = next_probe_interval(None, ProbeKind::Failed);
        let backoff = Some(ProbeEntry {
            at: 1_061,
            interval: failed_interval,
        });
        let state = Arc::clone(&remote);
        let skipped = auto_sync(
            &flights,
            "u-board",
            check_at(&remote, 1_062, backoff, 3_500),
            move || {
                let state = Arc::clone(&state);
                async move {
                    state.pulls.fetch_add(1, Ordering::SeqCst);
                    Ok(98)
                }
            },
        )
        .await;
        assert!(matches!(skipped, AutoOutcome::Skipped));
        assert_eq!(remote.pulls.load(Ordering::SeqCst), 1);
        remote.fail.store(false, Ordering::SeqCst);
        let state = Arc::clone(&remote);
        let retried = auto_sync(
            &flights,
            "u-board",
            check_at(&remote, 1_073, backoff, 3_500),
            move || {
                let state = Arc::clone(&state);
                async move {
                    state.pulls.fetch_add(1, Ordering::SeqCst);
                    if state.fail.load(Ordering::SeqCst) {
                        return Err(SyncFailure::Network);
                    }
                    state.commit(1_073, 98);
                    Ok(98)
                }
            },
        )
        .await;
        let AutoOutcome::Done(result) = retried else {
            panic!("短退避结束必须允许重试");
        };
        assert_eq!(result.as_ref().clone(), Ok(98));
        assert_eq!(remote.score(), 98);
        assert_eq!(remote.pulls.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn failures_surface_a_visible_hint_instead_of_being_swallowed() {
        assert_eq!(SyncFailure::from_kind(Kind::TokenInvalid, "x"), SyncFailure::Token);
        assert_eq!(SyncFailure::from_kind(Kind::SessionExpired, "x"), SyncFailure::Session);
        assert_eq!(SyncFailure::from_kind(Kind::RateLimited, "x"), SyncFailure::RateLimited);
        assert_eq!(SyncFailure::from_kind(Kind::Timeout, "x"), SyncFailure::Network);
        assert_eq!(SyncFailure::from_kind(Kind::Network, "x"), SyncFailure::Network);
        assert!(SyncFailure::Token.hint().contains("/p bind"));
        assert!(SyncFailure::Session.hint().contains("/p login"));
        assert!(SyncFailure::Network.hint().contains("当前展示上次同步数据"));
        assert!(SyncFailure::RateLimited.hint().contains("当前展示上次同步数据"));
        assert!(SyncFailure::Stale.hint().contains("本地数据未改动"));
        assert!(SyncFailure::Other(String::from("db down")).hint().contains("db down"));
    }

    #[tokio::test]
    async fn concurrent_joiners_share_one_job() {
        let hub: Arc<Singleflight<usize>> = Arc::new(Singleflight::new());
        let calls = Arc::new(AtomicUsize::new(0));
        let mut tasks = Vec::new();
        for _ in 0..8 {
            let hub = Arc::clone(&hub);
            let calls = Arc::clone(&calls);
            tasks.push(tokio::spawn(async move {
                hub.join("u1", move || async move {
                    calls.fetch_add(1, Ordering::SeqCst);
                    tokio::time::sleep(Duration::from_millis(40)).await;
                    7usize
                })
                .await
            }));
        }
        for task in tasks {
            let value = task.await.expect("任务不得 panic").expect("必须拿到结果");
            assert_eq!(*value, 7);
        }
        assert_eq!(calls.load(Ordering::SeqCst), 1, "8 个并发只允许一次真实拉取");
        assert_eq!(hub.inflight(), 0, "完成后单飞表必须自动清理");
    }

    #[tokio::test]
    async fn slow_job_returns_pending_and_keeps_running_in_background() {
        let hub: Arc<Singleflight<usize>> = Arc::new(Singleflight::new());
        let calls = Arc::new(AtomicUsize::new(0));
        let started = Instant::now();
        let waited = {
            let hub = Arc::clone(&hub);
            let calls = Arc::clone(&calls);
            hub.join_timeout(
                "u2",
                move || async move {
                    calls.fetch_add(1, Ordering::SeqCst);
                    tokio::time::sleep(Duration::from_millis(250)).await;
                    42usize
                },
                Duration::from_millis(20),
            )
            .await
        };
        assert!(matches!(waited, Waited::Pending));
        assert!(
            started.elapsed() < Duration::from_millis(200),
            "调用方必须在等待预算内立刻返回"
        );
        assert_eq!(hub.inflight(), 1, "后台任务仍在途");
        tokio::time::sleep(Duration::from_millis(320)).await;
        assert_eq!(calls.load(Ordering::SeqCst), 1, "后台任务不得被取消");
        assert_eq!(hub.inflight(), 0, "后台完成后自动清理条目");
    }

    #[tokio::test]
    async fn failed_job_is_shared_and_slot_is_reusable_afterwards() {
        let hub: Arc<Singleflight<Result<usize, String>>> = Arc::new(Singleflight::new());
        let calls = Arc::new(AtomicUsize::new(0));
        let mut tasks = Vec::new();
        for _ in 0..6 {
            let hub = Arc::clone(&hub);
            let calls = Arc::clone(&calls);
            tasks.push(tokio::spawn(async move {
                hub.join("u3", move || async move {
                    calls.fetch_add(1, Ordering::SeqCst);
                    tokio::time::sleep(Duration::from_millis(30)).await;
                    Err(String::from("token 失效"))
                })
                .await
            }));
        }
        for task in tasks {
            let value = task.await.expect("任务不得 panic").expect("必须拿到结果");
            assert_eq!(value.as_ref().clone().err().as_deref(), Some("token 失效"));
        }
        assert_eq!(calls.load(Ordering::SeqCst), 1, "失败结果同样只拉一次");
        let again = hub
            .join("u3", {
                let calls = Arc::clone(&calls);
                move || async move {
                    calls.fetch_add(1, Ordering::SeqCst);
                    Ok(9usize)
                }
            })
            .await
            .expect("新任务");
        assert_eq!(*again, Ok(9usize));
        assert_eq!(calls.load(Ordering::SeqCst), 2, "完成后允许重新发起");
    }

    #[tokio::test]
    async fn note_is_first_wins_and_only_visible_inside_scope() {
        set_note("外层没有作用域时必须被忽略");
        assert!(take_note().is_none());
        let text = scoped(async {
            set_note("第一条");
            set_note("第二条");
            let out = Outgoing::new(aurorix_plugin::ReplyKind::Handler, String::from("正文"));
            attach(out)
        })
        .await;
        let joined = format!("{:?}", text.parts);
        assert!(joined.contains("第一条"));
        assert!(!joined.contains("第二条"));
    }
}
