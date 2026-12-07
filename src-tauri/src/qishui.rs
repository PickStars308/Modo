use base64::Engine;
use md5::{Digest, Md5};
use p256::ecdsa::{signature::Signer, Signature, SigningKey};
use p256::elliptic_curve::rand_core::OsRng;
use p256::pkcs8::{DecodePrivateKey, EncodePrivateKey, EncodePublicKey, LineEnding};
use p256::SecretKey;
use rand::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::State;

use base64::engine::general_purpose::STANDARD as BASE64;

const LUNA: &str = "https://beta-luna.douyin.com";
const DOUYIN_OAUTH: &str = "https://open.douyin.com";
const QISHUI_CLIENT_KEY: &str = "aw4bbxfujo741d09";
const QISHUI_QR_SIGNATURE: &str = "cf9024ea72d9c71813238b13ea107a3d";
const QISHUI_PREFIX: &str = "/api/luna/v1/platform";
const QISHUI_UA: &str = "LunaOpenSDK/1.0.10";
const QISHUI_APP_IDENTITY: &str = "82a0737a3f8d93d9958c8a7938bbc365";
const QISHUI_QR_SCOPE: &str =
    "user_info,luna.openapi.platform.interaction,luna.openapi.platform.me_tab,luna.commerce.openapi_platform.vip_info";
const UA: &str = "Luna/19.1.0 Android";
const QISHUI_API: &str = "https://api.qishui.com";
const PC_LUNA_UA: &str = "LunaPC/3.0.0(290101097)";
const PC_AID: &str = "386088";
// PC_APP_VERSION 用于设备注册与 UA；Passport 登录参数里的 version_code 是另一个语义，
// 固定为 3.5.2 与官方 PC 登录链路一致。两者不要互相复用，避免同一次请求自相矛盾。
const PC_APP_VERSION: &str = "3.7.0";
const PC_LOGIN_VERSION_CODE: &str = "3.5.2";
const PC_SDK_VERSION: &str = "2.4.13";
const PC_VERIFY_SDK_VERSION: &str = "1.0.29";
const PC_SECURE_SDK_VERSION: &str = "3.3.5";
const PC_BDMS_VERSION: &str = "1.0.0.41";
const PC_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) SodaMusic/3.7.0 Chrome/136.0.7103.59 Electron/36.4.0-rs.29.release.main.0 TTElectron/36.4.0-rs.29.release.main.0 Safari/537.36";
const SCAN_LOGIN: &str = "https://bff-pc.qishui.com/light/invoke/scan_login";

#[tauri::command]
pub fn qishui_auth_identity(state: State<'_, QishuiState>) -> Result<Value, String> {
    {
        let mut session = state.session.lock().map_err(|e| e.to_string())?;
        if session.pc_device_id.is_empty() { session.pc_device_id = random_digits(16, 8); }
        if session.install_id.is_empty() { session.install_id = random_digits(15, 8); }
        if session.verify_portrait.is_empty() { session.verify_portrait = format!("{}.login", stable_uuid()); }
    }
    state.save();
    let params: serde_json::Map<String, Value> = state.pc_login_params().into_iter()
        .map(|(k, v)| (k, Value::String(v))).collect();
    let portrait = state.session.lock().map_err(|e| e.to_string())?.verify_portrait.clone();
    let computer = login_computer_name()?;
    Ok(json!({ "params": params, "portrait": portrait, "computerName": computer }))
}

#[tauri::command]
pub async fn qishui_auth_request(state: State<'_, QishuiState>, request: Value) -> Result<Value, String> {
    let raw_url = request.get("url").and_then(Value::as_str).ok_or("缺少请求地址")?;
    let url = reqwest::Url::parse(raw_url).map_err(|e| e.to_string())?;
    if url.scheme() != "https" || url.host_str() != Some("api.qishui.com") || url.port().is_some()
        || !url.path().starts_with("/passport/") || !url.username().is_empty() || url.password().is_some() {
        return Err("只允许汽水 Passport 登录请求".into());
    }
    if matches!(url.path(), "/passport/web/get_qrcode/" | "/passport/web/check_qrconnect/") {
        let has = |name: &str| url.query_pairs().any(|(k, v)| k == name && !v.is_empty());
        if !has("a_bogus") || !has("msToken") || !has("account_sdk_source_info") {
            return Err("汽水安全参数未生成，已停止发送未签名请求".into());
        }
    }
    let method = match request.get("method").and_then(Value::as_str).unwrap_or("GET").to_uppercase().as_str() {
        "GET" => reqwest::Method::GET,
        "POST" => reqwest::Method::POST,
        _ => return Err("不支持的登录请求方法".into()),
    };
    let user_agent = request.get("userAgent").and_then(Value::as_str)
        .filter(|value| !value.is_empty() && value.len() <= 2048)
        .ok_or("缺少签名环境的 User-Agent")?;
    let mut call = state.client.request(method, url)
        .header(reqwest::header::USER_AGENT, user_agent)
        .header(reqwest::header::COOKIE, state.cookie());
    if let Some(headers) = request.get("headers").and_then(Value::as_object) {
        for (name, value) in headers {
            let lower = name.to_ascii_lowercase();
            if (lower.starts_with("x-tt-") || lower == "content-type" || lower == "accept") && value.is_string() {
                call = call.header(name, value.as_str().unwrap_or_default());
            }
        }
    }
    if let Some(body) = request.get("body").and_then(Value::as_str) {
        if body.len() > 65536 { return Err("登录请求过大".into()); }
        call = call.header("x-ss-stub", format!("{:X}", Md5::digest(body.as_bytes()))).body(body.to_string());
    }
    let response = call.send().await.map_err(|e| e.to_string())?;
    let status = response.status().as_u16();
    {
        let mut session = state.session.lock().map_err(|e| e.to_string())?;
        for cookie in response.headers().get_all(reqwest::header::SET_COOKIE) {
            if let Ok(cookie) = cookie.to_str() { absorb_cookie(&mut session.cookie, cookie); }
        }
    }
    let body = response.text().await.map_err(|e| e.to_string())?;
    state.save();
    Ok(json!({ "status": status, "body": body }))
}

#[tauri::command]
pub async fn qishui_auth_complete(state: State<'_, QishuiState>, data: Value) -> Result<Value, String> {
    let status = pc_status_label(data.get("status").unwrap_or(&Value::Null));
    if let Some(cookie) = data.get("session_cookie").and_then(Value::as_str) {
        let mut session = state.session.lock().map_err(|e| e.to_string())?;
        absorb_cookie_string(&mut session.cookie, cookie);
    }
    let logged = (status == "confirmed" || data.get("session_cookie").and_then(Value::as_str).is_some_and(|c| !c.is_empty())) && has_login_cookie(&state.cookie());
    if logged {
        state.session.lock().map_err(|e| e.to_string())?.login_mode = "pc".into();
        let _ = refresh_pc_profile(&state).await;
    }
    state.save();
    let session = state.session.lock().map_err(|e| e.to_string())?;
    Ok(json!({ "status": if logged { "confirmed" } else { &status }, "loggedIn": logged,
        "nickname": session.nickname, "avatar": session.avatar, "userId": session.userid }))
}

#[derive(Clone, Serialize, Deserialize, Default)]
struct Session {
    #[serde(default)]
    login_mode: String,
    #[serde(default)]
    cookie: String,
    #[serde(default)]
    token: String,
    #[serde(default)]
    nickname: String,
    #[serde(default)]
    avatar: String,
    #[serde(default)]
    userid: String,
    #[serde(default)]
    qr_token: String,
    #[serde(default)]
    qr_kind: String,
    #[serde(default)]
    pc_device_id: String,
    #[serde(default)]
    install_id: String,
    #[serde(default)]
    device_id: String,
    #[serde(default)]
    credential: Option<Value>,
    #[serde(default)]
    registered: bool,
    #[serde(default)]
    pc_uuid: String,
    #[serde(default)]
    verify_portrait: String,
}

pub struct QishuiState {
    client: reqwest::Client,
    session: Mutex<Session>,
    register_note: Mutex<String>,
    poll_trace: Mutex<Vec<String>>,
    poll_seq: AtomicU32,
    last_poll: Mutex<Option<std::time::Instant>>,
}


fn absorb_cookie(jar: &mut String, line: &str) {
    let Some(pair) = line.split(';').next() else { return };
    let Some((name, value)) = pair.split_once('=') else { return };
    let name = name.trim();
    if name.is_empty() {
        return;
    }
    let mut pairs: Vec<(String, String)> = jar
        .split("; ")
        .filter_map(|item| item.split_once('='))
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect();
    if let Some(item) = pairs.iter_mut().find(|(key, _)| key == name) {
        item.1 = value.to_string();
    } else {
        pairs.push((name.to_string(), value.to_string()));
    }
    *jar = pairs
        .into_iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join("; ");
}

fn new_device_id() -> String {
    random_digits(19, 9)
}



fn has_login_cookie(cookie: &str) -> bool {
    cookie.split(';').any(|pair| {
        let Some((name, value)) = pair.split_once('=') else { return false };
        !value.trim().is_empty()
            && matches!(
                name.trim().to_ascii_lowercase().as_str(),
                "sessionid" | "sessionid_ss" | "sid_guard" | "sid_tt"
            )
    })
}

fn passport_headers(
    session: &Session,
    params: &[(String, String)],
    body: Option<&str>,
) -> Vec<(reqwest::header::HeaderName, String)> {
    use reqwest::header::HeaderName;
    let trace = params
        .iter()
        .find(|(key, _)| key == "biz_trace_id")
        .map(|(_, value)| value.clone())
        .unwrap_or_default();
    let mut random = [0u8; 16];
    rand::thread_rng().fill(&mut random);
    let hex: String = random.iter().map(|byte| format!("{byte:02x}")).collect();
    let mut headers = vec![
        (
            reqwest::header::ACCEPT,
            "application/json, text/javascript".to_string(),
        ),
        (reqwest::header::USER_AGENT, PC_UA.to_string()),
        (
            HeaderName::from_static("sec-ch-ua"),
            "\"Not.A/Brand\";v=\"99\", \"Chromium\";v=\"136\"".to_string(),
        ),
        (HeaderName::from_static("sec-ch-ua-mobile"), "?0".to_string()),
        (HeaderName::from_static("sec-ch-ua-platform"), "\"Windows\"".to_string()),
        (
            HeaderName::from_static("x-tt-passport-verify-portrait"),
            session.verify_portrait.clone(),
        ),
        (HeaderName::from_static("x-tt-passport-trace-id"), trace),
        (
            HeaderName::from_static("x-tt-trace-id"),
            format!("00-{hex}-{}-01", &hex[..16]),
        ),
    ];
    if let Some(body) = body {
        let mut hasher = Md5::new();
        hasher.update(body.as_bytes());
        headers.push((
            reqwest::header::CONTENT_TYPE,
            "application/x-www-form-urlencoded".to_string(),
        ));
        headers.push((
            HeaderName::from_static("x-ss-stub"),
            format!("{:X}", hasher.finalize()),
        ));
    }
    headers
}

fn stable_uuid() -> String {
    let value = crate::machine::device_uuid();
    if value.is_empty() {
        crate::crypto::random_uuid()
    } else {
        value
    }
}

fn random_digits(length: usize, first_max: u32) -> String {
    let mut rng = rand::thread_rng();
    let mut id = String::with_capacity(length);
    id.push(char::from(b'0' + rng.gen_range(1..=first_max.min(9)) as u8));
    while id.len() < length {
        id.push(char::from(b'0' + rng.gen_range(0..10) as u8));
    }
    id
}

fn absorb_cookie_string(jar: &mut String, text: &str) {
    for pair in text.split(';') {
        let pair = pair.trim();
        if pair.is_empty() {
            continue;
        }
        absorb_cookie(jar, pair);
    }
}

fn login_computer_name() -> Result<String, String> {
    std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME"))
        .ok().filter(|name| !name.trim().is_empty())
        .ok_or_else(|| "无法读取系统设备名称".to_string())
}

fn scan_login_url(index_url: &str) -> Option<String> {
    let source = reqwest::Url::parse(index_url).ok()?;
    let token = source
        .query_pairs()
        .find(|(key, _)| key == "token")
        .map(|(_, value)| value.into_owned())?;
    if token.is_empty() {
        return None;
    }
    let computer = login_computer_name().ok()?;
    let mut target = reqwest::Url::parse(SCAN_LOGIN).ok()?;
    target
        .query_pairs_mut()
        .append_pair("token", &token)
        .append_pair("os", "Windows")
        .append_pair("computer_name", &computer);
    Some(target.as_str().replace('+', "%20"))
}

impl QishuiState {
    fn pc_session(&self) -> bool {
        self.session.lock().map(|session| {
            has_login_cookie(&session.cookie) && (session.login_mode != "car" || session.credential.is_none())
        }).unwrap_or(false)
    }
    pub fn new() -> Self {
        let mut session: Session = crate::credentials::get("qishui").unwrap_or_default();
        if session.device_id.is_empty() {
            session.device_id = new_device_id();
        }
        if session.pc_device_id.is_empty() {
            session.pc_device_id = random_digits(16, 8);
        }
        // 首次生成时与 device_id 保持同一套规则（15 位，首位 1-8）；
        // 已有 install_id 一律保留，避免设备注册后身份漂移。
        if session.install_id.is_empty() {
            session.install_id = random_digits(15, 8);
        }
        Self {
            client: reqwest::Client::builder()
                .connect_timeout(Duration::from_secs(8))
                .timeout(Duration::from_secs(20))
                .build()
                .expect("http client"),
            session: Mutex::new(session),
            register_note: Mutex::new(String::new()),
            poll_trace: Mutex::new(Vec::new()),
            poll_seq: AtomicU32::new(0),
            last_poll: Mutex::new(None),
        }
    }

    fn note_register(&self, note: String) {
        if let Ok(mut guard) = self.register_note.lock() {
            *guard = note;
        }
    }

    fn next_poll(&self) -> u32 {
        self.poll_seq.fetch_add(1, Ordering::Relaxed)
    }

    fn gap_seconds(&self) -> u64 {
        let now = std::time::Instant::now();
        let previous = self.last_poll.lock().ok().and_then(|mut guard| guard.replace(now));
        match previous {
            Some(instant) => now.duration_since(instant).as_secs(),
            None => 0,
        }
    }

    fn note_poll(&self, label: String) {
        if let Ok(mut guard) = self.poll_trace.lock() {
            guard.push(label);
            if guard.len() > 24 {
                guard.remove(0);
            }
        }
    }

    fn poll_trace(&self) -> String {
        self.poll_trace
            .lock()
            .map(|guard| guard.join(","))
            .unwrap_or_default()
    }

    fn register_note(&self) -> String {
        self.register_note
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    fn save(&self) {
        if let Ok(session) = self.session.lock() {
            crate::credentials::set("qishui", &*session);
        }
    }

    fn registered(&self) -> bool {
        self.session
            .lock()
            .map(|session| session.registered)
            .unwrap_or(false)
    }

    fn pc_login_params(&self) -> Vec<(String, String)> {
        let (device_id, install_id) = {
            let session = self.session.lock().expect("session");
            (session.pc_device_id.clone(), session.install_id.clone())
        };
        let trace = format!("{:08x}", rand::random::<u32>());
        vec![
            ("passport_jssdk_version".into(), PC_SDK_VERSION.into()),
            ("passport_jssdk_type".into(), "normal".into()),
            ("is_from_ttaccountsdk".into(), "1".into()),
            ("aid".into(), PC_AID.into()),
            ("language".into(), "zh".into()),
            ("account_sdk_source".into(), "web".into()),
            ("p_js_v".into(), PC_SDK_VERSION.into()),
            ("p_js_t".into(), "pro".into()),
            ("p_zt".into(), PC_SECURE_SDK_VERSION.into()),
            ("p_ver".into(), PC_VERIFY_SDK_VERSION.into()),
            ("request_host".into(), "app%3A%2F%2Fresources".into()),
            ("p_bd".into(), PC_BDMS_VERSION.into()),
            ("biz_trace_id".into(), trace),
            ("is_new_login".into(), "1".into()),
            ("is_from_iesaccountsaas".into(), "1".into()),
            ("device_id".into(), device_id.clone()),
            ("install_id".into(), install_id.clone()),
            ("did".into(), device_id),
            ("iid".into(), install_id),
            ("device_platform".into(), "PC".into()),
            ("version_code".into(), PC_LOGIN_VERSION_CODE.into()),
            ("account_sdk_source_info".into(), crate::machine::source_info()),
        ]
    }

    fn cookie(&self) -> String {
        self.session
            .lock()
            .map(|session| session.cookie.clone())
            .unwrap_or_default()
    }
}

fn first_http_url(value: &Value) -> Option<String> {
    if let Some(text) = value.as_str() {
        return text.starts_with("http").then(|| text.to_string());
    }
    if let Some(items) = value.as_array() {
        return items.iter().find_map(first_http_url);
    }
    if let Some(object) = value.as_object() {
        for key in ["url_list", "urls", "url", "uri"] {
            if let Some(found) = object.get(key).and_then(first_http_url) {
                return Some(found);
            }
        }
        return object.values().find_map(first_http_url);
    }
    None
}

fn find_avatar(user: &Value) -> String {
    for key in [
        "medium_avatar_url",
        "avatar_url",
        "thumb_avatar_url",
        "avatar_thumb",
        "avatar_medium",
        "avatar_larger",
        "avatar",
    ] {
        if let Some(found) = user.get(key).and_then(first_http_url) {
            return found;
        }
    }
    if let Some(object) = user.as_object() {
        for (key, value) in object {
            if key.to_lowercase().contains("avatar") {
                if let Some(found) = first_http_url(value) {
                    return found;
                }
            }
        }
    }
    String::new()
}

fn cover(value: &Value) -> String {
    if let Some(text) = value.as_str() {
        return text.to_string();
    }
    let base = value
        .get("urls")
        .and_then(Value::as_array)
        .and_then(|items| items.first())
        .and_then(Value::as_str)
        .unwrap_or("");
    let uri = value.get("uri").and_then(Value::as_str).unwrap_or("");
    let prefix = value
        .get("template_prefix")
        .and_then(Value::as_str)
        .unwrap_or("");
    if prefix.is_empty() {
        format!("{base}{uri}")
    } else {
        format!("{base}{uri}~{prefix}-resize:240:240.image")
    }
}






fn scalar_text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(scalar_text)
        .unwrap_or_default()
}

fn lyric_text(raw: &str) -> String {
    let mut out = Vec::new();
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Some(end) = line.find(']') else { continue };
        let head = &line[1..end];
        let body = line[end + 1..].to_string();
        if head.contains(':') {
            out.push(line.to_string());
            continue;
        }
        let mut fields = head.split(',');
        let Some(start) = fields.next().and_then(|item| item.parse::<u64>().ok()) else {
            continue;
        };
        let mut plain = String::new();
        let mut rest = body.as_str();
        while let Some(open) = rest.find('<') {
            plain.push_str(&rest[..open]);
            let Some(close) = rest[open..].find('>') else { break };
            rest = &rest[open + close + 1..];
        }
        plain.push_str(rest);
        let minutes = start / 60000;
        let seconds = (start % 60000) as f64 / 1000.0;
        out.push(format!("[{minutes:02}:{seconds:05.2}]{plain}"));
    }
    out.join("\n")
}

fn der_len(len: usize) -> Vec<u8> {
    if len < 128 {
        vec![len as u8]
    } else if len < 256 {
        vec![0x81, len as u8]
    } else {
        vec![0x82, (len >> 8) as u8, len as u8]
    }
}

fn der(tag: u8, content: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    out.extend_from_slice(&der_len(content.len()));
    out.extend_from_slice(content);
    out
}

fn der_seq(parts: &[Vec<u8>]) -> Vec<u8> {
    let mut content = Vec::new();
    for part in parts {
        content.extend_from_slice(part);
    }
    der(0x30, &content)
}

fn der_oid(bytes: &[u8]) -> Vec<u8> {
    der(0x06, bytes)
}

struct Guard {
    key_pem: String,
    csr_b64: String,
}

fn create_guard() -> Result<Guard, String> {
    let secret = SecretKey::random(&mut OsRng);
    let public = secret.public_key().to_public_key_der().map_err(|error| error.to_string())?;
    let signing = SigningKey::from(&secret);
    let attr = |id: &[u8], value: &str| {
        der_seq(&[der_oid(id), der(0x0c, value.as_bytes())])
    };
    let subject = der_seq(&[
        der(0x31, &attr(&[0x55, 0x04, 0x03], "bd-ticket-guard")),
        der(0x31, &attr(&[0x55, 0x04, 0x0b], "")),
        der(0x31, &attr(&[0x55, 0x04, 0x0a], "")),
    ]);
    let info = der_seq(&[
        der(0x02, &[0]),
        subject,
        public.as_bytes().to_vec(),
        der(0xa0, &[]),
    ]);
    let signature: Signature = signing.sign(&info);
    let mut bit = vec![0u8];
    bit.extend_from_slice(signature.to_der().as_bytes());
    let alg = der_seq(&[der_oid(&[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x02])]);
    let csr = der_seq(&[info, alg, der(0x03, &bit)]);
    let csr_pem = format!(
        "-----BEGIN CERTIFICATE REQUEST-----\n{}\n-----END CERTIFICATE REQUEST-----\n",
        BASE64.encode(csr)
    );
    let key_pem = secret
        .to_pkcs8_pem(LineEnding::LF)
        .map_err(|error| error.to_string())?
        .to_string();
    Ok(Guard {
        key_pem,
        csr_b64: BASE64.encode(csr_pem),
    })
}

/// `access-token` 头默认用登录凭证里的 ticket；但部分车机接口（如 `playlist/detail`）
/// 要的是这个固定的客户端令牌，用 ticket 会回 `28001003 access_token无效`。
const QISHUI_ACCESS_TOKEN: &str = "clt.luna.is.numberone";

fn guard_headers_with_token(
    credential: &Value,
    path: &str,
    token: Option<&str>,
) -> Result<Vec<(&'static str, String)>, String> {
    let ticket = credential.get("ticket").and_then(Value::as_str).unwrap_or("");
    let key_pem = credential.get("guardKey").and_then(Value::as_str).unwrap_or("");
    let cert = credential.get("guardCert").and_then(Value::as_str).unwrap_or("");
    let ts_sign = credential.get("guardTsSign").and_then(Value::as_str).unwrap_or("");
    if ticket.is_empty() || key_pem.is_empty() || cert.is_empty() || ts_sign.is_empty() {
        return Err("汽水 登录凭证不完整".into());
    }
    let signing = SigningKey::from_pkcs8_pem(key_pem).map_err(|error| error.to_string())?;
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or(0);
    let content = format!(
        "ticket={ticket}&path={QISHUI_PREFIX}{path}&timestamp={timestamp}"
    );
    let signature: Signature = signing.sign(content.as_bytes());
    let data = json!({
        "ts_sign": ts_sign,
        "req_content": "ticket,path,timestamp",
        "req_sign": BASE64.encode(signature.to_der().as_bytes()),
        "timestamp": timestamp
    })
    .to_string();
    Ok(vec![
        ("access-token", token.unwrap_or(ticket).to_string()),
        ("bd-ticket-guard-version", "1".into()),
        ("bd-ticket-guard-client-cert", cert.to_string()),
        ("bd-ticket-guard-client-data", BASE64.encode(data)),
    ])
}

fn guard_headers(credential: &Value, path: &str) -> Result<Vec<(&'static str, String)>, String> {
    guard_headers_with_token(credential, path, None)
}




fn device_params(device_id: &str) -> Vec<(String, String)> {
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or(0);
    let nonce = rand::thread_rng().gen_range(0..65535);
    vec![
        ("aid".into(), "765213".into()),
        ("app_id".into(), "765213".into()),
        ("app_name".into(), "byte_autoservice_lite".into()),
        ("version_code".into(), "100010".into()),
        ("version_name".into(), "1.0.10".into()),
        ("channel".into(), "bydSong".into()),
        ("sdk_aid".into(), "753999".into()),
        ("caller_name".into(), "luna_open_sdk".into()),
        ("sdk_version_code".into(), "100000100".into()),
        ("sdk_version_name".into(), "0.0.1".into()),
        ("sdk_channel".into(), "Test".into()),
        ("vehicle_type".into(), "BYD".into()),
        ("device_brand".into(), "BYD".into()),
        ("device_type".into(), "BYD".into()),
        ("device_platform".into(), "android".into()),
        ("resolution".into(), "1920x1080".into()),
        ("os_version".into(), "13".into()),
        ("ac".into(), "wifi".into()),
        ("device_id".into(), device_id.into()),
        ("did".into(), device_id.into()),
        ("iid".into(), device_id.into()),
        ("vehicle_id".into(), format!("qishui-{device_id}")),
        ("_timestamp".into(), timestamp.to_string()),
        ("_nonce".into(), nonce.to_string()),
    ]
}

async fn exchange_login(state: &QishuiState, code: &str) -> Result<(), String> {
    let device_id = state
        .session
        .lock()
        .map(|session| session.device_id.clone())
        .unwrap_or_default();
    if device_id.is_empty() {
        return Err("汽水 设备标识缺失".into());
    }
    let mut params = device_params(&device_id);
    params.push(("auth_code".into(), code.to_string()));
    let access: Value = state
        .client
        .get(format!("https://open.qishui.com{QISHUI_PREFIX}/access/code/get/"))
        .query(&params)
        .header(reqwest::header::USER_AGENT, QISHUI_UA)
        .send()
        .await
        .map_err(|error| error.to_string())?
        .json()
        .await
        .map_err(|error| error.to_string())?;
    let data = access
        .pointer("/data/data")
        .or_else(|| access.get("data"))
        .unwrap_or(&access);
    let access_code = data
        .get("access_code")
        .or_else(|| access.get("access_code"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let open_id = data
        .get("open_id")
        .or_else(|| data.get("open_uid"))
        .or_else(|| access.get("open_id"))
        .and_then(Value::as_str)
        .unwrap_or("");
    if access_code.is_empty() {
        let reason = access
            .get("err_msg")
            .or_else(|| access.pointer("/data/err_msg"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let raw = access.to_string();
        let detail = if reason.is_empty() {
            raw.chars().take(300).collect::<String>()
        } else {
            reason.to_string()
        };
        return Err(format!("汽水 授权码换取失败：{detail}"));
    }
    let guard = create_guard()?;
    let response = state
        .client
        .post("https://open-client.douyin.com/passport/open/get_access_ticket/")
        .query(&[
            ("aid", "1128"),
            ("client_key", QISHUI_CLIENT_KEY),
            ("device_platform", "android"),
        ])
        .header(reqwest::header::USER_AGENT, QISHUI_UA)
        .header("bd-ticket-guard-version", "1")
        .header("bd-ticket-guard-client-csr", guard.csr_b64)
        .form(&[("access_code", access_code), ("open_id", open_id)])
        .send()
        .await
        .map_err(|error| error.to_string())?;
    let status = response.status();
    let header = response
        .headers()
        .get("bd-ticket-guard-server-data")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_string();
    if header.is_empty() {
        let body = response.text().await.unwrap_or_default();
        return Err(format!(
            "汽水 登录票据缺失：HTTP {status} {}",
            body.chars().take(300).collect::<String>()
        ));
    }
    let raw = BASE64.decode(header).map_err(|error| error.to_string())?;
    let guard_data: Value = serde_json::from_slice(&raw).map_err(|error| error.to_string())?;
    let ticket = guard_data.get("ticket").and_then(Value::as_str).unwrap_or("");
    let ts_sign = guard_data.get("ts_sign").and_then(Value::as_str).unwrap_or("");
    let cert = guard_data.get("client_cert").and_then(Value::as_str).unwrap_or("");
    if ticket.is_empty() || ts_sign.is_empty() || cert.is_empty() {
        return Err("汽水 登录票据无效".into());
    }
    let cert = if cert.contains("-----BEGIN") {
        BASE64.encode(cert)
    } else {
        cert.to_string()
    };
    let credential = json!({
        "ticket": ticket,
        "guardKey": guard.key_pem,
        "guardCert": cert,
        "guardTsSign": ts_sign,
        "accessCode": access_code,
        "openId": open_id,
        "deviceId": device_id
    });
    let headers = guard_headers(&credential, "/me/info/")?;
    let params = device_params(&device_id);
    let mut request = state
        .client
        .post(format!("https://open.douyin.com{QISHUI_PREFIX}/me/info/"))
        .query(&params)
        .header(reqwest::header::USER_AGENT, QISHUI_UA)
        .json(&json!({ "common_params": {} }));
    for (name, value) in headers {
        request = request.header(name, value);
    }
    let profile: Value = request
        .send()
        .await
        .map_err(|error| error.to_string())?
        .json()
        .await
        .map_err(|error| error.to_string())?;
    let user = profile
        .pointer("/data/my_info")
        .or_else(|| profile.get("my_info"))
        .or_else(|| profile.get("data"))
        .unwrap_or(&Value::Null);
    let nickname = user.get("nickname").and_then(Value::as_str).unwrap_or("");
    let avatar = find_avatar(user);
    let userid = user
        .get("id")
        .map(|value| value.to_string().trim_matches('"').to_string())
        .unwrap_or_default();
    if let Ok(mut session) = state.session.lock() {
        session.credential = Some(credential);
        session.login_mode = "car".into();
        session.qr_token.clear();
        session.token.clear();
        session.nickname = nickname.to_string();
        session.avatar = avatar.to_string();
        session.userid = userid;
    }
    state.save();
    Ok(())
}

fn car_qr_params() -> Vec<(&'static str, String)> {
    vec![
        ("aid", "1128".into()),
        ("client_key", QISHUI_CLIENT_KEY.into()),
        ("scope", QISHUI_QR_SCOPE.into()),
        ("state", "".into()),
        ("next", "".into()),
        ("jump_type", "native".into()),
        ("optional_scope_check", "".into()),
        ("optional_scope_uncheck", "".into()),
        (
            "customize_params",
            "{\"source\":\"pc_auth\",\"not_skip_confirm\":\"true\"}".into(),
        ),
        ("source_from", "native".into()),
        ("device_platform", "android".into()),
        ("app_identity", QISHUI_APP_IDENTITY.into()),
        ("signature", QISHUI_QR_SIGNATURE.into()),
    ]
}

async fn with_signature(base: &str, params: Vec<(String, String)>) -> (Vec<(String, String)>, bool) {
    let mut url = match reqwest::Url::parse(base) {
        Ok(url) => url,
        Err(_) => return (params, false),
    };
    url.query_pairs_mut()
        .extend_pairs(params.iter().map(|(key, value)| (key.as_str(), value.as_str())));
    let Some(bogus) = crate::signing::sign(url.as_str()).await else {
        return (params, false);
    };
    let mut signed = params;
    signed.push(("a_bogus".into(), bogus));
    (signed, true)
}

async fn register_device(state: &QishuiState) -> bool {
    use std::io::Write;
    let (pc_uuid, did, iid) = {
        let mut session = state.session.lock().expect("session");
        if session.pc_uuid.is_empty() {
            session.pc_uuid = stable_uuid();
        }
        if session.verify_portrait.is_empty() {
            session.verify_portrait = format!("{}.login", stable_uuid());
        }
        (
            session.pc_uuid.clone(),
            session.pc_device_id.clone(),
            session.install_id.clone(),
        )
    };
    let os_release = crate::machine::os_release();
    let time_zone = crate::machine::time_zone();
    // 下面这些字段全部取自本机真实参数：MAC、处理器型号、分辨率、时区偏移。
    // 仅在系统拒绝提供时才回退到官方 PC 客户端的占位值。
    let mac = crate::machine::mac_address();
    let mac = if mac.is_empty() { "00:00:00:00:00:00".to_string() } else { mac };
    let device_model = crate::machine::device_model();
    let device_model = if device_model.is_empty() { "no detected".to_string() } else { device_model };
    let resolution = crate::machine::resolution();
    let tz_offset = crate::machine::time_zone_offset_seconds();
    let gen_time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_millis())
        .unwrap_or(0);
    let payload = serde_json::json!({
        "header": {
            "device_id": did,
            "install_id": iid,
            "os": "Windows",
            "device_platform": "PC",
            "sdk_version": "1.0",
            "sdk_version_code": 1,
            "aid": PC_AID,
            "mc": mac,
            "channel": "official",
            "package": "com.soda.music",
            "language": crate::machine::locale(),
            "app_version": PC_APP_VERSION,
            "os_version": os_release,
            "device_model": device_model,
            "time_zone": time_zone,
            "tz_name": time_zone,
            "tz_offset": tz_offset,
            "resolution": resolution,
            "app_region": "cn",
            "app_language": "zh-CN",
            "display_name": "汽水音乐",
            "pc_uuid": pc_uuid,
            "pc_serial": crate::machine::serial(),
        },
        "gen_time": gen_time,
        "magic_tag": "ss_app_log",
    });
    let body = payload.to_string();
    let gzipped = {
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        match encoder.write_all(body.as_bytes()).and_then(|_| encoder.finish()) {
            Ok(data) => data,
            Err(_) => Vec::new(),
        }
    };
    let query = [
        ("aid", PC_AID),
        ("channel", "official"),
        ("os", "Windows_NT"),
        ("os_version", os_release.as_str()),
        ("device_platform", "PC"),
        ("app_version", PC_APP_VERSION),
    ];
    let attempts = [
        (Some("gzip"), gzipped, "application/octet-stream"),
        (None, body.as_bytes().to_vec(), "application/json"),
    ];
    let mut notes: Vec<String> = Vec::new();
    for (encoding, data, content_type) in attempts {
        let label = if encoding.is_some() { "gzip" } else { "plain" };
        if data.is_empty() {
            notes.push(format!("{label}: 压缩失败"));
            continue;
        }
        let mut request = state
            .client
            .post(format!("{QISHUI_API}/service/2/desktop/device_register/"))
            .query(&query)
            .header(reqwest::header::USER_AGENT, PC_UA)
            .header(reqwest::header::CONTENT_TYPE, content_type)
            .header(reqwest::header::ACCEPT, "application/json")
            .body(data);
        if let Some(encoding) = encoding {
            request = request.header(reqwest::header::CONTENT_ENCODING, encoding);
        }
        let Ok(response) = request.send().await else {
            notes.push(format!("{label}: 请求失败"));
            continue;
        };
        let status = response.status().as_u16();
        let text = response.text().await.unwrap_or_default();
        let short = text.chars().take(180).collect::<String>();
        let value: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        let did = value.get("device_id_str").and_then(Value::as_str).unwrap_or("");
        let iid = value.get("install_id_str").and_then(Value::as_str).unwrap_or("");
        if did.is_empty() || iid.is_empty() {
            notes.push(format!("{label}: HTTP {status} {short}"));
            continue;
        }
        if let Ok(mut session) = state.session.lock() {
            session.pc_device_id = did.to_string();
            session.install_id = iid.to_string();
            session.registered = true;
        }
        state.save();
        state.note_register(format!("成功，did={did} iid={iid}"));
        return true;
    }
    state.note_register(notes.join(" | "));
    false
}

async fn pc_qr(state: &QishuiState) -> Result<(String, String), String> {
    if !state.registered() {
        let _ = register_device(state).await;
    }
    let mut params = state.pc_login_params();
    params.push(("next".into(), QISHUI_API.into()));
    params.push(("need_logo".into(), "false".into()));
    params.push(("need_short_url".into(), "false".into()));
    let (params, _) = with_signature(&format!("{QISHUI_API}/passport/web/get_qrcode/"), params).await;
    let mut request = state
        .client
        .get(format!("{QISHUI_API}/passport/web/get_qrcode/"))
        .query(&params);
    if let Ok(session) = state.session.lock() {
        for (name, value) in passport_headers(&session, &params, None) {
            request = request.header(name, value);
        }
    }
    let response = request
        .send()
        .await
        .map_err(|error| error.to_string())?;
    let headers = response.headers().clone();
    let value: Value = response.json().await.map_err(|error| error.to_string())?;
    let data = value.get("data").unwrap_or(&Value::Null);
    let token = data.get("token").and_then(Value::as_str).unwrap_or("");
    let index = data
        .get("qrcode_index_url")
        .and_then(Value::as_str)
        .unwrap_or("");
    if token.is_empty() || index.is_empty() {
        let reason = data
            .get("description")
            .or_else(|| data.get("desc_url"))
            .and_then(Value::as_str)
            .unwrap_or("");
        return Err(if reason.is_empty() {
            "汽水 PC 二维码申请失败".into()
        } else {
            format!("汽水 PC 二维码申请失败：{reason}")
        });
    }
    let scan = scan_login_url(index).ok_or("汽水 PC 二维码缺少 token")?;
    if let Ok(mut session) = state.session.lock() {
        for value in headers.get_all(reqwest::header::SET_COOKIE).iter() {
            if let Ok(text) = value.to_str() {
                absorb_cookie(&mut session.cookie, text);
            }
        }
    }
    Ok((token.to_string(), scan))
}

async fn car_qr(state: &QishuiState) -> Result<(String, String), String> {
    let value: Value = state
        .client
        .get(format!("{DOUYIN_OAUTH}/oauth/get_qrcode/"))
        .query(&car_qr_params())
        .header(reqwest::header::USER_AGENT, QISHUI_UA)
        .send()
        .await
        .map_err(|error| error.to_string())?
        .json()
        .await
        .map_err(|error| error.to_string())?;
    let data = value.get("data").unwrap_or(&Value::Null);
    let token = data.get("token").and_then(Value::as_str).unwrap_or("");
    let image = data.get("qrcode").and_then(Value::as_str).unwrap_or("");
    if token.is_empty() || image.is_empty() {
        return Err("汽水 车机二维码申请失败".into());
    }
    Ok((token.to_string(), image.to_string()))
}

#[tauri::command]
pub async fn qishui_qr(state: State<'_, QishuiState>) -> Result<Value, String> {
    let (kind, token, image, scan) = match pc_qr(&state).await {
        Ok((token, scan)) => ("pc", token, String::new(), scan),
        Err(pc_error) => match car_qr(&state).await {
            Ok((token, image)) => ("car", token, image, String::new()),
            Err(car_error) => return Err(format!("{pc_error}；{car_error}")),
        },
    };
    {
        let mut session = state.session.lock().expect("session");
        if session.device_id.is_empty() {
            session.device_id = new_device_id();
        }
        session.qr_token = token.clone();
        session.qr_kind = kind.to_string();
    }
    state.save();
    let src = if image.is_empty() {
        String::new()
    } else if image.starts_with("data:") {
        image
    } else {
        format!("data:image/png;base64,{image}")
    };
    Ok(json!({ "image": src, "key": token, "kind": kind, "scanUrl": scan }))
}

fn pc_status_label(raw: &Value) -> String {
    if let Some(text) = raw.as_str() {
        return match text {
            "new" => "new".into(),
            "scanned" => "scanned".into(),
            "confirmed" | "success" | "3" => "confirmed".into(),
            "2" => "scanned".into(),
            "0" => "expired".into(),
            "expired" | "refused" | "cancel" => "expired".into(),
            other => other.to_string(),
        };
    }
    match raw.as_i64().unwrap_or(1) {
        0 => "expired".into(),
        2 => "scanned".into(),
        3 | 4 => "confirmed".into(),
        _ => "new".into(),
    }
}

async fn car_qr_check(state: &QishuiState, token: &str) -> Result<Value, String> {
    let mut params = car_qr_params();
    params.push(("token", token.to_string()));
    params.push((
        "timestamp".into(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|value| value.as_millis().to_string())
            .unwrap_or_default(),
    ));
    let value: Value = state
        .client
        .get(format!("{DOUYIN_OAUTH}/oauth/check_qrcode/"))
        .query(&params)
        .header(reqwest::header::USER_AGENT, QISHUI_UA)
        .send()
        .await
        .map_err(|error| error.to_string())?
        .json()
        .await
        .map_err(|error| error.to_string())?;
    let data = value.get("data").unwrap_or(&Value::Null);
    let status = data
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("new")
        .to_string();
    if matches!(status.as_str(), "expired" | "refused") {
        if let Ok(mut session) = state.session.lock() {
            session.qr_token.clear();
        }
        state.save();
    }
    if status == "confirmed" {
        let code = data
            .get("code")
            .or_else(|| data.get("auth_code"))
            .and_then(Value::as_str)
            .unwrap_or("");
        if !code.is_empty() {
            if let Err(error) = exchange_login(state, code).await {
                return Ok(json!({
                    "status": "confirmed",
                    "loggedIn": false,
                    "message": error
                }));
            }
        }
    }
    let session = state.session.lock().expect("session");
    Ok(json!({
        "status": status,
        "loggedIn": session.credential.is_some(),
        "nickname": session.nickname,
        "avatar": session.avatar,
        "userId": session.userid
    }))
}

#[tauri::command]
pub async fn qishui_qr_check(state: State<'_, QishuiState>) -> Result<Value, String> {
    let (token, cookie, kind) = {
        let session = state.session.lock().expect("session");
        (
            session.qr_token.clone(),
            session.cookie.clone(),
            session.qr_kind.clone(),
        )
    };
    if token.is_empty() {
        return Err("汽水 二维码已失效".into());
    }
    if kind == "car" {
        return car_qr_check(&state, &token).await;
    }
    let sequence = state.next_poll();
    let (params, signed) = if sequence % 2 == 1 {
        with_signature(
            &format!("{QISHUI_API}/passport/web/check_qrconnect/"),
            state.pc_login_params(),
        )
        .await
    } else {
        (state.pc_login_params(), false)
    };
    let gap = state.gap_seconds();
    let tail: String = token.chars().rev().take(6).collect::<String>().chars().rev().collect();
    state.note_poll(format!(
        "{}{} t={} tok=…{}",
        if signed { "sig=1," } else { "sig=0," },
        "",
        gap,
        tail
    ));
    let form = [
        ("need_logo", "false"),
        ("need_short_url", "false"),
        ("is_frontier", "true"),
        ("token", token.as_str()),
        ("is_new_login", "1"),
        ("next", QISHUI_API),
    ];
    let encoded: String = match reqwest::Url::parse("https://api.qishui.com/") {
        Ok(mut body_url) => {
            body_url
                .query_pairs_mut()
                .extend_pairs(form.iter().map(|(key, value)| (*key, *value)));
            body_url.query().unwrap_or_default().to_string()
        }
        Err(_) => String::new(),
    };
    let mut request = state
        .client
        .post(format!("{QISHUI_API}/passport/web/check_qrconnect/"))
        .query(&params);
    if let Ok(session) = state.session.lock() {
        for (name, value) in passport_headers(&session, &params, Some(&encoded)) {
            request = request.header(name, value);
        }
    }
    request = request.header(reqwest::header::COOKIE, cookie);
    let response = request
        .body(encoded)
        .send()
        .await
        .map_err(|error| error.to_string())?;
    let headers = response.headers().clone();
    let value: Value = response.json().await.map_err(|error| error.to_string())?;
    let data = value.get("data").unwrap_or(&Value::Null);
    let error_code = data.get("error_code").and_then(Value::as_i64).unwrap_or(0);
    let session_cookie = data
        .get("session_cookie")
        .and_then(Value::as_str)
        .unwrap_or("");
    let mut status = pc_status_label(data.get("status").unwrap_or(&Value::Null));
    if let Ok(mut session) = state.session.lock() {
        for value in headers.get_all(reqwest::header::SET_COOKIE).iter() {
            if let Ok(text) = value.to_str() {
                absorb_cookie(&mut session.cookie, text);
            }
        }
        if !session_cookie.is_empty() {
            absorb_cookie_string(&mut session.cookie, session_cookie);
        }
    }
    state.note_poll(format!("s={status} e={error_code}"));
    if error_code != 0 && error_code != 2046 {
        let description = data.get("description").or_else(|| data.get("message"))
            .or_else(|| value.get("message")).and_then(Value::as_str).unwrap_or("上游未提供错误描述");
        return Ok(json!({
            "status": "error", "loggedIn": false,
            "errorCode": error_code, "upstreamMessage": description,
            "upstreamBody": value.to_string().chars().take(700).collect::<String>(),
            "diagnostic": format!(
                "registered={} did={} iid={} | {} | polls=[{}]",
                state.registered(),
                state.session.lock().map(|session| session.pc_device_id.clone()).unwrap_or_default(),
                state.session.lock().map(|session| session.install_id.clone()).unwrap_or_default(),
                state.register_note(),
                state.poll_trace()
            ),
            "message": format!("汽水扫码检查失败（上游错误码 {}）：{}", error_code, description)
        }));
    }
    let logged = has_login_cookie(&state.cookie());
    if !logged && error_code == 2046 {
        return Ok(json!({
            "status": "confirmed",
            "loggedIn": false,
            "message": "汽水要求二次验证，当前无法完成"
        }));
    }
    if logged {
        status = "confirmed".into();
        state.session.lock().map_err(|e| e.to_string())?.login_mode = "pc".into();
        let _ = refresh_pc_profile(&state).await;
    }
    if matches!(status.as_str(), "confirmed" | "expired") {
        if let Ok(mut session) = state.session.lock() {
            session.qr_token.clear();
        }
    }
    state.save();
    let session = state.session.lock().expect("session");
    Ok(json!({
        "status": status,
        "loggedIn": logged,
        "nickname": session.nickname,
        "avatar": session.avatar,
        "userId": session.userid
    }))
}

#[tauri::command]
pub async fn qishui_status(state: State<'_, QishuiState>) -> Result<Value, String> {
    let pc = state.pc_session();
    let logged = has_login_cookie(&state.cookie())
        || state
            .session
            .lock()
            .map(|session| session.credential.is_some())
            .unwrap_or(false);
    if logged {
        let needs_profile = {
            let session = state.session.lock().expect("session");
            session.nickname.is_empty() || session.avatar.is_empty()
        };
        if pc && needs_profile {
            let _ = refresh_pc_profile(&state).await;
        }
    }
    let session = state.session.lock().expect("session");
    Ok(json!({
        "loggedIn": logged,
        "loginMode": if pc { "pc" } else { "car" },
        "nickname": session.nickname,
        "avatar": session.avatar,
        "userId": session.userid
    }))
}

#[tauri::command]
pub fn qishui_logout(state: State<'_, QishuiState>) {
    if let Ok(mut session) = state.session.lock() {
        let device_id = session.device_id.clone();
        *session = Session::default();
        session.device_id = if device_id.is_empty() { new_device_id() } else { device_id };
    }
    state.save();
}

#[tauri::command]
pub async fn qishui_catalog(state: State<'_, QishuiState>) -> Result<Value, String> {
    let body = json!({ "count": 12 });
    let cookie = state.cookie();
    let mut request = state
        .client
        .post(format!("{LUNA}/luna/discover/mix"))
        .header(reqwest::header::USER_AGENT, UA);
    if !cookie.is_empty() {
        request = request.header(reqwest::header::COOKIE, cookie);
    }
    let value: Value = read_json_labeled(
        request.json(&body).send().await.map_err(|error| error.to_string())?,
        "luna/discover/mix",
    )
    .await?;
    let mut playlists = Vec::new();
    if let Some(blocks) = value.get("inner_block").and_then(Value::as_array) {
        for block in blocks {
            let Some(resources) = block.get("resources").and_then(Value::as_array) else {
                continue;
            };
            for resource in resources {
                let playlist = resource
                    .pointer("/entity/playlist")
                    .or_else(|| resource.get("playlist"))
                    .unwrap_or(&Value::Null);
                let id = ["id", "playlist_id", "global_collection_id", "special_id"]
                    .iter()
                    .find_map(|key| playlist.get(key).and_then(scalar_text))
                    .unwrap_or_default();
                if id.is_empty() {
                    continue;
                }
                playlists.push(json!({
                    "id": playlists.len() + 1,
                    "qishuiId": id,
                    "name": text(playlist, "title"),
                    "cover": cover(playlist.get("url_cover").unwrap_or(&Value::Null)),
                    "count": playlist.get("count_tracks").and_then(Value::as_i64).unwrap_or(0)
                }));
            }
        }
    }
    Ok(json!({ "playlists": playlists }))
}




fn parse_playlists(value: &Value) -> Vec<Value> {
    let items = value
        .get("playlists")
        .or_else(|| value.pointer("/data/playlists"))
        .or_else(|| value.pointer("/data/list"))
        .and_then(Value::as_array);
    let mut playlists = Vec::new();
    if let Some(items) = items {
        for item in items {
            let source = item
                .pointer("/playlist")
                .or_else(|| item.pointer("/entity/playlist"))
                .unwrap_or(item);
            let base = source.get("base_info").unwrap_or(source);
            let id = ["id", "playlist_id", "global_collection_id", "special_id"]
                .iter()
                .find_map(|key| base.get(*key).and_then(scalar_text))
                .or_else(|| {
                    ["id", "playlist_id"].iter().find_map(|key| source.get(*key).and_then(scalar_text))
                })
                .unwrap_or_default();
            if id.is_empty() {
                continue;
            }
            let name = ["title", "name"]
                .iter()
                .find_map(|key| base.get(*key).and_then(scalar_text))
                .or_else(|| ["title", "name"].iter().find_map(|key| source.get(*key).and_then(scalar_text)))
                .unwrap_or_default();
            // 车机的封面在 `display_info.url_cover`，不在 base_info。
            let cover_node = source
                .get("url_cover")
                .or_else(|| source.get("cover"))
                .or_else(|| base.get("url_cover"))
                .or_else(|| base.get("cover"))
                .or_else(|| source.pointer("/display_info/url_cover"))
                .unwrap_or(&Value::Null);
            let count = base
                .get("count_tracks")
                .or_else(|| base.get("track_count"))
                .or_else(|| base.get("song_count"))
                .or_else(|| source.get("count_tracks"))
                .or_else(|| source.get("track_count"))
                .or_else(|| source.get("song_count"))
                .and_then(Value::as_i64)
                .or_else(|| {
                    source
                        .pointer("/resource_cnt/track_cnt")
                        .or_else(|| source.pointer("/resource_cnt/media_count"))
                        .or_else(|| source.pointer("/stats/count_visible"))
                        .and_then(Value::as_i64)
                })
                .unwrap_or(0);
            playlists.push(json!({
                "id": playlists.len() + 1,
                "qishuiId": id,
                "name": name,
                "cover": cover(cover_node),
                "count": count,
                // 车机版 playlist/detail 需要这两个字段，顺手带出去。
                "ownerId": base
                    .get("owner_id")
                    .or_else(|| source.pointer("/relation_info/owner/id"))
                    .and_then(scalar_text)
                    .unwrap_or_default(),
                "kind": base.get("type").and_then(Value::as_i64).unwrap_or(1)
            }));
        }
    }
    playlists
}





#[tauri::command]
pub async fn qishui_my_playlists(state: State<'_, QishuiState>) -> Result<Value, String> {
    let cookie = state.cookie();
    if state.pc_session() {
        let mut result = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut failure = None;
        let mut requests = vec![("/luna/pc/me/collection/mixed", Vec::new())];
        if let Some(id) = refresh_pc_profile_id(&state).await {
            requests.insert(0, ("/luna/pc/user/playlist", vec![("user_id", id)]));
        } else {
            failure = Some("汽水 PC 账号信息读取失败，请检查登录状态".into());
        }
        for (path, extra) in requests {
            match read_pc_library(&state, path, &cookie, extra).await {
                Ok(value) => collect_pc_playlists(&value, false, 0, &mut seen, &mut result),
                Err(error) => { failure = Some(error); }
            }
        }
        if result.is_empty() {
            if let Some(error) = failure { return Err(error); }
        }
        return Ok(json!({ "playlists": result, "via": "pc" }));
    }
    let (credential, device_id) = {
        let session = state.session.lock().map_err(|error| error.to_string())?;
        (session.credential.clone(), session.device_id.clone())
    };
    let credential = credential.ok_or("汽水 尚未登录")?;
    if device_id.is_empty() { return Err("汽水 设备标识缺失".into()); }
    let mut request = state.client
        .post(format!("https://open.douyin.com{QISHUI_PREFIX}/me/playlist/"))
        .query(&device_params(&device_id))
        .header(reqwest::header::USER_AGENT, QISHUI_UA)
        .json(&json!({ "common_params": {} }));
    for (name, value) in guard_headers(&credential, "/me/playlist/")? {
        request = request.header(name, value);
    }
    let response = request.send().await.map_err(|error| error.to_string())?;
    let value = read_json_labeled(response, "me/playlist(car)").await?;
    Ok(json!({ "playlists": parse_playlists(&value), "via": "car" }))
}

async fn read_pc_library(state: &QishuiState, path: &str, cookie: &str, mut extra: Vec<(&str, String)>) -> Result<Value, String> {
    extra.extend([("cursor", String::new()), ("count", "50".into())]);
    let response = state.client.get(format!("{QISHUI_API}{path}"))
        .query(&pc_app_params(state, extra))
        .header(reqwest::header::USER_AGENT, PC_LUNA_UA)
        .header(reqwest::header::COOKIE, cookie)
        .header("x-luna-background-type", "foreground")
        .send().await.map_err(|error| format!("汽水 {path} 请求失败：{error}"))?;
    if !response.status().is_success() {
        return Err(format!("汽水 {path} 请求失败（HTTP {}）", response.status().as_u16()));
    }
    let value = read_json_labeled(response, path).await?;
    if let Some(code) = ["status_code", "error_code", "code"].iter()
        .find_map(|key| value.get(key).and_then(scalar_text).filter(|code| code != "0" && code != "200")) {
        return Err(format!("汽水 {path} 返回错误码 {code}"));
    }
    Ok(value)
}

fn collect_pc_playlists(value: &Value, playlist: bool, depth: u8, seen: &mut std::collections::HashSet<String>, result: &mut Vec<Value>) {
    if depth > 8 { return; }
    if let Some(items) = value.as_array() {
        for item in items { collect_pc_playlists(item, playlist, depth + 1, seen, result); }
    } else if let Some(fields) = value.as_object() {
        let text = |keys: &[&str]| keys.iter().find_map(|key| value.get(*key).and_then(scalar_text).filter(|text| !text.is_empty()));
        let kind = text(&["type", "resource_type", "card_type"]).unwrap_or_default().to_ascii_lowercase();
        if playlist || kind.contains("playlist") || value.get("playlist_id").is_some() {
            if let (Some(id), Some(name)) = (text(&["playlist_id", "collection_id", "id", "item_id"]), text(&["title", "public_title", "name", "display_name", "playlist_name"])) {
                if seen.insert(id.clone()) {
                    let image = ["url_cover", "cover_url", "cover", "cover_uri", "image_url", "image", "icon", "avatar"].iter()
                        .filter_map(|key| value.get(*key))
                        .find_map(|image| {
                            let formatted = cover(image);
                            if formatted.starts_with("https://") || formatted.starts_with("http://") {
                                Some(formatted)
                            } else {
                                first_http_url(image)
                            }
                        }).unwrap_or_default();
                    let count = text(&["count_tracks", "track_count", "media_count", "song_count", "count"])
                        .and_then(|count| count.parse::<u64>().ok()).unwrap_or(0);
                    result.push(json!({ "id": result.len() + 1, "qishuiId": id, "name": name, "cover": image, "count": count }));
                }
                return;
            }
        }
        for (key, child) in fields {
            let is_playlist = matches!(key.as_str(), "playlist" | "playlists" | "playlist_list" | "playlist_info" | "collection" | "collect_playlist" | "fav_playlist");
            collect_pc_playlists(child, is_playlist, depth + 1, seen, result);
        }
    }
}

fn pc_app_params(state: &QishuiState, extra: Vec<(&str, String)>) -> Vec<(String, String)> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_millis())
        .unwrap_or(0);
    let (device_id, install_id) = state
        .session
        .lock()
        .map(|session| (session.pc_device_id.clone(), session.install_id.clone()))
        .unwrap_or_default();
    let device = if device_id.is_empty() { now.to_string() } else { device_id };
    let install = if install_id.is_empty() { (now + 1).to_string() } else { install_id };
    let mut params: Vec<(String, String)> = vec![
        ("aid".into(), PC_AID.into()),
        ("app_name".into(), "luna_pc".into()),
        ("region".into(), "cn".into()),
        ("geo_region".into(), "cn".into()),
        ("os_region".into(), "cn".into()),
        ("sim_region".into(), String::new()),
        ("device_id".into(), device.clone()),
        ("cdid".into(), String::new()),
        ("iid".into(), install),
        ("version_name".into(), "3.3.0".into()),
        ("version_code".into(), "30030000".into()),
        ("channel".into(), "official".into()),
        ("build_mode".into(), "master".into()),
        ("network_carrier".into(), String::new()),
        ("ac".into(), "wifi".into()),
        ("tz_name".into(), crate::machine::time_zone()),
        ("resolution".into(), crate::machine::resolution()),
        ("device_platform".into(), "windows".into()),
        ("device_type".into(), "Windows".into()),
        ("os_version".into(), crate::machine::os_display_name()),
        ("fp".into(), device),
    ];
    params.extend(extra.into_iter().map(|(key, value)| (key.to_string(), value)));
    params
}

fn luna_items(value: &Value) -> Vec<Value> {
    const KEYS: [&str; 13] = [
        "media_resources",
        "media_list",
        "related_media",
        "medias",
        "media",
        "tracks",
        "track_list",
        "songs",
        "items",
        "list",
        "result",
        "song_list",
        "recommend_media_list",
    ];
    let data = value.get("data").unwrap_or(value);
    for key in KEYS {
        if let Some(items) = data.get(key).and_then(Value::as_array) {
            if !items.is_empty() {
                return items.clone();
            }
        }
    }
    let mut best: Vec<Value> = Vec::new();
    collect_items(data, 0, &mut best);
    best
}

fn collect_items(node: &Value, depth: usize, best: &mut Vec<Value>) {
    if depth > 4 {
        return;
    }
    match node {
        Value::Array(items) => {
            let media: Vec<Value> = items
                .iter()
                .filter(|item| {
                    item.is_object()
                        && ["media", "track_entity", "entity", "base_info", "id", "media_id"]
                            .iter()
                            .any(|key| item.get(*key).is_some())
                })
                .cloned()
                .collect();
            if media.len() > best.len() {
                *best = media;
            }
            for item in items {
                collect_items(item, depth + 1, best);
            }
        }
        Value::Object(map) => {
            for (index, child) in map.values().enumerate() {
                if index > 80 {
                    break;
                }
                collect_items(child, depth + 1, best);
            }
        }
        _ => {}
    }
}

fn track_of(item: &Value) -> &Value {
    for path in [
        "/entity/track_wrapper/track",
        "/entity/track",
        "/track_wrapper/track",
        "/track",
        "/media/track_entity/base_info",
        "/media/track_entity",
        "/media",
        "/track_entity/base_info",
        "/track_entity",
        "/entity",
    ] {
        if let Some(track) = item.pointer(path) {
            if track.get("id").is_some() || track.get("name").is_some() {
                return track;
            }
        }
    }
    item
}


#[tauri::command]
pub async fn qishui_car_probe(state: State<'_, QishuiState>) -> Result<Value, String> {
    let cookie = state.cookie();
    let (credential, device_id) = {
        let session = state.session.lock().map_err(|error| error.to_string())?;
        (session.credential.clone(), session.device_id.clone())
    };
    let has_credential = credential.is_some();
    if device_id.is_empty() {
        return Err("汽水 设备标识缺失".into());
    }
    let mut out = Vec::new();
    for path in ["/me/recent-played/", "/me/playlist/", "/me/info/"] {
        let mut request = state
            .client
            .post(format!("https://open.douyin.com{QISHUI_PREFIX}{path}"))
            .query(&device_params(&device_id))
            .header(reqwest::header::USER_AGENT, QISHUI_UA)
            .json(&json!({ "common_params": {} }));
        // 有凭证就必须签名；只带 cookie 必然是 28003003。
        match &credential {
            Some(credential) => match guard_headers(credential, path) {
                Ok(headers) => {
                    for (name, value) in headers {
                        request = request.header(name, value);
                    }
                }
                Err(error) => {
                    out.push(json!({ "path": path, "signErr": error }));
                    continue;
                }
            },
            None => {
                if !cookie.is_empty() {
                    request = request.header(reqwest::header::COOKIE, cookie.clone());
                }
            }
        }
        let entry = match request.send().await {
            Ok(response) => {
                let status = response.status().as_u16();
                let text = response.text().await.unwrap_or_default();
                json!({ "path": path, "status": status, "len": text.len(),
                        "head": text.chars().take(220).collect::<String>() })
            }
            Err(error) => json!({ "path": path, "err": error.to_string() }),
        };
        out.push(entry);
    }
    Ok(json!({ "hasCredential": has_credential, "deviceId": device_id, "signed": has_credential, "results": out }))
}


#[tauri::command]
pub async fn qishui_car_login_start(state: State<'_, QishuiState>) -> Result<Value, String> {
    let (token, image) = car_qr(&state).await?;
    if let Ok(mut session) = state.session.lock() {
        session.qr_token = token.clone();
        session.qr_kind = "car".into();
    }
    state.save();
    let src = if image.starts_with("data:") {
        image
    } else {
        format!("data:image/png;base64,{image}")
    };
    Ok(json!({ "token": token, "image": src }))
}


#[tauri::command]
pub async fn qishui_car_login_check(state: State<'_, QishuiState>) -> Result<Value, String> {
    let token = state
        .session
        .lock()
        .map(|session| session.qr_token.clone())
        .unwrap_or_default();
    if token.is_empty() {
        return Err("没有进行中的车机二维码".into());
    }
    car_qr_check(&state, &token).await
}





async fn read_json_labeled(response: reqwest::Response, label: &str) -> Result<Value, String> {
    let status = response.status();
    let code = status.as_u16();
    let headers = response.headers().clone();
    let bytes = response.bytes().await.map_err(|error| {
        let message = error.to_string();
        format!("汽水 {label} 读取响应失败（HTTP {code}）：{message}")
    })?;
    if bytes.is_empty() {
        return Err(format!("汽水 {label} 响应体为空（HTTP {code}）"));
    }
    if let Ok(value) = serde_json::from_slice(&bytes) {
        return Ok(value);
    }
    let lossy = String::from_utf8_lossy(&bytes);
    match serde_json::from_str::<Value>(&lossy) {
        Ok(value) => Ok(value),
        Err(error) => {
            let message = error.to_string();
            let encoding = headers
                .get(reqwest::header::CONTENT_ENCODING)
                .and_then(|value| value.to_str().ok())
                .unwrap_or("(none)");
            Err(format!(
                "汽水 {label} 响应不是合法 JSON（HTTP {code}，Content-Encoding: {encoding}，{} 字节）：{message}",
                bytes.len()
            ))
        }
    }
}


/// 车机的歌手列表在 `related_info.artist_links[].name`。
fn artist_links_of(value: &Value) -> Option<String> {
    let names: Vec<String> = value
        .pointer("/related_info/artist_links")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.get("name").and_then(Value::as_str))
                .filter(|name| !name.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    if names.is_empty() {
        None
    } else {
        Some(names.join(" / "))
    }
}

fn map_tracks(items: &[Value]) -> Vec<Value> {
    let mut tracks = Vec::new();
    for item in items {
        // 先尝试拿到整个 track_entity：display_info / related_info 是它的同级部分，
        // 若只看 base_info 会丢掉封面和歌手。
        let node = [
            "/media/track_entity",
            "/track_entity",
            "/entity/track_wrapper/track",
            "/entity/track",
            "/track_wrapper/track",
            "/track",
        ]
        .iter()
        .find_map(|path| item.pointer(path))
        .unwrap_or(item);
        let track = if node.get("base_info").is_some() {
            node.get("base_info").unwrap_or(node)
        } else {
            track_of(item)
        };
        let base = track.get("base_info").unwrap_or(track);
        let id = ["id", "media_id", "track_id"]
            .iter()
            .find_map(|key| base.get(*key).and_then(scalar_text))
            .or_else(|| track.get("id").and_then(scalar_text))
            .or_else(|| track.get("track_id").and_then(scalar_text))
            .or_else(|| track.get("media_id").and_then(scalar_text))
            .or_else(|| item.pointer("/media/media_id").and_then(scalar_text))
            .unwrap_or_default();
        if id.is_empty() {
            continue;
        }
        let name = ["name", "title"]
            .iter()
            .find_map(|key| base.get(*key).and_then(scalar_text))
            .or_else(|| ["name", "title"].iter().find_map(|key| track.get(*key).and_then(scalar_text)))
            .unwrap_or_default();
        let artist: String = track
            .get("artists")
            .and_then(Value::as_array)
            .and_then(|items| items.first())
            .and_then(|item| item.get("name"))
            .and_then(Value::as_str)
            .or_else(|| {
                base.get("artists")
                    .and_then(Value::as_array)
                    .and_then(|items| items.first())
                    .and_then(|item| item.get("name"))
                    .and_then(Value::as_str)
            })
            .map(str::to_string)
            // 车机：歌手在 track_entity.related_info.artist_links[].name（node 层级）
            .or_else(|| artist_links_of(node))
            .or_else(|| artist_links_of(track))
            .unwrap_or_default();
        // 车机的封面在 display_info.cover_url；PC 链路在 album.url_cover。
        let cover_node = ["cover", "url_cover"]
            .iter()
            .find_map(|key| node.get(*key))
            .or_else(|| node.pointer("/display_info/cover_url"))
            .or_else(|| node.pointer("/display_info/url_cover"))
            .or_else(|| node.pointer("/display_info/card_items/0/entity/cover/anchor/image"))
            .or_else(|| ["cover", "url_cover"].iter().find_map(|key| base.get(*key)))
            .or_else(|| node.pointer("/album/url_cover"))
            .unwrap_or(&Value::Null);
        // duration 可能是秒（PC）或 duration_ms（车机）。
        let duration = track
            .get("duration")
            .and_then(Value::as_f64)
            .or_else(|| base.get("duration").and_then(Value::as_f64))
            .or_else(|| {
                base.get("duration_ms")
                    .or_else(|| track.get("duration_ms"))
                    .and_then(Value::as_f64)
                    .map(|ms| ms / 1000.0)
            })
            .unwrap_or(0.0);
        tracks.push(json!({
            "id": tracks.len() + 1,
            "qishuiId": id,
            "name": name,
            "artist": artist,
            "cover": cover(cover_node),
            "duration": duration,
            "source": "qishui"
        }));
    }
    tracks
}




#[tauri::command]
pub async fn qishui_recent_played(state: State<'_, QishuiState>) -> Result<Value, String> {
    if state.pc_session() {
        let value = read_pc_library(&state, "/luna/pc/me/recently-played-media", &state.cookie(), Vec::new()).await?;
        return Ok(json!({ "tracks": map_tracks(&luna_items(&value)) }));
    }
    let (credential, device_id) = {
        let session = state.session.lock().map_err(|error| error.to_string())?;
        (session.credential.clone(), session.device_id.clone())
    };
    let Some(credential) = credential else {
        return Err("未登录".into());
    };
    if device_id.is_empty() {
        return Err("汽水 设备标识缺失".into());
    }
    let mut request = state
        .client
        .post(format!("https://open.douyin.com{QISHUI_PREFIX}/me/recent-played/"))
        .query(&device_params(&device_id))
        .header(reqwest::header::USER_AGENT, QISHUI_UA)
        .json(&json!({ "common_params": {}, "count": 50 }));
    for (name, value) in guard_headers(&credential, "/me/recent-played/")? {
        request = request.header(name, value);
    }
    let value: Value = read_json_labeled(
        request
            .send()
            .await
            .map_err(|error| error.to_string())?,
        "recent-played",
    )
    .await?;
    Ok(json!({ "tracks": map_tracks(&luna_items(&value)) }))
}

/// TEMP 诊断：取汽水 `my_info.id`（火山账号 id），与抖音 userid 不同。
async fn refresh_pc_profile_id(state: &QishuiState) -> Option<String> {
    let cookie = state.cookie();
    if cookie.is_empty() {
        return None;
    }
    let value: Value = state
        .client
        .get(format!("{QISHUI_API}/luna/pc/me"))
        .query(&pc_app_params(state, Vec::new()))
        .header(reqwest::header::USER_AGENT, PC_LUNA_UA)
        .header(reqwest::header::COOKIE, cookie)
        .send()
        .await
        .ok()?
        .json()
        .await
        .ok()?;
    let info = value
        .pointer("/data/my_info")
        .or_else(|| value.get("my_info"))
        .or_else(|| value.pointer("/data/user"))
        .or_else(|| value.pointer("/data/user_info"))
        .or_else(|| value.get("data"))
        .unwrap_or(&value);
    ["id", "user_id", "userId", "uid"].iter().find_map(|key| info.get(*key).and_then(scalar_text).filter(|id| !id.is_empty() && id != "0"))
}

/// 车机版歌单曲目：`open.douyin.com/…/playlist/detail/`。
/// 请求体是车机 App 自己那套：`playlist_id` / `owner_id` / `count` / `cursor` / `type`
/// 加 `common_params.user_id`。与 PC 链路 `/luna/pc/playlist/detail` 相比，
/// 车机链路只有它才能配合「最近播放」一起用，而且不需要 PC cookie。
#[tauri::command]
pub async fn qishui_car_playlist_tracks(
    state: State<'_, QishuiState>,
    playlist_id: String,
    owner_id: Option<String>,
    kind: Option<i64>,
) -> Result<Value, String> {
    let (credential, device_id, user_id) = {
        let session = state.session.lock().map_err(|error| error.to_string())?;
        (
            session.credential.clone(),
            session.device_id.clone(),
            session.userid.clone(),
        )
    };
    let Some(credential) = credential else {
        return Err("汽水 歌单曲目需要车机登录凭证，请用扫码登录车机版".into());
    };
    if device_id.is_empty() {
        return Err("汽水 设备标识缺失".into());
    }
    let body = json!({
        "playlist_id": playlist_id,
        "owner_id": owner_id.unwrap_or_default(),
        "count": 100,
        "cursor": "",
        "type": kind.unwrap_or(1),
        "common_params": if user_id.is_empty() { json!({}) } else { json!({ "user_id": user_id }) }
    });
    // TEMP 诊断：对比「会话 userid」与「汽水 my_info.id」，定位 access_token 无效的原因。
    let profile_id = refresh_pc_profile_id(&state).await.unwrap_or_default();
    {
        let session_ticket = credential
            .get("ticket")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let access_code = credential
            .get("accessCode")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
    }
    let mut request = state
        .client
        .post(format!("https://open.douyin.com{QISHUI_PREFIX}/playlist/detail/"))
        .query(&device_params(&device_id))
        .header(reqwest::header::USER_AGENT, QISHUI_UA)
        .json(&body);
    // TEMP 诊断：这个接口报 access_token无效，试试补上 cookie。
    let detail_cookie = state.cookie();
    if !detail_cookie.is_empty() {
        request = request.header(reqwest::header::COOKIE, detail_cookie);
    }
    for (name, value) in guard_headers_with_token(&credential, "/playlist/detail/", Some(QISHUI_ACCESS_TOKEN))? {
        request = request.header(name, value);
    }
    let value: Value = read_json_labeled(
        request
            .send()
            .await
            .map_err(|error| error.to_string())?,
        "playlist/detail(car)",
    )
    .await?;
    Ok(json!({ "tracks": map_tracks(&luna_items(&value)) }))
}


#[tauri::command]
pub async fn qishui_recent_probe(state: State<'_, QishuiState>) -> Result<Value, String> {
    let (credential, device_id) = {
        let session = state.session.lock().map_err(|error| error.to_string())?;
        (session.credential.clone(), session.device_id.clone())
    };
    let Some(credential) = credential else {
        return Err("没有车机凭证".into());
    };
    // (label, body, 额外 query)
    let variants: Vec<(&str, Value, Vec<(&str, &str)>)> = vec![
        ("count20-body", json!({ "common_params": {}, "count": 20 }), vec![]),
        ("count20-query", json!({ "common_params": {} }), vec![("count", "20")]),
        ("cursor-empty-count20", json!({ "common_params": {}, "cursor": "", "count": 20 }), vec![]),
        ("count1-body", json!({ "common_params": {}, "count": 1 }), vec![]),
        ("media-count", json!({ "common_params": {}, "count": 20, "media_type": "track" }), vec![]),
    ];
    let mut results = Vec::new();
    for (label, body, extra) in variants {
        let mut params = device_params(&device_id);
        for (key, value) in &extra {
            params.push((key.to_string(), value.to_string()));
        }
        let mut request = state
            .client
            .post(format!("https://open.douyin.com{QISHUI_PREFIX}/me/recent-played/"))
            .query(&params)
            .header(reqwest::header::USER_AGENT, QISHUI_UA)
            .json(&body);
        for (name, value) in guard_headers(&credential, "/me/recent-played/")? {
            request = request.header(name, value);
        }
        let entry = match request.send().await {
            Ok(response) => match response.json::<Value>().await {
                Ok(value) => json!({
                    "label": label,
                    "err_no": value.get("err_no"),
                    "total_num": value.pointer("/data/total_num"),
                    "media_len": value.pointer("/data/media").and_then(Value::as_array).map(|items| items.len()),
                    "data_keys": value.get("data").and_then(Value::as_object).map(|map| map.keys().cloned().collect::<Vec<_>>()),
                }),
                Err(error) => json!({ "label": label, "parseErr": error.to_string() }),
            },
            Err(error) => json!({ "label": label, "err": error.to_string() }),
        };
        results.push(entry);
    }
    Ok(json!({ "results": results }))
}

#[tauri::command]
pub async fn qishui_tracks(
    state: State<'_, QishuiState>,
    playlist_id: String,
) -> Result<Value, String> {
    let cookie = state.cookie();
    if state.pc_session() {
        let value = read_pc_library(&state, "/luna/pc/playlist/detail", &cookie, vec![("playlist_id", playlist_id)]).await?;
        let items = luna_items(&value);
        return Ok(json!({ "tracks": map_tracks(&items), "count": items.len() }));
    }
    let params = pc_app_params(
        &state,
        vec![
            ("playlist_id", playlist_id.clone()),
            ("cursor", String::new()),
            ("count", "50".to_string()),
        ],
    );
    let body = json!({ "playlist_id": playlist_id, "cursor": "", "count": 50 });
    let mut request = state
        .client
        .post(format!("{QISHUI_API}/luna/pc/playlist/detail"))
        .query(&params)
        .header(reqwest::header::USER_AGENT, PC_LUNA_UA)
        .header(reqwest::header::ACCEPT, "application/json,text/plain,*/*")
        .header(reqwest::header::CONTENT_TYPE, "application/json; charset=utf-8")
        .header("x-luna-background-type", "foreground");
    if !cookie.is_empty() {
        request = request.header(reqwest::header::COOKIE, cookie);
    }
    let value: Value = read_json_labeled(
        request.json(&body).send().await.map_err(|error| error.to_string())?,
        "pc/playlist/detail",
    )
    .await?;
    let items = luna_items(&value);
    let tracks = map_tracks(&items);
    Ok(json!({ "tracks": tracks, "count": items.len() }))
}

async fn refresh_pc_profile(state: &QishuiState) -> Option<()> {
    let cookie = state.cookie();
    if cookie.is_empty() {
        return None;
    }
    let response = state
        .client
        .get(format!("{QISHUI_API}/luna/pc/me"))
        .query(&[("aid", PC_AID)])
        .header(reqwest::header::USER_AGENT, PC_LUNA_UA)
        .header(reqwest::header::COOKIE, &cookie)
        .send()
        .await
        .ok()?;
    if !response.status().is_success() { return None; }
    let response_headers = response.headers().clone();
    let value: Value = response.json().await.ok()?;
    let info = value
        .pointer("/data/my_info")
        .or_else(|| value.get("my_info"))
        .or_else(|| value.get("user"))
        .or_else(|| value.get("data"))
        .unwrap_or(&value);
    let nickname = info
        .get("nickname")
        .or_else(|| info.get("name"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let avatar = find_avatar(info);
    let userid = info
        .get("id")
        .or_else(|| info.get("user_id"))
        .map(|value| value.to_string().trim_matches('"').to_string())
        .unwrap_or_default();
    if userid.is_empty() && nickname.is_empty() { return None; }
    if let Ok(mut session) = state.session.lock() {
        if session.cookie != cookie { return None; }
        let mut updated_cookie = cookie;
        for value in response_headers.get_all(reqwest::header::SET_COOKIE) {
            if let Ok(value) = value.to_str() { absorb_cookie(&mut updated_cookie, value); }
        }
        if has_login_cookie(&updated_cookie) { session.cookie = updated_cookie; }
        if !nickname.is_empty() {
            session.nickname = nickname.to_string();
        }
        if !avatar.is_empty() {
            session.avatar = avatar;
        }
        if !userid.is_empty() {
            session.userid = userid;
        }
    }
    state.save();
    Some(())
}

fn is_encrypted_item(item: &Value) -> bool {
    item.pointer("/encrypt_info/encrypt")
        .and_then(Value::as_bool)
        .unwrap_or(false)
        || item
            .pointer("/encrypt_info/spade_a")
            .and_then(Value::as_str)
            .map(|value| !value.is_empty())
            .unwrap_or(false)
        || item
            .get("PlayAuth")
            .or_else(|| item.get("play_auth"))
            .and_then(Value::as_str)
            .map(|value| !value.is_empty())
            .unwrap_or(false)
        || item
            .get("spade_a")
            .and_then(Value::as_str)
            .map(|value| !value.is_empty())
            .unwrap_or(false)
}

fn video_model_url(info: &Value) -> Option<String> {
    for key in [
        "video_model",
        "video_model_string",
        "videoModel",
        "videoModelString",
    ] {
        let Some(model) = info.get(key) else { continue };
        let parsed = if let Some(text) = model.as_str() {
            match serde_json::from_str::<Value>(text) {
                Ok(value) => value,
                Err(_) => continue,
            }
        } else {
            model.clone()
        };
        let Some(items) = parsed.get("video_list").and_then(Value::as_array) else {
            continue;
        };
        for item in items {
            if is_encrypted_item(item) {
                continue;
            }
            if let Some(url) = item
                .get("main_url")
                .or_else(|| item.get("backup_url"))
                .and_then(Value::as_str)
                .filter(|url| url.starts_with("https://"))
            {
                return Some(url.to_string());
            }
        }
    }
    None
}

async fn pc_media_url(state: &QishuiState, track_id: &str) -> Option<String> {
    if !has_login_cookie(&state.cookie()) {
        return None;
    }
    let cookie = state.cookie();
    let body = json!({
        "media_id": track_id,
        "media_type": "track",
        "queue_type": "",
        "enable_refresh_api": false,
        "enable_dash": true
    });
    let value: Value = state
        .client
        .post(format!("{QISHUI_API}/luna/media-player"))
        .header(reqwest::header::USER_AGENT, UA)
        .header(
            reqwest::header::CONTENT_TYPE,
            "application/json; charset=utf-8",
        )
        .header(reqwest::header::COOKIE, cookie)
        .json(&body)
        .send()
        .await
        .ok()?
        .json()
        .await
        .ok()?;
    let infos = value
        .get("player_infos")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for info in &infos {
        if let Some(url) = video_model_url(info) {
            return Some(url);
        }
    }
    for info in &infos {
        let Some(play) = info.get("url_player_info").and_then(Value::as_str) else {
            continue;
        };
        if !play.starts_with("https://") {
            continue;
        }
        let Ok(response) = state.client.get(play).send().await else {
            continue;
        };
        let Ok(body) = response.json::<Value>().await else {
            continue;
        };
        let list = body
            .pointer("/Result/Data/PlayInfoList")
            .or_else(|| body.pointer("/data/PlayInfoList"))
            .or_else(|| body.get("PlayInfoList"))
            .and_then(Value::as_array);
        if let Some(items) = list {
            for item in items {
                if is_encrypted_item(item) {
                    continue;
                }
                if let Some(url) = item
                    .get("MainPlayUrl")
                    .and_then(Value::as_str)
                    .filter(|url| url.starts_with("https://"))
                {
                    return Some(url.to_string());
                }
            }
        }
    }
    None
}

async fn track_payload(state: &QishuiState, track_id: &str) -> Result<Value, String> {
    let cookie = state.cookie();
    let mut request = state
        .client
        .get(format!("{LUNA}/luna/h5/seo_track"))
        .query(&[("track_id", track_id), ("device_platform", "web")])
        .header(reqwest::header::USER_AGENT, "Mozilla/5.0")
        .header(reqwest::header::REFERER, "https://www.qishui.com/")
        .header(reqwest::header::ORIGIN, "https://www.qishui.com");
    if !cookie.is_empty() {
        request = request.header(reqwest::header::COOKIE, cookie);
    }
    request
        .send()
        .await
        .map_err(|error| error.to_string())?
        .json()
        .await
        .map_err(|error| error.to_string())
}

async fn car_media_url(state: &QishuiState, track_id: &str) -> Option<String> {
    let (credential, device_id, userid) = {
        let session = state.session.lock().ok()?;
        (
            session.credential.clone()?,
            session.device_id.clone(),
            session.userid.clone(),
        )
    };
    let headers = guard_headers(&credential, "/media/mget/").ok()?;
    let body = json!({
        "media_list": [{ "id": track_id, "type": "track" }],
        "card_context": {},
        "common_params": if userid.is_empty() { json!({}) } else { json!({ "user_id": userid }) }
    });
    let mut request = state
        .client
        .post(format!("https://open.douyin.com{QISHUI_PREFIX}/media/mget/"))
        .query(&device_params(&device_id))
        .header(reqwest::header::USER_AGENT, QISHUI_UA)
        .json(&body);
    for (name, value) in headers {
        request = request.header(name, value);
    }
    let value: Value = request.send().await.ok()?.json().await.ok()?;
    let track = value
        .pointer("/data/data/media_list/0/track_entity")
        .or_else(|| value.pointer("/data/media_list/0/track_entity"))?;
    let player = track.get("player_info")?;
    for variant in ["full", "preview"] {
        let Some(info) = player.pointer(&format!("/{variant}/video_model_info")) else {
            continue;
        };
        let model = info.get("video_model")?;
        let parsed = if let Some(text) = model.as_str() {
            serde_json::from_str::<Value>(text).ok()?
        } else {
            model.clone()
        };
        if let Some(items) = parsed.get("video_list").and_then(Value::as_array) {
            for item in items {
                let encrypted = item
                    .pointer("/encrypt_info/encrypt")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                    || item
                        .pointer("/encrypt_info/spade_a")
                        .and_then(Value::as_str)
                        .map(|value| !value.is_empty())
                        .unwrap_or(false)
                    || item
                        .get("PlayAuth")
                        .or_else(|| item.get("play_auth"))
                        .and_then(Value::as_str)
                        .map(|value| !value.is_empty())
                        .unwrap_or(false)
                    || item
                        .get("spade_a")
                        .and_then(Value::as_str)
                        .map(|value| !value.is_empty())
                        .unwrap_or(false);
                if encrypted {
                    continue;
                }
                if let Some(url) = item
                    .get("main_url")
                    .or_else(|| item.get("backup_url"))
                    .and_then(Value::as_str)
                    .filter(|url| url.starts_with("https://"))
                {
                    return Some(url.to_string());
                }
            }
        }
    }
    None
}

#[tauri::command]
pub async fn qishui_url(state: State<'_, QishuiState>, track_id: String) -> Result<String, String> {
    if let Some(url) = pc_media_url(&state, &track_id).await {
        return Ok(url);
    }
    if let Some(url) = car_media_url(&state, &track_id).await {
        return Ok(url);
    }
    let value = track_payload(&state, &track_id).await?;
    let model = value
        .pointer("/track_player/video_model")
        .and_then(Value::as_str)
        .unwrap_or("");
    if model.is_empty() {
        return Err("汽水 没有可用播放地址".into());
    }
    let parsed: Value = serde_json::from_str(model).map_err(|error| error.to_string())?;
    let url = parsed
        .pointer("/video_list/0/main_url")
        .and_then(Value::as_str)
        .or_else(|| parsed.pointer("/video_list/0/backup_url").and_then(Value::as_str))
        .unwrap_or("");
    if url.is_empty() {
        return Err("汽水 没有可用播放地址".into());
    }
    Ok(url.to_string())
}

#[tauri::command]
pub async fn qishui_audio(state: State<'_, QishuiState>, url: String) -> Result<String, String> {
    let parsed = reqwest::Url::parse(&url).map_err(|error| error.to_string())?;
    if parsed.scheme() != "https" {
        return Err("汽水 音频地址不安全".into());
    }
    let host = parsed.host_str().unwrap_or("");
    if ![
        "douyinvod.com",
        "douyinscdn.com",
        "bytefcdn.com",
        "bytecdn.cn",
        "byteicdn.com",
        "qishui.com",
        "pstatp.com",
        "snssdk.com",
        "bytedance.com",
    ]
    .iter()
    .any(|name| host == *name || host.ends_with(&format!(".{name}")))
    {
        return Err("汽水 音频域名不受信任".into());
    }
    let response = state
        .client
        .get(parsed)
        .header(reqwest::header::USER_AGENT, "Mozilla/5.0")
        .header(reqwest::header::REFERER, "https://www.qishui.com/")
        .send()
        .await
        .map_err(|error| error.to_string())?;
    if !response.status().is_success() {
        return Err(format!("汽水 音频 HTTP {}", response.status()));
    }
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("audio/mp4")
        .to_string();
    let bytes = response.bytes().await.map_err(|error| error.to_string())?;
    if bytes.len() > 16 * 1024 * 1024 {
        return Err("汽水 音频文件过大".into());
    }
    Ok(format!(
        "data:{content_type};base64,{}",
        BASE64.encode(bytes)
    ))
}

#[tauri::command]
pub async fn qishui_lyric(
    state: State<'_, QishuiState>,
    track_id: String,
) -> Result<String, String> {
    let value = track_payload(&state, &track_id).await?;
    Ok(lyric_text(
        value
            .pointer("/lyric/content")
            .and_then(Value::as_str)
            .unwrap_or(""),
    ))
}
