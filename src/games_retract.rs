//! 猜歌系小游戏（`/p guess`、`/p clip`、`/p letter`）的统一智能撤回协调器。
//!
//! 三条铁律：
//! 1. 过程态与终局态严格分离：只有 [`process`] 返回的 [`Process`] 会拿本局滑动窗口槽位；
//!    [`terminal`] 返回的 [`Terminal`] 强制清空 `supersede`，永不入队、永久豁免撤回。
//! 2. 局次边界隔离：槽位统一带本局 epoch（`Round::seed`），[`open`] 会重置上一局窗口，
//!    [`terminal`] 收口本局窗口；旧局异步任务用旧 epoch 拿不到槽位，也碰不到新局。
//! 3. 单一入口：盘面/提示（[`Lane::Board`]）保留最新 [`BOARD_WINDOW`] 条，
//!    一次性反馈（[`Lane::Notice`]）保留最新 1 条；局外提示走 [`idle_notice`] 的独立槽位。

use std::cell::Cell;
use std::sync::OnceLock;
use std::time::Duration;

use moka::ops::compute::{CompResult, Op};
use moka::sync::Cache;

use aurorix_plugin::Outgoing;

use crate::cmd_games::Game;

/// 盘面/进度提示滑动窗口保留的最新消息条数。
pub const BOARD_WINDOW: usize = 2;

pub const SESSION_CAPACITY: u64 = 2_048;

pub const SESSION_IDLE: Duration = Duration::from_secs(30 * 60);

const SLOT_PREFIX: &str = "phigros";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane {
    /// 开局面板、刷新盘面、提示卡、放长卡片等可反复替换的过程内容。
    Board,
    /// 猜错反馈、冷却/次数提示等一次性过程反馈，不顶掉盘面窗口。
    Notice,
}

#[derive(Clone, Debug)]
struct Session {
    epoch: i64,
    boards: u64,
}

fn sessions() -> &'static Cache<String, Session> {
    static CELL: OnceLock<Cache<String, Session>> = OnceLock::new();
    CELL.get_or_init(|| {
        Cache::builder()
            .max_capacity(SESSION_CAPACITY)
            .time_to_idle(SESSION_IDLE)
            .build()
    })
}

fn session_key(game: Game, key: &str) -> String {
    format!("{}:{}", game.command(), key)
}

fn slot_of(game: Game, epoch: i64, lane: Lane, index: u64) -> String {
    let lane = match lane {
        Lane::Board => "board",
        Lane::Notice => "notice",
    };
    format!(
        "{}:{}:r{:x}:{}:{}",
        SLOT_PREFIX,
        game.command(),
        epoch as u64,
        lane,
        index
    )
}

/// 过程消息：携带本局滑动窗口槽位（或陈旧/已收口时明确无槽位）。
#[derive(Clone, Debug)]
pub struct Process {
    out: Outgoing,
}

impl Process {
    pub fn slot(&self) -> Option<&str> {
        self.out.supersede.as_deref()
    }

    pub fn outgoing(&self) -> &Outgoing {
        &self.out
    }

    pub fn into_outgoing(self) -> Outgoing {
        self.out
    }
}

/// 终局消息：永远不带撤回槽位。
#[derive(Clone, Debug)]
pub struct Terminal {
    out: Outgoing,
}

impl Terminal {
    pub fn outgoing(&self) -> &Outgoing {
        &self.out
    }

    pub fn into_outgoing(self) -> Outgoing {
        self.out
    }
}

pub fn open(game: Game, key: &str, epoch: i64) {
    sessions().insert(
        session_key(game, key),
        Session {
            epoch,
            boards: 0,
        },
    );
}

pub fn reset(game: Game, key: &str) {
    sessions().invalidate(&session_key(game, key));
}

pub fn close(game: Game, key: &str, epoch: i64) {
    let _ = sessions()
        .entry(session_key(game, key))
        .and_compute_with(|slot| match slot {
            Some(entry) if entry.value().epoch == epoch => Op::Remove,
            _ => Op::Nop,
        });
}

/// 领取过程槽位：必须命中当前开局 epoch，否则返回 `None`（陈旧任务不得入队）。
fn allocate(game: Game, key: &str, epoch: i64, lane: Lane) -> Option<String> {
    let map_key = session_key(game, key);
    match lane {
        Lane::Notice => sessions()
            .get(&map_key)
            .filter(|session| session.epoch == epoch)
            .map(|_| slot_of(game, epoch, lane, 0)),
        Lane::Board => {
            let index = Cell::new(0u64);
            let outcome = sessions().entry(map_key).and_compute_with(|slot| {
                let Some(entry) = slot else {
                    return Op::Nop;
                };
                let session = entry.value();
                if session.epoch != epoch {
                    return Op::Nop;
                }
                index.set(session.boards % BOARD_WINDOW as u64);
                Op::Put(Session {
                    epoch,
                    boards: session.boards.saturating_add(1),
                })
            });
            match outcome {
                CompResult::Inserted(_) | CompResult::ReplacedWith(_) => {
                    Some(slot_of(game, epoch, lane, index.get()))
                }
                _ => None,
            }
        }
    }
}

/// 局内过程消息入口：只有这里会分配本局滑动窗口槽位。
pub fn process(game: Game, key: &str, epoch: i64, lane: Lane, out: Outgoing) -> Process {
    let mut out = out;
    out.supersede = allocate(game, key, epoch, lane);
    Process { out }
}

/// 局外提示（无当前对局）独立槽位：只和上一条局外提示互相替换。
pub fn idle_notice(game: Game, out: Outgoing) -> Process {
    let mut out = out;
    out.supersede = Some(format!("{}:{}:idle:notice", SLOT_PREFIX, game.command()));
    Process { out }
}

/// 终局消息入口：强制清空槽位并收口本局窗口，终局永远不会被撤回。
pub fn terminal(game: Game, key: &str, epoch: i64, out: Outgoing) -> Terminal {
    let mut out = out;
    out.supersede = None;
    close(game, key, epoch);
    Terminal { out }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    use aurorix_plugin::{Media, ReplyKind};

    #[test]
    fn session_table_stays_bounded_and_idles_out() {
        for index in 0..(SESSION_CAPACITY as usize * 2) {
            open(Game::Guess, &format!("probe-{index}"), 1);
        }
        sessions().run_pending_tasks();
        assert!(
            sessions().entry_count() <= SESSION_CAPACITY,
            "会话表不得超过容量上限"
        );
        assert!(
            SESSION_IDLE <= Duration::from_secs(30 * 60),
            "会话表必须有 TTL"
        );
    }

    #[derive(Default)]
    struct MockChat {
        slots: HashMap<String, String>,
        next: usize,
        sent: Vec<String>,
        recalled: Vec<String>,
    }

    impl MockChat {
        fn send(&mut self, out: Outgoing) -> String {
            self.next += 1;
            let id = format!("m{}", self.next);
            if let Some(slot) = out.supersede.clone() {
                if let Some(old) = self.slots.insert(slot, id.clone()) {
                    self.recalled.push(old);
                }
            }
            self.sent.push(id.clone());
            id
        }

        fn delivered(&self, id: &str) -> bool {
            self.sent.iter().any(|sent| sent == id) && !self.recalled(id)
        }

        fn recalled(&self, id: &str) -> bool {
            self.recalled.iter().any(|recalled| recalled == id)
        }
    }

    fn text(body: &str) -> Outgoing {
        Outgoing::new(ReplyKind::Handler, body)
    }

    fn final_answer(body: &str) -> Outgoing {
        Outgoing::new(ReplyKind::Handler, body)
            .image_url("https://example.test/cover.png", "完整曲绘")
            .voice(Media::bytes(vec![1_u8, 2, 3], "answer.mp3"))
    }

    fn final_video() -> Outgoing {
        Outgoing::new(ReplyKind::Handler, String::new())
            .video(Media::bytes(vec![4_u8; 8], "clip.mp4"))
            .no_footer()
    }

    fn process_board(game: Game, key: &str, epoch: i64, body: &str) -> Process {
        process(game, key, epoch, Lane::Board, text(body))
    }

    #[test]
    fn guess_and_clip_keep_terminals_across_rounds_while_process_window_slides() {
        for game in [Game::Guess, Game::Clip] {
            let key = format!("test-cross-{}", game.command());
            let chat = &mut MockChat::default();
            open(game, &key, 0x101);

            let boards: Vec<String> = (0..4)
                .map(|index| {
                    chat.send(
                        process_board(game, &key, 0x101, &format!("局内过程 {index}"))
                            .into_outgoing(),
                    )
                })
                .collect();
            assert!(
                chat.recalled(&boards[0]) && chat.recalled(&boards[1]),
                "{game:?} 超出窗口的旧过程应被撤回"
            );
            assert!(
                chat.delivered(&boards[2]) && chat.delivered(&boards[3]),
                "{game:?} 最新两条过程必须保留"
            );

            let notice_one = chat.send(
                process(game, &key, 0x101, Lane::Notice, text("再想想")).into_outgoing(),
            );
            let notice_two = chat.send(
                process(game, &key, 0x101, Lane::Notice, text("不是这首")).into_outgoing(),
            );
            assert!(
                chat.recalled(&notice_one) && chat.delivered(&notice_two),
                "{game:?} 提示反馈只保留最新一条且不顶掉盘面"
            );
            assert!(chat.delivered(&boards[2]) && chat.delivered(&boards[3]));

            let answer = terminal(game, &key, 0x101, final_answer("最终答案"));
            assert!(
                answer.outgoing().supersede.is_none(),
                "{game:?} 终局答案禁止带撤回槽位"
            );
            let answer_id = chat.send(answer.into_outgoing());
            let video_id = chat.send(terminal(game, &key, 0x101, final_video()).into_outgoing());
            let plain_id = chat.send(
                terminal(game, &key, 0x101, text("猜中了，答案是 Foo")).into_outgoing(),
            );

            open(game, &key, 0x202);
            let next: Vec<String> = (0..4)
                .map(|index| {
                    chat.send(
                        process_board(game, &key, 0x202, &format!("新一局过程 {index}"))
                            .into_outgoing(),
                    )
                })
                .collect();
            assert!(
                chat.recalled(&next[0]) && chat.recalled(&next[1]),
                "{game:?} 新一局窗口仍需自动防刷屏"
            );
            assert!(chat.delivered(&next[2]) && chat.delivered(&next[3]));
            for id in [
                &answer_id,
                &video_id,
                &plain_id,
                &boards[2],
                &boards[3],
                &notice_two,
            ] {
                assert!(
                    !chat.recalled(id),
                    "{game:?} 新一局触发了上一局消息撤回: {id}"
                );
            }
        }
    }

    #[test]
    fn letter_keeps_latest_boards_and_exempts_hit_timeout_and_stop_endings() {
        for (epoch, ending) in [
            (0x11, "全部猜出来了"),
            (0x12, "时间到"),
            (0x13, "这一局结束了"),
        ] {
            let key = format!("test-letter-{epoch:x}");
            let chat = &mut MockChat::default();
            open(Game::Letter, &key, epoch);

            let boards: Vec<String> = (0..4)
                .map(|index| {
                    chat.send(
                        process_board(Game::Letter, &key, epoch, &format!("盘面 {index}"))
                            .into_outgoing(),
                    )
                })
                .collect();
            assert!(
                chat.recalled(&boards[0]) && chat.recalled(&boards[1]),
                "开字母旧盘面要按窗口上限自动撤回"
            );
            assert!(
                chat.delivered(&boards[2]) && chat.delivered(&boards[3]),
                "当前与上一张盘面（最新两条）必须保留"
            );

            let notice = chat.send(
                process(Game::Letter, &key, epoch, Lane::Notice, text("这些都开过了"))
                    .into_outgoing(),
            );
            let reveal = terminal(
                Game::Letter,
                &key,
                epoch,
                text(&format!("1. Foo\n2. Bar\n{ending}")),
            );
            assert!(reveal.outgoing().supersede.is_none());
            let reveal_id = chat.send(reveal.into_outgoing());
            assert!(chat.delivered(&reveal_id), "终局揭晓必须保留");

            let next_epoch = epoch + 0x100;
            open(Game::Letter, &key, next_epoch);
            let next: Vec<String> = (0..3)
                .map(|index| {
                    chat.send(
                        process_board(
                            Game::Letter,
                            &key,
                            next_epoch,
                            &format!("下一局盘面 {index}"),
                        )
                        .into_outgoing(),
                    )
                })
                .collect();
            assert!(
                chat.recalled(&next[0]) && chat.delivered(&next[1]) && chat.delivered(&next[2]),
                "下一局盘面窗口正常滚动"
            );
            for id in [&reveal_id, &boards[2], &boards[3], &notice] {
                assert!(
                    !chat.recalled(id),
                    "下一局不得撤回上一局终局或过程消息: {id}"
                );
            }
        }
    }

    #[test]
    fn terminal_and_open_close_the_previous_window_and_reject_stale_epoch() {
        let key = "test-reset-window";
        open(Game::Guess, key, 0x77);
        let chat = &mut MockChat::default();
        let first = chat.send(process_board(Game::Guess, key, 0x77, "第一张").into_outgoing());
        let second = chat.send(process_board(Game::Guess, key, 0x77, "第二张").into_outgoing());

        let leaked = text("终局答案").supersede("stale-slot");
        let sealed = terminal(Game::Guess, key, 0x77, leaked);
        assert!(
            sealed.outgoing().supersede.is_none(),
            "终局入口必须剥离任何误带的槽位"
        );
        let sealed_id = chat.send(sealed.into_outgoing());

        let after_terminal = process_board(Game::Guess, key, 0x77, "终局后的残留过程");
        assert!(
            after_terminal.slot().is_none(),
            "终局收口后同局过程消息不得再入队"
        );
        chat.send(after_terminal.into_outgoing());
        assert!(
            chat.delivered(&first) && chat.delivered(&second) && chat.delivered(&sealed_id),
            "终局收口不得撤回已有消息"
        );
        assert!(chat.recalled.is_empty(), "无槽位复用就不应有召回");

        open(Game::Guess, key, 0x88);
        let fresh = process_board(Game::Guess, key, 0x88, "新局盘面");
        let fresh_slot = fresh.slot().expect("新局应重新进入窗口").to_string();
        assert!(
            !fresh_slot.contains("r77"),
            "新局槽位必须换成本局 epoch: {fresh_slot}"
        );
        let stale = process_board(Game::Guess, key, 0x77, "旧局异步残留");
        assert!(stale.slot().is_none(), "旧局任务不得领取新局槽位");

        reset(Game::Guess, key);
        let closed = process_board(Game::Guess, key, 0x88, "收口后的消息");
        assert!(closed.slot().is_none(), "reset 后窗口状态应清空");
    }
}
