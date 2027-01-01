use std::path::{Path, PathBuf};

use aurorix_plugin::{PluginAssets, PluginCommands};

pub mod backend;
pub mod bundle;
pub mod cache;
pub mod cards;
pub mod domain;
pub mod entity_index;
pub mod model;
pub mod history;
pub mod rank;
pub mod repo;
pub mod templates;
pub mod warm;
pub mod commands;
pub mod hints;
pub mod cmd_account;
pub mod cmd_account_watch;
pub mod cmd_admin;
pub mod cmd_games;
pub mod cmd_query;
pub mod cmd_score;
pub mod cmd_song;
pub mod games_buttons;
pub mod games_retract;
pub mod videoclip;
pub mod buttons;
pub mod limits;
pub mod service;
pub mod token;
pub mod sync;
pub mod settings;
pub mod render;
pub mod webui;

pub const PLUGIN_ID: &str = "phigros";

pub const PLUGIN_NAME: &str = "Phigros";

pub const ASSETS_DIR: &str = "assets";

pub fn assets_root() -> PathBuf {
    let local = Path::new(ASSETS_DIR).join(PLUGIN_ID);
    if local.is_dir() {
        return local;
    }
    Path::new(env!("CARGO_MANIFEST_DIR")).join(ASSETS_DIR)
}

pub fn deck() -> &'static aurorix_core::FairDeck {
    static DECK: std::sync::OnceLock<aurorix_core::FairDeck> = std::sync::OnceLock::new();
    DECK.get_or_init(aurorix_core::FairDeck::new)
}

pub fn assets() -> PluginAssets {
    assets_in(assets_root())
}

pub fn assets_in(root: impl Into<PathBuf>) -> PluginAssets {
    PluginAssets::new(PLUGIN_ID, root)
}

pub async fn install(
    db: std::sync::Arc<aurorix_db::PluginDb>,
    backend: std::sync::Arc<crate::backend::SaveClient>,
    scheduler: std::sync::Arc<aurorix_render::RenderScheduler>,
) -> Result<PluginCommands, String> {
    install_with_report(db, backend, scheduler)
        .await
        .map(|(commands, _, _)| commands)
}
pub async fn install_with_report(
    db: std::sync::Arc<aurorix_db::PluginDb>,
    backend: std::sync::Arc<crate::backend::SaveClient>,
    scheduler: std::sync::Arc<aurorix_render::RenderScheduler>,
) -> Result<(PluginCommands, crate::webui::WebuiService, String), String> {
    crate::render::install(scheduler);
    aurorix_render::memory::register_reclaimer(
        "phigros.cards",
        std::sync::Arc::new(crate::cards::reclaim),
    );

    crate::repo::Repo::open(db.clone())
        .await
        .map_err(|error| {
            crate::backend::error::error("插件数据库迁移失败", &[("detail", error.detail())]);
            format!("插件数据库迁移失败：{error}")
        })?;
    let mut notes: Vec<String> = Vec::new();
    match crate::repo::legacy::import_once(&db).await {
        Ok(report) => notes.push(report.summary()),
        Err(error) => {
            crate::backend::error::error("旧数据迁移跳过", &[("detail", error.detail())]);
            notes.push(format!("旧数据迁移跳过：{error}"));
        }
    }
    let registry = aurorix_template::Registry::global();
    let templates = crate::templates::register_templates(registry);
    notes.push(format!("模板 {templates} 个"));
    let assets = std::sync::Arc::new(assets());
    let fonts = {
        let root = assets.root().to_path_buf();
        tokio::task::spawn_blocking(move || crate::cards::register_fonts(&root))
            .await
            .map_err(|error| format!("字体注册任务失败：{error}"))?
    };
    notes.push(format!("字体 {fonts} 支"));
    let context = crate::render::context(assets.loader())
        .ok_or_else(|| String::from("渲染调度器尚未注入"))?;
    let warm = {
        let assets = std::sync::Arc::clone(&assets);
        let context = std::sync::Arc::clone(&context);
        tokio::task::spawn_blocking(move || crate::warm::warmup(&assets, &context))
            .await
            .map_err(|error| format!("预热任务失败：{error}"))?
    };
    notes.push(format!("预热 {}", warm.summary()));
    let path =
        crate::service::catalog_path_for(assets.root(), &backend.settings_store().get());
    let catalog = {
        let path = path.clone();
        tokio::task::spawn_blocking(move || crate::domain::catalog::Catalog::open(&path))
            .await
            .map_err(|error| format!("曲库读取任务失败：{error}"))?
    }
    .map_err(|error| format!("曲库打开失败 {}：{error}", path.display()))?;
    notes.push(format!("曲库 {} 首", catalog.songs().len()));
    let clips = tokio::task::spawn_blocking(crate::videoclip::library).await;
    if clips.is_err() {
        notes.push(String::from("视频片段索引跳过"));
    }
    let service = crate::service::PhigrosService::new(
        catalog,
        assets.clone(),
        context,
        backend,
        db,
    );
    match service.refresh_aliases().await {
        Ok(()) => notes.push(String::from("别名索引已合并")),
        Err(error) => notes.push(format!("别名索引跳过：{error}")),
    }
    crate::history::spawn(service.clone());
    crate::rank::peer_index::spawn(service.clone());
    let commands = crate::commands::plugin(service.clone());
    let tips = crate::hints::install(&commands.commands)
        .map_err(|error| format!("推荐行装配失败：{error}"))?;
    notes.push(format!("推荐行 {tips} 条"));
    let mut callbacks = crate::buttons::install(&service);
    callbacks += crate::cmd_admin::install(&service);
    notes.push(format!("按钮回调 {callbacks} 个"));
    let webui = crate::webui::WebuiService::new(service.clone());
    Ok((commands, webui, notes.join("；")))
}
