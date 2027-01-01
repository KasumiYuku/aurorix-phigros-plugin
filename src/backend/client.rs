use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::{Semaphore, SemaphorePermit};

use crate::model::{Archive, Server};
use crate::settings::{Settings, SettingsStore};

use super::error::{BackendError, Kind};
use super::http;
use super::savefile::{self, SaveError};

#[derive(Clone, Copy, Debug)]
struct Endpoint {
    lc_base: &'static str,
    lc_id: &'static str,
    lc_key: &'static str,
}

fn endpoint_of(server: Server) -> Endpoint {
    match server {
        Server::Global => Endpoint {
            lc_base: "https://kviehlel.cloud.ap-sg.tapapis.com/1.1",
            lc_id: "kviehleldgxsagpozb",
            lc_key: "tG9CTm0LDD736k9HMM9lBZrbeBGRmUkjSfNLDNib",
        },
        Server::Cn => Endpoint {
            lc_base: "https://rak3ffdi.cloud.tds1.tapapis.cn/1.1",
            lc_id: "rAK3FfdieFob2Nn8Am",
            lc_key: "Qr9AEqtuoSVS3zeD6iVbM4ZC0AtkJcQ89tywVyi0",
        },
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayerInfo {
    pub object_id: String,
    pub nickname: String,
    pub avatar: String,
    pub short_id: String,
    pub joined_at: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SaveStamp {
    pub object_id: String,
    pub modified_at: i64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SaveRef {
    pub object_id: String,
    pub modified_at: i64,
    pub summary: String,
    pub url: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FetchedSave {
    pub archive: Archive,
    pub summary: crate::model::Summary,
    pub player: PlayerInfo,
    pub object_id: String,
    pub modified_at: i64,
}

pub struct SaveClient {
    settings: Arc<SettingsStore>,
    http: Mutex<Option<(String, reqwest::Client)>>,
    permits: Semaphore,
    applied: Mutex<i64>,
}

impl SaveClient {
    pub fn new() -> Result<Self, BackendError> {
        let path = crate::service::settings_path(&crate::assets_root());
        Ok(Self {
            settings: Arc::new(SettingsStore::load(Some(path))),
            http: Mutex::new(None),
            permits: Semaphore::new(0),
            applied: Mutex::new(0),
        })
    }

    pub fn settings_store(&self) -> &Arc<SettingsStore> {
        &self.settings
    }

    pub async fn player(
        &self,
        server: Server,
        token: &str,
    ) -> Result<PlayerInfo, BackendError> {
        let endpoint = endpoint_of(server);
        let url = format!("{}/users/me", endpoint.lc_base);
        let payload = self
            .get("player", &url, Some((endpoint, token)))
            .await?;
        parse_player(&payload)
    }

    pub async fn saves(
        &self,
        server: Server,
        token: &str,
        object_id: &str,
    ) -> Result<Vec<SaveRef>, BackendError> {
        let endpoint = endpoint_of(server);
        let where_clause = format!(
            "{{\"user\":{{\"__type\":\"Pointer\",\"className\":\"_User\",\"objectId\":\"{object_id}\"}}}}"
        );
        let url = format!(
            "{}/gamesaves?skip=0&limit=100&order=-modifiedAt&where={}&include=cover,gameFile",
            endpoint.lc_base,
            urlencode(&where_clause)
        );
        let payload = self
            .get("saves", &url, Some((endpoint, token)))
            .await?;
        parse_saves(&payload)
    }

    pub async fn download(&self, url: &str) -> Result<Vec<u8>, BackendError> {
        if url.is_empty() {
            return Err(BackendError::new(Kind::SaveEmpty, "存档缺少下载地址"));
        }
        self.get("save_file", url, None).await
    }

    pub async fn newest(
        &self,
        server: Server,
        token: &str,
        object_id: &str,
    ) -> Result<Option<SaveRef>, BackendError> {
        let mut saves = self.saves(server, token, object_id).await?;
        saves.retain(|item| !item.url.is_empty());
        saves.sort_by(|left, right| {
            right
                .modified_at
                .cmp(&left.modified_at)
                .then_with(|| left.object_id.cmp(&right.object_id))
        });
        Ok(saves.into_iter().next())
    }

    pub async fn probe(&self, server: Server, token: &str) -> Result<SaveStamp, BackendError> {
        let player = self.player(server, token).await?;
        let latest = self
            .newest(server, token, &player.object_id)
            .await?
            .ok_or_else(|| BackendError::new(Kind::SaveEmpty, "云端没有可用的存档文件"))?;
        Ok(SaveStamp {
            object_id: latest.object_id,
            modified_at: latest.modified_at,
        })
    }

    pub async fn archive(
        &self,
        server: Server,
        token: &str,
    ) -> Result<FetchedSave, BackendError> {
        let player = self.player(server, token).await?;
        let latest = self
            .newest(server, token, &player.object_id)
            .await?
            .ok_or_else(|| BackendError::new(Kind::SaveEmpty, "云端没有可用的存档文件"))?;
        let payload = self.download(&latest.url).await?;
        let archive = savefile::parse_zip(&payload).map_err(archive_error)?;
        let summary = savefile::parse_summary(&latest.summary).map_err(|error| {
            BackendError::new(Kind::CorruptSave, format!("存档摘要无法解析：{error}")).report("summary")
        })?;
        Ok(FetchedSave {
            archive,
            summary,
            player,
            object_id: latest.object_id,
            modified_at: latest.modified_at,
        })
    }

    fn http(&self, settings: &Settings) -> Result<reqwest::Client, BackendError> {
        let proxy = settings.save_proxy.trim();
        let mut guard = self
            .http
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some((cached, client)) = guard.as_ref() {
            if cached == proxy {
                return Ok(client.clone());
            }
        }
        let client = match proxy.is_empty() {
            true => http::shared()?.clone(),
            false => http::proxied(proxy)?,
        };
        *guard = Some((proxy.to_string(), client.clone()));
        Ok(client)
    }

    fn apply_limit(&self, want: i64) {
        let want = want.max(1);
        let mut applied = self
            .applied
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if *applied == want {
            return;
        }
        if want > *applied {
            self.permits.add_permits((want - *applied) as usize);
        } else {
            self.permits.forget_permits((*applied - want) as usize);
        }
        *applied = want;
    }

    async fn gate(&self, want: i64) -> Result<SemaphorePermit<'_>, BackendError> {
        self.apply_limit(want);
        self.permits
            .acquire()
            .await
            .map_err(|_| BackendError::new(Kind::ServiceDown, "出站并发闸已关闭"))
    }

    async fn get(
        &self,
        operation: &'static str,
        url: &str,
        session: Option<(Endpoint, &str)>,
    ) -> Result<Vec<u8>, BackendError> {
        let settings = self.settings.get();
        let client = self.http(&settings)?;
        let _permit = self.gate(settings.query_concurrency).await?;
        let timeout = Duration::from_secs(settings.save_timeout_seconds.max(1) as u64);
        let mut request = client.get(url).timeout(timeout);
        if let Some((endpoint, token)) = session {
            request = request
                .header("X-LC-Id", endpoint.lc_id)
                .header("X-LC-Key", endpoint.lc_key)
                .header("X-LC-Session", token);
        }
        http::get(operation, request).await
    }
}

pub fn archive_error(error: SaveError) -> BackendError {
    match error {
        SaveError::Version => BackendError::new(Kind::SaveVersion, error.to_string()).report("save"),
        _ => BackendError::new(Kind::CorruptSave, format!("存档无法解析：{error}")).report("save"),
    }
}

pub fn parse_player(payload: &[u8]) -> Result<PlayerInfo, BackendError> {
    let value: serde_json::Value = serde_json::from_slice(payload)
        .map_err(|error| BackendError::decode("player", error))?;
    let object_id = text_field(&value, "objectId");
    if object_id.is_empty() {
        return Err(BackendError::missing("player", "objectId"));
    }
    Ok(PlayerInfo {
        object_id,
        nickname: text_field(&value, "nickname"),
        avatar: text_field(&value, "avatar"),
        short_id: text_field(&value, "shortId"),
        joined_at: parse_time(&text_field(&value, "createdAt")),
    })
}

pub fn parse_saves(payload: &[u8]) -> Result<Vec<SaveRef>, BackendError> {
    let value: serde_json::Value = serde_json::from_slice(payload)
        .map_err(|error| BackendError::decode("saves", error))?;
    let results = match value.get("results").and_then(serde_json::Value::as_array) {
        Some(results) => results.as_slice(),
        None if value.get("code").is_some() => {
            return Err(BackendError::classify(200, &String::from_utf8_lossy(payload)).report("saves"))
        }
        None => &[],
    };
    Ok(results
        .iter()
        .map(|item| SaveRef {
            object_id: text_field(item, "objectId"),
            modified_at: stamp_of(item),
            summary: text_field(item, "summary"),
            url: item
                .get("gameFile")
                .and_then(|inner| inner.get("url"))
                .and_then(|inner| inner.as_str())
                .unwrap_or("")
                .to_string(),
        })
        .collect())
}

fn stamp_of(item: &serde_json::Value) -> i64 {
    let candidates = [
        item.get("modifiedAt"),
        item.get("updatedAt"),
        item.get("gameFile").and_then(|file| file.get("updatedAt")),
    ];
    for candidate in candidates.into_iter().flatten() {
        let text = match candidate.as_str() {
            Some(text) => text,
            None => match candidate.get("iso").and_then(|inner| inner.as_str()) {
                Some(text) => text,
                None => continue,
            },
        };
        let stamp = parse_time(text);
        if stamp > 0 {
            return stamp;
        }
    }
    0
}

fn text_field(value: &serde_json::Value, key: &str) -> String {
    value
        .get(key)
        .and_then(|item| item.as_str())
        .unwrap_or("")
        .to_string()
}

pub fn parse_time(text: &str) -> i64 {
    let text = text.trim();
    if text.is_empty() {
        return 0;
    }
    if let Ok(value) = chrono::DateTime::parse_from_rfc3339(text) {
        return value.timestamp();
    }
    for format in ["%Y-%m-%d %H:%M:%S", "%Y-%m-%dT%H:%M:%S"] {
        if let Ok(value) = chrono::NaiveDateTime::parse_from_str(text, format) {
            return value.and_utc().timestamp();
        }
    }
    0
}

fn urlencode(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 3);
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoints_match_go_constants() {
        let cn = endpoint_of(Server::Cn);
        assert_eq!(cn.lc_base, "https://rak3ffdi.cloud.tds1.tapapis.cn/1.1");
        assert_eq!(cn.lc_id, "rAK3FfdieFob2Nn8Am");
        let global = endpoint_of(Server::Global);
        assert_eq!(global.lc_base, "https://kviehlel.cloud.ap-sg.tapapis.com/1.1");
        assert_eq!(global.lc_id, "kviehleldgxsagpozb");
    }

    #[test]
    fn player_fields_come_from_json() {
        let payload = br#"{"objectId":"o1","nickname":"n","avatar":"a","shortId":"s","createdAt":"2021-03-04T05:06:07.123Z"}"#;
        let player = parse_player(payload).expect("要能解析");
        assert_eq!(player.object_id, "o1");
        assert_eq!(player.nickname, "n");
        assert_eq!(player.short_id, "s");
        assert!(player.joined_at > 0);
    }

    #[test]
    fn player_without_object_id_is_a_decode_failure() {
        let error = parse_player(br#"{"nickname":"n"}"#).expect_err("缺 objectId 要报错");
        assert_eq!(error.kind, Kind::DecodeFailed);
        assert_ne!(error.kind, Kind::SaveEmpty);
        let broken = parse_player(b"not json").expect_err("非法 JSON 要报错");
        assert_eq!(broken.kind, Kind::DecodeFailed);
    }

    #[test]
    fn saves_take_newest_by_modified_at() {
        let payload = br#"{"results":[{"objectId":"a","modifiedAt":{"iso":"2023-01-01T00:00:00Z"},"gameFile":{"url":"u1"}},{"objectId":"b","modifiedAt":{"iso":"2024-01-01T00:00:00Z"},"gameFile":{"url":"u2"}}]}"#;
        let mut saves = parse_saves(payload).expect("要能解析");
        assert_eq!(saves.len(), 2);
        saves.sort_by_key(|item| std::cmp::Reverse(item.modified_at));
        assert_eq!(saves[0].object_id, "b");
        assert_eq!(saves[0].url, "u2");
    }

    #[test]
    fn broken_save_list_is_not_an_empty_list() {
        let error = parse_saves(br#"{"code":211,"error":"token expired"}"#).expect_err("token 失效不能变成空列表");
        assert_eq!(error.kind, Kind::TokenInvalid);
        assert_eq!(parse_saves(br#"{"results":[]}"#).expect("空列表合法").len(), 0);
    }

    #[test]
    fn where_clause_is_percent_encoded() {
        let encoded = urlencode(r#"{"user":{"objectId":"x"}}"#);
        assert!(encoded.contains("%7B") || encoded.contains("%22"));
        assert!(!encoded.contains('"'));
    }

    #[test]
    fn probe_stamp_survives_alternate_fields_and_tie_breaks_deterministically() {
        let payload = br#"{"results":[
            {"objectId":"z","modifiedAt":{"iso":"not a time"},"updatedAt":{"iso":"2024-05-01T00:00:00Z"},"gameFile":{"url":"u1"}},
            {"objectId":"b","gameFile":{"url":"u2","updatedAt":"2024-05-01 00:00:00"}},
            {"objectId":"a","gameFile":{"url":"u3","updatedAt":"2024-05-01 00:00:00"}},
            {"objectId":"x","gameFile":{"url":"u4"}}
        ]}"#;
        let mut saves = parse_saves(payload).expect("要能解析");
        assert_eq!(saves.len(), 4);
        assert_eq!(saves[0].modified_at, 1_714_521_600);
        assert_eq!(saves[1].modified_at, 1_714_521_600);
        assert_eq!(saves[3].modified_at, 0);
        saves.retain(|item| !item.url.is_empty());
        saves.sort_by(|left, right| {
            right
                .modified_at
                .cmp(&left.modified_at)
                .then_with(|| left.object_id.cmp(&right.object_id))
        });
        assert_eq!(saves[0].object_id, "a");
        assert_eq!(saves[1].object_id, "b");
        assert_eq!(saves[2].object_id, "z");
        assert_eq!(saves[3].object_id, "x");
        assert_eq!(parse_time("2024-05-01 00:00:00"), 1_714_521_600);
    }
}
