use std::sync::Arc;
use std::time::Duration;

use aurorix_plugin::{InvocationSender, Outgoing};

use crate::backend::taptap::{DeviceLogin, DeviceState, POLL_MAX, POLL_MIN};
use crate::cmd_account::{commit, login_reply, mention, LOGIN_SCAN, LOGIN_TIMEOUT};
use crate::service::{now_seconds, PhigrosService};

#[must_use]
pub fn auth_login_slot(user: &str) -> String {
    format!("phigros:auth-login:{}:{user}", user.len())
}

async fn still_active(service: &PhigrosService, user: &str, login: &DeviceLogin) -> bool {
    is_current(service.peek_login(user).await.as_ref(), login)
}

fn is_current(current: Option<&DeviceLogin>, login: &DeviceLogin) -> bool {
    current.is_some_and(|current| current.device_code == login.device_code)
}

pub async fn watch_login(
    service: Arc<PhigrosService>,
    user: String,
    login: DeviceLogin,
    sender: InvocationSender,
) {
    let slot = auth_login_slot(&user);
    let interval = login.interval.clamp(POLL_MIN, POLL_MAX);
    let deadline = now_seconds() + login.expires_in as i64;
    let mut noticed = false;
    loop {
        tokio::time::sleep(Duration::from_secs(interval)).await;
        if !still_active(&service, &user, &login).await {
            return;
        }
        if now_seconds() >= deadline {
            let out = mention(&user, PhigrosService::notice(LOGIN_TIMEOUT));
            finish(&sender, out, slot).await;
            return;
        }
        let (session, state) = match service.flow().poll(&login).await {
            Ok(pair) => pair,
            Err(error) => {
                let out = mention(&user, PhigrosService::fail(error.message));
                finish(&sender, out, slot).await;
                return;
            }
        };
        if !still_active(&service, &user, &login).await {
            return;
        }
        if let Some(session) = session {
            service.take_login(&user).await;
            let out = match commit(&service, &user, &session, Some(login.server)).await {
                Ok(report) => login_reply(&service, &report).await,
                Err(reason) => PhigrosService::fail(reason),
            };
            finish(&sender, mention(&user, out), slot).await;
            return;
        }
        if state == DeviceState::Scanned && !noticed {
            noticed = true;
            let out = mention(&user, PhigrosService::notice(LOGIN_SCAN));
            let _ = sender.send(out.supersede(slot.clone())).await;
        }
    }
}

async fn finish(sender: &InvocationSender, out: Outgoing, slot: String) {
    let _ = sender.send(out.recall_slot(slot)).await;
}

#[cfg(test)]
mod tests {
    use aurorix_plugin::ReplyKind;

    use super::*;
    use crate::model::Server;

    fn login_of(device_code: &str) -> DeviceLogin {
        DeviceLogin {
            device_code: device_code.to_string(),
            user_code: String::from("CODE"),
            url: String::from("example.test/qr"),
            expires_in: 300,
            interval: 2,
            device_id: String::from("device"),
            server: Server::Cn,
        }
    }

    #[test]
    fn login_slot_is_user_scoped_and_stable() {
        let slot = auth_login_slot("user-1");
        assert_eq!(slot, auth_login_slot("user-1"), "同一用户槽位必须稳定");
        assert_ne!(slot, auth_login_slot("user-2"), "不同用户槽位必须隔离");
        assert_ne!(
            auth_login_slot(""),
            auth_login_slot(" "),
            "空用户不得与空白用户撞槽"
        );
    }

    #[test]
    fn stale_watch_generation_never_touches_the_new_login() {
        let old = login_of("device-old");
        let new = login_of("device-new");
        assert!(is_current(Some(&old), &old), "当前代次必须继续轮询");
        assert!(!is_current(Some(&new), &old), "旧任务不得干扰新登录");
        assert!(!is_current(None, &old), "已取消的登录不得再推终态");
    }

    #[test]
    fn ticket_scan_and_terminal_share_one_recall_slot() {
        let slot = auth_login_slot("user-1");
        let ticket = Outgoing::new(ReplyKind::Handler, "ticket").supersede(slot.clone());
        assert_eq!(ticket.supersede.as_deref(), Some(slot.as_str()));
        assert!(ticket.recall_slot.is_none(), "票据只登记槽位");
        let scan = Outgoing::new(ReplyKind::Handler, "scan").supersede(slot.clone());
        assert_eq!(scan.supersede.as_deref(), Some(slot.as_str()), "扫码提示顶替票据");
        let done = Outgoing::new(ReplyKind::Handler, "done").recall_slot(slot.clone());
        assert_eq!(done.recall_slot.as_deref(), Some(slot.as_str()));
        assert!(done.supersede.is_none(), "终态不得再登记槽位");
    }
}
