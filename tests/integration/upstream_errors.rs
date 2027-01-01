use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use aurorix_phigros_plugin::backend::client::{archive_error, parse_player, parse_saves};
use aurorix_phigros_plugin::backend::error::Kind;
use aurorix_phigros_plugin::backend::{http, savefile};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

struct Upstream {
    base: String,
    hits: Arc<AtomicUsize>,
}

impl Upstream {
    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }

    fn hits(&self) -> usize {
        self.hits.load(Ordering::SeqCst)
    }
}

async fn upstream(status_line: &'static str, body: &'static str) -> Upstream {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("要能监听回环端口");
    let address = listener.local_addr().expect("要能取到端口");
    let hits = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&hits);
    tokio::spawn(async move {
        loop {
            let accepted = listener.accept().await;
            let Ok((mut socket, _)) = accepted else {
                return;
            };
            counter.fetch_add(1, Ordering::SeqCst);
            tokio::spawn(async move {
                let mut buffer = [0u8; 2048];
                let _read = socket.read(&mut buffer).await;
                let response = format!(
                    "{status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _written = socket.write_all(response.as_bytes()).await;
                let _closed = socket.shutdown().await;
            });
        }
    });
    Upstream {
        base: format!("http://{address}"),
        hits,
    }
}

async fn silent_upstream() -> Upstream {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("要能监听回环端口");
    let address = listener.local_addr().expect("要能取到端口");
    let hits = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&hits);
    tokio::spawn(async move {
        loop {
            let accepted = listener.accept().await;
            let Ok((socket, _)) = accepted else {
                return;
            };
            counter.fetch_add(1, Ordering::SeqCst);
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_secs(5)).await;
                drop(socket);
            });
        }
    });
    Upstream {
        base: format!("http://{address}"),
        hits,
    }
}

fn client() -> &'static reqwest::Client {
    http::shared().expect("要能建出共享客户端")
}

async fn status_error(status_line: &'static str) -> (aurorix_phigros_plugin::backend::BackendError, usize) {
    let server = upstream(status_line, r#"{"code":0,"error":"boom"}"#).await;
    let error = http::get("probe", client().get(server.url("/probe")))
        .await
        .expect_err("非 2xx 必须报错");
    (error, server.hits())
}

#[tokio::test]
async fn unauthorized_is_a_token_failure() {
    let (error, hits) = status_error("HTTP/1.1 401 Unauthorized").await;
    assert_eq!(error.kind, Kind::TokenInvalid);
    assert_eq!(error.status, Some(401));
    assert_ne!(error.kind, Kind::SaveEmpty);
    assert_eq!(hits, 1, "401 不允许重试");
}

#[tokio::test]
async fn forbidden_is_a_token_failure() {
    let (error, hits) = status_error("HTTP/1.1 403 Forbidden").await;
    assert_eq!(error.kind, Kind::TokenInvalid);
    assert_ne!(error.kind, Kind::SaveEmpty);
    assert_eq!(hits, 1, "403 不允许重试");
}

#[tokio::test]
async fn expired_session_is_not_a_token_failure() {
    let server = upstream("HTTP/1.1 400 Bad Request", r#"{"code":209,"error":"expired"}"#).await;
    let error = http::get("probe", client().get(server.url("/probe")))
        .await
        .expect_err("400 必须报错");
    assert_eq!(error.kind, Kind::SessionExpired);
    assert_ne!(error.kind, Kind::TokenInvalid);
    assert_ne!(error.kind, Kind::SaveEmpty);
    assert_eq!(server.hits(), 1);
}

#[tokio::test]
async fn missing_resource_is_not_found() {
    let (error, hits) = status_error("HTTP/1.1 404 Not Found").await;
    assert_eq!(error.kind, Kind::NotFound);
    assert_eq!(server_status(&error), Some(404));
    assert_eq!(hits, 1, "404 不允许重试");
}

#[tokio::test]
async fn rate_limited_is_not_retried() {
    let (error, hits) = status_error("HTTP/1.1 429 Too Many Requests").await;
    assert_eq!(error.kind, Kind::RateLimited);
    assert_eq!(hits, 1, "429 不允许重试");
}

#[tokio::test]
async fn server_error_stays_an_upstream_status() {
    let (error, hits) = status_error("HTTP/1.1 500 Internal Server Error").await;
    assert_eq!(error.kind, Kind::UpstreamStatus);
    assert_eq!(server_status(&error), Some(500));
    assert_eq!(hits, 1, "500 不属于瞬时抖动，不重试");
}

#[tokio::test]
async fn gateway_errors_retry_at_most_twice() {
    let (error, hits) = status_error("HTTP/1.1 503 Service Unavailable").await;
    assert_eq!(error.kind, Kind::UpstreamStatus);
    assert_eq!(server_status(&error), Some(503));
    assert!((2..=3).contains(&hits), "503 应重试但最多 2 次，实际 {hits}");
}

#[tokio::test]
async fn slow_upstream_is_a_timeout_not_a_save() {
    let server = silent_upstream().await;
    let request = client()
        .get(server.url("/slow"))
        .timeout(Duration::from_millis(150));
    let error = http::get("probe", request).await.expect_err("超时必须报错");
    assert_eq!(error.kind, Kind::Timeout);
    assert_ne!(error.kind, Kind::SaveEmpty);
    assert!(server.hits() >= 1);
}

#[tokio::test]
async fn refused_connection_is_a_network_error() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("要能监听回环端口");
    let address = listener.local_addr().expect("要能取到端口");
    drop(listener);
    let request = client().get(format!("http://{address}/dead"));
    let error = http::get("probe", request).await.expect_err("连接失败必须报错");
    assert_eq!(error.kind, Kind::Network);
    assert_ne!(error.kind, Kind::SaveEmpty);
}

#[test]
fn broken_json_is_a_decode_failure() {
    let saves = parse_saves(b"<html>502</html>").expect_err("非法 JSON 要报错");
    assert_eq!(saves.kind, Kind::DecodeFailed);
    assert_ne!(saves.kind, Kind::SaveEmpty);
    let player = parse_player(b"").expect_err("空响应要报错");
    assert_eq!(player.kind, Kind::DecodeFailed);
    assert_ne!(player.kind, Kind::SaveEmpty);
}

#[test]
fn empty_save_list_is_not_a_token_failure() {
    let saves = parse_saves(br#"{"results":[]}"#).expect("空列表是合法响应");
    assert!(saves.is_empty());
}

#[test]
fn corrupt_save_is_never_an_empty_save() {
    let error = savefile::parse_zip(b"definitely not a save")
        .map_err(archive_error)
        .expect_err("损坏存档要报错");
    assert_eq!(error.kind, Kind::CorruptSave);
    assert_ne!(error.kind, Kind::SaveEmpty);
    assert_ne!(error.kind, Kind::TokenInvalid);
}

fn server_status(error: &aurorix_phigros_plugin::backend::BackendError) -> Option<u16> {
    error.status
}
