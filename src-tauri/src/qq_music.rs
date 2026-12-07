use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use tauri::{AppHandle, Manager, State};

use crate::credentials;

const MUSICU: &str = "https://u.y.qq.com/cgi-bin/musicu.fcg";
const UA: &str = "QQMusic 14090008(android 10)";
const VERSION: i64 = 14090008;

#[derive(Clone, Serialize, Deserialize)]
struct Stored {
    musicid: Value,
    musickey: String,
    login_type: i64,
    #[serde(default)]
    nickname: String,
    #[serde(default)]
    encrypt_uin: String,
    #[serde(default)]
    renewal: Value,
}

struct Device {
    fingerprint: String,
    open_udid: String,
    android_id: String,
}

pub struct QqMusicState {
    client: reqwest::Client,
    credential: Mutex<Option<Stored>>,
    device: Device,
}

fn create_device() -> Device {
    // 这条链路声明的是 Android 版 QQ 音乐，机型/系统必须保持客机身份；
    // 但设备号应当由本机硬件标识派生，保证同一台机器始终是同一个设备，
    // 而不是每次启动都换一个新设备。
    Device {
        fingerprint: format!(
            "xiaomi/iarim/sagit:10/eomam.200122.001/{}:user/release-keys",
            crate::machine::device_digits(7)
        ),
        open_udid: crate::machine::device_hex(32),
        android_id: crate::machine::device_hex(16),
    }
}

fn renewal_fields(credential: &Value) -> serde_json::Map<String, Value> {
    ["openid", "unionid", "refresh_token", "refresh_key", "musickeyCreateTime", "keyExpiresIn"]
        .into_iter().filter_map(|key| credential.get(key).filter(|value| {
            value.as_str().is_some_and(|text| !text.is_empty()) || value.is_number()
        }).map(|value| (key.to_string(), value.clone()))).collect()
}

impl QqMusicState {
    pub(crate) async fn renew_session(&self) {
        let Some(previous) = self.credential.lock().unwrap().clone() else { return };
        let data = &previous.renewal;
        let Some(refresh_key) = data["refresh_key"].as_str().filter(|value| !value.is_empty()) else { return };
        let seconds = |key: &str| data[key].as_u64().or_else(|| data[key].as_str()?.parse().ok()).unwrap_or(0);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
        let expires = seconds("musickeyCreateTime").saturating_add(seconds("keyExpiresIn"));
        if expires > now + 6 * 3600 { return; }
        let user = previous.musicid.as_str().map(str::to_owned).unwrap_or_else(|| previous.musicid.to_string());
        let body = json!({
            "comm": self.comm(Some(previous.login_type)),
            "req_0": { "module": "music.login.LoginServer", "method": "Login", "param": {
                "openid": data["openid"].as_str().unwrap_or_default(),
                "refresh_token": data["refresh_token"].as_str().unwrap_or_default(),
                "str_musicid": user, "musickey": previous.musickey,
                "unionid": data["unionid"].as_str().unwrap_or_default(), "refresh_key": refresh_key, "loginMode": 2
            } }
        });
        let cookie = format!("uin={user}; qqmusic_uin={user}; qm_keyst={}; qqmusic_key={}", previous.musickey, previous.musickey);
        let Ok(response) = self.musicu(body, Some(&cookie)).await else { return };
        if response["code"].as_i64() != Some(0) || response["req_0"]["code"].as_i64() != Some(0) { return; }
        let update = &response["req_0"]["data"];
        let Some(key) = update["musickey"].as_str().filter(|value| !value.is_empty()) else { return };
        let identity = update.get("musicid").or_else(|| update.get("str_musicid"));
        if identity.is_some_and(|id| id.as_str().map(str::to_owned).unwrap_or_else(|| id.to_string()) != user) { return; }
        let mut stored = self.credential.lock().unwrap();
        let Some(current) = stored.as_mut().filter(|value| value.musickey == previous.musickey && value.musicid == previous.musicid) else { return };
        current.musickey = key.to_string();
        let mut renewal = renewal_fields(data);
        renewal.extend(renewal_fields(update));
        current.renewal = Value::Object(renewal);
        credentials::set("qq", current);
    }


    pub fn new(app: &AppHandle) -> Self {
        let mut credential: Option<Stored> = credentials::get("qq");
        if credential.is_none() {
            let legacy = app
                .path()
                .app_data_dir()
                .ok()
                .map(|dir| dir.join("qqmusic-session.json"));
            if let Some(path) = &legacy {
                credential = std::fs::read_to_string(path)
                    .ok()
                    .and_then(|text| serde_json::from_str::<Stored>(&text).ok());
                if let Some(value) = &credential {
                    credentials::set("qq", value);
                    let _ = std::fs::remove_file(path);
                }
            }
        }
        Self {
            client: reqwest::Client::builder()
                .connect_timeout(Duration::from_secs(6))
                .timeout(Duration::from_secs(15))
                .build()
                .expect("http client"),
            credential: Mutex::new(credential),
            device: create_device(),
        }
    }
    fn comm(&self, login_type: Option<i64>) -> Value {
        let mut comm = Map::new();
        comm.insert("ct".into(), json!(11));
        comm.insert("cv".into(), json!(VERSION));
        comm.insert("v".into(), json!(VERSION));
        comm.insert("chid".into(), json!("10003505"));
        comm.insert("tmeAppID".into(), json!("qqmusic"));
        comm.insert("QIMEI".into(), json!(""));
        comm.insert("QIMEI36".into(), json!(""));
        comm.insert("OpenUDID".into(), json!(self.device.open_udid));
        comm.insert("udid".into(), json!(self.device.open_udid));
        comm.insert("OpenUDID2".into(), json!(self.device.open_udid));
        comm.insert("aid".into(), json!(self.device.android_id));
        comm.insert("os_ver".into(), json!("10"));
        comm.insert("phonetype".into(), json!("MI 6"));
        comm.insert("devicelevel".into(), json!("29"));
        comm.insert("newdevicelevel".into(), json!("29"));
        comm.insert("rom".into(), json!(self.device.fingerprint));
        if let Some(login_type) = login_type {
            comm.insert("tmeLoginType".into(), json!(login_type));
        }
        Value::Object(comm)
    }

    async fn musicu(&self, body: Value, cookie: Option<&str>) -> Result<Value, String> {
        let mut request = self
            .client
            .post(MUSICU)
            .header(reqwest::header::USER_AGENT, UA)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body.to_string());
        if let Some(cookie) = cookie {
            request = request.header(reqwest::header::COOKIE, cookie);
        }
        let response = request
            .send()
            .await
            .map_err(|error| error.to_string())?;
        response.json().await.map_err(|error| error.to_string())
    }

    fn store(&self, credential: Stored) {
        credentials::set("qq", &credential);
        *self.credential.lock().unwrap() = Some(credential);
    }

    fn status_value(&self, credential: &Stored) -> Value {
        let user_id = credential
            .musicid
            .as_i64()
            .or_else(|| credential.musicid.as_str().and_then(|value| value.parse().ok()))
            .unwrap_or(0);
        json!({
            "loggedIn": true,
            "userId": user_id,
            "nickname": credential.nickname,
            "avatar": "",
            "vipType": 0
        })
    }
}

#[tauri::command]
pub async fn qq_music_qr(state: State<'_, QqMusicState>) -> Result<Value, String> {
    let body = json!({
        "comm": state.comm(None),
        "req_0": {
            "module": "music.login.LoginServer",
            "method": "CreateQRCode",
            "param": { "tmeAppID": "qqmusic", "ct": 11, "cv": VERSION }
        }
    });
    let value = state.musicu(body, None).await?;
    let global = value.get("code").and_then(Value::as_i64).unwrap_or(-1);
    let request = value
        .pointer("/req_0/code")
        .and_then(Value::as_i64)
        .unwrap_or(-1);
    if global != 0 || request != 0 {
        return Err(format!("QQ音乐 二维码申请失败（{request}/{global}）"));
    }
    let data = value
        .pointer("/req_0/data")
        .ok_or("QQ音乐 二维码响应无效")?;
    let qrcode_id = data
        .get("qrcodeID")
        .and_then(Value::as_str)
        .ok_or("QQ音乐 二维码缺少标识")?;
    let image = data
        .get("qrcode")
        .and_then(Value::as_str)
        .ok_or("QQ音乐 二维码缺少图片")?;
    Ok(json!({
        "qrcodeId": qrcode_id,
        "image": image,
        "expiresIn": data.get("expiresIn").cloned().unwrap_or(Value::Null)
    }))
}

#[tauri::command]
pub async fn qq_music_exchange(
    state: State<'_, QqMusicState>,
    musicid: String,
    token: String,
    qrcode_id: String,
) -> Result<Value, String> {
    let music_value = musicid
        .parse::<i64>()
        .map(Value::from)
        .unwrap_or_else(|_| Value::String(musicid.clone()));
    let body = json!({
        "comm": state.comm(Some(6)),
        "req_0": {
            "module": "music.login.LoginServer",
            "method": "Login",
            "param": { "musicid": music_value, "qrCodeID": qrcode_id, "token": token }
        }
    });
    let value = state.musicu(body, None).await?;
    let global = value.get("code").and_then(Value::as_i64).unwrap_or(-1);
    let request = value
        .pointer("/req_0/code")
        .and_then(Value::as_i64)
        .unwrap_or(-1);
    if global != 0 || request != 0 {
        return Err(format!("QQ音乐 登录被拒绝（{request}/{global}）"));
    }
    let data = value
        .pointer("/req_0/data")
        .and_then(Value::as_object)
        .ok_or("QQ音乐 登录没有凭证")?;
    let stored_id = data
        .get("musicid")
        .or_else(|| data.get("str_musicid"))
        .cloned()
        .unwrap_or(music_value);
    let musickey = data
        .get("musickey")
        .and_then(Value::as_str)
        .ok_or("QQ音乐 登录没有 musickey")?;
    let login_type = data.get("loginType").and_then(Value::as_i64).unwrap_or(6);
    let nickname = data
        .get("nickname")
        .or_else(|| data.get("str_nick"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let credential = Stored {
        musicid: stored_id,
        renewal: Value::Object(renewal_fields(&Value::Object(data.clone()))),
        musickey: musickey.to_string(),
        login_type,
        nickname,
        encrypt_uin: ["encryptUin", "encrypt_uin", "enc_uin"].iter()
            .find_map(|key| data.get(*key).and_then(Value::as_str).filter(|value| !value.is_empty()))
            .unwrap_or_default().to_string(),
    };
    let status = state.status_value(&credential);
    state.store(credential);
    Ok(status)
}

#[tauri::command]
pub fn qq_music_status(state: State<'_, QqMusicState>) -> Value {
    let credential = state.credential.lock().unwrap();
    match credential.as_ref() {
        Some(value) => state.status_value(value),
        None => json!({
            "loggedIn": false,
            "userId": 0,
            "nickname": "",
            "avatar": "",
            "vipType": 0
        }),
    }
}

#[tauri::command]
pub fn qq_music_logout(state: State<'_, QqMusicState>) -> Value {
    *state.credential.lock().unwrap() = None;
    crate::credentials::remove("qq");
    json!({ "ok": true })
}
