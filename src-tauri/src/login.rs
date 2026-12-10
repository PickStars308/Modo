use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

use aes::cipher::{BlockEncrypt, KeyInit};
use aes::Aes128;
use aes_gcm::aead::Aead;
use aes_gcm::{Aes256Gcm, Nonce};
use rand::Rng;
use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Manager, State};

use crate::credentials;

const EAPI_KEY: &[u8] = b"e82ckenh8dichen8";
const EAPI_DOMAIN: &str = "https://interface.music.163.com";
const EAPI_URI_SEP: &str = "-36cd479b6b5-";
const UA: &str = "NeteaseMusic 9.0.90/5038 (iPhone; iOS 16.2; zh_CN)";
const APPVER: &str = "3.1.17.204416";
const CHANNEL: &str = "netease";

fn ecb_hex(plain: &str) -> String {
    let cipher = Aes128::new_from_slice(EAPI_KEY).expect("eapi key");
    let mut data = plain.as_bytes().to_vec();
    let pad = 16 - data.len() % 16;
    data.extend(std::iter::repeat(pad as u8).take(pad));
    let mut out = String::with_capacity(data.len() * 2);
    for chunk in data.chunks(16) {
        let mut block = [0u8; 16];
        block.copy_from_slice(chunk);
        cipher.encrypt_block((&mut block).into());
        for byte in block {
            out.push_str(&format!("{:02X}", byte));
        }
    }
    out
}

fn eapi_params(uri: &str, payload: &Value) -> String {
    let text = payload.to_string();
    let message = format!("nobody{}use{}md5forencrypt", uri, text);
    let digest = crate::crypto::md5_hex(&message);
    let data = format!("{}{}{}{}{}", uri, EAPI_URI_SEP, text, EAPI_URI_SEP, digest);
    ecb_hex(&data)
}

fn cipher(key: &[u8; 32]) -> Aes256Gcm {
    Aes256Gcm::new_from_slice(key).expect("aes key")
}

fn open(key: &[u8; 32], path: &Path) -> Option<String> {
    let blob = std::fs::read(path).ok()?;
    if blob.len() <= 12 {
        return None;
    }
    let (nonce, body) = blob.split_at(12);
    let plain = cipher(key).decrypt(Nonce::from_slice(nonce), body).ok()?;
    String::from_utf8(plain).ok()
}

pub struct LoginState {
    client: reqwest::Client,
    jar: Mutex<HashMap<String, String>>,
    device_id: String,
}

impl LoginState {
    pub(crate) async fn renew_session(&self) {
        let header = self.device_header();
        let Some(token) = header["MUSIC_U"].as_str().filter(|value| !value.is_empty()) else { return };
        let uri = "/api/login/token/refresh";
        let params = eapi_params(uri, &json!({ "header": header.clone(), "e_r": false }));
        let Ok(response) = self.client.post(format!("{EAPI_DOMAIN}/eapi/login/token/refresh"))
            .header("User-Agent", UA)
            .header("Cookie", self.cookie_header(&header))
            .form(&[("params", params)])
            .send().await else { return };
        let updates: HashMap<_, _> = response.headers().get_all("set-cookie").iter()
            .filter_map(|value| value.to_str().ok()?.split(';').next()?.split_once('='))
            .map(|(name, value)| (name.trim().to_string(), value.trim().to_string()))
            .collect();
        let Ok(body) = response.json::<Value>().await else { return };
        if body["code"].as_i64() != Some(200) || !updates.get("MUSIC_U").is_some_and(|value| !value.is_empty()) {
            return;
        }
        let mut jar = self.jar.lock().expect("cookie jar");
        if jar.get("MUSIC_U").map(String::as_str) != Some(token) { return; }
        jar.extend(updates);
        drop(jar);
        self.save();
    }

    pub fn new(app: &AppHandle) -> Self {
        let dir = app.path().app_data_dir().ok();
        let mut stored: Option<String> = credentials::get("netease");
        if stored.is_none() {
            if let Some(dir) = &dir {
                let session_file = dir.join("session.bin");
                let key_file = dir.join("session.key");
                if let (Ok(bytes), true) = (std::fs::read(&key_file), session_file.exists()) {
                    if bytes.len() == 32 {
                        let mut key = [0u8; 32];
                        key.copy_from_slice(&bytes);
                        stored = open(&key, &session_file);
                    }
                }
                if stored.is_some() {
                    if let Some(text) = &stored {
                        credentials::set("netease", text);
                    }
                    let _ = std::fs::remove_file(&session_file);
                    let _ = std::fs::remove_file(&key_file);
                }
            }
        }

        let mut jar = HashMap::new();
        if let Some(text) = stored {
            for pair in text.split(';') {
                if let Some((name, value)) = pair.trim().split_once('=') {
                    jar.insert(name.trim().to_string(), value.trim().to_string());
                }
            }
        }

        // deviceId 优先沿用已保存的会话；首次生成时用本机硬件标识派生，
        // 让同一台机器得到稳定且真实的设备号，取不到硬件标识才退回随机。
        let device_id = jar.get("deviceId").cloned().unwrap_or_else(|| {
            let seed = crate::machine::device_seed();
            if seed == 0 {
                format!("{:016X}", rand::thread_rng().r#gen::<u64>())
            } else {
                format!("{seed:016X}")
            }
        });
        jar.insert("deviceId".to_string(), device_id.clone());

        Self {
            client: reqwest::Client::builder()
                .connect_timeout(std::time::Duration::from_secs(5))
                .timeout(std::time::Duration::from_secs(10))
                .build()
                .expect("http client"),
            jar: Mutex::new(jar),
            device_id,
        }
    }

    fn has_session(&self) -> bool {
        self.jar
            .lock()
            .map(|jar| jar.contains_key("MUSIC_U"))
            .unwrap_or(false)
    }

    fn device_header(&self) -> Value {
        let mut header = json!({
            "osver": crate::machine::osver(),
            "deviceId": self.device_id,
            "os": "pc",
            "appver": APPVER,
            "versioncode": "140",
            "mobilename": "",
            "buildver": format!("{}", now_secs()),
            "resolution": crate::machine::resolution(),
            "__csrf": "",
            "channel": CHANNEL,
            "requestId": format!("{}_{:04}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis(), rand::thread_rng().gen_range(0..10000)),
        });
        let jar = self.jar.lock().expect("cookie jar");
        for name in ["MUSIC_U", "MUSIC_A", "__csrf"] {
            if let Some(value) = jar.get(name) {
                header[name] = Value::String(value.clone());
            }
        }
        header
    }

    fn cookie_header(&self, header: &Value) -> String {
        let jar = self.jar.lock().expect("cookie jar");
        let mut pairs: Vec<(String, String)> = Vec::new();

        if let Some(map) = header.as_object() {
            for (name, value) in map {
                if let Some(text) = value.as_str() {
                    pairs.push((name.clone(), text.to_string()));
                }
            }
        }
        for name in ["MUSIC_U", "MUSIC_A", "NMTID"] {
            if header.get(name).is_some() {
                continue;
            }
            if let Some(value) = jar.get(name) {
                pairs.push((name.to_string(), value.clone()));
            }
        }

        pairs
            .iter()
            .map(|(name, value)| {
                format!(
                    "{}={}",
                    crate::crypto::percent_encode(name),
                    crate::crypto::percent_encode(value)
                )
            })

            .collect::<Vec<_>>()
            .join("; ")
    }

    fn absorb(&self, response: &reqwest::Response) {
        let mut jar = self.jar.lock().expect("cookie jar");
        for value in response.headers().get_all("set-cookie") {
            let Ok(text) = value.to_str() else { continue };
            let Some(pair) = text.split(';').next() else {
                continue;
            };
            if let Some((name, value)) = pair.split_once('=') {
                jar.insert(name.trim().to_string(), value.trim().to_string());
            }
        }
    }

    fn save(&self) {
        let jar = self.jar.lock().expect("cookie jar");
        let text = jar
            .iter()
            .map(|(name, value)| format!("{}={}", name, value))
            .collect::<Vec<_>>()
            .join(";");
        credentials::set("netease", &text);
    }

    fn clear(&self) {
        self.jar.lock().expect("cookie jar").clear();
        credentials::remove("netease");
    }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|time| time.as_secs())
        .unwrap_or(0)
}

async fn eapi_post(state: &LoginState, uri: &str, mut payload: Value) -> Result<Value, String> {
    let header = state.device_header();
    if let Some(map) = payload.as_object_mut() {
        map.insert("header".to_string(), header.clone());
        map.insert("e_r".to_string(), Value::Bool(false));
    }
    let params = eapi_params(uri, &payload);
    let cookie = state.cookie_header(&header);
    let response = state
        .client
        .post(format!("{}/eapi/{}", EAPI_DOMAIN, uri.trim_start_matches("/api/")))
        .header("User-Agent", UA)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .header("Cookie", cookie)
        .form(&[("params", params)])
        .send()
        .await
        .map_err(|error| error.to_string())?;

    state.absorb(&response);
    let status = response.status();
    let text = response.text().await.map_err(|error| error.to_string())?;
    serde_json::from_str(&text).map_err(|_| format!("HTTP {} {}", status.as_u16(), text))
}

#[derive(Serialize)]
pub struct QrPayload {
    key: String,
    url: String,
}

#[derive(Serialize)]
pub struct QrState {
    code: u32,
    message: String,
    nickname: String,
    avatar: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    logged_in: bool,
    nickname: String,
    avatar: String,
    user_id: u64,
    vip_type: u64,
}

#[derive(Serialize)]
pub struct Track {
    id: u64,
    name: String,
    artist_id: u64,
    artist: String,
    cover: String,
}

#[derive(Serialize)]
pub struct Playlist {
    id: u64,
    name: String,
    cover: String,
    count: u64,
    editable: bool,
    liked: bool,
}

#[tauri::command]
pub async fn qr_login_key(state: State<'_, LoginState>) -> Result<QrPayload, String> {
    let body = eapi_post(state.inner(), "/api/login/qrcode/unikey", json!({ "type": 3 })).await?;
    let key = body
        .get("unikey")
        .and_then(|value| value.as_str())
        .unwrap_or("")
        .to_string();
    if key.is_empty() {
        return Err(format!("获取二维码失败: {}", body));
    }
    Ok(QrPayload {
        url: format!("https://music.163.com/login?codekey={}", key),
        key,
    })
}

#[tauri::command]
pub async fn qr_login_check(state: State<'_, LoginState>, key: String) -> Result<QrState, String> {
    let body = eapi_post(
        state.inner(),
        "/api/login/qrcode/client/login",
        json!({ "key": key, "type": 3 }),
    )
    .await?;
    let code = body.get("code").and_then(|value| value.as_u64()).unwrap_or(0) as u32;
    let message = body
        .get("message")
        .and_then(|value| value.as_str())
        .unwrap_or("")
        .to_string();

    let mut nickname = String::new();
    let mut avatar = String::new();

    if code == 803 {
        state.save();
        if let Ok(status) = eapi_post(state.inner(), "/api/w/nuser/account/get", json!({})).await {
            if let Some(profile) = status.get("profile") {
                nickname = profile
                    .get("nickname")
                    .and_then(|value| value.as_str())
                    .unwrap_or("")
                    .to_string();
                avatar = profile
                    .get("avatarUrl")
                    .and_then(|value| value.as_str())
                    .unwrap_or("")
                    .to_string();
            }
            state.save();
        }
    }

    Ok(QrState {
        code,
        message,
        nickname,
        avatar,
    })
}

#[tauri::command]
pub async fn login_status(state: State<'_, LoginState>) -> Result<Session, String> {
    let body = eapi_post(state.inner(), "/api/w/nuser/account/get", json!({})).await?;
    let profile = body.get("profile").filter(|value| {
        value
            .get("userId")
            .and_then(Value::as_u64)
            .unwrap_or(0)
            > 0
    });
    Ok(Session {
        logged_in: profile.is_some(),
        nickname: profile
            .and_then(|value| value.get("nickname"))
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .to_string(),
        avatar: profile
            .and_then(|value| value.get("avatarUrl"))
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .to_string(),
        user_id: profile
            .and_then(|value| value.get("userId"))
            .and_then(|value| value.as_u64())
            .unwrap_or(0),
        vip_type: profile
            .and_then(|value| value.get("vipType"))
            .and_then(|value| value.as_u64())
            .unwrap_or(0),
    })
}

/// 网易云的字段类型并不稳定：`specialType`、`creator.userId` 都出现过数字与字符串两种形态。
/// 只认 `as_u64` 会让「我喜欢的音乐」这一条直接消失（`specialType` 读成 0 → 不当成喜欢），
/// 表现为「点了喜欢、列表里却没有这个歌单」。
fn loose_u64(value: Option<&Value>) -> Option<u64> {
    match value? {
        Value::Number(number) => number.as_u64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

#[tauri::command]
pub async fn user_playlists(
    state: State<'_, LoginState>,
    uid: u64,
) -> Result<Vec<Playlist>, String> {
    let body = eapi_post(
        state.inner(),
        "/api/user/playlist",
        json!({ "uid": uid, "limit": 50, "offset": 0 }),
    )
    .await?;
    let list = body
        .get("playlist")
        .and_then(|value| value.as_array())
        .cloned()
        .unwrap_or_default();
    Ok(list
        .iter()
        .map(|item| {
            let owned = loose_u64(
                item.get("creator")
                    .and_then(|creator| creator.get("userId"))
                    .or_else(|| item.get("userId")),
            ) == Some(uid);
            let special_type = loose_u64(item.get("specialType")).unwrap_or(0);
            Playlist {
            editable: owned && special_type == 0,
            liked: owned && special_type == 5,
            id: loose_u64(item.get("id")).unwrap_or(0),
            name: item
                .get("name")
                .and_then(|value| value.as_str())
                .unwrap_or("")
                .to_string(),
            cover: item
                .get("coverImgUrl")
                .and_then(|value| value.as_str())
                .unwrap_or("")
                .to_string(),
            count: loose_u64(item.get("trackCount")).unwrap_or(0),
            }
        })
        .collect())
}

#[tauri::command]
pub async fn playlist_tracks(
    state: State<'_, LoginState>,
    id: u64,
) -> Result<Vec<Track>, String> {
    let body = eapi_post(
        state.inner(),
        "/api/playlist/detail",
        json!({ "id": id, "n": 200 }),
    )
    .await?;

    let items: Vec<Value> = body
        .get("result")
        .and_then(|value| value.get("tracks"))
        .or_else(|| body.get("playlist").and_then(|value| value.get("tracks")))
        .or_else(|| {
            body.get("result")
                .and_then(|value| value.get("playlist"))
                .and_then(|value| value.get("tracks"))
        })
        .and_then(|value| value.as_array())
        .cloned()
        .unwrap_or_default();

    Ok(map_tracks(&items))
}

#[tauri::command]
pub async fn search_netease(state: State<'_, LoginState>, keyword: String) -> Result<Vec<Track>, String> {
    let songs = netease_search_items(&state, &keyword, "song").await?;
    Ok(map_tracks(&songs))
}

async fn netease_search_items(state: &LoginState, keyword: &str, kind: &str) -> Result<Vec<Value>, String> {
    let (code, field) = match kind {
        "song" => (1, "songs"),
        "album" => (10, "albums"),
        "artist" => (100, "artists"),
        "playlist" => (1000, "playlists"),
        _ => return Err("未知的搜索类型".into()),
    };
    let body = eapi_post(state, "/api/cloudsearch/pc", json!({
        "s": keyword.trim(), "type": code, "limit": 30, "offset": 0, "total": true,
    })).await?;
    if body.get("code").and_then(Value::as_i64) != Some(200) {
        return Err("网易云搜索请求失败".into());
    }
    Ok(body["result"][field].as_array().cloned().unwrap_or_default())
}

#[tauri::command]
pub async fn search_netease_catalog(state: State<'_, LoginState>, keyword: String, kind: String) -> Result<Vec<Value>, String> {
    netease_search_items(&state, &keyword, &kind).await
}

#[tauri::command]
pub async fn netease_hot_search(state: State<'_, LoginState>) -> Result<Vec<String>, String> {
    let body = eapi_post(&state, "/api/search/hot", json!({ "type": 1111 })).await?;
    let items = body.pointer("/result/hots").and_then(Value::as_array).ok_or("热搜暂不可用")?;
    Ok(items.iter().filter_map(|item| item["first"].as_str().map(str::to_owned)).collect())
}

#[tauri::command]
pub async fn netease_search_suggestions(state: State<'_, LoginState>, keyword: String) -> Result<Vec<String>, String> {
    let body = eapi_post(&state, "/api/search/suggest/keyword", json!({ "s": keyword.trim() })).await?;
    Ok(body.pointer("/result/allMatch").and_then(Value::as_array).into_iter().flatten()
        .filter_map(|item| item["keyword"].as_str().map(str::to_owned)).collect())
}

#[tauri::command]
pub async fn netease_album_tracks(state: State<'_, LoginState>, id: u64) -> Result<Vec<Track>, String> {
    let body = eapi_post(&state, &format!("/api/v1/album/{id}"), json!({})).await?;
    let songs = body["songs"].as_array().ok_or("专辑歌曲暂不可用")?;
    Ok(map_tracks(songs))
}

fn map_tracks(items: &[Value]) -> Vec<Track> {
    items
        .iter()
        .filter(|item| item.get("id").and_then(|value| value.as_u64()).is_some())
        .map(|item| Track {
            id: item.get("id").and_then(|value| value.as_u64()).unwrap_or(0),
            name: item
                .get("name")
                .and_then(|value| value.as_str())
                .unwrap_or("")
                .to_string(),
            artist_id: item
                .get("ar")
                .and_then(|value| value.as_array())
                .and_then(|value| value.first())
                .and_then(|value| value.get("id"))
                .or_else(|| {
                    item.get("artists")
                        .and_then(|value| value.as_array())
                        .and_then(|value| value.first())
                        .and_then(|value| value.get("id"))
                })
                .and_then(|value| value.as_u64())
                .unwrap_or(0),
            artist: item
                .get("ar")
                .and_then(|value| value.as_array())
                .and_then(|value| value.first())
                .and_then(|value| value.get("name"))
                .or_else(|| {
                    item.get("artists")
                        .and_then(|value| value.as_array())
                        .and_then(|value| value.first())
                        .and_then(|value| value.get("name"))
                })
                .and_then(|value| value.as_str())
                .unwrap_or("")
                .to_string(),
            cover: item
                .get("al")
                .and_then(|value| value.get("picUrl"))
                .or_else(|| item.get("album").and_then(|value| value.get("picUrl")))
                .and_then(|value| value.as_str())
                .unwrap_or("")
                .to_string(),
        })
        .collect()
}

/// 把歌单接口里的 id 拼进请求体：数字直接用，字符串去掉引号再用。
fn json_id(value: &Value) -> String {
    match value {
        Value::String(text) => text.trim().to_string(),
        other => other.to_string(),
    }
}

#[tauri::command]
pub async fn liked_tracks(state: State<'_, LoginState>, uid: u64) -> Result<Vec<Track>, String> {
    // 参考 netmusic-api 的 module/likelist.js：eapi 下取红心列表是 `/api/song/like/get`，
    // 老的 `/api/likelist` 是 weapi 时代的路径，eapi 请求它拿不到 ids —— 表现就是
    // 「红心点了、歌单里一首都没有」。两个都试，兼容不同账号与接口版本。
    let mut body = eapi_post(state.inner(), "/api/song/like/get", json!({ "uid": uid })).await?;
    if body.get("ids").is_none() {
        if let Ok(fallback) = eapi_post(state.inner(), "/api/likelist", json!({ "uid": uid })).await {
            if fallback.get("ids").is_some() {
                body = fallback;
            }
        }
    }
    let ids: Vec<Value> = body
        .get("ids")
        .and_then(|value| value.as_array())
        .cloned()
        .unwrap_or_default();
    if ids.is_empty() {
        // 把状态码和原文打到终端：能直接区分「接口不认路径」和「账号确实没有红心」。
        eprintln!(
            "[MODO] 红心列表为空（uid={uid}）：{}",
            serde_json::to_string(&body).unwrap_or_else(|_| "<无法序列化>".into())
        );
        return Ok(Vec::new());
    }
    // 之前只取前 100 首，喜欢超过 100 首就会丢歌；改成按批取全部。
    let mut tracks = Vec::new();
    for chunk in ids.chunks(500) {
        // 参考 module/song_detail.js：批量详情走 v3，用 `c=[{"id":..}]` 字符串传参。
        let c = format!(
            "[{}]",
            chunk.iter().map(|id| format!("{{\"id\":{}}}", json_id(id))).collect::<Vec<_>>().join(",")
        );
        let detail = eapi_post(state.inner(), "/api/v3/song/detail", json!({ "c": c })).await?;
        let mut songs = detail
            .get("songs")
            .and_then(|value| value.as_array())
            .cloned()
            .unwrap_or_default();
        if songs.is_empty() {
            // v3 不可用时退回老接口，别让整份红心列表跟着空掉。
            let legacy = eapi_post(state.inner(), "/api/song/detail", json!({ "ids": chunk })).await?;
            songs = legacy
                .get("songs")
                .and_then(|value| value.as_array())
                .cloned()
                .unwrap_or_default();
        }
        if songs.is_empty() {
            eprintln!("[MODO] 红心歌曲详情为空：本次请求 {} 首", chunk.len());
        }
        tracks.extend(map_tracks(&songs));
    }
    Ok(tracks)
}

/// 编辑普通歌曲歌单。仅在新增歌曲成功时返回 true。
#[tauri::command]
pub async fn playlist_tracks_edit(
    state: State<'_, LoginState>,
    playlist_id: u64,
    track_id: u64,
    remove: bool,
) -> Result<bool, String> {
    if !state.has_session() {
        return Err("请先登录网易云音乐".to_string());
    }
    let body = eapi_post(
        state.inner(),
        "/api/playlist/manipulate/tracks",
        json!({
            "op": if remove { "del" } else { "add" },
            "pid": playlist_id,
            "trackIds": json!([track_id.to_string()]).to_string(),
            "imme": "true",
        }),
    )
    .await?;
    let code = body.get("code").and_then(Value::as_i64)
        .ok_or_else(|| "歌单操作失败：服务器未返回状态码".to_string())?;
    let message = body
        .get("message")
        .or_else(|| body.get("msg"))
        .and_then(Value::as_str)
        .unwrap_or("");
    if code == 200 {
        Ok(!remove)
    } else if !remove && ["已存在", "已在歌单", "已经在歌单", "已在该歌单", "已经在该歌单"]
        .iter()
        .any(|text| message.contains(*text))
    {
        Ok(false)
    } else if message.is_empty() {
        Err(format!("歌单操作失败（code {code}）"))
    } else {
        Err(format!("歌单操作失败：{message}"))
    }
}

/// 红心 / 取消红心（参考实现：`POST /api/radio/like`，`like` 为布尔）。
#[tauri::command]
pub async fn like_track(
    state: State<'_, LoginState>,
    id: u64,
    like: bool,
) -> Result<bool, String> {
    let body = eapi_post(
        state.inner(),
        "/api/radio/like",
        json!({ "alg": "itembased", "trackId": id, "like": like, "time": "3" }),
    )
    .await?;
    // 上游成功时回 code 200；部分版本只在失败时给 code，所以以「没有明确错误」为成功。
    let code = body.get("code").and_then(Value::as_i64).unwrap_or(200);
    if code == 200 {
        Ok(like)
    } else {
        let message = body
            .get("message")
            .or_else(|| body.get("msg"))
            .and_then(Value::as_str)
            .unwrap_or("");
        Err(if message.is_empty() {
            format!("汽水 红心操作失败（code {code}）")
        } else {
            format!("红心操作失败：{message}")
        })
    }
}

#[tauri::command]
pub async fn image_data(state: State<'_, LoginState>, url: String) -> Result<String, String> {
    let response = state
        .client
        .get(url)
        .header("Referer", "https://music.163.com/")
        .header("User-Agent", UA)
        .send()
        .await
        .map_err(|error| error.to_string())?;
    let mime = response
        .headers()
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("image/jpeg")
        .split(';')
        .next()
        .unwrap_or("image/jpeg")
        .to_string();
    let bytes = response.bytes().await.map_err(|error| error.to_string())?;
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    Ok(format!(
        "data:{};base64,{}",
        mime,
        STANDARD.encode(bytes)
    ))
}

#[tauri::command]
pub async fn daily_recommend(state: State<'_, LoginState>) -> Result<Vec<Track>, String> {
    let body = eapi_post(
        state.inner(),
        "/api/v3/discovery/recommend/songs",
        json!({ "afresh": false }),
    )
    .await?;

    let empty = Vec::new();
    let songs = body
        .get("data")
        .and_then(|value| value.get("dailySongs"))
        .and_then(|value| value.as_array())
        .unwrap_or(&empty);

    Ok(songs
        .iter()
        .map(|item| Track {
            id: item.get("id").and_then(|value| value.as_u64()).unwrap_or(0),
            name: item.get("name").and_then(|value| value.as_str()).unwrap_or("").to_string(),
            artist_id: item
                .get("ar")
                .and_then(|value| value.as_array())
                .and_then(|value| value.first())
                .and_then(|value| value.get("id"))
                .or_else(|| {
                    item.get("artists")
                        .and_then(|value| value.as_array())
                        .and_then(|value| value.first())
                        .and_then(|value| value.get("id"))
                })
                .and_then(|value| value.as_u64())
                .unwrap_or(0),
            artist: item
                .get("ar")
                .and_then(|value| value.as_array())
                .and_then(|value| value.first())
                .and_then(|value| value.get("name"))
                .and_then(|value| value.as_str())
                .or_else(|| {
                    item.get("artists")
                        .and_then(|value| value.as_array())
                        .and_then(|value| value.first())
                        .and_then(|value| value.get("name"))
                        .and_then(|value| value.as_str())
                })
                .unwrap_or("")
                .to_string(),
            cover: item
                .get("al")
                .and_then(|value| value.get("picUrl"))
                .and_then(|value| value.as_str())
                .or_else(|| {
                    item.get("album")
                        .and_then(|value| value.get("picUrl"))
                        .and_then(|value| value.as_str())
                })
                .unwrap_or("")
                .to_string(),
        })
        .collect())
}

#[tauri::command]
pub async fn toplist(state: State<'_, LoginState>) -> Result<Vec<Playlist>, String> {
    let body = eapi_post(state.inner(), "/api/toplist", json!({})).await?;
    let empty = Vec::new();
    let list = body.get("list").and_then(|value| value.as_array()).unwrap_or(&empty);
    Ok(list
        .iter()
        .map(|item| Playlist {
            editable: false,
            liked: false,
            id: item.get("id").and_then(|value| value.as_u64()).unwrap_or(0),
            name: item.get("name").and_then(|value| value.as_str()).unwrap_or("").to_string(),
            cover: item
                .get("coverImgUrl")
                .and_then(|value| value.as_str())
                .unwrap_or("")
                .to_string(),
            count: item
                .get("trackCount")
                .or_else(|| item.get("playCount"))
                .and_then(|value| value.as_u64())
                .unwrap_or(0),
        })
        .collect())
}

#[tauri::command]
pub async fn play_state_submit(
    state: State<'_, LoginState>,
    id: u64,
    progress: u64,
    session_id: String,
    play_mode: String,
) -> Result<bool, String> {
    let payload = json!({
        "resource": { "id": id.to_string(), "type": "song" },
        "progress": progress,
        "sessionId": session_id,
        "playMode": play_mode,
    })
    .to_string();

    let body = eapi_post(
        state.inner(),
        "/api/relay/play/state/submit",
        json!({ "playStateSubmitReq": payload }),
    )
    .await?;

    Ok(body.get("code").and_then(|value| value.as_i64()) == Some(200))
}

#[tauri::command]
pub async fn playlist_rename(
    state: State<'_, LoginState>,
    id: u64,
    name: String,
) -> Result<bool, String> {
    let body = eapi_post(
        state.inner(),
        "/api/playlist/update/name",
        json!({ "id": id, "name": name }),
    )
    .await?;
    Ok(body.get("code").and_then(|value| value.as_i64()) == Some(200))
}

#[tauri::command]
pub async fn lyric(state: State<'_, LoginState>, id: u64) -> Result<String, String> {
    let body = eapi_post(state.inner(), "/api/song/lyric", json!({ "id": id, "tv": -1, "lv": -1, "rv": -1, "kv": -1 })).await?;
    Ok(body
        .pointer("/lrc/lyric")
        .or_else(|| body.pointer("/result/lrc/lyric"))
        .and_then(|value| value.as_str())
        .unwrap_or("")
        .to_string())
}

#[tauri::command]
pub async fn song_url(
    state: State<'_, LoginState>,
    id: u64,
    br: Option<u64>,
    level: Option<String>,
) -> Result<String, String> {
    let level = level.unwrap_or_else(|| "exhigh".to_string());
    let attempts = [
        (
            "新版下载 /song/download/url/v1",
            "/api/song/enhance/download/url/v1",
            json!({ "id": id, "level": level, "immerseType": "c51" }),
            "/data/url",
            "/data",
        ),
        (
            "V1播放 /song/url/v1",
            "/api/song/enhance/player/url/v1",
            json!({ "ids": format!("[{}]", id), "level": level, "encodeType": "flac" }),
            "/data/0/url",
            "/data/0",
        ),
        (
            "旧版播放 /song/url",
            "/api/song/enhance/player/url",
            json!({ "ids": format!("[{}]", id), "br": br.unwrap_or(320000) }),
            "/data/0/url",
            "/data/0",
        ),
    ];

    for (index, (_source, uri, payload, url_path, data_path)) in attempts.into_iter().enumerate() {
        let body = match eapi_post(state.inner(), uri, payload).await {
            Ok(body) => body,
            Err(error) => {
                if index == 2 {
                    return Err(error);
                }
                continue;
            }
        };

        let _data = body.pointer(data_path).unwrap_or(&Value::Null);
        if let Some(url) = body.pointer(url_path).and_then(Value::as_str).filter(|url| !url.is_empty()) {
            if let Some(rest) = url.strip_prefix("http://") {
                return Ok(format!("https://{rest}"));
            }
            return Ok(url.to_string());
        }
    }

    Ok(String::new())
}

#[tauri::command]
pub async fn cover_color(state: State<'_, LoginState>, url: String) -> Result<String, String> {
    let response = state
        .client
        .get(url)
        .send()
        .await
        .map_err(|error| error.to_string())?;
    let bytes = response.bytes().await.map_err(|error| error.to_string())?;
    let image = image::load_from_memory(&bytes)
        .map_err(|error| error.to_string())?
        .to_rgb8();
    let (width, height) = image.dimensions();
    let mut red = 0u64;
    let mut green = 0u64;
    let mut blue = 0u64;
    let mut count = 0u64;
    for y in (0..height).step_by(8) {
        for x in (0..width).step_by(8) {
            let pixel = image.get_pixel(x, y);
            red += pixel[0] as u64;
            green += pixel[1] as u64;
            blue += pixel[2] as u64;
            count += 1;
        }
    }
    if count == 0 {
        return Err("empty image".to_string());
    }
    Ok(format!(
        "#{:02x}{:02x}{:02x}",
        (red / count) as u8,
        (green / count) as u8,
        (blue / count) as u8
    ))
}

#[tauri::command]
pub fn session_cached(state: State<'_, LoginState>) -> bool {
    state.has_session()
}

#[tauri::command]
pub async fn artist_songs(state: State<'_, LoginState>, id: u64) -> Result<Vec<Track>, String> {
    let body = eapi_post(
        state.inner(),
        "/api/v1/artist/songs",
        json!({
            "id": id,
            "private_cloud": "true",
            "work_type": 1,
            "order": "hot",
            "offset": 0,
            "limit": 100
        }),
    )
    .await?;
    let items = body
        .get("songs")
        .or_else(|| body.get("result").and_then(|value| value.get("songs")))
        .and_then(|value| value.as_array())
        .cloned()
        .unwrap_or_default();
    Ok(map_tracks(&items))
}

#[tauri::command]
pub async fn logout(state: State<'_, LoginState>) -> Result<(), String> {
    let _ = eapi_post(state.inner(), "/api/logout", json!({})).await;
    state.clear();
    Ok(())
}
