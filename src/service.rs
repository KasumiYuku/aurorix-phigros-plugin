use std::collections::HashMap;
use std::fmt::{Debug, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use arc_swap::Guard;
use aurorix_db::PluginDb;
use aurorix_plugin::{Attachment, Outgoing, PluginAssets, RenderCard, ReplyKind};
use aurorix_render::{CanvasKit, RenderContext};
use aurorix_template::{Arg, Args};

use crate::backend::client::{FetchedSave, SaveClient};
use crate::backend::phi;
use crate::backend::savefile::{self, SongLimits};
use crate::backend::taptap::{DeviceFlow, DeviceLogin};
use crate::bundle::{CatalogBundle, CatalogSnapshot};
use crate::cards::player::Player;
use crate::domain::catalog::Catalog;
use crate::domain::{best, rks};
use crate::entity_index::EntityIndex;
use crate::model::{
    grade_of, Binding, Counters, Difficulty, PlayRecord, Profile, Progress, Scored, Server, Summary,
};
use crate::repo::{
    LeaderBoard, LeaderRow, LeaderWindow, Repo, RepoError, RksDaily, RksPoint, ScoreEvent,
    Snapshot, SyncWrite, SyncWriteOutcome,
};
use crate::settings::{Settings, SettingsStore};
use crate::sync::{self, Singleflight, SyncFailure};

pub const COMMAND_PREFIX: &str = "p";

pub const SCORE_PREFIX: &str = "p score ";

pub const SONG_PREFIX: &str = "p song ";

pub const CATALOG_FILE: &str = "../data/phi.db";

pub const SETTINGS_FILE: &str = "../data/phg_settings.json";

pub const CATALOG_NAME: &str = "phi.db";

#[derive(Clone)]
pub struct SyncReport {
    pub binding: Binding,
    pub profile: Profile,
    pub scored: Vec<Scored>,
    pub events: Vec<ScoreEvent>,
    pub first_run: bool,
    pub challenge: i32,
}

#[derive(Clone)]
pub struct JobResult {
    pub outcome: JobOutcome,
    pub forced: bool,
}

#[derive(Clone)]
pub enum JobOutcome {
    UpToDate,
    Synced(Box<SyncReport>),
    Failed(SyncFailure),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Freshness {
    Fresh,
    Synced,
    Syncing,
    Failed(SyncFailure),
}

pub enum ExplicitOutcome {
    Updated(Box<SyncReport>),
    TooSoon(i64),
    Failed(SyncFailure),
}

#[derive(Debug)]
pub enum StoreError {
    Stale,
    Message(String),
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Stale => formatter.write_str("云端存档比本地更旧，已跳过覆盖"),
            Self::Message(message) => formatter.write_str(message),
        }
    }
}

#[derive(Clone)]
struct Syncer {
    client: Arc<SaveClient>,
    repo: Repo,
    settings: Arc<SettingsStore>,
    bundle: Arc<CatalogSnapshot>,
    history: Arc<crate::history::Worker>,
}

impl Syncer {
    fn settings(&self) -> Arc<Settings> {
        self.settings.get()
    }

    fn catalog(&self) -> Arc<Catalog> {
        Arc::clone(&self.bundle.bundle().catalog)
    }

    async fn refresh(&self, user_id: &str, force: bool) -> JobResult {
        let outcome = self.refresh_inner(user_id, force).await;
        JobResult {
            outcome,
            forced: force,
        }
    }

    async fn refresh_inner(&self, user_id: &str, force: bool) -> JobOutcome {
        let binding = match self.repo.binding(user_id).await {
            Ok(Some(binding)) => binding,
            Ok(None) => {
                return JobOutcome::Failed(SyncFailure::Other(String::from("未绑定 Phigros 账号")))
            }
            Err(error) => return JobOutcome::Failed(SyncFailure::Other(repo_message(&error))),
        };
        if binding.token.is_empty() {
            return JobOutcome::Failed(SyncFailure::Token);
        }
        let settings = self.settings();
        let now = now_seconds();
        if !force {
            if sync::auto_wait(
                binding.last_sync_at,
                now,
                settings.save_min_interval_seconds,
            ) > 0
            {
                return JobOutcome::UpToDate;
            }
            if !sync::probe_due(probe_entry(user_id).await, now) {
                return JobOutcome::UpToDate;
            }
            let stamp = match self.client.probe(binding.server, &binding.token).await {
                Ok(stamp) => stamp,
                Err(error) => {
                    probe_note(user_id, now_seconds(), sync::ProbeKind::Failed).await;
                    return JobOutcome::Failed(SyncFailure::from_kind(error.kind, &error.message));
                }
            };
            if !sync::should_pull(
                &stamp.object_id,
                stamp.modified_at,
                &binding.object_id,
                binding.save_modified_at,
            ) {
                probe_note(user_id, now_seconds(), sync::ProbeKind::Unchanged).await;
                return JobOutcome::UpToDate;
            }
        }
        let fetched = match self.client.archive(binding.server, &binding.token).await {
            Ok(fetched) => fetched,
            Err(error) => {
                probe_note(user_id, now_seconds(), sync::ProbeKind::Failed).await;
                return JobOutcome::Failed(SyncFailure::from_kind(error.kind, &error.message));
            }
        };
        match self.store(&binding, &fetched).await {
            Ok(report) => {
                probe_note(user_id, now_seconds(), sync::ProbeKind::Changed).await;
                JobOutcome::Synced(Box::new(report))
            }
            Err(StoreError::Stale) => {
                probe_note(user_id, now_seconds(), sync::ProbeKind::Failed).await;
                JobOutcome::Failed(SyncFailure::Stale)
            }
            Err(StoreError::Message(message)) => {
                probe_note(user_id, now_seconds(), sync::ProbeKind::Failed).await;
                JobOutcome::Failed(SyncFailure::Other(message))
            }
        }
    }

    async fn store(
        &self,
        binding: &Binding,
        fetched: &FetchedSave,
    ) -> Result<SyncReport, StoreError> {
        let catalog = self.catalog();
        let limits = SongLimits::compute(catalog.game_version(), catalog.songs())
            .for_game_version(fetched.summary.game_version);
        savefile::validate(&fetched.archive, &fetched.summary, limits)
            .map_err(|error| StoreError::Message(format!("存档校验失败：{error}")))?;
        let archive = savefile::sanitize(&fetched.archive);
        let previous = self
            .repo
            .records(&binding.user_id)
            .await
            .map_err(|error| StoreError::Message(repo_message(&error)))?;
        let fresh = match self.repo.binding(&binding.user_id).await {
            Ok(Some(old)) => !old.token.is_empty() && old.token != binding.token,
            Ok(None) => true,
            Err(_) => false,
        };
        let scored = judge_records(&catalog, &archive.records);
        let official = fetched.summary.ranking_score;
        let computed = rks::rks(&scored);
        let card = best::board(&scored, computed, scored.len().max(1));
        let now = now_seconds();
        let mut synced = synced_binding(binding, fetched, now);
        let token = crate::token::normalize_token(&synced.token)
            .map_err(|error| StoreError::Message(error.to_string()))?
            .to_owned();
        synced.token = token;
        let object_id = crate::token::normalize_object_id(&synced.object_id)
            .map_err(|error| StoreError::Message(error.to_string()))?
            .to_owned();
        synced.object_id = object_id;
        let profile = synced_profile(&binding.user_id, fetched, computed, now);
        let first_run = previous.is_empty();
        let observed_at = match fetched.modified_at > 0 {
            true => fetched.modified_at,
            false => now,
        };
        let events = diff(catalog.as_ref(), &previous, &archive.records, observed_at);
        let persisted_events: &[ScoreEvent] = history_events(first_run, &events);
        let point = RksPoint {
            observed_at: now,
            rks: official,
            computed,
            records: card.records as i64,
            phi: card.phi.len() as i64,
            challenge: i64::from(fetched.summary.challenge_mode_rank),
        };
        let daily = RksDaily {
            day: now / 86_400,
            observed_at: now,
            rks: official,
            records: point.records,
            phi: point.phi,
            challenge: point.challenge,
        };
        let snapshot = Snapshot {
            owner: binding.user_id.clone(),
            observed_at: now,
            account: fetched.object_id.clone(),
            session: String::new(),
            nickname: synced.nickname.clone(),
            rks: official,
            challenge: point.challenge,
            phi: point.phi,
            payload: payload_of(&scored, computed),
        };
        let secrets = [synced.token.as_str(), synced.object_id.as_str()];
        let write = SyncWrite {
            binding: &synced,
            profile: &profile,
            records: &archive.records,
            events: persisted_events,
            point: &point,
            daily: &daily,
            snapshot: &snapshot,
        };
        let moved = match self.repo.write_sync(&write).await {
            Ok(SyncWriteOutcome::Written { moved }) => moved,
            Ok(SyncWriteOutcome::Stale) => return Err(StoreError::Stale),
            Err(error) => return Err(StoreError::Message(repo_message_secret(&error, &secrets))),
        };
        forget_bindings(&synced.user_id, &moved, &synced.token).await;
        crate::history::schedule(&self.repo, &binding.user_id, fresh).await;
        self.history.poke();
        Ok(SyncReport {
            binding: synced,
            profile,
            scored,
            events,
            first_run,
            challenge: fetched.summary.challenge_mode_rank,
        })
    }
}

pub struct PhigrosService {
    bundle: Arc<CatalogSnapshot>,
    assets: Arc<PluginAssets>,
    context: Arc<RenderContext>,
    client: Arc<SaveClient>,
    flow: DeviceFlow,
    db: Arc<PluginDb>,
    settings: Arc<SettingsStore>,
    phi: Arc<phi::Source>,
    history: Arc<crate::history::Worker>,
    syncer: Arc<Syncer>,
    flights: Arc<Singleflight<JobResult>>,
}

impl PhigrosService {
    pub fn new(
        catalog: Catalog,
        assets: Arc<PluginAssets>,
        context: Arc<RenderContext>,
        client: Arc<SaveClient>,
        db: Arc<PluginDb>,
    ) -> Arc<Self> {
        let bundle = Arc::new(CatalogSnapshot::new(catalog));
        let constants: phi::Constants = {
            let bundle = Arc::clone(&bundle);
            Box::new(move |song_id: &str, difficulty: Difficulty| {
                let catalog = Arc::clone(&bundle.bundle().catalog);
                catalog.song(song_id).and_then(|song| {
                    let chart = &song.charts[difficulty.index()];
                    chart.known().then_some(chart.constant)
                })
            })
        };
        let history = Arc::new(crate::history::Worker::default());
        let syncer = Arc::new(Syncer {
            client: Arc::clone(&client),
            repo: Repo::new(db.clone()),
            settings: Arc::clone(client.settings_store()),
            bundle: Arc::clone(&bundle),
            history: Arc::clone(&history),
        });
        Arc::new(Self {
            settings: Arc::clone(client.settings_store()),
            bundle,
            assets,
            context,
            client,
            flow: DeviceFlow::new(),
            db,
            phi: Arc::new(phi::Source::new(phi::DEFAULT_BASE, constants)),
            history,
            syncer,
            flights: Arc::new(Singleflight::new()),
        })
    }

    pub fn bundle(&self) -> Guard<Arc<CatalogBundle>> {
        self.bundle.bundle()
    }

    pub fn catalog(&self) -> Arc<Catalog> {
        Arc::clone(&self.bundle().catalog)
    }

    pub fn entities(&self) -> Arc<EntityIndex> {
        Arc::clone(&self.bundle().entities)
    }

    pub async fn reload(&self) -> Result<u64, String> {
        let flights = crate::cache::reloads();
        let outcome = flights
            .try_get_with(crate::cache::RELOAD_KEY, self.rebuild_catalog())
            .await;
        flights.invalidate(crate::cache::RELOAD_KEY).await;
        outcome.map_err(|error| error.to_string())
    }

    async fn rebuild_catalog(&self) -> Result<u64, String> {
        let path = self.catalog_path();
        let entries = self.repo().all_aliases().await.unwrap_or_default();
        let rebuilt = crate::limits::offload(move || {
            Catalog::open(&path)
                .map(|catalog| catalog.with_aliases(&entries))
                .map_err(|error| format!("曲库重载失败 {}：{error}", path.display()))
        })
        .await
        .map_err(|error| format!("曲库重载任务失败：{error}"))??;
        Ok(self.bundle.store(rebuilt))
    }

    pub fn catalog_path(&self) -> PathBuf {
        resolve_catalog_path(self.root(), &self.settings())
    }

    pub fn root(&self) -> &Path {
        self.assets.root()
    }

    pub fn assets(&self) -> &Arc<PluginAssets> {
        &self.assets
    }

    pub fn context(&self) -> &RenderContext {
        self.apply_runtime_settings();
        &self.context
    }

    pub fn shared_context(&self) -> Arc<RenderContext> {
        self.apply_runtime_settings();
        Arc::clone(&self.context)
    }

    fn apply_runtime_settings(&self) {
        let settings = self.settings();
        aurorix_render::apply_settings(aurorix_render::RenderSettings {
            webp_enabled: settings.webp_enabled,
            render_budget_mb: settings.render_budget_mb.max(0) as u64,
            render_concurrency: settings.render_concurrency.max(0) as usize,
            render_queue: settings.render_queue.max(0) as usize,
        });
        aurorix_assets::set_url_cache_policy(aurorix_assets::UrlCachePolicy::new(
            settings.url_cache_seconds.max(0) as u64,
            settings.url_cache_verify,
            settings.url_cache_renewals.max(0) as u32,
            settings.url_cache_probe_percent.max(0) as u8,
        ));
    }

    pub fn client(&self) -> &SaveClient {
        &self.client
    }

    pub fn flow(&self) -> &DeviceFlow {
        &self.flow
    }

    pub fn settings(&self) -> Arc<Settings> {
        self.settings.get()
    }

    pub fn settings_store(&self) -> &Arc<SettingsStore> {
        &self.settings
    }

    pub fn phi(&self) -> &phi::Source {
        self.phi.set_online_rank(self.settings().online_rank);
        &self.phi
    }

    pub fn history_worker(&self) -> &crate::history::Worker {
        &self.history
    }

    pub fn repo(&self) -> Repo {
        Repo::new(self.db.clone())
    }

    pub async fn put_login(&self, user: &str, login: DeviceLogin) {
        crate::cache::logins().insert(user.to_string(), login).await;
    }

    pub async fn take_login(&self, user: &str) -> Option<DeviceLogin> {
        crate::cache::logins().remove(user).await
    }

    pub async fn peek_login(&self, user: &str) -> Option<DeviceLogin> {
        crate::cache::logins().get(user).await
    }

    pub fn find_songs(&self, text: &str, limit: usize) -> Vec<(String, String, String)> {
        let catalog = self.catalog();
        catalog
            .search(text, limit)
            .into_iter()
            .map(|(song, _)| (song.id.clone(), song.title.clone(), song.composer.clone()))
            .collect()
    }

    pub async fn binding(&self, user_id: &str) -> Result<Option<Binding>, String> {
        self.repo()
            .binding(user_id)
            .await
            .map_err(|error| repo_message(&error))
    }

    pub async fn profile(&self, user_id: &str) -> Result<Option<Profile>, String> {
        self.repo()
            .profile(user_id)
            .await
            .map_err(|error| repo_message(&error))
    }

    pub async fn records(&self, user_id: &str) -> Result<Vec<PlayRecord>, String> {
        self.records_local(user_id).await
    }

    async fn records_local(&self, user_id: &str) -> Result<Vec<PlayRecord>, String> {
        self.repo()
            .records(user_id)
            .await
            .map_err(|error| repo_message(&error))
    }

    pub async fn scored(&self, user_id: &str) -> Result<Vec<Scored>, String> {
        let records = self.records(user_id).await?;
        Ok(self.judge(&records))
    }

    pub async fn require_binding(&self, user_id: &str) -> Result<Binding, Box<Outgoing>> {
        match self.binding(user_id).await {
            Ok(Some(binding)) => Ok(binding),
            Ok(None) => Err(Box::new(Self::unbound())),
            Err(error) => Err(Box::new(Self::fail(error))),
        }
    }

    pub fn judge(&self, records: &[PlayRecord]) -> Vec<Scored> {
        judge_records(&self.catalog(), records)
    }

    pub fn board(&self, scored: &[Scored], official: f64, size: usize) -> crate::model::Best {
        best::board(scored, official, size)
    }

    pub async fn online_board(
        &self,
        user: &str,
        binding: &Binding,
        profile: &Profile,
        rks: f64,
        limit: i64,
    ) -> Option<LeaderBoard> {
        let me = LeaderRow {
            user_id: user.to_string(),
            nickname: binding.nickname.clone(),
            avatar: binding.avatar_key(),
            rks,
            challenge: i64::from(profile.challenge_mode_rank),
        };
        self.phi().board(&me, limit.max(0) as usize).await.ok()
    }

    pub async fn online_window(
        &self,
        user: &str,
        binding: &Binding,
        profile: &Profile,
        rks: f64,
        count: usize,
    ) -> Option<LeaderWindow> {
        let me = LeaderRow {
            user_id: user.to_string(),
            nickname: binding.nickname.clone(),
            avatar: binding.avatar_key(),
            rks,
            challenge: i64::from(profile.challenge_mode_rank),
        };
        self.phi().window_board(&me, count).await.ok()
    }

    pub fn player(
        &self,
        binding: &Binding,
        profile: Option<&Profile>,
        scored: &[Scored],
    ) -> Player {
        self.player_with_rks(binding, profile, rks::rks(scored))
    }

    pub fn player_with_rks(
        &self,
        binding: &Binding,
        profile: Option<&Profile>,
        rks: f64,
    ) -> Player {
        crate::cards::player::player_of(binding, profile, rks)
    }

    pub async fn ensure_fresh(&self, user_id: &str) -> Freshness {
        if !sync::claim_fresh() {
            return Freshness::Fresh;
        }
        let settings = self.settings();
        if !settings.fresh_enabled {
            return Freshness::Fresh;
        }
        let binding = match self.repo().binding(user_id).await {
            Ok(Some(binding)) => binding,
            _ => return Freshness::Fresh,
        };
        if binding.token.is_empty() {
            return Freshness::Fresh;
        }
        let now = now_seconds();
        let check = sync::FreshCheck {
            enabled: true,
            last_sync_at: binding.last_sync_at,
            now,
            interval: settings.save_min_interval_seconds,
            probe: probe_entry(user_id).await,
            budget_ms: settings.fresh_budget_ms,
        };
        let syncer = Arc::clone(&self.syncer);
        let owner = user_id.to_string();
        let synced_started = std::time::Instant::now();
        let waited = sync::auto_sync(&self.flights, user_id, check, move || async move {
            syncer.refresh(&owner, false).await
        })
        .await;
        let waited_tag = match &waited {
            sync::AutoOutcome::Skipped => "skipped",
            sync::AutoOutcome::Pending => "pending",
            sync::AutoOutcome::Done(_) => "done",
        };
        if waited_tag != "skipped" {
            aurorix_log::module("phigros").debug(&format!(
                "云存档同步等待 ms={} outcome={waited_tag}",
                synced_started.elapsed().as_millis()
            ));
        }
        match waited {
            sync::AutoOutcome::Skipped => Freshness::Fresh,
            sync::AutoOutcome::Pending => {
                sync::set_note(sync::HINT_SYNCING);
                Freshness::Syncing
            }
            sync::AutoOutcome::Done(result) => match &result.outcome {
                JobOutcome::UpToDate => Freshness::Fresh,
                JobOutcome::Synced(_) => Freshness::Synced,
                JobOutcome::Failed(failure) => {
                    sync::set_note(&failure.hint());
                    Freshness::Failed(failure.clone())
                }
            },
        }
    }

    pub async fn sync_explicit(&self, user_id: &str) -> ExplicitOutcome {
        let binding = match self.binding(user_id).await {
            Ok(Some(binding)) => binding,
            Ok(None) => {
                return ExplicitOutcome::Failed(SyncFailure::Other(String::from(
                    "未绑定 Phigros 账号",
                )))
            }
            Err(error) => return ExplicitOutcome::Failed(SyncFailure::Other(error)),
        };
        if binding.token.is_empty() {
            return ExplicitOutcome::Failed(SyncFailure::Token);
        }
        let now = now_seconds();
        let last = crate::cache::explicit_updates().get(user_id).await;
        let wait = sync::explicit_wait(last, now, sync::EXPLICIT_COOLDOWN_SECONDS);
        if wait > 0 {
            return ExplicitOutcome::TooSoon(wait);
        }
        let mut attempt = 0;
        loop {
            let syncer = Arc::clone(&self.syncer);
            let owner = user_id.to_string();
            let joined = self
                .flights
                .join(user_id, move || async move {
                    syncer.refresh(&owner, true).await
                })
                .await;
            let Some(result) = joined else {
                return ExplicitOutcome::Failed(SyncFailure::Other(String::from(
                    "同步任务意外中断",
                )));
            };
            match &result.outcome {
                JobOutcome::Synced(report) => {
                    crate::cache::explicit_updates()
                        .insert(user_id.to_string(), now_seconds())
                        .await;
                    return ExplicitOutcome::Updated(report.clone());
                }
                JobOutcome::Failed(failure) => return ExplicitOutcome::Failed(failure.clone()),
                JobOutcome::UpToDate => {
                    if result.forced || attempt >= 1 {
                        return ExplicitOutcome::Failed(SyncFailure::Other(String::from(
                            "没有可同步的存档",
                        )));
                    }
                    attempt += 1;
                }
            }
        }
    }

    pub async fn sync(&self, user_id: &str) -> Result<SyncReport, String> {
        match self.sync_explicit(user_id).await {
            ExplicitOutcome::Updated(report) => Ok(*report),
            ExplicitOutcome::TooSoon(seconds) => Err(format!("更新太频繁，请 {seconds} 秒后再试")),
            ExplicitOutcome::Failed(failure) => Err(failure.reason()),
        }
    }

    pub async fn store(
        &self,
        binding: &Binding,
        fetched: &FetchedSave,
    ) -> Result<SyncReport, String> {
        self.syncer
            .store(binding, fetched)
            .await
            .map_err(|error| error.to_string())
    }

    pub fn card<P>(
        &self,
        width: i32,
        height: i32,
        label: impl Into<String>,
        input: &impl Debug,
        paint: P,
    ) -> RenderCard
    where
        P: Fn(&CanvasKit<'_>) + Send + Sync + 'static,
    {
        let label = label.into();
        let request = crate::cards::card_request(width, height);
        RenderCard::new(request, label.clone(), move |kit| {
            crate::cards::with_device_scale(kit, width, height, || paint(kit));
        })
        .with_cache_key(fingerprint(&label, input))
    }

    pub async fn refresh_aliases(&self) -> Result<(), String> {
        let flights = crate::cache::reloads();
        let outcome = flights
            .try_get_with(crate::cache::ALIASES_KEY, self.rebuild_aliases())
            .await;
        flights.invalidate(crate::cache::ALIASES_KEY).await;
        outcome.map(|_| ()).map_err(|error| error.to_string())
    }

    async fn rebuild_aliases(&self) -> Result<u64, String> {
        let entries = self
            .repo()
            .all_aliases()
            .await
            .map_err(|error| repo_message(&error))?;
        let catalog = self.catalog();
        let rebuilt = tokio::task::spawn_blocking(move || catalog.with_aliases(&entries))
            .await
            .map_err(|error| format!("别名重建失败：{error}"))?;
        Ok(self.bundle.store(rebuilt))
    }

    pub const NO_FOOTER_PREFIXES: [&str; 4] = ["account.", "guess.", "clip.", "letter."];

    pub fn fill(&self, id: &str, args: &Args) -> String {
        aurorix_template::fill_for(crate::PLUGIN_ID, id, args).unwrap_or_default()
    }

    pub fn text(&self, id: &str, args: &Args) -> Outgoing {
        let body = self.fill(id, args);
        let out = if body.trim().is_empty() {
            Outgoing::new(ReplyKind::Handler, id.to_string())
        } else {
            Outgoing::new(ReplyKind::Handler, body)
        };
        if Self::NO_FOOTER_PREFIXES
            .iter()
            .any(|prefix| id.starts_with(prefix))
        {
            return out.no_footer();
        }
        crate::hints::finish(id, out)
    }

    pub fn bare() -> Outgoing {
        Outgoing::new(ReplyKind::Handler, String::new())
    }

    pub fn fail(reason: impl Into<String>) -> Outgoing {
        let mut args = Args::new();
        put(&mut args, "reason", reason.into());
        let body = aurorix_template::fill_for(crate::PLUGIN_ID, "fail", &args)
            .unwrap_or_else(|_| String::from("出现了一些小问题"));
        Outgoing::new(ReplyKind::Handler, body)
    }

    pub fn notice(reason: impl Into<String>) -> Outgoing {
        let mut args = Args::new();
        put(&mut args, "reason", reason.into());
        let body = aurorix_template::fill_for(crate::PLUGIN_ID, "notice", &args)
            .unwrap_or_else(|_| String::from("请注意"));
        Outgoing::new(ReplyKind::Handler, body)
    }

    pub fn unbound() -> Outgoing {
        let args = Args::new();
        let body = aurorix_template::fill_for(crate::PLUGIN_ID, "unbound", &args)
            .unwrap_or_else(|_| String::from("请先绑定 Phigros 账号"));
        let out = Outgoing::new(ReplyKind::Handler, body);
        crate::buttons::with_keyboard(out, crate::buttons::Page::Unbound).with_guide()
    }

    pub fn pick(
        &self,
        raw: &str,
        prefix: &str,
        candidates: &[&crate::model::Song],
        total: usize,
    ) -> Outgoing {
        self.pick_with(raw, prefix, "", candidates, total)
    }

    pub fn pick_with(
        &self,
        raw: &str,
        prefix: &str,
        suffix: &str,
        candidates: &[&crate::model::Song],
        total: usize,
    ) -> Outgoing {
        let body = crate::domain::pick::pick_markdown_with(raw, prefix, suffix, candidates, total);
        Outgoing::new(ReplyKind::Handler, body)
    }

    pub async fn attachment(&self, key: &str, fallback: &str) -> Option<Attachment> {
        let root = self.root().to_path_buf();
        let key = String::from(key);
        let fallback = String::from(fallback);
        let _permit = crate::limits::acquire(crate::limits::decode_permits())
            .await
            .ok()?;
        let (data, name) = tokio::task::spawn_blocking(move || {
            let mut name = key;
            if !root.join(&name).is_file() {
                name = fallback;
            }
            let data = std::fs::read(root.join(&name)).ok()?;
            Some((data, name))
        })
        .await
        .ok()??;
        Some(Attachment::new(
            data,
            file_name(&name),
            mime_of(&name).to_string(),
        ))
    }
}

pub fn now_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|span| span.as_secs() as i64)
        .unwrap_or_default()
}

pub fn put(args: &mut Args, key: &str, value: impl Into<String>) {
    args.insert(key.to_string(), Arg::Str(value.into()));
}

pub fn fingerprint(tag: &str, input: &impl Debug) -> u64 {
    let mut sink = Fnv(0xCBF2_9CE4_8422_2325);
    let _ = write!(sink, "{tag}|{input:?}");
    sink.0
}

struct Fnv(u64);

impl Write for Fnv {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        for byte in text.as_bytes() {
            self.0 ^= u64::from(*byte);
            self.0 = self.0.wrapping_mul(0x100_0000_01B3);
        }
        Ok(())
    }
}

fn file_name(key: &str) -> String {
    key.rsplit('/').next().unwrap_or(key).to_string()
}

fn mime_of(key: &str) -> &'static str {
    if key.ends_with(".png") {
        return "image/png";
    }
    if key.ends_with(".jpg") || key.ends_with(".jpeg") {
        return "image/jpeg";
    }
    if key.ends_with(".mp3") {
        return "audio/mpeg";
    }
    "application/octet-stream"
}

pub(crate) fn synced_binding(binding: &Binding, fetched: &FetchedSave, now: i64) -> Binding {
    let mut synced = binding.clone();
    synced.object_id = fetched.object_id.clone();
    synced.nickname = if fetched.player.nickname.is_empty() {
        binding.nickname.clone()
    } else {
        fetched.player.nickname.clone()
    };
    synced.avatar = fetched.player.avatar.clone();
    synced.game_avatar = fetched.summary.avatar.clone();
    synced.joined_at = fetched.player.joined_at;
    synced.save_modified_at = fetched.modified_at;
    synced.last_sync_at = now;
    synced.status = 1;
    synced.error.clear();
    synced
}

pub(crate) fn synced_profile(user_id: &str, fetched: &FetchedSave, rks: f64, now: i64) -> Profile {
    Profile {
        user_id: user_id.to_string(),
        rks,
        challenge_mode_rank: fetched.summary.challenge_mode_rank,
        self_intro: fetched.archive.user.self_intro.clone(),
        background: fetched.archive.user.background.clone(),
        game_version: fetched.summary.game_version,
        save_version: fetched.summary.save_version,
        updated_at: now,
        counters: counters_of(&fetched.summary, &fetched.archive.progress),
    }
}

fn counters_of(summary: &Summary, progress: &Progress) -> Counters {
    Counters {
        cleared: summary.cleared,
        full_combo: summary.full_combo,
        phi: summary.phi,
        money: progress.money,
    }
}

fn repo_note(error: &RepoError, secrets: &[&str]) {
    let raw = error.detail();
    let detail = crate::token::scrub(&raw, secrets);
    crate::backend::error::error("数据访问失败", &[("detail", detail.into_owned())]);
}

pub(crate) fn repo_message(error: &RepoError) -> String {
    repo_note(error, &[]);
    error.to_string()
}

fn repo_message_secret(error: &RepoError, secrets: &[&str]) -> String {
    repo_note(error, secrets);
    error.to_string()
}

async fn forget_bindings(user_id: &str, moved: &[String], token: &str) {
    for id in std::iter::once(user_id).chain(moved.iter().map(String::as_str)) {
        crate::cache::forget_user(id).await;
    }
    if moved.is_empty() {
        return;
    }
    crate::backend::error::warn(
        "绑定迁移",
        &[
            ("user", String::from(user_id)),
            ("moved", moved.len().to_string()),
            ("token", crate::token::redacted(token)),
        ],
    );
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ProbeEntry {
    pub at: i64,
    pub interval: i64,
}

async fn probe_entry(user_id: &str) -> Option<ProbeEntry> {
    crate::cache::probes().get(user_id).await
}

async fn probe_note(user_id: &str, now: i64, kind: sync::ProbeKind) {
    let interval = sync::next_probe_interval(probe_entry(user_id).await, kind);
    crate::cache::probes()
        .insert(user_id.to_string(), ProbeEntry { at: now, interval })
        .await;
}

pub fn judge_records(catalog: &Catalog, records: &[PlayRecord]) -> Vec<Scored> {
    let mut out: Vec<Scored> = Vec::with_capacity(records.len());
    for record in records {
        let Some(song) = catalog.song(&record.song_id) else {
            continue;
        };
        let chart = &song.charts[record.difficulty.index()];
        let known = chart.known();
        let constant = chart.constant;
        out.push(Scored {
            record: record.clone(),
            title: song.title.clone(),
            composer: song.composer.clone(),
            constant,
            known,
            notes: chart.notes.combo(),
            rks: if known {
                rks::single_rks(record.acc, constant)
            } else {
                0.0
            },
            grade: grade_of(record.score, record.fc),
            rank: 0,
            suggest: 0.0,
            suggest_ok: false,
            suspect: record.is_suspect(),
            variant: song.variant(),
            rks_excluded: song.rks_chart(record.difficulty).is_none(),
            cover_luma: song.cover_luma,
        });
    }
    out
}

fn payload_of(scored: &[Scored], computed: f64) -> String {
    let records = scored.iter().filter(|item| item.counted()).count();
    format!("{{\"records\":{records},\"computed\":{computed:.4}}}")
}

fn history_events(first_run: bool, events: &[ScoreEvent]) -> &[ScoreEvent] {
    match first_run {
        true => &[],
        false => events,
    }
}

fn diff(
    catalog: &Catalog,
    previous: &[PlayRecord],
    current: &[PlayRecord],
    observed_at: i64,
) -> Vec<ScoreEvent> {
    let mut old = HashMap::with_capacity(previous.len());
    for record in previous {
        old.insert((record.song_id.clone(), record.difficulty), record.clone());
    }
    let mut events: Vec<ScoreEvent> = Vec::new();
    for record in current {
        let before = old.get(&(record.song_id.clone(), record.difficulty));
        if let Some(before) = before {
            if before.score == record.score
                && (before.acc - record.acc).abs() < 0.0001
                && before.fc == record.fc
            {
                continue;
            }
        }
        let constant = catalog
            .song(&record.song_id)
            .map(|song| song.charts[record.difficulty.index()].constant)
            .unwrap_or_default();
        events.push(ScoreEvent {
            observed_at,
            song_id: record.song_id.clone(),
            difficulty: record.difficulty,
            has_old: before.is_some(),
            old_score: before.map(|item| item.score).unwrap_or_default(),
            old_acc: before.map(|item| item.acc).unwrap_or_default(),
            old_fc: before.map(|item| item.fc).unwrap_or(false),
            new_score: record.score,
            new_acc: record.acc,
            new_fc: record.fc,
            old_rks: before
                .map(|item| rks::single_rks(item.acc, constant))
                .unwrap_or_default(),
            new_rks: rks::single_rks(record.acc, constant),
        });
    }
    events
}

pub fn catalog_path(root: &Path) -> PathBuf {
    resolve_catalog_path(root, &SettingsStore::load(Some(settings_path(root))).get())
}

pub fn catalog_path_for(root: &Path, settings: &Settings) -> PathBuf {
    resolve_catalog_path(root, settings)
}

fn resolve_catalog_path(root: &Path, settings: &Settings) -> PathBuf {
    let file = settings.data_file.trim();
    if !file.is_empty() {
        return PathBuf::from(file);
    }
    let dir = settings.data_dir.trim();
    if !dir.is_empty() {
        return PathBuf::from(dir).join(CATALOG_NAME);
    }
    root.join(CATALOG_FILE)
}

pub fn server_label(server: Server) -> &'static str {
    match server {
        Server::Cn => "国服",
        Server::Global => "国际服",
    }
}

pub fn settings_path(root: &Path) -> PathBuf {
    root.join(SETTINGS_FILE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_history_uses_save_time_and_skips_first_run() {
        let first = ScoreEvent::default();
        assert!(history_events(true, std::slice::from_ref(&first)).is_empty());
        assert_eq!(history_events(false, std::slice::from_ref(&first)).len(), 1);
        let observed = 1_700_000_000_i64;
        let prev = PlayRecord {
            song_id: String::from("mirror.0"),
            difficulty: Difficulty::In,
            score: 900_000,
            acc: 96.0,
            fc: false,
        };
        let next = PlayRecord {
            song_id: String::from("mirror.0"),
            difficulty: Difficulty::In,
            score: 980_000,
            acc: 99.0,
            fc: false,
        };
        let Ok(catalog) =
            Catalog::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/data/phi.db"))
        else {
            return;
        };
        let events = diff(
            &catalog,
            std::slice::from_ref(&prev),
            std::slice::from_ref(&next),
            observed,
        );
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].observed_at, observed, "变化时间取存档修改时间");
        assert_eq!(events[0].old_score, 900_000, "旧分必须保留");
        let first = diff(&catalog, &[], std::slice::from_ref(&next), observed);
        assert_eq!(first.len(), 1, "首次同步仍要算出新增用于回执文字");
        assert!(!first[0].has_old);
    }

    #[test]
    fn sync_store_carries_new_identity_and_computed_rks() {
        let binding = Binding {
            user_id: String::from("u1"),
            object_id: String::from("save-old"),
            nickname: String::from("旧昵称"),
            avatar: String::from("old-avatar"),
            ..Binding::default()
        };
        let fetched = FetchedSave {
            object_id: String::from("save-new"),
            modified_at: 1_700_000_123,
            player: crate::backend::client::PlayerInfo {
                object_id: String::from("tap-user"),
                nickname: String::from("新昵称"),
                avatar: String::from("tap-avatar"),
                short_id: String::new(),
                joined_at: 42,
            },
            summary: Summary {
                avatar: String::from("game-avatar"),
                ranking_score: 12.0,
                challenge_mode_rank: 502,
                ..Summary::default()
            },
            archive: crate::model::Archive {
                user: crate::model::GameUser {
                    self_intro: String::from("intro"),
                    ..crate::model::GameUser::default()
                },
                ..crate::model::Archive::default()
            },
        };
        let synced = synced_binding(&binding, &fetched, 1_700_000_200);
        assert_eq!(
            (
                synced.object_id.as_str(),
                synced.nickname.as_str(),
                synced.avatar.as_str(),
                synced.game_avatar.as_str(),
                synced.save_modified_at
            ),
            (
                "save-new",
                "新昵称",
                "tap-avatar",
                "game-avatar",
                1_700_000_123
            ),
            "同步落库必须原子写入新存档对象、昵称与双头像"
        );
        let profile = synced_profile("u1", &fetched, 15.5, 1_700_000_200);
        assert_eq!(
            (profile.rks, profile.challenge_mode_rank),
            (15.5, 502),
            "Profile.rks 必须持久化实时重算值而非旧官方 summary.ranking_score"
        );
    }
}
