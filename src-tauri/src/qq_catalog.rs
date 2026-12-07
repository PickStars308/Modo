use std::time::Duration;

use serde_json::{json, Map, Value};
use tauri::State;

const MUSICU: &str = "https://u.y.qq.com/cgi-bin/musicu.fcg";
const UA: &str = "QQMusic 14090008(android 10)";
const VERSION: i64 = 14090008;

pub struct QqCatalogState {
    client: reqwest::Client,
}

impl QqCatalogState {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::builder()
                .connect_timeout(Duration::from_secs(6))
                .timeout(Duration::from_secs(15))
                .build()
                .expect("http client"),
        }
    }

    fn comm() -> Value {
        // 设备号由本机硬件标识派生，保证 QQ 音乐各接口拿到同一台设备身份。
        let open_udid = crate::machine::device_hex(32);
        let android_id = crate::machine::device_hex(16);
        let mut comm = Map::new();
        comm.insert("ct".into(), json!(11));
        comm.insert("cv".into(), json!(VERSION));
        comm.insert("v".into(), json!(VERSION));
        comm.insert("chid".into(), json!("10003505"));
        comm.insert("tmeAppID".into(), json!("qqmusic"));
        comm.insert("QIMEI".into(), json!(""));
        comm.insert("QIMEI36".into(), json!(""));
        comm.insert("OpenUDID".into(), json!(open_udid));
        comm.insert("udid".into(), json!(open_udid));
        comm.insert("OpenUDID2".into(), json!(open_udid));
        comm.insert("aid".into(), json!(android_id));
        comm.insert("os_ver".into(), json!("10"));
        comm.insert("phonetype".into(), json!("MI 6"));
        comm.insert("devicelevel".into(), json!("29"));
        comm.insert("newdevicelevel".into(), json!("29"));
        comm.insert(
            "rom".into(),
            json!("xiaomi/iarim/sagit:10/eomam.200122.001/0000000:user/release-keys"),
        );
        Value::Object(comm)
    }

    async fn call(&self, module: &str, method: &str, param: Value) -> Result<Value, String> {
        let body = json!({
            "comm": Self::comm(),
            "req_0": { "module": module, "method": method, "param": param }
        });
        let response = self
            .client
            .post(MUSICU)
            .header(reqwest::header::USER_AGENT, UA)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body.to_string())
            .send()
            .await
            .map_err(|error| error.to_string())?;
        response.json().await.map_err(|error| error.to_string())
    }
}

fn text(value: Option<&Value>) -> String {
    value.and_then(Value::as_str).unwrap_or("").to_string()
}

fn cover_of(cover: &Value) -> String {
    for key in ["default_url", "big_url", "medium_url", "small_url"] {
        let value = text(cover.get(key));
        if !value.is_empty() {
            return value;
        }
    }
    String::new()
}

#[tauri::command]
pub async fn qq_music_catalog(state: State<'_, QqCatalogState>) -> Result<Value, String> {
    let mut items: Vec<Value> = Vec::new();

    if let Ok(value) = state
        .call("music.playlist.PlaylistSquare", "GetRecommendFeed", json!({ "From": 0, "Size": 24 }))
        .await
    {
        if let Some(list) = value
            .pointer("/req_0/data/List")
            .and_then(Value::as_array)
        {
            for entry in list {
                let basic = entry.pointer("/Playlist/basic").unwrap_or(&Value::Null);
                let id = basic.get("tid").and_then(Value::as_i64).unwrap_or(0);
                if id <= 0 {
                    continue;
                }
                let cover = basic.get("cover").map(cover_of).unwrap_or_default();
                items.push(json!({
                    "id": id,
                    "name": text(basic.get("title")),
                    "cover": cover,
                    "count": basic.get("song_cnt").and_then(Value::as_i64).unwrap_or(0),
                    "chart": false
                }));
            }
        }
    }

    if let Ok(value) = state
        .call("musicToplist.ToplistInfoServer", "GetAll", json!({}))
        .await
    {
        if let Some(groups) = value
            .pointer("/req_0/data/group")
            .and_then(Value::as_array)
        {
            for group in groups {
                let Some(list) = group.get("toplist").and_then(Value::as_array) else {
                    continue;
                };
                for chart in list {
                    let id = chart.get("topId").and_then(Value::as_i64).unwrap_or(0);
                    if id <= 0 {
                        continue;
                    }
                    let cover = ["headPicUrl", "frontPicUrl", "musichallPicUrl"]
                        .iter()
                        .map(|key| text(chart.get(*key)))
                        .find(|value| !value.is_empty())
                        .unwrap_or_default();
                    items.push(json!({
                        "id": id,
                        "name": text(chart.get("title")),
                        "cover": cover,
                        "count": chart.get("totalNum").and_then(Value::as_i64).unwrap_or(0),
                        "chart": true
                    }));
                }
            }
        }
    }

    if items.is_empty() {
        return Err("QQ音乐 歌单暂时没有数据".into());
    }
    Ok(json!({ "playlists": items }))
}
