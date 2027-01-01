use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

use aurorix_core::RoleRequired;
use aurorix_plugin::{CommandSpec, Outgoing, Part};
use aurorix_template::{Arg, Args};

pub const HINTS_ENABLED: bool = true;

pub const PER_MESSAGE: usize = 3;

const ROOT: &str = "/p";

pub const LABELS: [(&str, &str); 30] = [
    ("b30", "Best30"),
    ("b50", "Best50"),
    ("ap30", "满分榜"),
    ("fc30", "全连榜"),
    ("x30", "1G30"),
    ("score", "单曲成绩"),
    ("his", "成绩历史"),
    ("cal", "RKS计算"),
    ("challenge", "随机课题"),
    ("aim", "控分反推"),
    ("song", "曲目图鉴"),
    ("alias", "曲目别名"),
    ("search", "曲目检索"),
    ("rand", "随机谱面"),
    ("play", "点歌听曲"),
    ("ill", "单曲曲绘"),
    ("chart", "谱面预览"),
    ("list", "成绩筛选"),
    ("stats", "区间统计"),
    ("suggest", "推分建议"),
    ("table", "查定数表"),
    ("chap", "章节进度"),
    ("trend", "成绩趋势"),
    ("ahv", "成就进度"),
    ("guess", "曲绘猜歌"),
    ("letter", "猜字母"),
    ("clip", "看谱猜歌"),
    ("video", "看谱视频"),
    ("pull", "更新存档"),
    ("me", "我的档案"),
];

pub const ARGS: [&str; 15] = [
    "score",
    "his",
    "cal",
    "challenge",
    "aim",
    "song",
    "alias",
    "search",
    "play",
    "ill",
    "chart",
    "list",
    "stats",
    "suggest",
    "table",
];

pub const HIDDEN: [&str; 4] = ["bind", "login", "unbind", "clean"];

pub const NO_HINT: [&str; 7] = [
    "help",
    "video.info",
    "song.play",
    "fail",
    "notice",
    "unbound",
    "warn",
];

const NO_HINT_PREFIXES: [&str; 2] = ["admin.", "account."];

const HINT_PREFIX: &str = "---\n\n>🔗";

pub(crate) struct Tip {
    pub(crate) label: &'static str,
    pub(crate) command: String,
}

pub(crate) struct Pool {
    tips: Vec<Tip>,
    cursor: AtomicUsize,
}

impl Pool {
    pub(crate) fn build(specs: &[CommandSpec]) -> Result<Self, String> {
        let mut pool = Self {
            tips: Vec::new(),
            cursor: AtomicUsize::new(0),
        };
        for spec in specs {
            match spec.handler.is_none() && !spec.subcommands.is_empty() {
                true => pool.walk(&spec.subcommands, "")?,
                false => pool.walk(std::slice::from_ref(spec), "")?,
            }
        }
        Ok(pool)
    }

    fn walk(&mut self, specs: &[CommandSpec], parent: &str) -> Result<(), String> {
        for spec in specs {
            let path = if parent.is_empty() {
                spec.name.clone()
            } else {
                format!("{parent} {}", spec.name)
            };
            if spec.handler.is_some() && member(spec) && !HIDDEN.contains(&path.as_str()) {
                self.tips.push(Tip {
                    label: label_of(&path)?,
                    command: command_of(&path),
                });
            }
            self.walk(&spec.subcommands, &path)?;
        }
        Ok(())
    }

    pub(crate) fn count(&self) -> usize {
        self.tips.len()
    }

    pub(crate) fn pick(&self) -> Vec<&Tip> {
        let total = self.tips.len();
        if total == 0 {
            return Vec::new();
        }
        let start = self.cursor.fetch_add(PER_MESSAGE, Ordering::SeqCst) % total;
        let mut picked = Vec::with_capacity(PER_MESSAGE);
        for offset in 0..total {
            if picked.len() == PER_MESSAGE {
                break;
            }
            picked.push(&self.tips[(start + offset) % total]);
        }
        picked
    }
}

static POOL: OnceLock<Pool> = OnceLock::new();

static REGISTERED: OnceLock<()> = OnceLock::new();

pub fn install(specs: &[CommandSpec]) -> Result<usize, String> {
    let pool = Pool::build(specs)?;
    let total = pool.count();
    let _ = POOL.set(pool);
    Ok(total)
}

fn member(spec: &CommandSpec) -> bool {
    matches!(spec.role, None | Some(RoleRequired::Member))
}

fn label_of(path: &str) -> Result<&'static str, String> {
    match LABELS.iter().find(|(name, _)| *name == path) {
        Some((_, label)) => Ok(label),
        None => Err(format!(
            "指令 {ROOT} {path} 没有四字推荐名：在 src/hints.rs 的 LABELS 里补一条"
        )),
    }
}

fn command_of(path: &str) -> String {
    match ARGS.contains(&path) {
        true => format!("{ROOT} {path} "),
        false => format!("{ROOT} {path}"),
    }
}

fn ensure_templates() {
    REGISTERED.get_or_init(|| {
        crate::templates::register_templates(aurorix_template::Registry::global());
    });
}

fn render(tips: &[&Tip]) -> String {
    if tips.is_empty() {
        return String::new();
    }
    ensure_templates();
    let mut items: Vec<Arg> = Vec::with_capacity(tips.len());
    for tip in tips {
        let mut item = BTreeMap::new();
        item.insert("label".to_string(), Arg::Str(format!("[{}]", tip.label)));
        item.insert("command".to_string(), Arg::Str(tip.command.clone()));
        items.push(Arg::Map(item));
    }
    let mut args = Args::new();
    args.insert("tips".to_string(), Arg::List(items));
    aurorix_template::fill_for(crate::PLUGIN_ID, "hints.line", &args)
        .map(|line| line.trim().to_string())
        .unwrap_or_default()
}

pub fn line_for() -> String {
    if !HINTS_ENABLED {
        return String::new();
    }
    let Some(pool) = POOL.get() else {
        return String::new();
    };
    render(&pool.pick())
}

pub fn skipped(template_id: &str) -> bool {
    NO_HINT.contains(&template_id)
        || NO_HINT_PREFIXES
            .iter()
            .any(|prefix| template_id.starts_with(prefix))
}

pub fn finish(template_id: &str, out: Outgoing) -> Outgoing {
    if skipped(template_id) {
        return out;
    }
    let line = line_for();
    if line.is_empty() {
        return out;
    }
    let separator = match out.body().trim().is_empty() {
        true => "",
        false => "\n\n",
    };
    out.markdown(format!("{separator}{line}"))
}

pub fn land(mut out: Outgoing) -> Outgoing {
    let Some(index) = out
        .parts
        .iter()
        .position(|part| matches!(part, Part::Markdown(text) if is_hint_line(text)))
    else {
        return out;
    };
    if index + 1 == out.parts.len() {
        return out;
    }
    let hint = out.parts.remove(index);
    out.parts.push(hint);
    out
}

fn is_hint_line(text: &str) -> bool {
    text.trim_start().starts_with(HINT_PREFIX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurorix_plugin::{sync_handler, ReplyKind};

    fn leaf(name: &str) -> CommandSpec {
        CommandSpec::new(name).handler(sync_handler(|_| Ok(None)))
    }

    fn tree() -> Vec<CommandSpec> {
        vec![CommandSpec::new("p").subcommands(vec![
            leaf("b30"),
            leaf("pull"),
            leaf("me"),
            leaf("clip"),
            leaf("guess"),
            leaf("video"),
            leaf("bind"),
        ])]
    }

    #[test]
    fn the_root_wrapper_is_unwrapped_and_account_only_commands_stay_out() {
        let pool = Pool::build(&tree()).expect("装配必须成功");
        assert_eq!(pool.count(), 6, "bind 不该进池");
        let commands: Vec<&str> = pool.tips.iter().map(|tip| tip.command.as_str()).collect();
        assert!(commands.contains(&"/p b30"), "{commands:?}");
        assert!(!commands.contains(&"/p bind"), "{commands:?}");
    }

    #[test]
    fn every_pick_carries_three_tips_and_rotates() {
        let pool = Pool::build(&tree()).expect("装配必须成功");
        let first = pool.pick();
        assert_eq!(first.len(), PER_MESSAGE);
        let second = pool.pick();
        assert_eq!(second.len(), PER_MESSAGE);
        assert_ne!(first[0].command, second[0].command, "轮换要让推荐换一换");
        let mut unique: Vec<&str> = first.iter().map(|tip| tip.command.as_str()).collect();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), PER_MESSAGE, "同一条不许在一行里出现两次");
    }

    #[test]
    fn the_rendered_line_is_markdown_with_three_clickable_tips() {
        let pool = Pool::build(&tree()).expect("装配必须成功");
        let line = render(&pool.pick());
        assert!(line.starts_with(HINT_PREFIX), "{line}");
        assert_eq!(
            line.matches("qqbot-cmd-input").count(),
            PER_MESSAGE,
            "{line}"
        );
        assert!(line.contains("text=\"%2Fp%20"), "{line}");
        assert!(
            !line.contains("arc.afkeru.icu"),
            "Phigros 不许挂 Arcaea 的社区链接：{line}"
        );
    }

    #[test]
    fn skipped_templates_never_get_the_footer() {
        assert!(skipped("help"));
        assert!(skipped("video.info"));
        assert!(skipped("admin.stats"));
        assert!(skipped("account.bind.ok"), "账号类模板不带推荐行");
        assert!(skipped("account.me"), "账号类模板不带推荐行");
        assert!(skipped("song.play"), "点歌反馈不带推荐行");
        for shared in ["fail", "notice", "unbound", "warn"] {
            assert!(skipped(shared), "shared 模板 {shared} 不带推荐行");
        }
        assert!(!skipped("score.b30"));
        let out = finish(
            "help",
            Outgoing::new(ReplyKind::Handler, String::from("帮助")),
        );
        assert_eq!(out.parts.len(), 1, "跳过的模板不许挂推荐行");
    }

    #[test]
    fn land_moves_the_footer_behind_every_picture() {
        let out = Outgoing::new(ReplyKind::Handler, String::from("正文"))
            .markdown("\n\n---\n\n>🔗 换个玩法试试")
            .image_url("https://example.com/a.png", "图");
        let landed = land(out);
        assert!(
            matches!(landed.parts.last(), Some(Part::Markdown(text)) if is_hint_line(text)),
            "推荐行必须落到图之后"
        );
        assert!(
            matches!(landed.parts.get(1), Some(Part::Image(_))),
            "图片要排在推荐行前面"
        );
        assert!(
            landed
                .parts
                .iter()
                .any(|part| matches!(part, Part::Markdown(text) if is_hint_line(text))),
            "推荐行不能被丢掉"
        );
    }

    #[test]
    fn labels_cover_the_command_set_without_duplicates() {
        let mut seen: Vec<&str> = Vec::with_capacity(LABELS.len());
        for (path, label) in LABELS {
            assert!(!seen.contains(&path), "{path} 重复");
            seen.push(path);
            assert!(!label.is_empty(), "{path} 缺少推荐名");
            assert!(label.chars().count() <= 8, "{label} 太长");
        }
        for path in ARGS {
            assert!(
                LABELS.iter().any(|(name, _)| *name == path),
                "{path} 没进 LABELS"
            );
        }
        for path in HIDDEN {
            assert!(
                !LABELS.iter().any(|(name, _)| *name == path),
                "{path} 隐藏了就别写推荐名"
            );
        }
        let specs: Vec<CommandSpec> = LABELS.iter().map(|(name, _)| leaf(name)).collect();
        let pool = Pool::build(&[CommandSpec::new("p").subcommands(specs)]).expect("装配必须成功");
        assert_eq!(pool.count(), LABELS.len(), "每条推荐名都要能变成一条推荐");
    }
}
