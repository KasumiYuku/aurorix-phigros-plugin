use std::borrow::Cow;
use std::collections::BTreeMap;
use std::time::Duration;

use aurorix_log::{module, Level};

const MODULE: &str = "phigros";

const SNIPPET_LIMIT: usize = 120;

pub fn warn(message: &str, fields: &[(&'static str, String)]) {
    module(MODULE).log_fields(Level::Warn, message, collect(fields));
}

pub fn error(message: &str, fields: &[(&'static str, String)]) {
    module(MODULE).log_fields(Level::Error, message, collect(fields));
}

fn collect(fields: &[(&'static str, String)]) -> BTreeMap<Cow<'static, str>, String> {
    fields
        .iter()
        .map(|(key, value)| (Cow::Borrowed(*key), value.clone()))
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Kind {
    #[error("登录凭据无效")]
    TokenInvalid,
    #[error("登录会话已过期")]
    SessionExpired,
    #[error("云端限流")]
    RateLimited,
    #[error("请求超时")]
    Timeout,
    #[error("网络异常")]
    Network,
    #[error("上游状态异常")]
    UpstreamStatus,
    #[error("云端没有该资源")]
    NotFound,
    #[error("云端没有可用存档")]
    SaveEmpty,
    #[error("存档版本不支持")]
    SaveVersion,
    #[error("存档损坏")]
    CorruptSave,
    #[error("云端响应无法解析")]
    DecodeFailed,
    #[error("服务不可用")]
    ServiceDown,
}

impl Kind {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Kind::TokenInvalid => "token_invalid",
            Kind::SessionExpired => "session_expired",
            Kind::RateLimited => "rate_limited",
            Kind::Timeout => "timeout",
            Kind::Network => "network",
            Kind::UpstreamStatus => "upstream_status",
            Kind::NotFound => "not_found",
            Kind::SaveEmpty => "no_cloud_save",
            Kind::SaveVersion => "save_version",
            Kind::CorruptSave => "corrupt_save",
            Kind::DecodeFailed => "decode_failed",
            Kind::ServiceDown => "service_down",
        }
    }

    #[must_use]
    pub const fn transient(self) -> bool {
        matches!(self, Kind::Timeout | Kind::Network)
    }

    #[must_use]
    pub const fn severe(self) -> bool {
        !matches!(
            self,
            Kind::Network | Kind::Timeout | Kind::RateLimited | Kind::NotFound
        )
    }
}

#[derive(Clone, Debug, thiserror::Error)]
#[error("{message}")]
pub struct BackendError {
    pub kind: Kind,
    pub message: String,
    pub status: Option<u16>,
    pub snippet: String,
    pub operation: &'static str,
    pub elapsed: Duration,
}

impl BackendError {
    #[must_use]
    pub fn new(kind: Kind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            status: None,
            snippet: String::new(),
            operation: "",
            elapsed: Duration::ZERO,
        }
    }

    #[must_use]
    pub fn classify(status: u16, body: &str) -> Self {
        let kind = classify_kind(status, body);
        let message = match kind {
            Kind::TokenInvalid => String::from(
                "登录凭据已失效，请重新发送 /p bind 获取授权链接，或换一个有效的 sessionToken",
            ),
            Kind::SessionExpired => String::from("登录会话已过期，请重新发送 /p login 授权"),
            Kind::RateLimited => String::from("云端限流了，稍后再试"),
            Kind::NotFound => format!("云端没有这个资源（HTTP {status}）"),
            _ => format!("云端返回 {status}"),
        };
        Self {
            kind,
            message,
            status: Some(status),
            snippet: snippet(body),
            operation: "",
            elapsed: Duration::ZERO,
        }
    }

    pub fn decode(operation: &'static str, reason: impl std::fmt::Display) -> Self {
        Self::new(Kind::DecodeFailed, format!("云端响应无法解析：{reason}")).report(operation)
    }

    pub fn missing(operation: &'static str, field: &str) -> Self {
        Self::new(Kind::DecodeFailed, format!("云端响应缺少字段 {field}")).report(operation)
    }

    pub fn report(self, operation: &'static str) -> Self {
        self.logged(operation, Duration::ZERO)
    }

    #[must_use]
    pub fn logged(mut self, operation: &'static str, elapsed: Duration) -> Self {
        self.operation = operation;
        self.elapsed = elapsed;
        let fields = [
            ("op", String::from(operation)),
            ("kind", String::from(self.kind.code())),
            (
                "status",
                match self.status {
                    Some(code) => code.to_string(),
                    None => String::from("-"),
                },
            ),
            ("elapsed_ms", elapsed.as_millis().to_string()),
            ("detail", self.snippet.clone()),
        ];
        if self.kind.severe() {
            error("上游请求失败", &fields);
        } else {
            warn("上游请求失败", &fields);
        }
        self
    }
}

fn classify_kind(status: u16, body: &str) -> Kind {
    if let Some(code) = leancloud_code(body) {
        if code == 209 {
            return Kind::SessionExpired;
        }
        if matches!(code, 210..=212) {
            return Kind::TokenInvalid;
        }
    }
    if body.contains("sstk_invalid") {
        return Kind::TokenInvalid;
    }
    match status {
        401 | 403 => Kind::TokenInvalid,
        404 => Kind::NotFound,
        429 => Kind::RateLimited,
        _ => Kind::UpstreamStatus,
    }
}

fn leancloud_code(body: &str) -> Option<i64> {
    let value: serde_json::Value = match serde_json::from_str(body) {
        Ok(value) => value,
        Err(_) => return None,
    };
    value.get("code")?.as_i64()
}

fn snippet(body: &str) -> String {
    let text = body.trim();
    if text.len() <= SNIPPET_LIMIT {
        return text.to_owned();
    }
    let mut end = SNIPPET_LIMIT;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    match text.get(..end) {
        Some(head) => format!("{head}…"),
        None => String::new(),
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses_map_to_distinct_kinds() {
        assert_eq!(BackendError::classify(401, "").kind, Kind::TokenInvalid);
        assert_eq!(BackendError::classify(403, "").kind, Kind::TokenInvalid);
        assert_eq!(BackendError::classify(404, "").kind, Kind::NotFound);
        assert_eq!(BackendError::classify(429, "").kind, Kind::RateLimited);
        assert_eq!(BackendError::classify(503, "").kind, Kind::UpstreamStatus);
        assert_eq!(
            BackendError::classify(400, r#"{"code":211}"#).kind,
            Kind::TokenInvalid
        );
        assert_eq!(
            BackendError::classify(400, r#"{"code":209}"#).kind,
            Kind::SessionExpired
        );
        assert_eq!(
            BackendError::classify(200, r#"{"error":"x","code":"sstk_invalid"}"#).kind,
            Kind::TokenInvalid
        );
    }

    #[test]
    fn token_failures_never_look_like_an_empty_save() {
        for status in [400u16, 401, 403] {
            let error = BackendError::classify(status, r#"{"code":211}"#);
            assert!(
                matches!(error.kind, Kind::TokenInvalid | Kind::SessionExpired),
                "{status}"
            );
            assert_ne!(error.kind, Kind::SaveEmpty);
        }
        let expired = BackendError::classify(400, r#"{"code":209}"#);
        assert_eq!(expired.kind, Kind::SessionExpired);
        assert_ne!(expired.kind, Kind::SaveEmpty);
    }

    #[test]
    fn token_copy_keeps_the_bind_hint() {
        let error = BackendError::classify(401, "");
        assert!(error.message.contains("/p bind"));
        assert_eq!(error.status, Some(401));
        assert_eq!(error.to_string(), error.message);
    }

    #[test]
    fn snippet_is_bounded_and_char_safe() {
        let body = "错".repeat(200);
        let text = snippet(&body);
        assert!(text.len() <= SNIPPET_LIMIT + 4);
        assert!(text.ends_with('…'));
        assert_eq!(snippet("  ok  "), "ok");
    }

    #[test]
    fn retry_only_covers_transient_kinds() {
        assert!(Kind::Timeout.transient());
        assert!(Kind::Network.transient());
        assert!(!Kind::TokenInvalid.transient());
        assert!(!Kind::RateLimited.transient());
        assert!(!Kind::UpstreamStatus.transient());
        assert!(Kind::TokenInvalid.severe());
        assert!(!Kind::Timeout.severe());
    }
}
