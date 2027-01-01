use std::hash::Hash;
use std::sync::OnceLock;
use std::time::Duration;

use moka::future::Cache;

use crate::backend::taptap::DeviceLogin;
use crate::cmd_games::{Game, Round};
use crate::service::ProbeEntry;
pub const LOGIN_CAPACITY: u64 = 4_096;

pub const LOGIN_TTL: Duration = Duration::from_secs(15 * 60);

pub const PROBE_CAPACITY: u64 = 8_192;

pub const PROBE_IDLE: Duration = Duration::from_secs(30 * 60);

pub const ROUND_CAPACITY: u64 = 512;

pub const ROUND_IDLE: Duration = Duration::from_secs(30 * 60);

pub const VIDEO_HITS_CAPACITY: u64 = 8_192;

pub const VIDEO_HITS_IDLE: Duration = Duration::from_secs(10 * 60);

pub const HISTORY_CAPACITY: u64 = 4_096;

pub const HISTORY_FLIGHT: Duration = Duration::from_secs(1);

pub const EXPLICIT_CAPACITY: u64 = 4_096;

pub const EXPLICIT_IDLE: Duration = Duration::from_secs(30 * 60);

pub const RELOAD_CAPACITY: u64 = 1;

pub const RELOAD_FLIGHT: Duration = Duration::from_secs(1);

pub const RELOAD_KEY: &str = "catalog";

pub const ALIASES_KEY: &str = "aliases";

fn bounded<K, V>(capacity: u64, idle: Duration) -> Cache<K, V>
where
    K: Hash + Eq + Send + Sync + 'static,
    V: Clone + Send + Sync + 'static,
{
    Cache::builder()
        .max_capacity(capacity)
        .time_to_idle(idle)
        .build()
}

fn slot<K, V, F>(cell: &'static OnceLock<Cache<K, V>>, build: F) -> &'static Cache<K, V>
where
    K: Hash + Eq + Send + Sync + 'static,
    V: Clone + Send + Sync + 'static,
    F: FnOnce() -> Cache<K, V>,
{
    cell.get_or_init(build)
}

pub fn logins() -> &'static Cache<String, DeviceLogin> {
    static CELL: OnceLock<Cache<String, DeviceLogin>> = OnceLock::new();
    slot(&CELL, || {
        Cache::builder()
            .max_capacity(LOGIN_CAPACITY)
            .time_to_live(LOGIN_TTL)
            .build()
    })
}

pub fn probes() -> &'static Cache<String, ProbeEntry> {
    static CELL: OnceLock<Cache<String, ProbeEntry>> = OnceLock::new();
    slot(&CELL, || bounded(PROBE_CAPACITY, PROBE_IDLE))
}

pub fn rounds(game: Game) -> &'static Cache<String, Round> {
    static GUESS: OnceLock<Cache<String, Round>> = OnceLock::new();
    static LETTER: OnceLock<Cache<String, Round>> = OnceLock::new();
    static CLIP: OnceLock<Cache<String, Round>> = OnceLock::new();
    match game {
        Game::Guess => slot(&GUESS, || bounded(ROUND_CAPACITY, ROUND_IDLE)),
        Game::Letter => slot(&LETTER, || bounded(ROUND_CAPACITY, ROUND_IDLE)),
        Game::Clip => slot(&CLIP, || bounded(ROUND_CAPACITY, ROUND_IDLE)),
    }
}

pub fn video_hits() -> &'static Cache<String, Vec<i64>> {
    static CELL: OnceLock<Cache<String, Vec<i64>>> = OnceLock::new();
    slot(&CELL, || bounded(VIDEO_HITS_CAPACITY, VIDEO_HITS_IDLE))
}

pub fn history_commits() -> &'static Cache<String, ()> {
    static CELL: OnceLock<Cache<String, ()>> = OnceLock::new();
    slot(&CELL, || {
        Cache::builder()
            .max_capacity(HISTORY_CAPACITY)
            .time_to_live(HISTORY_FLIGHT)
            .build()
    })
}
pub fn explicit_updates() -> &'static Cache<String, i64> {
    static CELL: OnceLock<Cache<String, i64>> = OnceLock::new();
    slot(&CELL, || bounded(EXPLICIT_CAPACITY, EXPLICIT_IDLE))
}

pub async fn forget_user(user_id: &str) {
    probes().invalidate(user_id).await;
    history_commits().invalidate(user_id).await;
    explicit_updates().invalidate(user_id).await;
}

pub fn reloads() -> &'static Cache<&'static str, u64> {
    static CELL: OnceLock<Cache<&'static str, u64>> = OnceLock::new();
    slot(&CELL, || {
        Cache::builder()
            .max_capacity(RELOAD_CAPACITY)
            .time_to_live(RELOAD_FLIGHT)
            .build()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DROPPED: &str = "phg-test-forget-dropped";
    const KEPT: &str = "phg-test-forget-kept";

    #[tokio::test]
    async fn forget_user_drops_probe_and_history_slots() {
        probes()
            .insert(String::from(KEPT), ProbeEntry { at: 1, interval: 10 })
            .await;
        history_commits().insert(String::from(KEPT), ()).await;
        probes()
            .insert(
                String::from(DROPPED),
                ProbeEntry {
                    at: 2,
                    interval: 20,
                },
            )
            .await;
        history_commits().insert(String::from(DROPPED), ()).await;
        explicit_updates().insert(String::from(DROPPED), 1).await;
        explicit_updates().insert(String::from(KEPT), 2).await;

        forget_user(DROPPED).await;

        assert!(probes().get(DROPPED).await.is_none());
        assert!(history_commits().get(DROPPED).await.is_none());
        assert!(explicit_updates().get(DROPPED).await.is_none());
        assert!(probes().get(KEPT).await.is_some());
        assert!(history_commits().get(KEPT).await.is_some());
        assert_eq!(explicit_updates().get(KEPT).await, Some(2));
    }
}
