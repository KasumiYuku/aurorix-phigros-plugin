use std::sync::OnceLock;
use std::time::{Duration, Instant};

use reqwest::{Client, RequestBuilder};

use super::error::{BackendError, Kind};

pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

const POOL_IDLE_PER_HOST: usize = 8;

const USER_AGENT: &str = "Aurorix-Phigros/0.1 LeanCloud-CSharp-SDK/1.0.3";

const MAX_BODY: usize = 16 << 20;

const MAX_ATTEMPTS: u32 = 3;

const BACKOFF_MS: u64 = 120;

const BACKOFF_JITTER_MS: u64 = 60;

static SHARED: OnceLock<Result<Client, BackendError>> = OnceLock::new();

pub fn shared() -> Result<&'static Client, BackendError> {
    SHARED
        .get_or_init(|| build(None))
        .as_ref()
        .map_err(Clone::clone)
}

pub fn proxied(proxy: &str) -> Result<Client, BackendError> {
    build(Some(proxy))
}

fn build(proxy: Option<&str>) -> Result<Client, BackendError> {
    let mut builder = Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(REQUEST_TIMEOUT)
        .pool_max_idle_per_host(POOL_IDLE_PER_HOST)
        .tcp_keepalive(Duration::from_secs(60));
    if let Some(proxy) = proxy {
        let parsed = reqwest::Proxy::all(proxy)
            .map_err(|error| BackendError::new(Kind::Network, format!("代理配置无效：{error}")))?;
        builder = builder.proxy(parsed);
    }
    builder
        .build()
        .map_err(|error| BackendError::new(Kind::Network, format!("HTTP 客户端初始化失败：{error}")))
}

pub async fn get(operation: &'static str, request: RequestBuilder) -> Result<Vec<u8>, BackendError> {
    send(operation, request, true).await
}

pub async fn post(operation: &'static str, request: RequestBuilder) -> Result<Vec<u8>, BackendError> {
    send(operation, request, false).await
}

async fn send(
    operation: &'static str,
    request: RequestBuilder,
    idempotent: bool,
) -> Result<Vec<u8>, BackendError> {
    let started = Instant::now();
    let mut attempt = 1_u32;
    let mut pending = request;
    loop {
        let retry = if idempotent && attempt < MAX_ATTEMPTS {
            pending.try_clone()
        } else {
            None
        };
        match execute(pending).await {
            Ok(body) => return Ok(body),
            Err(error) => match retry {
                Some(next) if retryable(&error) => {
                    tokio::time::sleep(backoff(attempt)).await;
                    attempt += 1;
                    pending = next;
                }
                _ => return Err(error.logged(operation, started.elapsed())),
            },
        }
    }
}

async fn execute(request: RequestBuilder) -> Result<Vec<u8>, BackendError> {
    let response = request.send().await.map_err(transport)?;
    let status = response.status().as_u16();
    let body = response.bytes().await.map_err(transport)?;
    if body.len() > MAX_BODY {
        return Err(BackendError::new(
            Kind::UpstreamStatus,
            "云端响应超过体积上限",
        ));
    }
    if !(200..300).contains(&status) {
        return Err(BackendError::classify(
            status,
            &String::from_utf8_lossy(&body),
        ));
    }
    Ok(body.to_vec())
}

fn transport(error: reqwest::Error) -> BackendError {
    let kind = if error.is_timeout() {
        Kind::Timeout
    } else {
        Kind::Network
    };
    BackendError::new(kind, error.to_string())
}

fn retryable(error: &BackendError) -> bool {
    if error.kind.transient() {
        return true;
    }
    error.kind == Kind::UpstreamStatus && matches!(error.status, Some(502..=504))
}

fn backoff(attempt: u32) -> Duration {
    let base = BACKOFF_MS << (attempt - 1).min(2);
    Duration::from_millis(base + rand::random::<u64>() % BACKOFF_JITTER_MS)
}
