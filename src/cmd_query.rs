use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use aurorix_plugin::{CommandSpec, Invocation, Outgoing, PluginError};
use aurorix_template::{Arg, Args};

use crate::cards;
use crate::commands;
use crate::domain::catalog::Catalog;
use crate::domain::filter::{self, FilterError, ListGroup, ListOrder, Ordering, Plan, ScoreView};
use crate::domain::rks;
use crate::domain::span::Span;
use crate::entity_index::{SlotKind, Slots};
use crate::model::{
    Chapter, Chart, Difficulty, Grade, PersonKind, Scored, CLEAR_SCORE, GRADE_COUNT, MAX_SCORE,
    NUM_PLAYABLE,
};
use crate::service::PhigrosService;
use crate::settings::Settings;

pub const LIST_PREFIX: &str = "p list ";
pub const STATS_PREFIX: &str = "p stats ";
pub const SUGGEST_PREFIX: &str = "p suggest ";
pub const TABLE_PREFIX: &str = "p table ";
pub const CHAP_PREFIX: &str = "p chap ";

pub const TREND_PREFIX: &str = "p trend ";

pub const LIST_DEFAULT: usize = crate::settings::RENDER_ROWS;
pub const LIST_MAX: usize = crate::settings::RENDER_ROWS;
pub const AHV_PREFIX: &str = "p ahv ";
pub const STATS_SHORT: usize = 6;
pub const STATS_SHORT_MAX: usize = 20;

pub const STATS_CONST_MAX: usize = 30;

const PHI_PER_PAGE: usize = 4;

const ENTRY_PER_PAGE: usize = 10;

const LABEL_LIST: &str = "成绩清单";
const LABEL_STATS: &str = "成绩统计";
const LABEL_SUGGEST: &str = "推分建议";
const LABEL_TABLE: &str = "定数表";
const LABEL_CHAPTER: &str = "章节进度";
const LABEL_CHAPTER_DETAIL: &str = "章节详情";
const LABEL_AHV: &str = "定数完成表";

const LABEL_TREND: &str = "RKS 走势";

const CHAP_FOOTER: &str = "数据来自你上次拉取的存档，/p pull 可更新";

pub fn subcommands(service: &Arc<PhigrosService>) -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("list")
            .alias("筛选")
            .alias("成绩筛选")
            .describe("按条件筛选成绩")
            .handler(commands::on(service, run_list)),
        CommandSpec::new("stats")
            .alias("统计")
            .alias("区间")
            .describe("定数区间成绩统计")
            .handler(commands::on(service, run_stats)),
        CommandSpec::new("suggest")
            .alias("push")
            .alias("推分")
            .describe("推分建议")
            .handler(commands::on(service, run_suggest)),
        CommandSpec::new("table")
            .alias("const")
            .alias("定数")
            .alias("定数表")
            .describe("按定数 / 难度 / 章节查曲库里的谱面")
            .handler(commands::on(service, run_table)),
        CommandSpec::new("chap")
            .alias("章节")
            .alias("章节进度")
            .describe("查看各章节完成度 / 单章详情")
            .handler(commands::on(service, run_chap)),
        CommandSpec::new("trend")
            .alias("走势")
            .alias("rks走势")
            .describe("RKS 历史走势曲线")
            .handler(commands::on(service, run_trend)),
        CommandSpec::new("ahv")
            .alias("ach")
            .alias("achievement")
            .alias("完成表")
            .alias("进度表")
            .describe("定数完成表 / 成就进度表")
            .handler(commands::on(service, run_ahv)),
    ]
}

async fn run_list(
    service: Arc<PhigrosService>,
    inv: Invocation,
) -> Result<Option<Outgoing>, PluginError> {
    let out = list_out(&service, &inv.user, inv.text.trim(), 1).await;
    commands::ok(commands::with_at(out, &inv))
}

async fn run_stats(
    service: Arc<PhigrosService>,
    inv: Invocation,
) -> Result<Option<Outgoing>, PluginError> {
    let out = stats_out(&service, &inv.user, inv.text.trim(), STATS_SHORT).await;
    commands::ok(commands::with_at(out, &inv))
}

async fn run_suggest(
    service: Arc<PhigrosService>,
    inv: Invocation,
) -> Result<Option<Outgoing>, PluginError> {
    let out = suggest_out(&service, &inv.user, inv.text.trim()).await;
    commands::ok(commands::with_at(out, &inv))
}

async fn run_table(
    service: Arc<PhigrosService>,
    inv: Invocation,
) -> Result<Option<Outgoing>, PluginError> {
    let out = table_out(&service, &inv.user, inv.text.trim(), 1).await;
    commands::ok(commands::with_at(out, &inv))
}

async fn run_ahv(
    service: Arc<PhigrosService>,
    inv: Invocation,
) -> Result<Option<Outgoing>, PluginError> {
    let out = ahv_out(&service, &inv.user, inv.text.trim()).await;
    commands::ok(commands::with_at(out, &inv))
}

async fn run_trend(
    service: Arc<PhigrosService>,
    inv: Invocation,
) -> Result<Option<Outgoing>, PluginError> {
    let out = trend_out(&service, &inv.user, inv.text.trim()).await;
    commands::ok(commands::with_at(out, &inv))
}

async fn run_chap(
    service: Arc<PhigrosService>,
    inv: Invocation,
) -> Result<Option<Outgoing>, PluginError> {
    let text = inv.text.trim().to_string();
    let out = if text.is_empty() {
        chapter_out(&service, &inv.user).await
    } else {
        chapter_detail_out(&service, &inv.user, &text).await
    };
    commands::ok(commands::with_at(out, &inv))
}

pub fn score_text(score: i32) -> String {
    let digits = score.to_string();
    if score < 0 {
        return digits;
    }
    let mut out = String::with_capacity(digits.len() + 2);
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push('\'');
        }
        out.push(ch);
    }
    out
}

pub fn acc_text(acc: f64) -> String {
    format!("{acc:.4}%")
}

pub fn acc_short(acc: f64) -> String {
    format!("{acc:.2}%")
}

pub fn constant_text(value: f64, known: bool) -> String {
    if !known {
        return String::from("未收录");
    }
    format!("{value:.1}")
}

pub fn rks_text(value: f64) -> String {
    format!("{value:.4}")
}

pub fn signed_text(value: f64) -> String {
    format!("{value:+.4}")
}

pub fn percent_text(played: usize, total: usize) -> String {
    if total == 0 {
        return String::from("-");
    }
    let ratio = played as f64 / total as f64 * 100.0;
    format!("{}%", ratio.round() as i64)
}

pub fn page_limit(settings: &Settings, requested: usize) -> usize {
    if requested == 0 {
        settings.list_limit
    } else {
        requested.min(settings.list_max)
    }
}

pub fn page_count(total: usize, limit: usize) -> usize {
    if limit == 0 || total == 0 {
        return 1;
    }
    total.div_ceil(limit)
}

pub fn page_slice(total: usize, page: usize, limit: usize) -> (usize, usize) {
    if limit == 0 {
        return (0, 0);
    }
    let pages = page_count(total, limit);
    let page = page.clamp(1, pages);
    let start = (page - 1) * limit;
    (start, (start + limit).min(total))
}

fn map_arg(pairs: Vec<(&str, Arg)>) -> Arg {
    let mut out: BTreeMap<String, Arg> = BTreeMap::new();
    for (key, value) in pairs {
        out.insert(key.to_string(), value);
    }
    Arg::Map(out)
}

fn scored_key(song_id: &str, difficulty: Difficulty) -> String {
    format!("{song_id}#{}", difficulty.index())
}

fn record_map(scored: &[Scored]) -> HashMap<String, &Scored> {
    let mut out: HashMap<String, &Scored> = HashMap::new();
    for item in scored {
        if item.unrecorded() {
            continue;
        }
        out.insert(scored_key(item.song_id(), item.difficulty()), item);
    }
    out
}

const WHOLE: &str = "rks>=0";

pub fn plan_of(catalog: &Catalog, raw: &str) -> Result<Plan, FilterError> {
    let entities = catalog.entities();
    match filter::parse(raw, &*entities) {
        Ok(plan) => Ok(plan),
        Err(FilterError::Empty) => {
            let mut plan = filter::parse(&format!("{raw} {WHOLE}"), &*entities)?;
            plan.rks = Span::default();
            plan.raw = String::from(raw);
            Ok(plan)
        }
        Err(error) => Err(error),
    }
}

fn view_of(item: &Scored) -> ScoreView {
    ScoreView {
        acc: item.acc(),
        score: item.score(),
        rks: item.rks,
        fc: item.fc(),
        counted: item.counted(),
        unknown: !item.known,
        variant: item.variant,
        rank: 0,
    }
}

fn fallback_chart(item: &Scored) -> Chart {
    Chart {
        difficulty: item.difficulty(),
        constant: item.constant,
        ..Chart::default()
    }
}

pub fn plan_matches(plan: &Plan, catalog: &Catalog, item: &Scored) -> bool {
    if let Some(songs) = &plan.songs {
        if !songs.contains(item.song_id()) {
            return false;
        }
    }
    if plan.states.variant && !item.variant {
        return false;
    }
    let song = catalog.song(item.song_id());
    if plan.bpm.on() && song.is_none() {
        return false;
    }
    let view = view_of(item);
    match song {
        Some(song) => match song.chart(item.difficulty()) {
            Some(chart) => plan.matches_score(song, chart, &view),
            None => plan.matches_bare_score(item.song_id(), &fallback_chart(item), &view),
        },
        None => plan.matches_bare_score(item.song_id(), &fallback_chart(item), &view),
    }
}

fn head_text(plan: &Plan, empty: &str) -> String {
    let text = plan.describe();
    if text.is_empty() {
        String::from(empty)
    } else {
        text
    }
}

pub fn notice_of(catalog: &Catalog, command: &str, raw: &str, error: &FilterError) -> Outgoing {
    match disambiguation(catalog, command, raw, error) {
        Some(out) => out,
        None => PhigrosService::notice(error.to_string()),
    }
}

fn disambiguation(
    catalog: &Catalog,
    command: &str,
    raw: &str,
    error: &FilterError,
) -> Option<Outgoing> {
    let FilterError::Unknown { key, text } = error else {
        return None;
    };
    let kind = SlotKind::ALL
        .iter()
        .copied()
        .find(|slot| slot.noun() == *key)?;
    let entities = catalog.entities();
    let slots: Slots = match kind {
        SlotKind::Title => entities.title(text),
        SlotKind::Chapter => entities.chapter(text),
        SlotKind::Composer => entities.person(PersonKind::Composer, text),
        SlotKind::Charter => entities.person(PersonKind::Charter, text),
        SlotKind::Illustrator => entities.person(PersonKind::Illustrator, text),
    };
    if slots.total() < 2 {
        return None;
    }
    let rest = without_entity(raw, text);
    let listed = slots.candidates().len();
    let mut body = format!("请输入更精确的{}：\n\n", kind.noun());
    for (index, candidate) in slots.candidates().iter().enumerate() {
        let fill = refill(command, &rest, &candidate.fill);
        let label = format!(
            "{}（{} {}）",
            candidate.label,
            candidate.songs,
            kind.measure()
        );
        body.push_str(&format!(
            "> {}. {}\n\n",
            index + 1,
            aurorix_template::build_inline_command(&fill, &label, false)
        ));
    }
    if slots.total() > listed {
        body.push_str(&format!(
            "共 {} {}候选，这里只列前 {} {} · 输入前几个字收窄\n",
            slots.total(),
            kind.measure(),
            listed,
            kind.measure()
        ));
    }
    Some(PhigrosService::notice(body))
}

fn refill(command: &str, rest: &str, fill: &str) -> String {
    if rest.is_empty() {
        format!("/p {command} {fill}")
    } else {
        format!("/p {command} {rest} {fill}")
    }
}

fn without_entity(raw: &str, text: &str) -> String {
    let tokens: Vec<&str> = raw.split_whitespace().collect();
    if tokens.is_empty() {
        return String::new();
    }
    for size in 1..=tokens.len() {
        for start in 0..=(tokens.len() - size) {
            let end = start + size;
            if !clause_ends_with(&tokens[start..end].join(" "), text) {
                continue;
            }
            let begin = match start > 0 && bare_head(tokens[start - 1]) {
                true => start - 1,
                false => start,
            };
            let mut kept: Vec<&str> = Vec::with_capacity(tokens.len());
            kept.extend_from_slice(&tokens[..begin]);
            kept.extend_from_slice(&tokens[end..]);
            return kept.join(" ");
        }
    }
    String::from(raw)
}

fn clause_ends_with(joined: &str, text: &str) -> bool {
    if joined.ends_with(text) {
        return true;
    }
    match joined.strip_suffix('"') {
        Some(rest) => rest.ends_with(text),
        None => false,
    }
}

fn bare_head(token: &str) -> bool {
    matches!(
        token,
        "章节" | "曲包" | "曲师" | "谱师" | "画师" | "曲绘" | "曲名"
    )
}

fn stats_filter_raw(raw: &str) -> String {
    let mut kept: Vec<&str> = Vec::new();
    for token in raw.split_whitespace() {
        let folded = crate::domain::span::fold_symbols(token).to_lowercase();
        if matches!(folded.as_str(), "d" | "diff" | "c" | "const") {
            continue;
        }
        if folded_marker(&folded, 'n') || folded_marker(&folded, '前') {
            continue;
        }
        kept.push(token);
    }
    kept.join(" ")
}

fn folded_marker(text: &str, head: char) -> bool {
    match text.strip_prefix(head) {
        Some(rest) => rest.parse::<usize>().is_ok(),
        None => false,
    }
}

fn rank_map(scored: &[Scored]) -> HashMap<String, i32> {
    let mut ordered: Vec<&Scored> = scored.iter().filter(|item| !item.unrecorded()).collect();
    ordered.sort_by(|left, right| {
        right
            .rks
            .partial_cmp(&left.rks)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| right.score().cmp(&left.score()))
    });
    ordered
        .iter()
        .enumerate()
        .map(|(index, item)| {
            (
                scored_key(item.song_id(), item.difficulty()),
                index as i32 + 1,
            )
        })
        .collect()
}

fn list_row(
    item: &Scored,
    ranks: &HashMap<String, i32>,
    rule: &crate::domain::rks::PushRule,
) -> cards::list::Row {
    cards::list::Row {
        song_id: item.song_id().to_string(),
        title: item.title.clone(),
        difficulty: item.difficulty().name().to_string(),
        constant: item.constant,
        has_constant: item.known && item.constant > 0.0,
        score: item.score(),
        acc: item.acc(),
        grade: item.grade.name().to_string(),
        rating: item.rks,
        rank: ranks
            .get(&scored_key(item.song_id(), item.difficulty()))
            .copied()
            .unwrap_or_default(),
        push: rule.push_acc(item.rks, item.constant, item.acc()),
    }
}

fn grouping_of(group: ListGroup) -> cards::list::Grouping {
    match group {
        ListGroup::Difficulty => cards::list::Grouping::Chart,
        ListGroup::Constant => cards::list::Grouping::Constant,
        ListGroup::Grade => cards::list::Grouping::Grade,
        ListGroup::None => cards::list::Grouping::Flat,
    }
}

fn sort_rows(rows: &mut [cards::list::Row], ordering: Ordering) {
    rows.sort_by(|left, right| {
        let base = match ordering.key {
            ListOrder::Constant => right
                .constant
                .partial_cmp(&left.constant)
                .unwrap_or(std::cmp::Ordering::Equal),
            ListOrder::Rks => right
                .rating
                .partial_cmp(&left.rating)
                .unwrap_or(std::cmp::Ordering::Equal),
            ListOrder::Acc => right
                .acc
                .partial_cmp(&left.acc)
                .unwrap_or(std::cmp::Ordering::Equal),
            ListOrder::Score => right.score.cmp(&left.score),
            ListOrder::Rank => left.rank.cmp(&right.rank),
            ListOrder::Title => left.title.to_lowercase().cmp(&right.title.to_lowercase()),
        };
        let ordered = if ordering.reverse {
            base.reverse()
        } else {
            base
        };
        ordered.then_with(|| left.title.to_lowercase().cmp(&right.title.to_lowercase()))
    });
}

fn order_text(ordering: Ordering) -> String {
    let key = match ordering.key {
        ListOrder::Constant => "定数",
        ListOrder::Rks => "单曲 RKS",
        ListOrder::Acc => "ACC",
        ListOrder::Score => "分数",
        ListOrder::Rank => "全库名次",
        ListOrder::Title => "曲名",
    };
    let direction = match (ordering.key, ordering.reverse) {
        (ListOrder::Rank, false) => "从前往后",
        (ListOrder::Rank, true) => "从后往前",
        (_, false) => "从高到低",
        (_, true) => "从低到高",
    };
    format!("按{key}{direction}")
}

const LIST_ROWS: usize = crate::settings::RENDER_ROWS;

fn note_text(matched: usize, ordering: Ordering, cut: bool) -> String {
    match cut {
        true => format!(
            "命中 {matched} 张谱面 · {} · 仅显示前 {LIST_ROWS} 张",
            order_text(ordering)
        ),
        false => format!("命中 {matched} 张谱面 · {}", order_text(ordering)),
    }
}

pub async fn list_out(
    service: &Arc<PhigrosService>,
    user: &str,
    raw: &str,
    _page: usize,
) -> Outgoing {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return commands::usage::usage("/p", "list");
    }
    let catalog = &service.catalog();
    let plan = match plan_of(catalog, trimmed) {
        Ok(plan) => plan,
        Err(error) => return notice_of(catalog, "list", trimmed, &error),
    };
    let ordering = plan.order.unwrap_or(Ordering {
        key: ListOrder::Title,
        reverse: false,
    });
    let group = plan.group.unwrap_or(ListGroup::Difficulty);
    service.ensure_fresh(user).await;
    let binding = match service.require_binding(user).await {
        Ok(binding) => binding,
        Err(out) => return *out,
    };
    let profile = service.profile(user).await.ok().flatten();
    let scored = match service.scored(user).await {
        Ok(scored) => scored,
        Err(error) => return PhigrosService::fail(error),
    };
    let head = head_text(&plan, "全部成绩");
    let ranks = rank_map(&scored);
    let current = rks::rks(&scored);
    let rule = crate::domain::rks::PushRule::round(&scored, current);
    let mut rows: Vec<cards::list::Row> = scored
        .iter()
        .filter(|item| !item.unrecorded() && plan_matches(&plan, catalog, item))
        .map(|item| list_row(item, &ranks, &rule))
        .collect();
    sort_rows(&mut rows, ordering);
    let matched = rows.len();
    if matched == 0 {
        return PhigrosService::notice(format!("没有符合条件的成绩（{head}）"));
    }
    let cut = matched > LIST_ROWS;
    if cut {
        rows.truncate(LIST_ROWS);
    }
    let backdrop = rows
        .first()
        .map(|row| row.song_id.clone())
        .unwrap_or_default();
    let root = service.root().to_path_buf();
    let sections = cards::list::model::group(rows, grouping_of(group));
    cards::list::warm(service.shared_context(), root.clone(), &sections).await;
    let request = cards::list::Request {
        player: service.player(&binding, profile.as_ref(), &scored),
        title: head,
        note: note_text(matched, ordering, cut),
        backdrop,
        sections,
    };
    let (width, height) = cards::list::canvas_size(&request);
    let drawn = request.clone();
    let card = service.card(width, height, LABEL_LIST, &request, move |kit| {
        cards::list::draw(kit, &root, &drawn)
    });
    PhigrosService::bare().card(card)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StatsDetail {
    Both,
    Difficulty,
    Constant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StatsView {
    All,
    UnFc,
    UnPhi,
    Uncleared,
}

impl StatsView {
    fn keeps(self, item: &Scored) -> bool {
        match self {
            StatsView::All => true,
            StatsView::UnFc => !item.fc(),
            StatsView::UnPhi => item.score() < MAX_SCORE,
            StatsView::Uncleared => item.score() < CLEAR_SCORE,
        }
    }

    fn name(self) -> &'static str {
        match self {
            StatsView::All => "全部",
            StatsView::UnFc => "未fc",
            StatsView::UnPhi => "未phi",
            StatsView::Uncleared => "未通关",
        }
    }
    fn short_note(self) -> &'static str {
        match self {
            StatsView::All => "这一段里 ACC 最低的若干张",
            StatsView::UnFc => "这一段里还没全连的，ACC 高的在前",
            StatsView::UnPhi => "这一段里还没满分的，ACC 高的在前",
            StatsView::Uncleared => "这一段里还没通关的，分数高的在前",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct StatsOptions {
    detail: StatsDetail,
    view: StatsView,
    short: usize,
}

impl StatsOptions {
    fn new(short: usize) -> Self {
        Self {
            detail: StatsDetail::Both,
            view: StatsView::All,
            short,
        }
    }
}

fn stats_options(raw: &str, short: usize) -> StatsOptions {
    let mut options = StatsOptions::new(short);
    for token in raw.split_whitespace() {
        let token = crate::domain::span::fold_symbols(token.trim()).to_lowercase();
        match token.as_str() {
            "d" | "diff" => options.detail = StatsDetail::Difficulty,
            "c" | "const" => options.detail = StatsDetail::Constant,
            "nofc" => options.view = StatsView::UnFc,
            "nophi" => options.view = StatsView::UnPhi,
            "noclear" => options.view = StatsView::Uncleared,
            other => {
                if let Some(count) = other.strip_prefix('n').and_then(|rest| rest.parse().ok()) {
                    options.short = count;
                }
            }
        }
    }
    options
}

struct RangeScan {
    bands: Vec<cards::stats::StatsBand>,
    consts: Vec<cards::stats::StatsConst>,
    total: i32,
    played: i32,
    cleared: i32,
    full_combo: i32,
    phi: i32,
    acc_sum: f64,
}

#[derive(Default)]
struct TierScan {
    total: i32,
    played: i32,
    acc_sum: f64,
}
fn scan_range(catalog: &Catalog, records: &HashMap<String, &Scored>, plan: &Plan) -> RangeScan {
    let mut levels: Vec<cards::stats::StatsBand> = Vec::with_capacity(NUM_PLAYABLE);
    let mut tiers: BTreeMap<i32, TierScan> = BTreeMap::new();
    let mut scan = RangeScan {
        bands: Vec::new(),
        consts: Vec::new(),
        total: 0,
        played: 0,
        cleared: 0,
        full_combo: 0,
        phi: 0,
        acc_sum: 0.0,
    };
    for difficulty in Difficulty::playable_all() {
        if !plan.difficulties.is_empty() && !plan.difficulties.contains(difficulty) {
            continue;
        }
        let mut band = cards::stats::StatsBand {
            name: difficulty.name().to_string(),
            ..cards::stats::StatsBand::default()
        };
        for song in catalog.songs() {
            if !song.counts_for_stats() || !plan.matches_song(song) {
                continue;
            }
            let Some(chart) = song.chart(*difficulty) else {
                continue;
            };
            if plan.constant.on() && !plan.constant.contains(chart.constant) {
                continue;
            }
            band.total += 1;
            scan.total += 1;
            let tier = tiers
                .entry((chart.constant * 10.0).round() as i32)
                .or_default();
            tier.total += 1;
            let Some(item) = records.get(&scored_key(&song.id, *difficulty)) else {
                continue;
            };
            band.played += 1;
            band.avg_acc += item.acc();
            scan.played += 1;
            scan.acc_sum += item.acc();
            tier.played += 1;
            tier.acc_sum += item.acc();
            if item.score() >= CLEAR_SCORE {
                band.cleared += 1;
                scan.cleared += 1;
            }
            if item.fc() || item.score() >= MAX_SCORE {
                band.full_combo += 1;
                scan.full_combo += 1;
            }
            if item.score() >= MAX_SCORE {
                band.phi += 1;
                scan.phi += 1;
            }
        }
        if band.played > 0 {
            band.avg_acc /= f64::from(band.played);
        }
        levels.push(band);
    }
    scan.bands = levels;
    scan.consts = tiers
        .into_iter()
        .map(|(tier, item)| cards::stats::StatsConst {
            constant: f64::from(tier) / 10.0,
            total: item.total,
            played: item.played,
            avg_acc: if item.played > 0 {
                item.acc_sum / f64::from(item.played)
            } else {
                0.0
            },
        })
        .collect();
    scan
}

fn grade_counts(
    catalog: &Catalog,
    scored: &[Scored],
    plan: &Plan,
) -> Vec<cards::stats::StatsGrade> {
    let mut counts = [0_i32; GRADE_COUNT];
    for item in scored {
        if item.unrecorded() || !plan_matches(plan, catalog, item) {
            continue;
        }
        counts[item.grade.index()] += 1;
    }
    Grade::ALL
        .iter()
        .rev()
        .filter_map(|grade| {
            let count = counts[grade.index()];
            (count > 0).then(|| cards::stats::StatsGrade {
                name: grade.name().to_string(),
                count,
            })
        })
        .collect()
}

fn short_rows(
    catalog: &Catalog,
    scored: &[Scored],
    plan: &Plan,
    options: StatsOptions,
) -> Vec<cards::stats::StatsRow> {
    if options.short == 0 {
        return Vec::new();
    }
    let mut items: Vec<&Scored> = scored
        .iter()
        .filter(|item| {
            !item.unrecorded()
                && item.known
                && plan_matches(plan, catalog, item)
                && options.view.keeps(item)
        })
        .collect();
    items.sort_by(|left, right| {
        left.acc()
            .partial_cmp(&right.acc())
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    if options.view != StatsView::All {
        items.sort_by(|left, right| {
            if options.view == StatsView::Uncleared {
                right.score().cmp(&left.score())
            } else {
                right
                    .acc()
                    .partial_cmp(&left.acc())
                    .unwrap_or(std::cmp::Ordering::Equal)
            }
        });
    }
    items
        .into_iter()
        .take(options.short.min(STATS_SHORT_MAX))
        .map(|item| cards::stats::StatsRow {
            song_id: item.song_id().to_string(),
            title: item.title.clone(),
            diff: item.difficulty().name().to_string(),
            constant: item.constant,
            score: item.score(),
            acc: item.acc(),
            grade: item.grade.name().to_string(),
            gap: (MAX_SCORE - item.score()).max(0),
        })
        .collect()
}

pub async fn stats_out(
    service: &Arc<PhigrosService>,
    user: &str,
    raw: &str,
    short: usize,
) -> Outgoing {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return commands::usage::usage("/p", "stats");
    }
    let catalog = &service.catalog();
    let plan = match plan_of(catalog, &stats_filter_raw(trimmed)) {
        Ok(plan) => plan,
        Err(error) => return notice_of(catalog, "stats", trimmed, &error),
    };
    let options = stats_options(trimmed, short);
    service.ensure_fresh(user).await;
    let binding = match service.require_binding(user).await {
        Ok(binding) => binding,
        Err(out) => return *out,
    };
    let profile = service.profile(user).await.ok().flatten();
    let scored = match service.scored(user).await {
        Ok(scored) => scored,
        Err(error) => return PhigrosService::fail(error),
    };
    let head = head_text(&plan, "全部定数");
    let records = record_map(&scored);
    let scan = scan_range(catalog, &records, &plan);
    if scan.total == 0 {
        return PhigrosService::notice(format!("这一区间里没有谱面（{head}）"));
    }
    let grades = grade_counts(catalog, &scored, &plan);
    let shorts = short_rows(catalog, &scored, &plan, options);
    let backdrop = shorts
        .first()
        .map(|row| row.song_id.clone())
        .unwrap_or_default();
    let bands = if options.detail == StatsDetail::Constant {
        Vec::new()
    } else {
        scan.bands.clone()
    };
    let mut consts = if options.detail == StatsDetail::Difficulty {
        Vec::new()
    } else {
        scan.consts.clone()
    };
    let mut const_note = String::from("谱面数 / 已玩");
    if consts.len() > STATS_CONST_MAX {
        let dropped = consts.len() - STATS_CONST_MAX;
        const_note = format!("只画了最高的 {STATS_CONST_MAX} 档（略过 {dropped} 档）");
        consts = consts.split_off(dropped);
    }
    let mut note_parts: Vec<String> = vec![format!("共 {} 张谱面", scan.total)];
    if options.detail != StatsDetail::Both {
        note_parts.push(String::from(match options.detail {
            StatsDetail::Difficulty => "只看难度",
            _ => "只看定数",
        }));
    }
    if options.view != StatsView::All {
        note_parts.push(format!("只看{}", options.view.name()));
    }
    let request = cards::stats::StatsRequest {
        player: service.player(&binding, profile.as_ref(), &scored),
        head: head.clone(),
        note: note_parts.join(" · "),
        backdrop,
        stats: vec![
            cards::stats::ListStat {
                value: percent_text(scan.played as usize, scan.total as usize),
                label: String::from("完成度"),
            },
            cards::stats::ListStat {
                value: format!("{}/{}", scan.played, scan.total),
                label: String::from("已打"),
            },
            cards::stats::ListStat {
                value: scan.cleared.to_string(),
                label: String::from("通关"),
            },
            cards::stats::ListStat {
                value: scan.full_combo.to_string(),
                label: String::from("FC"),
            },
            cards::stats::ListStat {
                value: scan.phi.to_string(),
                label: String::from("Phi"),
            },
            cards::stats::ListStat {
                value: if scan.played > 0 {
                    acc_short(scan.acc_sum / f64::from(scan.played))
                } else {
                    String::from("-")
                },
                label: String::from("均 ACC"),
            },
        ],
        bands,
        consts,
        const_note,
        grades,
        short_title: if shorts.is_empty() {
            String::new()
        } else {
            String::from("短板")
        },
        short: shorts,
        short_note: String::from(options.view.short_note()),
    };
    let keyboard = crate::buttons::keyboard(
        crate::buttons::Page::Stats {
            raw: raw.to_string(),
            page: 1,
        },
        &crate::buttons::ButtonCtx { page: 1, pages: 1 },
    );
    let root = service.root().to_path_buf();
    let (width, height) = cards::stats::canvas_size(&request);
    let drawn = request.clone();
    let card = service.card(width, height, LABEL_STATS, &request, move |kit| {
        cards::stats::draw(kit, &root, &drawn)
    });
    let mut out = PhigrosService::bare().card(card);
    if let Some(keyboard) = keyboard {
        out = out.keyboard(keyboard);
    }
    out
}

fn push_card(
    pushed: &crate::rank::push::PushCandidate,
    phi_floor: f64,
) -> Option<cards::suggest::Card> {
    let kind = match pushed.via_phi {
        true => cards::suggest::SuggestKind::phi_push(pushed.acc, pushed.constant > phi_floor)?,
        false => cards::suggest::SuggestKind::acc_push(pushed.acc, pushed.target_acc)?,
    };
    Some(cards::suggest::Card {
        song_id: pushed.song_id.clone(),
        title: pushed.title.clone(),
        diff: pushed.difficulty.name().to_string(),
        constant: pushed.constant,
        gain: pushed.gain,
        kind,
    })
}

fn phi_card(item: &Scored, gain: f64, phi_floor: f64) -> Option<cards::suggest::Card> {
    let kind = cards::suggest::SuggestKind::phi_push(item.acc(), item.constant > phi_floor)?;
    Some(cards::suggest::Card {
        song_id: item.song_id().to_string(),
        title: item.title.clone(),
        diff: item.difficulty().name().to_string(),
        constant: item.constant,
        gain,
        kind,
    })
}

fn entry_card(candidate: &crate::rank::entry::EntryCandidate) -> Option<cards::suggest::Card> {
    let peer = match candidate.peer_users > 0 && candidate.peer_median > 0.0 {
        true => Some(candidate.peer_median),
        false => None,
    };
    let kind = cards::suggest::SuggestKind::entry(candidate.required_acc, candidate.via_phi, peer)?;
    Some(cards::suggest::Card {
        song_id: candidate.song_id.clone(),
        title: candidate.title.clone(),
        diff: candidate.difficulty.name().to_string(),
        constant: candidate.constant,
        gain: candidate.gain,
        kind,
    })
}

fn card_key(song_id: &str, diff: &str) -> String {
    format!("{song_id}|{diff}")
}

fn skip_note(out_of_reach: i32, out_of_reach_phi: i32) -> String {
    match (out_of_reach, out_of_reach_phi) {
        (0, _) => String::new(),
        (reach, 0) => format!("已略过 {reach} 首低于进榜线谱面"),
        (reach, phi) => format!("已略过 {reach} 首低于进榜线谱面（含 {phi} 首可 AP 冲 P3）"),
    }
}

pub async fn suggest_out(service: &Arc<PhigrosService>, user: &str, raw: &str) -> Outgoing {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return suggest_page(service, user, trimmed, None, String::from("全部定数")).await;
    }
    let catalog = &service.catalog();
    let plan = match plan_of(catalog, trimmed) {
        Ok(plan) => plan,
        Err(error) => return notice_of(catalog, "push", trimmed, &error),
    };
    let head = head_text(&plan, "全部定数");
    suggest_page(service, user, trimmed, Some(plan), head).await
}

async fn suggest_page(
    service: &Arc<PhigrosService>,
    user: &str,
    raw: &str,
    plan: Option<Plan>,
    head: String,
) -> Outgoing {
    service.ensure_fresh(user).await;
    let binding = match service.require_binding(user).await {
        Ok(binding) => binding,
        Err(out) => return *out,
    };
    let profile = service.profile(user).await.ok().flatten();
    let scored = match service.scored(user).await {
        Ok(scored) => scored,
        Err(error) => return PhigrosService::fail(error),
    };
    let catalog = &service.catalog();
    let computed = rks::rks(&scored);
    let guard = crate::rank::peer_index::snapshot();
    let peers = guard.at(computed);
    let board = crate::rank::push::push(&scored, 0, &peers);
    let phi_floor = crate::rank::phi::floor(&scored);
    let per_page = service.settings().push_per_page;
    let mut cards: Vec<cards::suggest::Card> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut pushed_count = 0usize;
    for pushed in board.candidates.iter() {
        if let Some(plan) = plan.as_ref() {
            if !plan_matches(plan, catalog, &scored[pushed.index]) {
                continue;
            }
        }
        if pushed_count >= per_page {
            continue;
        }
        let Some(card) = push_card(pushed, phi_floor) else {
            continue;
        };
        if !seen.insert(card_key(&card.song_id, &card.diff)) {
            continue;
        }
        pushed_count += 1;
        cards.push(card);
    }
    for pick in crate::rank::phi::candidates(&scored, PHI_PER_PAGE, &peers) {
        let item = &scored[pick.index];
        if let Some(plan) = plan.as_ref() {
            if !plan_matches(plan, catalog, item) {
                continue;
            }
        }
        let Some(card) = phi_card(item, pick.gain, phi_floor) else {
            continue;
        };
        if !seen.insert(card_key(&card.song_id, &card.diff)) {
            continue;
        }
        cards.push(card);
    }
    let scope = crate::rank::entry::EntryScope {
        span: plan.as_ref().map(|item| item.constant).unwrap_or_default(),
        levels: plan
            .as_ref()
            .map(|item| item.difficulties.clone())
            .unwrap_or_default(),
    };
    let entry = crate::rank::entry::board(&scored, catalog, &scope, ENTRY_PER_PAGE, &peers);
    for candidate in entry.candidates.iter() {
        let Some(card) = entry_card(candidate) else {
            continue;
        };
        if !seen.insert(card_key(&card.song_id, &card.diff)) {
            continue;
        }
        cards.push(card);
    }
    if cards.is_empty() {
        return PhigrosService::notice(String::from(
            "这一档没有要推的谱面：已打过的都到顶了，剩下的曲线也都进不了 B27",
        ));
    }
    let backdrop = cards
        .first()
        .map(|card| card.song_id.clone())
        .unwrap_or_default();
    let request = cards::suggest::Request {
        player: service.player(&binding, profile.as_ref(), &scored),
        backdrop,
        filter: head.clone(),
        cards,
        cutoff: board.cutoff,
        phi_floor,
        note: skip_note(board.out_of_reach, board.out_of_reach_phi),
        created_at: crate::service::now_seconds(),
    };
    let keyboard = crate::buttons::keyboard(
        crate::buttons::Page::Suggest {
            raw: raw.to_string(),
            page: 1,
        },
        &crate::buttons::ButtonCtx { page: 1, pages: 1 },
    );
    let root = service.root().to_path_buf();
    let ids: Vec<String> = request
        .cards
        .iter()
        .map(|card| card.song_id.clone())
        .collect();
    cards::suggest::warm(service.shared_context(), root.clone(), ids).await;
    let (width, height) = cards::suggest::canvas_size(&request);
    let drawn = request.clone();
    let card = service.card(width, height, LABEL_SUGGEST, &request, move |kit| {
        cards::suggest::draw(kit, &root, &drawn)
    });
    let mut out = PhigrosService::bare().card(card);
    if let Some(keyboard) = keyboard {
        out = out.keyboard(keyboard);
    }
    out
}

pub async fn table_out(
    service: &Arc<PhigrosService>,
    _user: &str,
    raw: &str,
    _page: usize,
) -> Outgoing {
    let Some(trimmed) = table_query(raw) else {
        return commands::usage::usage("/p", "table");
    };
    let catalog = &service.catalog();
    let plan = match plan_of(catalog, trimmed) {
        Ok(plan) => plan,
        Err(error) => return notice_of(catalog, "table", trimmed, &error),
    };
    let limit = page_limit(&service.settings(), plan.limit.unwrap_or(0));
    let request =
        cards::table::build_request(catalog, &plan, limit, cards::player::Player::default());
    if request.matched == 0 {
        return PhigrosService::notice(format!("没有符合条件的谱面（{}）", request.subtitle));
    }
    let mut args = Args::new();
    commands::put(&mut args, "note", request.note.clone());
    commands::put(&mut args, "title", request.title.clone());
    let keyboard = crate::buttons::keyboard(
        crate::buttons::Page::Table {
            raw: raw.to_string(),
            page: 1,
        },
        &crate::buttons::ButtonCtx { page: 1, pages: 1 },
    );
    let root = service.root().to_path_buf();
    let mut ids: Vec<String> = Vec::new();
    for song_id in request
        .bands
        .iter()
        .flat_map(|band| band.charts.iter().map(|chart| chart.song_id.clone()))
        .chain(request.songs.iter().map(|song| song.song_id.clone()))
    {
        if !ids.contains(&song_id) {
            ids.push(song_id);
        }
    }
    cards::table::warm(service.shared_context(), root.clone(), ids).await;
    let (width, height) = cards::table::canvas_size(&request);
    let drawn = request.clone();
    let card = service.card(width, height, LABEL_TABLE, &request, move |kit| {
        cards::table::draw(kit, &root, &drawn)
    });
    let mut out = service.text("table.sheet.image", &args).card(card);
    if let Some(keyboard) = keyboard {
        out = out.keyboard(keyboard);
    }
    out
}

fn ahv_entries(catalog: &Catalog, plan: &Plan, scored: &[Scored]) -> Vec<cards::ahv::Entry> {
    let mut records: HashMap<String, &Scored> = HashMap::new();
    for item in scored {
        if item.unrecorded() {
            continue;
        }
        records.insert(scored_key(item.song_id(), item.difficulty()), item);
    }
    let mut entries: Vec<cards::ahv::Entry> = Vec::new();
    for (song, level, chart) in catalog.rks_charts() {
        if !plan.allows_level(level) {
            continue;
        }
        let record = records.get(&scored_key(&song.id, level)).copied();
        let view = match record {
            Some(item) => view_of(item),
            None => ScoreView::default(),
        };
        if !plan.matches_score(song, chart, &view) {
            continue;
        }
        entries.push(cards::ahv::Entry {
            song_id: song.id.clone(),
            title: song.title.clone(),
            difficulty: level.name().to_string(),
            constant: chart.constant,
            score: record.map(|item| item.score()).unwrap_or_default(),
            acc: record.map(|item| item.acc()).unwrap_or_default(),
            fc: record.map(|item| item.fc()).unwrap_or(false),
        });
    }
    entries
}

fn ahv_song_ids(rows: &[cards::ahv::Row]) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for entry in rows.iter().flat_map(|row| row.entries.iter()) {
        if !entry.song_id.is_empty() && !ids.contains(&entry.song_id) {
            ids.push(entry.song_id.clone());
        }
    }
    ids
}

fn ahv_query(raw: &str) -> Option<&str> {
    let trimmed = raw.trim();
    (!trimmed.is_empty()).then_some(trimmed)
}

fn table_query(raw: &str) -> Option<&str> {
    let trimmed = raw.trim();
    (!trimmed.is_empty()).then_some(trimmed)
}

pub async fn ahv_out(service: &Arc<PhigrosService>, user: &str, raw: &str) -> Outgoing {
    let Some(trimmed) = ahv_query(raw) else {
        return commands::usage::usage("/p", "ahv");
    };
    let catalog = &service.catalog();
    let plan = match plan_of(catalog, trimmed) {
        Ok(plan) => plan,
        Err(error) => return notice_of(catalog, "ahv", trimmed, &error),
    };
    service.ensure_fresh(user).await;
    let binding = match service.require_binding(user).await {
        Ok(binding) => binding,
        Err(out) => return *out,
    };
    let profile = service.profile(user).await.ok().flatten();
    let scored = match service.scored(user).await {
        Ok(scored) => scored,
        Err(error) => return PhigrosService::fail(error),
    };
    let head = head_text(&plan, cards::ahv::model::FILTER_ALL);
    let entries = ahv_entries(catalog, &plan, &scored);
    let matched = entries.len();
    if matched == 0 {
        return PhigrosService::notice(format!("没有符合条件的谱面（{head}）"));
    }
    let rows = cards::ahv::model::arrange(entries, cards::ahv::model::RENDER_CHARTS);
    let backdrop = rows
        .first()
        .and_then(|row| row.entries.first())
        .map(|entry| entry.song_id.clone())
        .unwrap_or_default();
    let root = service.root().to_path_buf();
    cards::ahv::warm(service.shared_context(), root.clone(), ahv_song_ids(&rows)).await;
    let request = cards::ahv::Request {
        player: service.player(&binding, profile.as_ref(), &scored),
        head,
        matched,
        backdrop,
        created_at: crate::service::now_seconds(),
        rows,
    };
    let keyboard = crate::buttons::keyboard(
        crate::buttons::Page::Ahv {
            raw: raw.to_string(),
            page: 1,
        },
        &crate::buttons::ButtonCtx { page: 1, pages: 1 },
    );
    let (width, height) = cards::ahv::canvas_size(&request);
    let drawn = request.clone();
    let card = service.card(width, height, LABEL_AHV, &request, move |kit| {
        cards::ahv::draw(kit, &root, &drawn)
    });
    let mut out = PhigrosService::bare().card(card);
    if let Some(keyboard) = keyboard {
        out = out.keyboard(keyboard);
    }
    out
}

pub fn match_chapter(chapters: &[Chapter], text: &str) -> Option<Chapter> {
    let needle = text.trim().to_lowercase();
    if needle.is_empty() {
        return None;
    }
    chapters
        .iter()
        .find(|chapter| {
            chapter.name.to_lowercase().contains(&needle)
                || chapter.display.to_lowercase().contains(&needle)
                || chapter.label.to_lowercase().contains(&needle)
                || chapter
                    .aliases
                    .iter()
                    .any(|alias| alias.to_lowercase().contains(&needle))
        })
        .cloned()
}

pub fn chapter_not_found(text: &str) -> String {
    format!(
        "没有找到「{text}」这一章，发 /p chap 可以看全部章节（章节名可以只写一段，如「霓虹灯牌」）"
    )
}

pub async fn chapter_out(service: &Arc<PhigrosService>, user: &str) -> Outgoing {
    service.ensure_fresh(user).await;
    let binding = match service.require_binding(user).await {
        Ok(binding) => binding,
        Err(out) => return *out,
    };
    let profile = service.profile(user).await.ok().flatten();
    let scored = match service.scored(user).await {
        Ok(scored) => scored,
        Err(error) => return PhigrosService::fail(error),
    };
    let catalog = &service.catalog();
    let mut records = record_map(&scored);
    for item in &scored {
        if item.unrecorded() {
            continue;
        }
        let Some(song) = catalog.song(item.song_id()) else {
            continue;
        };
        if !song.variant() {
            continue;
        }
        records
            .entry(scored_key(&song.variant_of, item.difficulty()))
            .or_insert(item);
    }
    let mut chapters: Vec<cards::chapter::ChapterStat> = Vec::new();
    for chapter in catalog.chapters() {
        let mut entry = cards::chapter::ChapterStat {
            name: if chapter.display.is_empty() {
                chapter.name.clone()
            } else {
                chapter.display.clone()
            },
            label: chapter.label.clone(),
            banner: chapter.name.clone(),
            ..cards::chapter::ChapterStat::default()
        };
        for song in catalog.songs() {
            if !song.counts_for_stats() || song.chapter != chapter.name {
                continue;
            }
            for difficulty in Difficulty::playable_all() {
                if song.chart(*difficulty).is_none() {
                    continue;
                }
                entry.total += 1;
                let Some(item) = records.get(&scored_key(&song.id, *difficulty)) else {
                    continue;
                };
                entry.played += 1;
                if item.score() >= CLEAR_SCORE {
                    match cards::grade_bar::tier_of(item.score(), item.fc()) {
                        0 => entry.ap += 1,
                        1 => entry.fc += 1,
                        2 => entry.white_v += 1,
                        _ => entry.other += 1,
                    }
                }
            }
        }
        if entry.total > 0 {
            chapters.push(entry);
        }
    }
    if chapters.is_empty() {
        return PhigrosService::notice(String::from("曲库里还没有能统计的章节"));
    }
    let played: i32 = chapters.iter().map(|chapter| chapter.played).sum();
    let total: i32 = chapters.iter().map(|chapter| chapter.total).sum();
    let backdrop = scored
        .iter()
        .filter(|item| item.known && !item.unrecorded())
        .max_by(|left, right| {
            left.constant
                .partial_cmp(&right.constant)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|item| item.song_id().to_string())
        .unwrap_or_default();
    let root = service.root().to_path_buf();
    let request = cards::chapter::ChapterRequest {
        chapters: chapters.clone(),
        backdrop,
        player: service.player(&binding, profile.as_ref(), &scored),
    };
    let mut rows: Vec<Arg> = Vec::new();
    for chapter in &chapters {
        rows.push(map_arg(vec![
            ("name", Arg::Str(chapter.name.clone())),
            (
                "percent",
                Arg::Str(percent_text(
                    chapter.played as usize,
                    chapter.total as usize,
                )),
            ),
            ("played", Arg::Int(i64::from(chapter.played))),
            ("total", Arg::Int(i64::from(chapter.total))),
            ("cleared", Arg::Int(i64::from(chapter.cleared()))),
            ("fullCombo", Arg::Int(i64::from(chapter.ap + chapter.fc))),
            ("phi", Arg::Int(i64::from(chapter.ap))),
        ]));
    }
    let mut args = Args::new();
    commands::put(&mut args, "title", "章节进度");
    commands::put(
        &mut args,
        "percent",
        percent_text(played as usize, total as usize),
    );
    commands::put(&mut args, "played", played.to_string());
    commands::put(&mut args, "total", total.to_string());
    commands::put(&mut args, "chapters", chapters.len().to_string());
    args.insert("rows".to_string(), Arg::List(rows));
    commands::put(&mut args, "footer", CHAP_FOOTER);
    let names: Vec<String> = chapters.iter().map(|c| c.name.clone()).collect();
    let keyboard = crate::buttons::keyboard(
        crate::buttons::Page::Chapter {
            chapters: names.clone(),
        },
        &crate::buttons::ButtonCtx { page: 1, pages: 1 },
    );
    let banners: Vec<String> = request
        .chapters
        .iter()
        .map(|item| item.banner.clone())
        .collect();
    cards::chapter::warm(service.shared_context(), root.clone(), banners).await;
    let (width, height) = cards::chapter::canvas_size(&request);
    let drawn = request.clone();
    let card = service.card(width, height, LABEL_CHAPTER, &request, move |kit| {
        cards::chapter::draw(kit, &root, &drawn)
    });
    let mut out = service.text("chapter.progress.image", &args).card(card);
    if let Some(keyboard) = keyboard {
        out = out.keyboard(keyboard);
    }
    out
}

pub async fn chapter_detail_out(service: &Arc<PhigrosService>, user: &str, text: &str) -> Outgoing {
    let catalog = &service.catalog();
    let Some(chapter) = match_chapter(catalog.chapters(), text) else {
        return PhigrosService::notice(chapter_not_found(text));
    };
    service.ensure_fresh(user).await;
    let binding = match service.require_binding(user).await {
        Ok(binding) => binding,
        Err(out) => return *out,
    };
    let profile = service.profile(user).await.ok().flatten();
    let scored = match service.scored(user).await {
        Ok(scored) => scored,
        Err(error) => return PhigrosService::fail(error),
    };
    let records = record_map(&scored);
    let levels: Vec<Difficulty> = Difficulty::playable_all().to_vec();
    let mut songs: Vec<cards::chapterdetail::ChapterDetailSong> = Vec::new();
    for song in catalog.songs() {
        if !song.counts_for_stats() || song.chapter != chapter.name {
            continue;
        }
        let mut cells: Vec<cards::chapterdetail::ChapterDetailCell> = levels
            .iter()
            .map(|_| cards::chapterdetail::ChapterDetailCell::default())
            .collect();
        let mut exists = false;
        for (index, difficulty) in levels.iter().enumerate() {
            let Some(chart) = song.chart(*difficulty) else {
                continue;
            };
            exists = true;
            cells[index].constant = chart.constant;
            let Some(item) = records.get(&scored_key(&song.id, *difficulty)) else {
                continue;
            };
            cells[index].grade = item.grade.name().to_string();
            cells[index].score = item.score();
            cells[index].acc = item.acc();
        }
        if !exists {
            continue;
        }
        songs.push(cards::chapterdetail::ChapterDetailSong {
            song_id: song.id.clone(),
            title: song.title.clone(),
            sub: song.composer.clone(),
            cells,
        });
    }
    if songs.is_empty() {
        return PhigrosService::notice(format!("这一章在曲库里还没有谱面（{}）", chapter.name));
    }
    let title = if chapter.display.is_empty() {
        chapter.name.clone()
    } else {
        chapter.display.clone()
    };
    let request = cards::chapterdetail::ChapterDetailRequest {
        title: title.clone(),
        label: chapter.label.clone(),
        player: service.player(&binding, profile.as_ref(), &scored),
        backdrop: String::new(),
        banner: chapter.name.clone(),
        songs,
    };
    let mut args = Args::new();
    commands::put(&mut args, "title", title);
    let keyboard = crate::buttons::keyboard(
        crate::buttons::Page::ChapterDetail {
            name: chapter.name.clone(),
        },
        &crate::buttons::ButtonCtx { page: 1, pages: 1 },
    );
    let root = service.root().to_path_buf();
    let ids: Vec<String> = request
        .songs
        .iter()
        .map(|song| song.song_id.clone())
        .collect();
    let fallback = request
        .songs
        .first()
        .map(|song| song.song_id.clone())
        .unwrap_or_default();
    cards::chapterdetail::warm(
        service.shared_context(),
        root.clone(),
        request.banner.clone(),
        fallback,
        ids,
    )
    .await;
    let (width, height) = cards::chapterdetail::canvas_size(&request);
    let drawn = request.clone();
    let card = service.card(width, height, LABEL_CHAPTER_DETAIL, &request, move |kit| {
        cards::chapterdetail::draw(kit, &root, &drawn)
    });
    let mut out = service.text("chapter.detail.image", &args).card(card);
    if let Some(keyboard) = keyboard {
        out = out.keyboard(keyboard);
    }
    out
}

pub async fn trend_out(service: &Arc<PhigrosService>, user: &str, raw: &str) -> Outgoing {
    let trimmed = raw.trim();
    let period = match crate::domain::period::parse_period(trimmed) {
        Ok(value) => value,
        Err(message) => return PhigrosService::notice(message),
    };
    service.ensure_fresh(user).await;
    let binding = match service.require_binding(user).await {
        Ok(binding) => binding,
        Err(out) => return *out,
    };
    let profile = service.profile(user).await.ok().flatten();
    let scored = match service.scored(user).await {
        Ok(scored) => scored,
        Err(error) => return PhigrosService::fail(error),
    };
    let now = crate::service::now_seconds();
    let since = crate::domain::period::since_of(period, now);
    let window = match period {
        Some(crate::domain::period::Period::Days(days)) => {
            Some((now - i64::from(days) * 86_400, now))
        }
        _ => None,
    };
    let points = match service.repo().rks_points(&binding.user_id, since).await {
        Ok(points) => points,
        Err(error) => return PhigrosService::fail(error.to_string()),
    };
    let Some(series) = cards::trend::model::Series::from_repo(&points) else {
        return PhigrosService::notice(cards::trend::EMPTY_NOTE);
    };
    let mut songs: Vec<String> = service
        .catalog()
        .songs()
        .iter()
        .filter(|song| !song.variant())
        .map(|song| song.id.clone())
        .collect();
    songs.sort();
    let seed = cards::trend::layout::seed_of(user, &series);
    let domain = cards::trend::model::domain_of(&series, window);
    let request = cards::trend::Request {
        player: service.player(&binding, profile.as_ref(), &scored),
        label: cards::trend::range_label(period),
        backdrop: cards::trend::model::backdrop_song(&seed, &songs),
        series,
        domain,
        created_at: now,
    };
    let (width, height) = cards::trend::canvas_size();
    let root = service.root().to_path_buf();
    let drawn = request.clone();
    let card = service.card(width, height, LABEL_TREND, &request, move |kit| {
        cards::trend::draw(kit, &root, &drawn)
    });
    PhigrosService::bare().card(card)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pagination_clamps_to_bounds() {
        let settings = Settings::default();
        assert_eq!(page_limit(&settings, 0), LIST_DEFAULT);
        assert_eq!(page_limit(&settings, LIST_MAX + 50), LIST_MAX);
        assert_eq!(page_count(0, 10), 1);
        assert_eq!(page_count(95, 10), 10);
        assert_eq!(page_slice(95, 1, 10), (0, 10));
        assert_eq!(page_slice(95, 10, 10), (90, 95));
        assert_eq!(page_slice(95, 99, 10), (90, 95));
        assert_eq!(page_slice(95, 0, 10), (0, 10));
        assert_eq!(page_slice(0, 3, 10), (0, 0));
    }

    #[test]
    fn without_entity_drops_only_the_offending_clause() {
        assert_eq!(without_entity("曲师 姜米條 in", "姜米條"), "in");
        assert_eq!(without_entity("15+ 谱师 某谱师", "某谱师"), "15+");
        assert_eq!(without_entity("k:\"a b\" in", "a b"), "in");
        assert_eq!(without_entity("15+", "姜米條"), "15+");
    }

    #[test]
    fn stats_tokens_stay_out_of_the_filter() {
        assert_eq!(stats_filter_raw("15 c noclear n10"), "15 noclear");
        assert_eq!(stats_filter_raw("16+ d"), "16+");
        assert_eq!(stats_filter_raw("15 nofc"), "15 nofc");
        assert_eq!(stats_filter_raw("d:某谱师 const"), "d:某谱师");
    }

    #[test]
    fn chapter_matching_accepts_partial_names() {
        let chapters = vec![
            Chapter {
                name: String::from("Chapter 5 霓虹灯牌"),
                display: String::from("霓虹灯牌"),
                label: String::from("第五章"),
                category: String::from("main"),
                aliases: vec![String::from("ch5")],
            },
            Chapter {
                name: String::from("Chapter 6 方舟蜃景"),
                display: String::from("方舟蜃景"),
                label: String::from("第六章"),
                category: String::from("main"),
                aliases: Vec::new(),
            },
        ];
        assert_eq!(
            match_chapter(&chapters, "霓虹").map(|chapter| chapter.name),
            Some(String::from("Chapter 5 霓虹灯牌"))
        );
        assert_eq!(
            match_chapter(&chapters, "ch5").map(|chapter| chapter.display),
            Some(String::from("霓虹灯牌"))
        );
        assert!(match_chapter(&chapters, "   ").is_none());
        assert!(match_chapter(&chapters, "不存在").is_none());
        assert!(chapter_not_found("x").contains("「x」"));
    }

    #[test]
    fn percent_and_score_formatting_follow_go() {
        assert_eq!(percent_text(0, 0), "-");
        assert_eq!(percent_text(1, 3), "33%");
        assert_eq!(percent_text(3, 3), "100%");
        assert_eq!(score_text(1_000_000), "1'000'000");
        assert_eq!(score_text(999), "999");
        assert_eq!(constant_text(15.5, true), "15.5");
        assert_eq!(constant_text(0.0, false), "未收录");
        assert_eq!(acc_short(99.456), "99.46%");
    }

    fn real_catalog() -> Option<Catalog> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let primary = root.join("assets/data/phi.db");
        let sibling = root.join("assets/../data/phi.db");
        let path = if primary.exists() { primary } else { sibling };
        Catalog::open(path).ok()
    }

    #[test]
    fn ahv_refuses_to_run_without_arguments_and_reuses_the_usage_reply() {
        assert_eq!(ahv_query("   "), None);
        assert_eq!(ahv_query(""), None);
        assert_eq!(ahv_query(" 15+ "), Some("15+"));
        let body = crate::commands::usage::text("/p", "ahv");
        for needle in [
            "用法：",
            "例如：",
            "/p ahv 15+",
            "/p ahv 14-",
            "/p ahv 12-14 in at",
            "/p ahv 15.5",
            "/p ahv 方舟蜃景",
        ] {
            assert!(body.contains(needle), "缺参提示必须覆盖 {needle}: {body}");
        }
        let out = crate::commands::usage::usage("/p", "ahv");
        assert!(out.keyboard.is_some(), "缺参提示必须带原生重新输入按钮");
    }

    #[test]
    fn table_refuses_to_run_without_arguments_and_reuses_the_usage_reply() {
        assert_eq!(table_query("   "), None);
        assert_eq!(table_query(""), None);
        assert_eq!(table_query(" 14+ "), Some("14+"));
        let body = crate::commands::usage::text("/p", "table");
        for needle in [
            "参数必填",
            "例如：",
            "/p table 方舟蜃景 14-16",
            "/p table 曲师leaf in at",
            "/p table 15+ in",
        ] {
            assert!(body.contains(needle), "缺参提示必须覆盖 {needle}: {body}");
        }
        let out = crate::commands::usage::usage("/p", "table");
        assert!(out.keyboard.is_some(), "缺参提示必须带原生重新输入按钮");
    }

    #[test]
    fn ahv_ranges_share_the_domain_parser_and_conserve_the_catalog() {
        let Some(catalog) = real_catalog() else {
            return;
        };
        let plan = plan_of(&catalog, "16.0-16.4 in").expect("定数区间 + 难度要能解析");
        let entries = ahv_entries(&catalog, &plan, &[]);
        assert_eq!(entries.len(), 33, "16.0-16.4 的 IN 谱面数量");
        assert!(entries.iter().all(|entry| entry.difficulty == "IN"));
        assert!(entries
            .iter()
            .all(|entry| (16.0..=16.4).contains(&entry.constant)));
        let rows = cards::ahv::model::arrange(entries, 0);
        assert_eq!(
            rows.iter().map(|row| row.label()).collect::<Vec<String>>(),
            vec!["16.0", "16.1", "16.2", "16.3", "16.4"],
            "分组必须按 0.1 定数升序"
        );
        let union = ahv_entries(
            &catalog,
            &plan_of(&catalog, "15.9-16.4 in at").expect("组合难度要能解析"),
            &[],
        );
        assert_eq!(union.len(), 51, "多难度并集必须与全库一致");
        let summary = cards::ahv::model::Summary::of(&cards::ahv::model::arrange(union, 0));
        assert_eq!(summary.total, 51);
        assert_eq!(summary.cleared, 0, "没有成绩时不得凭空通关");
        assert_eq!(summary.acc_text(), cards::ahv::model::EMPTY_ACC);
        let wide = ahv_entries(
            &catalog,
            &plan_of(&catalog, "14-").expect("14- 要能解析"),
            &[],
        );
        assert!(
            wide.iter().all(|entry| entry.constant <= 14.9),
            "14- 必须覆盖整档 14"
        );
        assert!(
            wide.iter()
                .any(|entry| (14.0..=14.9).contains(&entry.constant)),
            "14- 必须真的包含 14 档谱面"
        );
    }

    #[test]
    fn ahv_only_counts_rks_charts() {
        let Some(catalog) = real_catalog() else {
            return;
        };
        let expected: HashSet<(String, String)> = catalog
            .rks_charts()
            .map(|(song, level, _)| (song.id.clone(), level.name().to_string()))
            .collect();
        assert_eq!(expected.len(), 1045, "真实 phi.db 的 RKS 有效谱面数");
        let songs: HashSet<&str> = catalog
            .rks_charts()
            .map(|(song, _, _)| song.id.as_str())
            .collect();
        assert_eq!(songs.len(), 329, "真实 phi.db 的 RKS 有效曲目数");
        let plan = plan_of(&catalog, "20-").expect("全集定数区间要能解析");
        let entries = ahv_entries(&catalog, &plan, &[]);
        let shown: HashSet<(String, String)> = entries
            .into_iter()
            .map(|entry| (entry.song_id, entry.difficulty))
            .collect();
        assert_eq!(shown, expected, "/p ahv 必须与 RKS 有效谱面逐一对应");
        for banned in [
            "Anomaly.0",
            "Destination.0",
            "Introduction.0",
            "Crave Wave(2024 April Fools' Day).0",
            "テリトリーバトル.0",
        ] {
            assert!(
                !shown.iter().any(|(song_id, _)| song_id == banned),
                "{banned} 不计入 RKS, 不得出现在 /p ahv"
            );
        }
        let valid = catalog.rks_charts().next().expect("至少存在一条有效谱面");
        let record = |song_id: &str, difficulty: Difficulty| crate::model::PlayRecord {
            song_id: song_id.to_string(),
            difficulty,
            score: 990_000,
            acc: 98.5,
            fc: false,
        };
        let scored = crate::service::judge_records(
            &catalog,
            &[
                record("Anomaly.0", Difficulty::In),
                record(&valid.0.id, valid.1),
            ],
        );
        assert!(!scored[0].counted(), "下架 SP 谱面不得计入 RKS");
        assert!(scored[1].counted(), "有效谱面必须计入 RKS");
    }

    #[test]
    fn a_deleted_song_never_enters_ahv_stats_but_keeps_its_scores() {
        let Some(catalog) = real_catalog() else {
            return;
        };
        let plan = plan_of(&catalog, "20-").expect("全集定数区间要能解析");
        let entries = ahv_entries(&catalog, &plan, &[]);
        assert!(
            !entries
                .iter()
                .any(|entry| entry.song_id == "テリトリーバトル.0"),
            "已删除曲目不得进入 /p ahv 列表与完成度分母"
        );
        let song = catalog
            .song("テリトリーバトル.0")
            .expect("已删除曲目仍必须能被单曲查询到");
        assert!(song.is_removed(), "隐藏章节曲目必须被识别为已删除");
        let scored = crate::service::judge_records(
            &catalog,
            &[crate::model::PlayRecord {
                song_id: String::from("テリトリーバトル.0"),
                difficulty: Difficulty::In,
                score: 995_000,
                acc: 98.0,
                fc: false,
            }],
        );
        assert_eq!(scored.len(), 1, "老玩家的删曲成绩必须仍可读取");
        assert!(!scored[0].counted(), "删曲成绩不得计入 RKS 与完成度");
    }
}
