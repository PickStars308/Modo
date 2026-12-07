use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use base64::Engine as _;
use rand::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Manager, State};

const PTLOGIN_HOST: &str = "https://xui.ptlogin2.qq.com";
const LOGIN_JUMP: &str = "https://graph.qq.com/oauth2.0/login_jump";
const AUTHORIZE: &str = "https://graph.qq.com/oauth2.0/authorize";
const REDIRECT: &str = "https://y.qq.com/portal/wx_redirect.html";
const MUSICU: &str = "https://u.y.qq.com/cgi-bin/musicu.fcg";
const APPID: &str = "716027609";
const CLIENT_ID: &str = "100497308";
const SCOPE: &str = "get_user_info,get_app_friends";
const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36";

#[derive(Serialize, Deserialize)]
struct StoredCredential {
    musicid: Value,
    musickey: String,
    login_type: i64,
    #[serde(default)]
    nickname: String,
    #[serde(default)]
    encrypt_uin: String,
}

pub struct QqState {
    client: reqwest::Client,
    pending: Mutex<HashMap<String, PendingQr>>,
    credential: Mutex<Option<StoredCredential>>,
}

struct PendingQr {
    qrsig: String,
    created: Instant,
}

fn hash33(value: &str, initial: u32) -> u32 {
    let mut result = initial;
    for byte in value.bytes() {
        result = result.wrapping_add((result << 5).wrapping_add(byte as u32));
    }
    result & 0x7fff_ffff
}

fn random_hex(bytes: usize) -> String {
    crate::crypto::random_hex(bytes)
}

fn cookie_of(response: &reqwest::Response, name: &str) -> Option<String> {
    let needle = format!("{name}=");
    for value in response.headers().get_all(reqwest::header::SET_COOKIE) {
        let text = value.to_str().ok()?;
        let bytes = text.as_bytes();
        let mut offset = 0;
        while let Some(found) = text[offset..].find(&needle) {
            let index = offset + found;
            if index == 0 || matches!(bytes[index - 1], b';' | b',' | b' ') {
                let rest = &text[index + needle.len()..];
                let end = rest
                    .find(|character| character == ';' || character == ',')
                    .unwrap_or(rest.len());
                return Some(rest[..end].trim().to_string());
            }
            offset = index + needle.len();
        }
    }
    None
}

fn location_of(response: &reqwest::Response) -> Option<String> {
    response
        .headers()
        .get(reqwest::header::LOCATION)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.to_string())
}

fn query_value(url: &str, name: &str) -> Option<String> {
    let query = url.split_once('?')?.1;
    for pair in query.split('&') {
        if let Some((key, value)) = pair.split_once('=') {
            if key == name {
                return Some(value.to_string());
            }
        }
    }
    None
}

impl QqState {
    pub fn new(app: &AppHandle) -> Self {
        let mut credential: Option<StoredCredential> = crate::credentials::get("qq_legacy");
        if credential.is_none() {
            let legacy = app
                .path()
                .app_data_dir()
                .ok()
                .map(|dir| dir.join("qq-session.json"));
            if let Some(path) = &legacy {
                credential = std::fs::read_to_string(path)
                    .ok()
                    .and_then(|text| serde_json::from_str::<StoredCredential>(&text).ok());
                if let Some(value) = &credential {
                    crate::credentials::set("qq_legacy", value);
                    let _ = std::fs::remove_file(path);
                }
            }
        }
        Self {
            client: reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(Duration::from_secs(6))
                .timeout(Duration::from_secs(15))
                .build()
                .expect("http client"),
            pending: Mutex::new(HashMap::new()),
            credential: Mutex::new(credential),
        }
    }
    fn save(&self, credential: &StoredCredential) {
        crate::credentials::set("qq_legacy", credential);
    }

    fn store(&self, credential: StoredCredential) {
        self.save(&credential);
        *self.credential.lock().unwrap() = Some(credential);
    }

    async fn exchange(&self, check_sig: &str) -> Result<(i64, String), String> {
        // 用本机真实 WebView UA 发起登录；尚未上报时才回退到内置 UA。
        let ua = crate::machine::user_agent(UA);
        let response = self
            .client
            .get(check_sig)
            .header(reqwest::header::USER_AGENT, ua.clone())
            .send()
            .await
            .map_err(|error| error.to_string())?;
        if response.status().as_u16() != 302 {
            return Err("QQ音乐 登录校验没有跳转".into());
        }
        let jump = location_of(&response).ok_or("QQ音乐 登录缺少跳转地址")?;
        let p_skey = cookie_of(&response, "p_skey").ok_or("QQ音乐 登录缺少 p_skey")?;
        let p_uin = cookie_of(&response, "p_uin").ok_or("QQ音乐 登录缺少 p_uin")?;
        let oauth = cookie_of(&response, "pt_oauth_token").ok_or("QQ音乐 登录缺少 pt_oauth_token")?;
        let cookie = format!("p_uin={p_uin}; p_skey={p_skey}; pt_oauth_token={oauth}");

        let response = self
            .client
            .get(&jump)
            .header(reqwest::header::USER_AGENT, ua.clone())
            .send()
            .await
            .map_err(|error| error.to_string())?;
        if !response.status().is_success() {
            return Err("QQ音乐 登录跳转失败".into());
        }

        let state = random_hex(16);
        let redirect = format!("{REDIRECT}?login_type=1&surl=https%3A%2F%2Fy.qq.com%2F");
        let form = format!(
            "response_type=code&client_id={CLIENT_ID}&redirect_uri={}&scope={}&state={state}&switch=&from_ptlogin=1&src=1&update_auth=1&openapi=1010_1030&g_tk={}&auth_time={}&ui={}",
            crate::crypto::percent_encode(&redirect),
            crate::crypto::percent_encode(SCOPE),
            hash33(&p_skey, 5381),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|value| value.as_millis())
                .unwrap_or(0),
            crate::crypto::random_uuid(),
        );
        let response = self
            .client
            .post(AUTHORIZE)
            .header(reqwest::header::USER_AGENT, ua.clone())
            .header(reqwest::header::COOKIE, cookie)
            .header(reqwest::header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(form)
            .send()
            .await
            .map_err(|error| error.to_string())?;
        if response.status().as_u16() != 302 {
            return Err("QQ音乐 授权没有跳转".into());
        }
        let back = location_of(&response).ok_or("QQ音乐 授权缺少跳转地址")?;
        let code = query_value(&back, "code").ok_or("QQ音乐 授权缺少 code")?;
        if !code.bytes().all(|byte| byte.is_ascii_hexdigit()) || code.len() != 32 {
            return Err("QQ音乐 授权 code 格式不对".into());
        }
        if query_value(&back, "state").as_deref() != Some(state.as_str()) {
            return Err("QQ音乐 授权 state 不匹配".into());
        }

        let body = json!({
            "comm": { "g_tk": 5381, "platform": "yqq", "ct": 24, "cv": 0 },
            "req": {
                "module": "QQConnectLogin.LoginServer",
                "method": "QQLogin",
                "param": { "code": code }
            }
        })
        .to_string();
        let response = self
            .client
            .post(MUSICU)
            .header(reqwest::header::USER_AGENT, ua.clone())
            .header(reqwest::header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(body)
            .send()
            .await
            .map_err(|error| error.to_string())?;
        let value: Value = response.json().await.map_err(|error| error.to_string())?;
        let global = value.get("code").and_then(Value::as_i64).unwrap_or(-1);
        let request = value
            .pointer("/req/code")
            .and_then(Value::as_i64)
            .unwrap_or(-1);
        if global != 0 || request != 0 {
            return Err(format!("QQ音乐 登录被拒绝（{request}/{global}）"));
        }
        let data = value
            .pointer("/req/data")
            .and_then(Value::as_object)
            .ok_or("QQ音乐 登录没有凭证")?;
        let musicid = data
            .get("musicid")
            .or_else(|| data.get("str_musicid"))
            .cloned()
            .ok_or("QQ音乐 登录没有账号")?;
        let musickey = data
            .get("musickey")
            .and_then(Value::as_str)
            .ok_or("QQ音乐 登录没有 musickey")?;
        let login_type = data.get("loginType").and_then(Value::as_i64).unwrap_or(2);
        if login_type != 2 {
            return Err("QQ音乐 登录凭证类型异常".into());
        }
        let user_id = musicid
            .as_i64()
            .or_else(|| musicid.as_str().and_then(|value| value.parse().ok()))
            .unwrap_or(0);
        let nickname = data
            .get("nickname")
            .or_else(|| data.get("str_nick"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        self.store(StoredCredential {
            musicid,
            musickey: musickey.to_string(),
            login_type,
            nickname: nickname.clone(),
            encrypt_uin: ["encryptUin", "encrypt_uin", "enc_uin"].iter()
                .find_map(|key| data.get(*key).and_then(Value::as_str).filter(|value| !value.is_empty()))
                .unwrap_or_default().to_string(),
        });
        Ok((user_id, nickname))
    }
}

#[tauri::command]
pub async fn qq_login_key(state: State<'_, QqState>) -> Result<Value, String> {
    let ua = crate::machine::user_agent(UA);
    let url = format!(
        "{PTLOGIN_HOST}/ssl/ptqrshow?appid={APPID}&e=2&l=M&s=3&d=72&v=4&t={}&daid=383&pt_3rd_aid={CLIENT_ID}&u1={}",
        rand::thread_rng().r#gen::<f64>(),
        crate::crypto::percent_encode(LOGIN_JUMP)
    );
    let response = state
        .client
        .get(url)
        .header(reqwest::header::USER_AGENT, ua.clone())
        .send()
        .await
        .map_err(|error| error.to_string())?;
    if !response.status().is_success() {
        return Err(format!("QQ音乐 二维码请求失败（{}）", response.status()));
    }
    let qrsig = cookie_of(&response, "qrsig").ok_or("QQ音乐 二维码缺少 qrsig")?;
    let bytes = response
        .bytes()
        .await
        .map_err(|error| error.to_string())?;
    if bytes.len() < 8 || bytes[0..8] != [137, 80, 78, 71, 13, 10, 26, 10] {
        return Err("QQ音乐 二维码不是 PNG".into());
    }
    let image = base64::engine::general_purpose::STANDARD.encode(&bytes);
    let key = random_hex(8);
    state.pending.lock().unwrap().insert(
        key.clone(),
        PendingQr {
            qrsig,
            created: Instant::now(),
        },
    );
    Ok(json!({ "key": key, "image": format!("data:image/png;base64,{image}") }))
}

#[tauri::command]
pub async fn qq_login_check(state: State<'_, QqState>, key: String) -> Result<Value, String> {
    let qrsig = {
        let mut pending = state.pending.lock().unwrap();
        match pending.get(&key) {
            Some(qr) if qr.created.elapsed() < Duration::from_secs(150) => qr.qrsig.clone(),
            _ => {
                pending.remove(&key);
                return Ok(json!({ "status": "expired" }));
            }
        }
    };
    let ua = crate::machine::user_agent(UA);
    let url = format!(
        "{PTLOGIN_HOST}/ssl/ptqrlogin?u1={}&from_ui=1&aid={APPID}&daid=383&pt_3rd_aid={CLIENT_ID}&ptqrtoken={}",
        crate::crypto::percent_encode(LOGIN_JUMP),
        hash33(&qrsig, 0)
    );
    let response = state
        .client
        .get(url)
        .header(reqwest::header::USER_AGENT, ua.clone())
        .header(reqwest::header::COOKIE, format!("qrsig={qrsig}"))
        .send()
        .await
        .map_err(|error| error.to_string())?;
    let text = response.text().await.map_err(|error| error.to_string())?;
    let body = text.trim();
    let start = body.find('(').ok_or("QQ音乐 扫码响应格式不对")? + 1;
    let end = body.rfind(')').ok_or("QQ音乐 扫码响应格式不对")?;
    let inner = &body[start..end];
    let mut values: Vec<String> = Vec::new();
    let mut chars = inner.chars();
    while let Some(character) = chars.next() {
        if character != '\'' {
            continue;
        }
        let mut value = String::new();
        let mut escaped = false;
        for next in chars.by_ref() {
            if escaped {
                value.push(next);
                escaped = false;
            } else if next == '\\' {
                escaped = true;
            } else if next == '\'' {
                break;
            } else {
                value.push(next);
            }
        }
        values.push(value);
    }
    let code = values
        .first()
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or(-1);
    match code {
        66 => Ok(json!({ "status": "waiting" })),
        67 => Ok(json!({ "status": "scanned" })),
        65 => {
            state.pending.lock().unwrap().remove(&key);
            Ok(json!({ "status": "expired" }))
        }
        0 => {
            let check_sig = values.get(2).cloned().ok_or("QQ音乐 扫码没有校验地址")?;
            let result = state.exchange(&check_sig).await;
            state.pending.lock().unwrap().remove(&key);
            match result {
                Ok((user_id, nickname)) => Ok(json!({
                    "status": "confirmed",
                    "userId": user_id,
                    "nickname": nickname
                })),
                Err(error) => Err(error),
            }
        }
        _ => Err(format!("QQ音乐 扫码返回未知状态（{code}）")),
    }
}

#[tauri::command]
pub fn qq_login_status(state: State<'_, QqState>) -> Value {
    let credential = state.credential.lock().unwrap();
    match credential.as_ref() {
        Some(value) => {
            let user_id = value
                .musicid
                .as_i64()
                .or_else(|| value.musicid.as_str().and_then(|item| item.parse().ok()))
                .unwrap_or(0);
            json!({
                "loggedIn": true,
                "userId": user_id,
                "nickname": value.nickname,
                "avatar": "",
                "vipType": 0
            })
        }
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
pub fn qq_logout(state: State<'_, QqState>) -> Value {
    *state.credential.lock().unwrap() = None;
    crate::credentials::remove("qq_legacy");
    json!({ "ok": true })
}
