use std::sync::Arc;
use std::time::Duration;

use futures_util::stream::{self, StreamExt};
use tokio::sync::Notify;

use crate::backend::phi::{HistoryArchive, PhiError};
use crate::model::Binding;
use crate::repo::{HistoryJob, Repo};
use crate::service::{now_seconds, PhigrosService};

pub const HISTORY_BUDGET: Duration = Duration::from_secs(25);

pub const POLL: Duration = Duration::from_secs(30);

pub const FLOOR: Duration = Duration::from_secs(1);

pub const BATCH: i64 = 16;

pub const HISTORY_CONCURRENCY: usize = 4;

pub const EMPTY_RETRY: i64 = 24 * 3600;

pub const HISTORY_REFRESH_SECONDS: i64 = 12 * 3600;

pub const BACKOFF: [i64; 5] = [60, 300, 1800, 7200, 21_600];

pub fn backoff_after(attempts: i64) -> i64 {
    if attempts < 1 {
        return BACKOFF[0];
    }
    let index = (attempts as usize).min(BACKOFF.len()) - 1;
    BACKOFF[index]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Rearm,
    Defer,
    Pause,
}

fn verdict(error: PhiError) -> Verdict {
    match error {
        PhiError::NoHistory | PhiError::Offline => Verdict::Rearm,
        PhiError::Unavailable => Verdict::Defer,
        PhiError::InvalidToken => Verdict::Pause,
    }
}

fn scheduled(mut job: HistoryJob) -> HistoryJob {
    job.pending = true;
    job.paused = false;
    job.next_at = 0;
    job.attempts = 0;
    job.error.clear();
    job
}

pub fn plan_schedule(job: Option<HistoryJob>, fresh: bool, now: i64) -> Option<HistoryJob> {
    let Some(job) = job else {
        return Some(scheduled(HistoryJob::default()));
    };
    if fresh {
        return Some(scheduled(job));
    }
    if job.paused || job.pending {
        return None;
    }
    if job.synced_at > 0 && now - job.synced_at < HISTORY_REFRESH_SECONDS {
        return None;
    }
    Some(scheduled(job))
}

#[derive(Default)]
pub struct Worker {
    wake: Notify,
}

impl Worker {
    pub fn poke(&self) {
        self.wake.notify_one();
    }

    pub async fn wait(&self, span: Duration) {
        tokio::select! {
            _ = self.wake.notified() => {}
            _ = tokio::time::sleep(span) => {}
        }
    }
}

pub fn spawn(service: Arc<PhigrosService>) {
    tokio::spawn(async move {
        run(service).await;
    });
}

async fn run(service: Arc<PhigrosService>) {
    loop {
        let wait = round(&service).await;
        service.history_worker().wait(wait).await;
    }
}

async fn round(service: &Arc<PhigrosService>) -> Duration {
    let repo = service.repo();
    let Ok(jobs) = repo.due_history_jobs(now_seconds(), BATCH).await else {
        return POLL;
    };
    let drained = jobs.len() as i64 == BATCH;
    stream::iter(jobs)
        .for_each_concurrent(HISTORY_CONCURRENCY, |job| async move {
            one(service, &job).await;
        })
        .await;
    if drained {
        FLOOR
    } else {
        POLL
    }
}

async fn one(service: &Arc<PhigrosService>, job: &HistoryJob) {
    let repo = service.repo();
    let binding = match repo.binding(&job.user_id).await {
        Ok(Some(binding)) => binding,
        Ok(None) => return finish(&repo, &job.user_id).await,
        Err(error) => {
            crate::backend::error::warn(
                "历史补拉读取绑定失败",
                &[("user", job.user_id.clone()), ("detail", error.detail())],
            );
            return defer(&repo, job).await;
        }
    };
    if binding.token.is_empty() {
        return finish(&repo, &job.user_id).await;
    }
    let archive = match tokio::time::timeout(
        HISTORY_BUDGET,
        service.phi().history(&binding.token),
    )
    .await
    {
        Ok(Ok(archive)) => archive,
        Ok(Err(error)) => return settle(&repo, job, error).await,
        Err(_) => return defer(&repo, job).await,
    };
    crate::cache::history_commits()
        .get_with(job.user_id.clone(), commit(&repo, job, &binding, &archive))
        .await;
}

async fn commit(repo: &Repo, job: &HistoryJob, binding: &Binding, archive: &HistoryArchive) {
    let current = match repo.binding(&job.user_id).await {
        Ok(Some(current)) => current,
        Ok(None) => return,
        Err(error) => {
            crate::backend::error::warn(
                "历史补拉读取绑定失败",
                &[("user", job.user_id.clone()), ("detail", error.detail())],
            );
            return defer(repo, job).await;
        }
    };
    if current.token != binding.token {
        return;
    }
    if let Err(error) = repo
        .adopt_snapshots(&job.user_id, &current.object_id)
        .await
    {
        crate::backend::error::warn(
            "历史快照接管失败",
            &[("user", job.user_id.clone()), ("detail", error.detail())],
        );
        return defer(repo, job).await;
    }
    if repo
        .import_history(&job.user_id, &archive.points, &archive.events)
        .await
        .is_err()
    {
        return defer(repo, job).await;
    }
    if archive.is_empty() {
        return rearm(repo, job).await;
    }
    finish(repo, &job.user_id).await;
}

async fn settle(repo: &Repo, job: &HistoryJob, error: PhiError) {
    match verdict(error) {
        Verdict::Rearm => rearm(repo, job).await,
        Verdict::Defer => defer(repo, job).await,
        Verdict::Pause => pause(repo, job).await,
    }
}

async fn pause(repo: &Repo, job: &HistoryJob) {
    let mut next = job.clone();
    next.pending = false;
    next.paused = true;
    next.next_at = 0;
    next.error = String::from("phib19 凭据已失效，等待重新 /p bind");
    let _ = repo.put_history_job(&next).await;
}

async fn defer(repo: &Repo, job: &HistoryJob) {
    let attempts = job.attempts + 1;
    let mut next = job.clone();
    next.pending = true;
    next.paused = false;
    next.attempts = attempts;
    next.next_at = now_seconds() + backoff_after(attempts);
    let _ = repo.put_history_job(&next).await;
}

async fn rearm(repo: &Repo, job: &HistoryJob) {
    let mut next = job.clone();
    next.pending = true;
    next.paused = false;
    next.attempts = 0;
    next.next_at = now_seconds() + EMPTY_RETRY;
    let _ = repo.put_history_job(&next).await;
}

async fn finish(repo: &Repo, user_id: &str) {
    let mut job = repo.history_job(user_id).await.ok().flatten().unwrap_or_default();
    job.user_id = user_id.to_string();
    job.pending = false;
    job.paused = false;
    job.next_at = 0;
    job.synced_at = now_seconds();
    job.error.clear();
    let _ = repo.put_history_job(&job).await;
}

pub async fn schedule(repo: &Repo, user_id: &str, fresh: bool) {
    let current = repo.history_job(user_id).await.ok().flatten();
    let Some(mut next) = plan_schedule(current, fresh, now_seconds()) else {
        return;
    };
    next.user_id = user_id.to_string();
    if repo.put_history_job(&next).await.is_err() {
        crate::backend::error::warn("历史队列写入失败", &[("user", user_id.to_string())]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_walks_the_table_and_stays_on_the_last_step() {
        assert_eq!(backoff_after(0), 60);
        assert_eq!(backoff_after(1), 60);
        assert_eq!(backoff_after(2), 300);
        assert_eq!(backoff_after(3), 1800);
        assert_eq!(backoff_after(4), 7200);
        assert_eq!(backoff_after(5), 21_600);
        assert_eq!(backoff_after(6), 21_600);
        assert_eq!(backoff_after(500), 21_600);
    }

    #[test]
    fn invalid_token_pauses_instead_of_spinning() {
        assert_eq!(verdict(PhiError::NoHistory), Verdict::Rearm);
        assert_eq!(verdict(PhiError::Offline), Verdict::Rearm);
        assert_eq!(verdict(PhiError::Unavailable), Verdict::Defer);
        assert_eq!(verdict(PhiError::InvalidToken), Verdict::Pause);
        assert_eq!(EMPTY_RETRY, 86_400);
    }

    #[test]
    fn schedule_keeps_backoff_and_only_refreshes_after_the_long_cycle() {
        let now = 1_000_000;
        let first = plan_schedule(None, false, now).expect("新用户必须排入队列");
        assert!(first.pending && !first.paused && first.next_at == 0 && first.attempts == 0);
        let backing_off = HistoryJob {
            user_id: String::from("u"),
            pending: true,
            attempts: 3,
            next_at: now + 1800,
            ..HistoryJob::default()
        };
        assert!(
            plan_schedule(Some(backing_off.clone()), false, now).is_none(),
            "退避中的任务不得被常规同步重置 next_at"
        );
        let woken = plan_schedule(Some(backing_off), true, now).expect("重新绑定必须立刻唤醒");
        assert!(woken.pending && woken.next_at == 0 && woken.attempts == 0);
        let paused = HistoryJob {
            user_id: String::from("u"),
            paused: true,
            error: String::from("phib19 凭据已失效"),
            ..HistoryJob::default()
        };
        assert!(
            plan_schedule(Some(paused.clone()), false, now).is_none(),
            "暂停的任务不得被常规同步唤醒"
        );
        let awake = plan_schedule(Some(paused), true, now).expect("重新绑定要能唤醒暂停任务");
        assert!(awake.pending && !awake.paused && awake.error.is_empty());
        let synced = HistoryJob {
            user_id: String::from("u"),
            synced_at: now - 3600,
            ..HistoryJob::default()
        };
        assert!(
            plan_schedule(Some(synced.clone()), false, now).is_none(),
            "已同步 12h 内不得重复拉整份历史"
        );
        assert!(
            plan_schedule(Some(synced), false, now + HISTORY_REFRESH_SECONDS).is_some(),
            "超过 12h 才重新对账"
        );
    }

    #[test]
    fn budgets_match_the_go_worker() {
        assert_eq!(HISTORY_BUDGET, Duration::from_secs(25));
        assert_eq!(BATCH, 16);
        assert_eq!(FLOOR, Duration::from_secs(1));
        assert_eq!(HISTORY_CONCURRENCY, 4);
    }
}
