use std::sync::Arc;

use aurorix_plugin::{
    Attachment, CommandSpec, Invocation, InvocationSender, Outgoing, PluginError, Scene,
};
use aurorix_template::Args;
use chrono::{DateTime, Local, Utc};

use crate::backend::taptap::DeviceLogin;
use crate::backend::Kind;
use crate::cards::overview as overview_card;
use crate::cards::sync as sync_card;
use crate::cmd_account_watch::{auth_login_slot, watch_login};
use crate::commands::{self, ok};
use crate::domain::overview as overview_domain;
use crate::domain::rks;
use crate::model::{
    Best, Binding, DifficultyStat, Profile, Scored, Server, COUNTED_BEST, NUM_PLAYABLE,
};
use crate::repo::{LeaderWindow, RksPoint, ScoreEvent};
use crate::service::{now_seconds, put, server_label, ExplicitOutcome, PhigrosService, SyncReport};

const ALREADY_BOUND: &str = "已经绑定了，可以使用 Phigros 相关能力了";

pub(crate) const LOGIN_SCAN: &str = "请在 TapTap 里点确认登录";

pub(crate) const LOGIN_TIMEOUT: &str = "Taptap 授权等待超时，请重新发送 /p login";

const TOKEN_INVALID: &str = "sessionToken 无效或已过期";

const CHANGE_PREVIEW: usize = 8;

const BOARD_WINDOW: usize = overview_domain::RANK_WINDOW;

const LOCAL_SCOPE: &str = "全服排名";

const SYNC_TITLE: &str = "更新存档";

pub fn subcommands(service: &Arc<PhigrosService>) -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("bind")
            .alias("绑定")
            .describe("绑定 Phigros 云端凭据")
            .handler(commands::on(service, run_bind)),
        CommandSpec::new("login")
            .alias("Taptap")
            .alias("登录")
            .describe("Taptap登录并绑定")
            .handler(commands::on(service, run_login)),
        CommandSpec::new("unbind")
            .alias("解绑")
            .describe("解除绑定（记录留在该账号名下）")
            .handler(commands::on(service, run_unbind)),
        CommandSpec::new("clean")
            .alias("清档")
            .describe("彻底删除本账号全部数据（不可恢复）")
            .handler(commands::on(service, run_clean)),
        CommandSpec::new("pull")
            .alias("update")
            .alias("更新数据")
            .alias("更新")
            .alias("更新存档")
            .describe("拉取最新存档")
            .handler(commands::on(service, run_pull)),
        CommandSpec::new("me")
            .alias("我的")
            .describe("查看绑定状态与账号档案")
            .handler(commands::on(service, run_me)),
    ]
}
async fn run_bind(
    service: Arc<PhigrosService>,
    inv: Invocation,
) -> Result<Option<Outgoing>, PluginError> {
    if bound(&service, &inv.user).await {
        return ok(commands::with_at(
            PhigrosService::notice(ALREADY_BOUND),
            &inv,
        ));
    }
    let raw = inv.text.trim().to_string();
    if wants_login(&raw) {
        return run_login(service, inv).await;
    }
    let Some((raw_token, server)) = parse_bind(&raw) else {
        return ok(commands::with_at(
            commands::usage::usage("/p", "bind").with_guide(),
            &inv,
        ));
    };
    let token = match crate::token::normalize_token(raw_token) {
        Ok(token) => token,
        Err(error) => {
            return ok(commands::with_at(
                PhigrosService::fail(error.to_string()),
                &inv,
            ))
        }
    };
    let out = match commit(&service, &inv.user, token, server).await {
        Ok(report) => {
            let reply = bind_reply(&service, &report).await;
            match service.take_login(&inv.user).await.is_some() {
                true => reply.recall_slot(auth_login_slot(&inv.user)),
                false => reply,
            }
        }
        Err(reason) => PhigrosService::fail(reason),
    };
    let out = with_token_warning(&service, &inv, out);
    ok(commands::with_at(out, &inv))
}

fn with_token_warning(service: &PhigrosService, inv: &Invocation, out: Outgoing) -> Outgoing {
    if matches!(inv.scene, Scene::C2c | Scene::Dm) {
        return out;
    }
    let warning = service.fill("account.token.group_warn", &Args::new());
    if warning.trim().is_empty() {
        return out;
    }
    let mut parts = out.parts;
    match parts.first_mut() {
        Some(aurorix_plugin::Part::Markdown(text)) => {
            *text = format!("{warning}\n\n{text}");
        }
        _ => parts.insert(0, aurorix_plugin::Part::Markdown(warning)),
    }
    Outgoing { parts, ..out }
}

async fn run_login(
    service: Arc<PhigrosService>,
    inv: Invocation,
) -> Result<Option<Outgoing>, PluginError> {
    let direct = matches!(inv.scene, Scene::C2c | Scene::Dm);
    let out = login_flow(
        &service,
        &inv.user,
        parse_server_arg(&inv.text),
        direct,
        inv.opt_sender.clone(),
    )
    .await;
    ok(commands::with_at(out, &inv))
}

pub async fn login_click(
    service: &Arc<PhigrosService>,
    user: &str,
    scene: Scene,
    sender: Option<InvocationSender>,
) -> Outgoing {
    login_flow(
        service,
        user,
        Some(Server::Cn),
        matches!(scene, Scene::C2c | Scene::Dm),
        sender,
    )
    .await
}

async fn login_flow(
    service: &Arc<PhigrosService>,
    user: &str,
    server: Option<Server>,
    direct: bool,
    sender: Option<InvocationSender>,
) -> Outgoing {
    if bound(service, user).await {
        return PhigrosService::notice(ALREADY_BOUND);
    }
    let Some(server) = server else {
        return commands::usage::usage("/p", "login");
    };
    let login = match service.flow().start(server).await {
        Ok(login) => login,
        Err(error) => return PhigrosService::fail(error.message),
    };
    service.put_login(user, login.clone()).await;
    let out = crate::buttons::with_keyboard(
        service.text("account.login.ticket", &ticket_args(&login, direct)),
        crate::buttons::Page::LoginTicket {
            user: user.to_string(),
        },
    )
    .supersede(auth_login_slot(user));
    let out = attach_qr(out, &login.url).await;
    if let Some(sender) = sender {
        tokio::spawn(watch_login(
            Arc::clone(service),
            user.to_string(),
            login,
            sender,
        ));
    }
    out
}

async fn attach_qr(out: Outgoing, url: &str) -> Outgoing {
    let content = url.to_string();
    match tokio::task::spawn_blocking(move || aurorix_render::encode_qr_png(&content, 360)).await {
        Ok(Ok(bytes)) => out.image(Attachment::new(bytes, "login-qr.png", "image/png")),
        _ => out,
    }
}

async fn run_unbind(
    service: Arc<PhigrosService>,
    inv: Invocation,
) -> Result<Option<Outgoing>, PluginError> {
    if service.binding(&inv.user).await.ok().flatten().is_none() {
        return ok(commands::with_at(
            PhigrosService::notice("尚未绑定任何账号，无需解绑"),
            &inv,
        ));
    }
    let out = unbind_confirm(&service, &inv.user).await;
    ok(commands::with_at(out, &inv))
}

async fn run_clean(
    service: Arc<PhigrosService>,
    inv: Invocation,
) -> Result<Option<Outgoing>, PluginError> {
    let out = clean_confirm(&service, &inv.user).await;
    ok(commands::with_at(out, &inv))
}

fn confirm_page(service: &PhigrosService, template: &str, page: crate::buttons::Page) -> Outgoing {
    let out = service.text(template, &Args::new());
    crate::buttons::with_keyboard(out, page)
}

pub async fn unbind_confirm(service: &Arc<PhigrosService>, user: &str) -> Outgoing {
    confirm_page(
        service,
        "account.unbind.confirm",
        crate::buttons::Page::UnbindConfirm {
            user: user.to_string(),
        },
    )
}

pub async fn clean_confirm(service: &Arc<PhigrosService>, user: &str) -> Outgoing {
    confirm_page(
        service,
        "account.clean.confirm",
        crate::buttons::Page::CleanConfirm {
            user: user.to_string(),
        },
    )
}

pub async fn login_ticket(_service: &Arc<PhigrosService>, user: &str) -> Outgoing {
    let out = PhigrosService::notice("Taptap 授权等待中，可以点下方按钮取消");
    crate::buttons::with_keyboard(
        out,
        crate::buttons::Page::LoginTicket {
            user: user.to_string(),
        },
    )
}

pub async fn unbind_apply(service: &Arc<PhigrosService>, user: &str) -> Outgoing {
    let binding = match service.binding(user).await {
        Ok(Some(binding)) => binding,
        Ok(None) => return PhigrosService::notice("尚未绑定任何账号，无需解绑"),
        Err(error) => return PhigrosService::fail(error),
    };
    if let Err(error) = service.repo().delete_user(user).await {
        return PhigrosService::fail(format!("解绑失败：{error}"));
    }
    let mut args = Args::new();
    put(&mut args, "player", display_name(&binding));
    service.text("account.unbind.ok", &args)
}

pub fn unbind_cancel() -> Outgoing {
    PhigrosService::notice("已取消，没有改动绑定")
}

pub async fn clean_apply(service: &Arc<PhigrosService>, user: &str) -> Outgoing {
    let bound = matches!(service.binding(user).await, Ok(Some(_)));
    if let Err(error) = service.repo().delete_user(user).await {
        return PhigrosService::fail(format!("清除失败：{error}"));
    }
    if bound {
        return service.text("account.clean.ok", &Args::new());
    }
    PhigrosService::notice("还没有绑定任何账号，已经没有任何数据了")
}

pub fn clean_cancel() -> Outgoing {
    PhigrosService::notice("已取消，没有删除任何数据")
}

pub async fn login_cancel(service: &Arc<PhigrosService>, user: &str) -> Outgoing {
    if service.take_login(user).await.is_some() {
        return PhigrosService::notice("已取消 Taptap 授权登录").recall_slot(auth_login_slot(user));
    }
    PhigrosService::notice("没有正在进行的 Taptap 授权登录")
}

async fn run_pull(
    service: Arc<PhigrosService>,
    inv: Invocation,
) -> Result<Option<Outgoing>, PluginError> {
    if let Err(out) = service.require_binding(&inv.user).await {
        return ok(*out);
    }
    let before = service.repo().records(&inv.user).await.unwrap_or_default();
    let before_rks = rks::rks(&service.judge(&before));
    let report = match service.sync_explicit(&inv.user).await {
        ExplicitOutcome::Updated(report) => *report,
        ExplicitOutcome::TooSoon(seconds) => {
            let reason = format!("更新太频繁，请 {seconds} 秒后再试");
            return ok(commands::with_at(PhigrosService::notice(reason), &inv));
        }
        ExplicitOutcome::Failed(failure) => {
            return ok(commands::with_at(
                PhigrosService::fail(failure.reason()),
                &inv,
            ))
        }
    };
    let after_rks = settle_rks(&report);
    let mut args = Args::new();
    put(&mut args, "player", display_name(&report.binding));
    put(&mut args, "records", report.scored.len().to_string());
    put(
        &mut args,
        "modified",
        stamp_text(report.binding.save_modified_at),
    );
    put(
        &mut args,
        "rks",
        rks_line(report.first_run, before_rks, after_rks),
    );
    put(
        &mut args,
        "changes",
        blockquote(&changes_text(&report, &service)),
    );
    let out = reply_with_sync(&service, "account.pull.ok", &args, &report).await;
    ok(commands::with_at(out, &inv))
}

async fn run_me(
    service: Arc<PhigrosService>,
    inv: Invocation,
) -> Result<Option<Outgoing>, PluginError> {
    service.ensure_fresh(&inv.user).await;
    let binding = match service.require_binding(&inv.user).await {
        Ok(binding) => binding,
        Err(out) => return ok(*out),
    };
    let out = me_card(&service, &inv.user, &binding).await;
    ok(commands::with_at(out, &inv))
}

pub async fn me_out(service: &Arc<PhigrosService>, user: &str) -> Outgoing {
    service.ensure_fresh(user).await;
    match service.require_binding(user).await {
        Ok(binding) => me_card(service, user, &binding).await,
        Err(out) => *out,
    }
}

async fn me_card(service: &PhigrosService, user: &str, binding: &Binding) -> Outgoing {
    let profile = match service.profile(user).await {
        Ok(profile) => profile.unwrap_or_default(),
        Err(error) => return PhigrosService::fail(error.to_string()),
    };
    let records = match service.records(user).await {
        Ok(records) => records,
        Err(error) => return PhigrosService::fail(error.to_string()),
    };
    let scored = service.judge(&records);
    let current = rks::rks(&scored);
    let best = service.board(&scored, current, scored.len().max(1));
    let repo = service.repo();
    let points = repo.rks_points(user, 0).await.unwrap_or_default();
    let board = match service
        .online_window(user, binding, &profile, current, BOARD_WINDOW)
        .await
    {
        Some(board) => board,
        None => repo
            .nearby_board(user, BOARD_WINDOW)
            .await
            .unwrap_or_default(),
    };
    let stats = diff_stats(service, &scored);
    let data = MeData {
        binding,
        profile: &profile,
        best: &best,
        scored: &scored,
        stats: &stats,
        points: &points,
        board: &board,
    };

    let req = overview_request(service, &data);
    let (width, height) = overview_card::canvas_size();
    let root = service.root().to_path_buf();
    let drawn = req.clone();
    let card = service.card(width, height, "玩家总览", &req, move |kit| {
        overview_card::draw(kit, &root, &drawn)
    });
    let out = PhigrosService::bare().card(card);
    crate::buttons::with_keyboard(out, crate::buttons::Page::Me)
}

pub(crate) async fn commit(
    service: &PhigrosService,
    user: &str,
    token: &str,
    server: Option<Server>,
) -> Result<SyncReport, String> {
    let candidates = match server {
        Some(server) => vec![server],
        None => vec![Server::Cn, Server::Global],
    };
    let mut token_error: Option<String> = None;
    let mut save_error: Option<String> = None;
    for candidate in candidates {
        match fetch(service, user, token, candidate).await {
            Ok(report) => return Ok(report),
            Err((Kind::TokenInvalid, message)) => {
                if token_error.is_none() {
                    token_error = Some(message);
                }
            }
            Err((Kind::SaveEmpty, message)) => {
                if save_error.is_none() {
                    save_error = Some(message);
                }
            }
            Err((_, message)) => return Err(message),
        }
    }
    Err(save_error
        .or(token_error)
        .unwrap_or_else(|| String::from(TOKEN_INVALID)))
}

async fn fetch(
    service: &PhigrosService,
    user: &str,
    token: &str,
    server: Server,
) -> Result<SyncReport, (Kind, String)> {
    let fetched = service
        .client()
        .archive(server, token)
        .await
        .map_err(|error| (error.kind, error.message))?;
    let binding = Binding {
        user_id: user.to_string(),
        token: token.to_string(),
        server,
        object_id: fetched.player.object_id.clone(),
        nickname: fetched.player.nickname.clone(),
        avatar: fetched.player.avatar.clone(),
        game_avatar: fetched.summary.avatar.clone(),
        save_modified_at: fetched.modified_at,
        bound_at: now_seconds(),
        last_sync_at: 0,
        status: 0,
        error: String::new(),
        joined_at: fetched.player.joined_at,
    };
    service
        .store(&binding, &fetched)
        .await
        .map_err(|reason| (Kind::ServiceDown, reason))
}

async fn bind_reply(service: &PhigrosService, report: &SyncReport) -> Outgoing {
    let mut args = bind_args(report);
    put(
        &mut args,
        "modified",
        stamp_text(report.binding.save_modified_at),
    );
    reply_with_sync(service, "account.bind.ok", &args, report).await
}

pub(crate) async fn login_reply(service: &PhigrosService, report: &SyncReport) -> Outgoing {
    let args = bind_args(report);
    reply_with_sync(service, "account.login.ok", &args, report).await
}

async fn reply_with_sync(
    service: &PhigrosService,
    id: &str,
    args: &Args,
    report: &SyncReport,
) -> Outgoing {
    let repo = service.repo();
    let events = repo
        .score_events(&report.binding.user_id, 0)
        .await
        .unwrap_or_default();
    let points = repo
        .rks_points(&report.binding.user_id, 0)
        .await
        .unwrap_or_default();
    let req = sync_request(service, report, &events, &points);
    let (width, height) = sync_card::canvas_size(&req);
    let root = service.root().to_path_buf();
    let drawn = req.clone();
    let card = service.card(width, height, SYNC_TITLE, &req, move |kit| {
        sync_card::draw(kit, &root, &drawn)
    });
    let caption = match id {
        "account.bind.ok" => "account.bind.ok.image",
        "account.login.ok" => "account.login.ok.image",
        _ => "",
    };
    let base = if caption.is_empty() {
        PhigrosService::bare()
    } else {
        service.text(caption, args)
    };
    crate::buttons::with_keyboard(base.card(card), crate::buttons::Page::BindOk)
}

fn bind_args(report: &SyncReport) -> Args {
    let mut args = Args::new();
    put(&mut args, "player", display_name(&report.binding));
    put(&mut args, "server", server_label(report.binding.server));
    put(&mut args, "rks", rks_text(settle_rks(report)));
    put(&mut args, "records", report.scored.len().to_string());
    args
}

fn settle_rks(report: &SyncReport) -> f64 {
    let computed = rks::rks(&report.scored);
    if computed > 0.0 {
        computed
    } else {
        report.profile.rks
    }
}

struct MeData<'a> {
    binding: &'a Binding,
    profile: &'a Profile,
    best: &'a Best,
    scored: &'a [Scored],
    stats: &'a [DifficultyStat],
    points: &'a [RksPoint],
    board: &'a LeaderWindow,
}

fn overview_request(service: &PhigrosService, data: &MeData<'_>) -> overview_card::OverviewRequest {
    let curve = overview_card::curve_from_points(data.points);
    let matrix = overview_card::Matrix::of(data.scored, data.stats);
    let archive =
        overview_card::Archive::of(data.scored, data.stats, &matrix, songs_total(service));
    overview_card::OverviewRequest {
        backdrop: backdrop_of(data.best),
        fallback: backdrop_of(data.best),
        player: service.player(data.binding, Some(data.profile), data.scored),
        server: String::from(crate::service::server_label(data.binding.server)),
        self_intro: data.profile.self_intro.trim().to_string(),
        curve,
        rks: overview_card::RksBoard::of(data.scored),
        matrix,
        archive,
        rank: overview_domain::window_rows(data.board, false, LOCAL_SCOPE),
        synced: synced_text(data.binding),
        data_text: overview_card::data_text(&data.profile.counters.money),
    }
}

fn songs_total(service: &PhigrosService) -> i32 {
    service
        .catalog()
        .songs()
        .iter()
        .filter(|song| song.counts_for_stats())
        .count() as i32
}

fn backdrop_of(best: &Best) -> String {
    if let Some(item) = best.top.first() {
        return item.song_id().to_string();
    }
    if let Some(item) = best.podium.first() {
        return item.song_id().to_string();
    }
    String::new()
}

fn sync_backdrop(best: &Best, events: &[ScoreEvent]) -> String {
    for event in events.iter().rev() {
        if !event.song_id.is_empty() {
            return event.song_id.clone();
        }
    }
    backdrop_of(best)
}

fn diff_stats(service: &PhigrosService, scored: &[Scored]) -> Vec<DifficultyStat> {
    let catalog = &service.catalog();
    let mut seen: Vec<(String, usize)> = Vec::new();
    let mut played = [0_usize; NUM_PLAYABLE];
    for item in scored {
        let index = item.difficulty().index();
        if index >= NUM_PLAYABLE {
            continue;
        }
        let id = match catalog.song(item.song_id()) {
            Some(song) if song.variant() => song.variant_of.clone(),
            Some(song) if song.is_removed() => continue,
            Some(song) => song.id.clone(),
            None => item.song_id().to_string(),
        };
        let key = (id, index);
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        played[index] += 1;
    }
    let mut total = [0_usize; NUM_PLAYABLE];
    for song in catalog.songs() {
        if !song.counts_for_stats() {
            continue;
        }
        for difficulty in song.difficulties() {
            let index = difficulty.index();
            if index < NUM_PLAYABLE {
                total[index] += 1;
            }
        }
    }
    (0..NUM_PLAYABLE)
        .map(|index| DifficultyStat {
            played: played[index],
            total: total[index],
        })
        .collect()
}

fn assemble_adopt(
    report: &SyncReport,
    set: &sync_card::ChartSet<'_>,
    stamps: &[i64],
    at: Option<DateTime<Utc>>,
) -> sync_card::SyncScene {
    sync_card::SyncScene::Adopt(sync_card::adopt_view(&report.scored, set, stamps, at))
}

fn assemble_update(
    report: &SyncReport,
    events: &[ScoreEvent],
    set: &sync_card::ChartSet<'_>,
    at: Option<DateTime<Utc>>,
) -> sync_card::SyncScene {
    let changed = !report.events.is_empty();
    sync_card::SyncScene::Update(sync_card::update_view(
        &report.scored,
        events,
        set,
        at,
        changed,
    ))
}

fn best_set(best: &Best) -> sync_card::ChartSet<'_> {
    let mut out = sync_card::ChartSet::new();
    for item in best.top.iter().take(COUNTED_BEST) {
        out.insert(sync_card::key(item.song_id(), item.difficulty()));
    }
    for item in &best.podium {
        out.insert(sync_card::key(item.song_id(), item.difficulty()));
    }
    out
}

fn sync_request(
    service: &PhigrosService,
    report: &SyncReport,
    events: &[ScoreEvent],
    points: &[RksPoint],
) -> sync_card::SyncRequest {
    let binding = &report.binding;
    let profile = &report.profile;
    let current = rks::rks(&report.scored);
    let best = service.board(&report.scored, current, report.scored.len().max(1));
    let set = best_set(&best);
    let at = DateTime::from_timestamp(binding.save_modified_at, 0);
    let stamps: Vec<i64> = points.iter().map(|point| point.observed_at).collect();
    let scene = if report.first_run {
        assemble_adopt(report, &set, &stamps, at)
    } else {
        assemble_update(report, events, &set, at)
    };
    let summary = sync_card::summarize(&scene, &report.scored);
    sync_card::SyncRequest {
        player: service.player(binding, Some(profile), &report.scored),
        backdrop: sync_backdrop(&best, events),
        at: DateTime::from_timestamp(now_seconds(), 0),
        save_modified: at,
        scene,
        summary,
    }
}

fn changes_text(report: &SyncReport, service: &PhigrosService) -> String {
    let mut out = String::new();
    let added = pick(report, |event| !event.has_old);
    let improved = pick(report, |event| {
        event.has_old && event.new_score > event.old_score
    });
    let dropped = pick(report, |event| {
        event.has_old && event.new_score < event.old_score
    });
    let suspect = report.scored.iter().filter(|item| item.suspect).count();
    if report.first_run {
        out.push_str(&format!("首次同步，已导入 {} 条成绩", report.scored.len()));
    } else if added.is_empty() && improved.is_empty() && dropped.is_empty() && suspect == 0 {
        out.push_str("本次没有发现新的成绩");
    } else {
        out.push_str(&summary(&added, &improved, &dropped));
    }
    write_group(&mut out, "新增", &added, service);
    write_group(&mut out, "↑", &improved, service);
    write_group(&mut out, "↓", &dropped, service);
    write_suspect(&mut out, report);
    out
}

fn pick<F>(report: &SyncReport, keep: F) -> Vec<&ScoreEvent>
where
    F: Fn(&ScoreEvent) -> bool,
{
    report.events.iter().filter(|event| keep(event)).collect()
}

fn summary(added: &[&ScoreEvent], improved: &[&ScoreEvent], dropped: &[&ScoreEvent]) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !added.is_empty() {
        parts.push(format!("新增 {} 首", added.len()));
    }
    if !improved.is_empty() {
        parts.push(format!("↑ {} 首", improved.len()));
    }
    if !dropped.is_empty() {
        parts.push(format!("↓ {} 首", dropped.len()));
    }
    parts.join(" · ")
}

fn write_group(out: &mut String, title: &str, items: &[&ScoreEvent], service: &PhigrosService) {
    if items.is_empty() {
        return;
    }
    out.push_str("\n\n");
    out.push_str(title);
    for (index, event) in items.iter().enumerate() {
        if index >= CHANGE_PREVIEW {
            out.push_str(&format!("\n  … 等 {} 首", items.len()));
            break;
        }
        out.push_str(&format!(
            "\n  {} [{}] {} · {}",
            title_of(service, &event.song_id),
            event.difficulty.name(),
            score_text(event.new_score),
            acc_short(event.new_acc)
        ));
    }
}

fn write_suspect(out: &mut String, report: &SyncReport) {
    let items: Vec<&Scored> = report.scored.iter().filter(|item| item.suspect).collect();
    if items.is_empty() {
        return;
    }
    out.push_str("\n\n数据不自洽（不进 B30 / RKS，请核对存档）");
    for (index, item) in items.iter().enumerate() {
        if index >= CHANGE_PREVIEW {
            out.push_str(&format!("\n  … 等 {} 条", items.len()));
            break;
        }
        out.push_str(&format!(
            "\n  {} [{}] {} · {} —— 满分却不满 100% 准确率",
            item.title,
            item.difficulty().name(),
            score_text(item.score()),
            acc_short(item.acc())
        ));
    }
}

fn title_of(service: &PhigrosService, song_id: &str) -> String {
    match service.catalog().song(song_id) {
        Some(song) if !song.title.is_empty() => song.title.clone(),
        _ => song_id.to_string(),
    }
}

fn blockquote(text: &str) -> String {
    if text.trim().is_empty() {
        return String::new();
    }
    text.split('\n')
        .map(|line| {
            if line.trim().is_empty() {
                String::from(">")
            } else {
                format!("> {line}")
            }
        })
        .collect::<Vec<String>>()
        .join("\n")
}

fn rks_line(first_sync: bool, before: f64, after: f64) -> String {
    if first_sync {
        return format!("RKS {}", rks_text(after));
    }
    if before <= 0.0 && after <= 0.0 {
        return String::new();
    }
    format!(
        "RKS {} → {}（{}）",
        rks_text(before),
        rks_text(after),
        signed_text(after - before)
    )
}

fn ticket_args(login: &DeviceLogin, direct: bool) -> Args {
    let mut args = Args::new();
    put(&mut args, "url", login.url.clone());
    put(&mut args, "remaining", login.expires_in.to_string());
    put(&mut args, "expires", minutes_text(login.expires_in));
    put(&mut args, "hint", ticket_hint(direct));
    args
}

fn ticket_hint(direct: bool) -> &'static str {
    if direct {
        "也可以直接把 sessionToken 用 `/p bind <sessionToken>` 发给我"
    } else {
        "也可以私聊我发送 `/p bind <sessionToken>` 直接绑定"
    }
}

fn minutes_text(seconds: u64) -> String {
    let minutes = seconds / 60;
    if minutes < 1 {
        return String::from("1 分钟");
    }
    format!("{minutes} 分钟")
}

pub(crate) fn mention(user: &str, out: Outgoing) -> Outgoing {
    Outgoing { at: false, ..out }.mention_user(user.to_string())
}

async fn bound(service: &PhigrosService, user: &str) -> bool {
    matches!(service.binding(user).await, Ok(Some(_)))
}

fn wants_login(raw: &str) -> bool {
    let fields: Vec<&str> = raw.split_whitespace().collect();
    match fields.len() {
        0 => true,
        1 => parse_server(fields[0]).is_some(),
        _ => false,
    }
}

fn parse_bind(raw: &str) -> Option<(&str, Option<Server>)> {
    let mut fields = raw.split_whitespace();
    let first = fields.next()?;
    let Some(second) = fields.next() else {
        return Some((first, None));
    };
    if fields.next().is_some() {
        return None;
    }
    parse_server(first).map(|server| (second, Some(server)))
}

fn parse_server_arg(raw: &str) -> Option<Server> {
    let fields: Vec<&str> = raw.split_whitespace().collect();
    match fields.len() {
        0 => Some(Server::Cn),
        1 => parse_server(fields[0]),
        _ => None,
    }
}

fn parse_server(text: &str) -> Option<Server> {
    match text.trim().to_lowercase().as_str() {
        "cn" | "国服" | "中国" | "china" => Some(Server::Cn),
        "gb" | "global" | "国际" | "国际服" => Some(Server::Global),
        _ => None,
    }
}

fn display_name(binding: &Binding) -> String {
    let name = binding.nickname.trim();
    if name.is_empty() {
        return String::from("未命名玩家");
    }
    name.to_string()
}

fn stamp_text(seconds: i64) -> String {
    if seconds <= 0 {
        return String::from("-");
    }
    match DateTime::from_timestamp(seconds, 0) {
        Some(stamp) => stamp
            .with_timezone(&Local)
            .format("%Y-%m-%d %H:%M")
            .to_string(),
        None => String::from("-"),
    }
}

fn synced_text(binding: &Binding) -> String {
    if binding.save_modified_at > 0 {
        return stamp_text(binding.save_modified_at);
    }
    if binding.last_sync_at > 0 {
        return stamp_text(binding.last_sync_at);
    }
    String::new()
}

fn rks_text(value: f64) -> String {
    format!("{value:.4}")
}

fn signed_text(value: f64) -> String {
    format!("{value:+.4}")
}

fn acc_short(value: f64) -> String {
    format!("{value:.2}%")
}

fn score_text(value: i32) -> String {
    let digits = value.to_string();
    if value < 0 {
        return digits;
    }
    let mut out = String::with_capacity(digits.len() + 3);
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push('\'');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Difficulty;

    fn event(at: i64, song_id: &str, old_score: i32, new_score: i32) -> ScoreEvent {
        ScoreEvent {
            observed_at: at,
            song_id: song_id.to_string(),
            difficulty: Difficulty::In,
            has_old: old_score > 0,
            old_score,
            old_acc: 0.0,
            old_fc: false,
            new_score,
            new_acc: 99.0,
            new_fc: false,
            old_rks: 0.0,
            new_rks: (new_score - old_score) as f64 / 1000.0,
        }
    }

    #[test]
    fn parse_bind_takes_optional_server_prefix() {
        assert_eq!(parse_bind("  token12345 "), Some(("token12345", None)));
        assert_eq!(
            parse_bind("cn token12345"),
            Some(("token12345", Some(Server::Cn)))
        );
        assert_eq!(
            parse_bind("国际服 token12345"),
            Some(("token12345", Some(Server::Global)))
        );
        assert_eq!(parse_bind("cn xx yy"), None);
        assert_eq!(parse_bind("   "), None);
        assert_eq!(parse_bind("cn"), Some(("cn", None)));
    }

    #[test]
    fn wants_login_only_when_no_credential_given() {
        assert!(wants_login(""));
        assert!(wants_login("   "));
        assert!(wants_login("国服"));
        assert!(wants_login("cn"));
        assert!(!wants_login("token12345"));
        assert!(!wants_login("cn token12345"));
    }

    #[test]
    fn parse_server_arg_defaults_to_cn_and_rejects_extra_words() {
        assert_eq!(parse_server_arg(""), Some(Server::Cn));
        assert_eq!(parse_server_arg("cn"), Some(Server::Cn));
        assert_eq!(parse_server_arg(" 国际服 "), Some(Server::Global));
        assert_eq!(parse_server_arg("cn global"), None);
        assert_eq!(parse_server_arg("火星服"), None);
    }

    #[test]
    fn sync_backdrop_prefers_this_sync_changes() {
        let base = 1_700_000_000_i64;
        let events = vec![event(base, "changed", 0, 900_000)];
        assert_eq!(sync_backdrop(&Best::default(), &events), "changed");
        assert_eq!(sync_backdrop(&Best::default(), &[]), "");
    }

    #[test]
    fn rks_line_reports_first_sync_and_skips_empty_sides() {
        assert_eq!(rks_line(true, 0.0, 15.2), "RKS 15.2000");
        assert_eq!(rks_line(false, 0.0, 0.0), "");
        assert_eq!(
            rks_line(false, 15.1, 15.2),
            "RKS 15.1000 → 15.2000（+0.1000）"
        );
    }
}
