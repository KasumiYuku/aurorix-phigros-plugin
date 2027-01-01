use std::fmt::Write as _;

use aurorix_plugin::Outgoing;

use crate::service::PhigrosService;

pub const USAGE_BUTTON: &str = "重新输入";

const ENTITY: &str = "  实体    章节:方舟蜃景（曲包 / ch:）· 曲师:姜米條（a:）· 谱师:某谱师（d:）· 画师:某画师（i:）· 曲名:Spasmodic（k:），值到空格为止，带空格用 \"…\" 引起来";
const RANGE: &str = "  数值    15 / 15+ / 14-16 / 15.0-15.9 / >=15 / !=15（也可写 ≠15）· 成绩 acc>=99 或 acc99+ · score990000+ · 单曲 rks15+";
const STATUS: &str = "  状态    phi / fc / nofc / nophi / noclear / counted / unknown / variant";
const DIFFICULTY: &str =
    "  难度    ez / hd / in / at 可叠加（in at）；legacy / sp 只在显式写时才纳入";
const ORDER: &str =
    "  排序    -const / +title，键写 const / rks / acc / score / title / rank，方向也认 asc / desc";
const GROUP: &str = "  分组    gdiff 分难度 / gconst 分定数 / ggrade 分评级 / gnone 不分带";

const MENU: [(&str, &str); 28] = [
    ("list", "成绩筛选"),
    ("stats", "区间统计"),
    ("push", "推分建议"),
    ("table", "定数表"),
    ("ahv", "定数完成表"),
    ("chap", "章节进度"),
    ("song", "曲目图鉴"),
    ("alias", "曲目别名"),
    ("search", "曲目检索"),
    ("rand", "随机谱面"),
    ("play", "点歌听曲"),
    ("ill", "单曲曲绘"),
    ("chart", "谱面预览"),
    ("score", "单曲成绩"),
    ("b30", "Best 30"),
    ("b50", "Best 50"),
    ("ap30", "满分榜"),
    ("fc30", "全连榜"),
    ("x30", "差一 Good"),
    ("his", "成绩历史"),
    ("aim", "控分反推"),
    ("cal", "RKS 计算"),
    ("challenge", "课题抽谱"),
    ("bind", "绑定账号"),
    ("login", "登录账号"),
    ("video", "曲目作画"),
    ("clip", "片段导出"),
    ("block", "屏蔽名单"),
];

pub fn usage(root: &str, command: &str) -> Outgoing {
    let body = text(root, command);
    let fill = format!("{root} {command}");
    let mut button = aurorix_buttons::Button {
        id: String::from("usage.refill"),
        render_data: aurorix_buttons::RenderData {
            label: String::from(USAGE_BUTTON),
            visited_label: String::from(USAGE_BUTTON),
            style: aurorix_buttons::ButtonStyle::Blue,
        },
        action: aurorix_buttons::Action::default(),
    };
    button.set_auto_command(fill.as_str(), false, false);
    button.set_permission(aurorix_buttons::AllowedPermission::AllUser);
    let mut keyboard = aurorix_buttons::Keyboard::new();
    let _ = keyboard.append_row(vec![button]);
    PhigrosService::notice(body).keyboard(keyboard)
}

pub fn all(root: &str) -> String {
    let mut out = String::with_capacity(64 + MENU.len() * 32);
    let _ = writeln!(out, "Phigros 指令总览");
    for (command, note) in MENU {
        let _ = writeln!(out, "{root} {command:<10}{note}");
    }
    out.truncate(out.trim_end().len());
    out
}

pub fn text(root: &str, command: &str) -> String {
    match command {
        "list" => format!(
            "用法：{root} list [条件…] [排序] [分组] [nN] [pN]\n{ENTITY}\n{RANGE}\n{STATUS}\n{DIFFICULTY}\n{ORDER}\n{GROUP}\n例如：{root} list 14+ in ap、{root} list 曲师姜米條 in at acc>=99 -const、{root} list 15!=14 ggrade n50"
        ),
        "stats" => format!(
            "用法：{root} stats <定数区间> [难度] [d|c] [nofc|nophi|noclear] [nN]\n  区间    15 / 15+ / 14-16 / >=15 / !=15（≠15 同义），裸写 15 表示 15.0-15.9\n{DIFFICULTY}\n  细分    d 只看难度 · c 只看定数（0.1 一档）\n  条数    nN 短板列几条，n0 不列\n例如：{root} stats 14-16、{root} stats 15+ in nofc n10"
        ),
        "push" | "suggest" => format!(
            "用法：{root} {command} [定数区间] [难度]（/p push 与 /p suggest 同义）\n  区间    15 / 15+ / 14-16 / >=15 / !=15（≠15 同义）\n{DIFFICULTY}\n例如：{root} {command}、{root} {command} 15+ in、{root} {command} 14-16 at"
        ),
        "table" | "const" => format!(
            "用法：{root} {command} <定数 / 难度 / 条件…>（参数必填，无参不会执行）\n{ENTITY}\n{RANGE}\n{DIFFICULTY}\n{ORDER}\n例如：{root} {command} 方舟蜃景 14-16、{root} {command} 曲师leaf in at、{root} {command} 15+ in"
        ),
        "ahv" | "ach" | "achievement" => format!(
            "用法：{root} {command} <定数 / 难度 / 条件…>（参数必填，无参不会执行）\n  区间    15 / 15.5 / 14+ / 14- / 12-14 / 15.2-15.8（裸写 15 = 15.0-15.9，14- = ≤14.9，12-14 = 12.0-14.9）\n{DIFFICULTY}\n{ENTITY}\n例如：{root} ahv 15+、{root} ahv 14-、{root} ahv 12-14 in at、{root} ahv 15.5、{root} ahv 方舟蜃景"
        ),
        "chap" => format!(
            "用法：{root} chap [章节]，不写章节就列全部章节进度\n  章节    章节:方舟蜃景 / 曲包:方舟蜃景 / ch:方舟蜃景，也可以只写一段\n例如：{root} chap、{root} chap 方舟蜃景"
        ),
        "song" => format!(
            "用法：{root} song <曲名>\n  曲名    曲名:Spasmodic / k:Spasmodic，也可以直接写片段\n例如：{root} song 光、{root} song 曲名:Spasmodic"
        ),
        "alias" => format!(
            "用法：{root} alias <曲名>，看这一首的全部别名（改别名请到管理台）\n  曲名    曲名:Spasmodic / k:Spasmodic，也可以直接写片段\n例如：{root} alias 光、{root} alias 曲名:Spasmodic"
        ),
        "search" => format!(
            "用法：{root} search [条件…] [排序] [nN]\n{ENTITY}\n{RANGE}\n{DIFFICULTY}\n{ORDER}\n例如：{root} search 15+ at -const、{root} search 谱师某谱师 in"
        ),
        "rand" => format!(
            "用法：{root} rand [定数区间] [曲包] [多难度]\n  区间    14 / 14-15 / 15+ / >14 / >=14 / <15 / !=15（≠15 同义）\n{DIFFICULTY}\n例如：{root} rand >14 in、{root} rand 8.5-12.0、{root} rand 单曲 14-15 at"
        ),
        "play" => format!(
            "用法：{root} play <曲名> [难度]\n  曲名    支持 ID、别名与模糊输入\n  难度    ez / hd / in / at 可叠加（in at），附加谱面写 sp / ly\n例如：{root} play 光、{root} play 光 in at"
        ),
        "ill" => format!(
            "用法：{root} ill <曲名> [难度]\n  曲名    支持 ID、别名与模糊输入\n  难度    ez / hd / in / at 可叠加（in at），附加谱面写 sp / ly\n例如：{root} ill 光、{root} ill 光 in"
        ),
        "chart" => format!(
            "用法：{root} chart <曲名> [难度]\n  曲名    支持 ID、别名与模糊输入\n  难度    ez / hd / in / at / legacy(ly) / sp，不写取最高难度\n例如：{root} chart 光、{root} chart 光 at"
        ),
        "score" => format!(
            "用法：{root} score <曲名> [难度]\n  曲名    支持 ID、别名与模糊输入\n  难度    ez / hd / in / at，不写按 in，附加谱面写 sp / ly\n例如：{root} score 光、{root} score 光 at"
        ),
        "b30" | "b50" => format!(
            "用法：{root} b30 看 Best 30，{root} b50 看 Best 50\n  两张榜都按单曲 rks 降序，不接参数\n例如：{root} b30、{root} b50"
        ),
        "ap30" | "ap" => format!(
            "用法：{root} {command} 看满分榜（ap30 / ap 同义）\n  只看 φ 的成绩，按定数降序，不接参数\n例如：{root} ap30、{root} ap"
        ),
        "fc30" | "fc" => format!(
            "用法：{root} {command} 看全连榜（fc30 / fc 同义）\n  只看全连但没满分的成绩，按定数降序，不接参数\n例如：{root} fc30、{root} fc"
        ),
        "x30" | "1g" => format!(
            "用法：{root} {command} 看差一 Good 榜（x30 / 1g 同义）\n  只看全连且正好差一个 Good 的成绩，不接参数\n例如：{root} x30、{root} 1g"
        ),
        "his" | "hist" => format!(
            "用法：{root} {command} <曲名> [难度] [nN]\n  曲名    支持别名与模糊输入\n  难度    ez / hd / in / at 可叠加（in at），不写就列全部难度\n例如：{root} his 光、{root} his 光 in n20"
        ),
        "aim" => format!(
            "用法：{root} aim <曲名> [难度] <目标分>\n  曲名    支持别名与模糊输入\n  目标分  不写曲名时改成 {root} aim <物量> <目标分>\n  课题    前面加 课题 表示课题模式\n例如：{root} aim 光 at 995000、{root} aim 课题 光 in 990000、{root} aim 2222 995000"
        ),
        "cal" => format!(
            "用法：{root} cal <定数> <acc>\n  acc     acc 可带 % 号，写 99.5 与 99.5% 等价\n例如：{root} cal 15.7 99.5、{root} cal 16.0 100"
        ),
        "challenge" => format!(
            "用法：{root} challenge [定数和] [难度…]\n  定数和  40 / 41-43 / 40+ / -43，三张按定数取整相加，不写就随机\n{DIFFICULTY}\n例如：{root} challenge、{root} challenge 41-43 in at"
        ),
        "bind" => format!(
            "用法：{root} bind <sessionToken>\n  国服    直接写 token，也可以写成 {root} bind cn <token>\n  国际服  {root} bind global <token>\n例如：{root} bind <token>、{root} bind global <token>"
        ),
        "login" => format!(
            "用法：{root} login [国服|国际服]\n  服务器  国服 / 国际服 / cn / global，不写默认国服\n例如：{root} login、{root} login 国际服"
        ),
        "video" | "clip" => format!(
            "用法：{root} video <曲名> [位置] [时长]\n  位置    1:30 / 50% / #600 / 1:30-2:00，不写就整首\n  时长    后面跟 +30 表示只放 30 秒\n例如：{root} video 风屿、{root} video 风屿 1:30 +30"
        ),
        "block" | "unblock" => format!(
            "用法：{root} block <名字>，{root} unblock <名字>\n  名字    按名字模糊找人，选中后确认\n例如：{root} block 青鸟"
        ),
        other => format!("用法：{root} {other}\n例如：{root} {other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: [&str; 26] = [
        "list",
        "stats",
        "push",
        "suggest",
        "table",
        "ahv",
        "chap",
        "song",
        "alias",
        "search",
        "rand",
        "play",
        "ill",
        "chart",
        "score",
        "b30",
        "b50",
        "ap30",
        "fc30",
        "x30",
        "his",
        "aim",
        "cal",
        "challenge",
        "bind",
        "login",
    ];

    #[test]
    fn every_command_has_a_usage_line_and_an_example() {
        for name in NAMES {
            let body = text("/p", name);
            assert!(body.starts_with("用法："), "{name}: {body}");
            assert!(body.contains("例如："), "{name}: {body}");
            assert!(body.contains("/p "), "{name}: {body}");
        }
    }

    #[test]
    fn usage_refills_with_one_blue_button() {
        let out = usage("/p", "list");
        let mut buttons = out
            .keyboard
            .map(|keyboard| keyboard.flatten())
            .unwrap_or_default();
        assert_eq!(buttons.len(), 1, "用法提示只带一个按钮");
        let Some(button) = buttons.pop() else {
            return;
        };
        assert_eq!(button.render_data.label, USAGE_BUTTON);
        assert_eq!(button.render_data.visited_label, USAGE_BUTTON);
        assert_eq!(button.render_data.style, aurorix_buttons::ButtonStyle::Blue);
        assert_eq!(button.action.msg.as_deref(), Some("/p list"));
    }

    #[test]
    fn the_menu_overview_lists_commands_under_the_root() {
        let menu = all("/p");
        for name in ["list", "stats", "table", "b30", "challenge"] {
            assert!(menu.contains(&format!("/p {name}")), "{menu}");
        }
    }
}
