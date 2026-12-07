use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use aes::{Aes128, Aes256, cipher::{BlockDecrypt, BlockEncrypt, KeyInit}};
use base64::Engine;
use num_bigint::BigUint;
use rand::Rng;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::State;

const APPID: i64 = 1005;
const SRCAPPID: i64 = 2919;
const CLIENTVER: i64 = 20489;
const WEB_SALT: &str = "NVPh5oo715z5DIWAeQlhMDsWXXQV4hwt";
const ANDROID_SALT: &str = "OIlwieks28dk2k092lksi2UIkp";
const RSA_MODULUS: &str = "C8006ED03842D2628209BD314984CA5ED6CFE06E30C95F9D4704D9C49791D7A935BA950ECB0BC8EBF5F5994F0BAC927A7EB151B3C1DE343303FA539C83136ECCFD7D7E511E2DBCE18EAA9F784C9B50D443E75865979E0A5E216E46C684066A8D6B998580BBAA22D73F5790286BB14742E83244E44DB6D707FFE162C5C7002D45";

fn rsa_raw(text: &str) -> String {
    let modulus = BigUint::parse_bytes(RSA_MODULUS.as_bytes(), 16).expect("modulus");
    let exponent = BigUint::from(65537u32);
    let mut bytes = text.as_bytes().to_vec();
    if bytes.len() < 128 {
        bytes.resize(128, 0);
    }
    let message = BigUint::from_bytes_be(&bytes);
    format!("{:0>256}", message.modpow(&exponent, &modulus).to_str_radix(16).to_uppercase())
}

#[derive(Clone, Serialize, Deserialize)]
struct Session {
    guid: String,
    mid: String,
    dfid: String,
    dev: String,
    #[serde(default)]
    userid: String,
    #[serde(default)]
    token: String,
    #[serde(default)]
    nickname: String,
    #[serde(default)]
    avatar: String,
    #[serde(default)]
    auth: String,
}

pub struct KugouState {
    client: reqwest::Client,
    session: Mutex<Session>,
}

fn md5_hex(text: &str) -> String {
    crate::crypto::md5_hex(text)
}

fn random_hex(length: usize) -> String {
    crate::crypto::random_hex(length)
}


fn new_guid() -> String {
    let part = |bytes: usize| crate::crypto::random_hex(bytes);
    format!("{}-{}-4{}-a{}-{}", part(4), part(2), part(3), part(3), part(6))
}


fn mid_of(guid: &str) -> String {
    BigUint::parse_bytes(crate::crypto::md5_hex(guid).as_bytes(), 16)
        .map(|value| value.to_str_radix(10))
        .unwrap_or_default()
}

fn web_sign(params: &[(String, String)]) -> String {    let mut sorted = params.to_vec();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let body = sorted
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<String>();
    md5_hex(&format!("{WEB_SALT}{body}{WEB_SALT}"))
}

impl KugouState {
    pub fn new() -> Self {
        let mut session: Option<Session> = crate::credentials::get("kugou");
        if session.is_none() {
            let legacy = std::env::var("APPDATA").ok().map(|dir| {
                PathBuf::from(dir)
                    .join("top.pickstars.modo")
                    .join("kugou-session.json")
            });
            if let Some(path) = &legacy {
                session = std::fs::read_to_string(path)
                    .ok()
                    .and_then(|text| serde_json::from_str::<Session>(&text).ok());
                if session.is_some() {
                    if let Some(value) = &session {
                        crate::credentials::set("kugou", value);
                    }
                    let _ = std::fs::remove_file(path);
                }
            }
        }
        let session = session.unwrap_or_else(|| {
            let guid = new_guid();
            Session {
                mid: mid_of(&guid),
                guid,
                dfid: random_hex(24),
                dev: random_hex(8).to_uppercase(),
                userid: String::new(),
                token: String::new(),
                nickname: String::new(),
                avatar: String::new(),
                auth: String::new(),
            }
        });
        let state = Self {
            client: reqwest::Client::builder()
                .connect_timeout(Duration::from_secs(8))
                .timeout(Duration::from_secs(20))
                .build()
                .expect("http client"),
            session: Mutex::new(session),
        };
        state.save();
        state
    }

    fn save(&self) {
        if let Ok(session) = self.session.lock() {
            crate::credentials::set("kugou", &*session);
        }
    }

    fn base_params(&self) -> Vec<(String, String)> {
        let session = self.session.lock().expect("session");
        vec![
            ("dfid".into(), session.dfid.clone()),
            ("mid".into(), session.mid.clone()),
            ("uuid".into(), "-".into()),
            ("clientver".into(), CLIENTVER.to_string()),
            (
                "clienttime".into(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|value| value.as_secs())
                    .unwrap_or(0)
                    .to_string(),
            ),
        ]
    }

    async fn get(&self, url: &str, params: Vec<(String, String)>) -> Result<Value, String> {
        let signature = web_sign(&params);
        let mut all = params;
        all.push(("signature".into(), signature));
        let response = self
            .client
            .get(url)
            .query(&all)
            .header(reqwest::header::USER_AGENT, "Mozilla/5.0")
            .send()
            .await
            .map_err(|error| error.to_string())?;
        response.json().await.map_err(|error| error.to_string())
    }
}

fn android_sign(params: &[(String, String)], body: &str) -> String {
    let mut sorted = params.to_vec();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let text = sorted
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<String>();
    md5_hex(&format!("{ANDROID_SALT}{text}{body}{ANDROID_SALT}"))
}

#[tauri::command]
pub async fn kugou_rank_catalog(
    state: State<'_, KugouState>,
) -> Result<Value, String> {
    let value: Value = state
        .client
        .get("https://m.kugou.com/rank/list?json=true")
        .header(reqwest::header::USER_AGENT, "Mozilla/5.0")
        .send()
        .await
        .map_err(|error| error.to_string())?
        .json()
        .await
        .map_err(|error| error.to_string())?;
    let playlists = value
        .pointer("/rank/list")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let rankid = item.get("rankid").and_then(Value::as_i64).unwrap_or(0);
                    if rankid <= 0 {
                        return None;
                    }
                    let cover = secure(
                        &item
                            .get("imgurl")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .replace("{size}", "240"),
                    );
                    Some(json!({
                        "id": rankid,
                        "name": item.get("rankname").and_then(Value::as_str).unwrap_or(""),
                        "cover": cover,
                        "count": item.pointer("/extra/resp/all_total").and_then(Value::as_i64).unwrap_or(0),
                        "rankCid": item.get("rank_cid").and_then(Value::as_i64).unwrap_or(0)
                    }))
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    Ok(json!({ "playlists": playlists }))
}

#[tauri::command]
pub async fn kugou_rank_tracks(
    state: State<'_, KugouState>,
    rank_id: i64,
    rank_cid: i64,
) -> Result<Value, String> {
    let body = json!({
        "show_portrait_mv": 1,
        "show_type_total": 1,
        "filter_original_remarks": 1,
        "area_code": 1,
        "pagesize": 100,
        "rank_cid": rank_cid,
        "type": 1,
        "page": 1,
        "rank_id": rank_id
    })
    .to_string();
    let mut params = state.base_params();
    params.push(("appid".into(), APPID.to_string()));
    let signature = android_sign(&params, &body);
    params.push(("signature".into(), signature));
    let value: Value = state
        .client
        .post("https://gateway.kugou.com/openapi/kmr/v2/rank/audio")
        .query(&params)
        .header("kg-tid", "369")
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .body(body)
        .send()
        .await
        .map_err(|error| error.to_string())?
        .json()
        .await
        .map_err(|error| error.to_string())?;
    let songs = value
        .pointer("/data/songlist")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .enumerate()
                .filter_map(|(index, item)| {
                    let audio = item.get("audio_info").unwrap_or(&Value::Null);
                    let hash = audio
                        .get("hash_128")
                        .and_then(Value::as_str)
                        .or_else(|| audio.get("hash_320").and_then(Value::as_str))
                        .unwrap_or("");
                    if hash.is_empty() {
                        return None;
                    }
                    let cover = secure(
                        &item
                            .pointer("/album_info/sizable_cover")
                            .and_then(Value::as_str)
                            .or_else(|| item.pointer("/trans_param/union_cover").and_then(Value::as_str))
                            .unwrap_or("")
                            .replace("{size}", "240"),
                    );
                    Some(json!({
                        "id": index + 1,
                        "name": item.get("songname").and_then(Value::as_str)
                            .or_else(|| item.get("name").and_then(Value::as_str))
                            .unwrap_or(""),
                        "artist": item.get("author_name").and_then(Value::as_str).unwrap_or(""),
                        "cover": cover,
                        "hash": hash,
                        "albumId": item.get("album_id").and_then(Value::as_i64).unwrap_or(0),
                        "albumAudioId": item.get("album_audio_id").and_then(Value::as_i64).unwrap_or(0)
                    }))
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    Ok(json!({ "tracks": songs }))
}

#[tauri::command]
pub async fn kugou_climax(
    state: State<'_, KugouState>,
    hash: String,
) -> Result<i64, String> {
    let data = json!([{ "hash": hash }]).to_string();
    let mut params = state.base_params();
    params.push(("appid".into(), APPID.to_string()));
    params.push(("data".into(), data));
    let signature = android_sign(&params, "");
    params.push(("signature".into(), signature));
    let value: Value = state
        .client
        .get("https://expendablekmrcdn.kugou.com/v1/audio_climax/audio")
        .query(&params)
        .header(reqwest::header::USER_AGENT, "Android712")
        .send()
        .await
        .map_err(|error| error.to_string())?
        .json()
        .await
        .map_err(|error| error.to_string())?;
    let start = value
        .pointer("/data/0/start_time")
        .and_then(Value::as_str)
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or(0);
    Ok((start / 1000).max(0))
}

fn tracker_request(
    state: &KugouState, url: &str, router: &str, mut params: Vec<(String, String)>,
    body: &str,
) -> reqwest::RequestBuilder {
    let signature = android_sign(&params, body);
    let mut request = if body.is_empty() { state.client.get(url) } else { state.client.post(url) };
    for name in ["dfid", "mid", "clienttime"] {
        if let Some((_, value)) = params.iter().find(|(key, _)| key == name) {
            request = request.header(name, value);
        }
    }
    params.push(("signature".into(), signature));
    if !router.is_empty() {
        request = request.header("x-router", router);
    }
    request.query(&params)
        .header("kg-rc", "1")
        .header("kg-thash", "5d816a0")
        .header("kg-rec", "1")
        .header("kg-rf", "B9EDA08A64250DEFFBCADDEE00F8F25F")
        .header(reqwest::header::USER_AGENT, "Android15-1070-11083-46-0-DiscoveryDRADProtocol-wifi")
}

fn tracker_params(state: &KugouState, session: &Session, version: i64) -> Vec<(String, String)> {
    let mut params = state.base_params();
    for (key, value) in &mut params {
        match key.as_str() {
            "clientver" => *value = version.to_string(),
            "mid" => *value = session.mid.clone(),
            "dfid" => *value = session.dfid.clone(),
            _ => {}
        }
    }
    params.push(("appid".into(), APPID.to_string()));
    if !session.userid.is_empty() {
        params.push(("userid".into(), session.userid.clone()));
    }
    if !session.token.is_empty() {
        params.push(("token".into(), session.token.clone()));
    }
    params
}

#[tauri::command]
pub async fn search_kugou(state: State<'_, KugouState>, keyword: String) -> Result<Vec<Value>, String> {
    let items = kugou_search_items(&state, &keyword, "song").await?;
    Ok(items.iter().filter_map(kugou_catalog_song).collect())
}

async fn kugou_search_items(state: &KugouState, keyword: &str, kind: &str) -> Result<Vec<Value>, String> {
    let (path, extra) = match kind {
        "song" => ("v2/search/song", vec![("privilegefilter", "0"), ("area_code", "1"), ("dopicfull", "1")]),
        "album" => ("v1/search/album", vec![("category", "1"), ("sorttype", "0"), ("searchsong", "0")]),
        "artist" => ("v1/search/author", vec![("albumhide", "0"), ("nocollect", "0")]),
        "playlist" => ("v1/search/special", vec![("albumhide", "0"), ("nocollect", "0")]),
        _ => return Err("未知的搜索类型".into()),
    };
    let session = state.session.lock().expect("session").clone();
    let mut params = tracker_params(state, &session, CLIENTVER);
    params.extend([
        ("keyword".into(), keyword.trim().into()), ("page".into(), "1".into()),
        ("pagesize".into(), "30".into()), ("platform".into(), "AndroidFilter".into()),
        ("iscorrection".into(), "1".into()),
    ]);
    params.extend(extra.into_iter().map(|(key, value)| (key.into(), value.into())));
    let result = tracker_request(state, &format!("https://gateway.kugou.com/{path}"),
        "complexsearch.kugou.com", params, "").send().await.map_err(|error| error.to_string())?
        .json::<Value>().await.map_err(|error| error.to_string())?;
    if result.get("status").and_then(Value::as_i64) != Some(1) {
        return Err("酷狗搜索请求失败".into());
    }
    Ok(["/data/lists", "/data/info", "/data/list"].iter()
        .find_map(|path| result.pointer(path).and_then(Value::as_array)).cloned().unwrap_or_default())
}

fn kugou_catalog_song(item: &Value) -> Option<Value> {
    let integer = |keys: &[&str]| keys.iter().find_map(|key| {
        let value = item.get(key)?;
        value.as_i64().or_else(|| value.as_str()?.parse().ok())
    }).unwrap_or(0);
    let text = |keys: &[&str]| keys.iter().find_map(|key| item.get(key)?.as_str().filter(|value| !value.is_empty())).unwrap_or("");
    let hash = text(&["FileHash", "hash", "audio_hash", "file_hash"]);
    if hash.is_empty() { return None; }
    let artist = text(&["SingerName", "author_name", "singername", "singer_name", "singer"]);
    Some(json!({
        "id": integer(&["MixSongID", "mixsongid", "audio_id", "album_audio_id"]), "hash": hash,
        "name": text(&["SongName", "songname", "song_name", "audio_name", "name", "filename"]),
        "artist": if artist.is_empty() { item.pointer("/authors/0/author_name").and_then(Value::as_str).unwrap_or("") } else { artist },
        "cover": secure(&text(&["Image", "cover", "sizable_cover", "img"]).replace("{size}", "400")), "source": "kugou",
        "albumId": integer(&["AlbumID", "album_id"]),
        "albumAudioId": integer(&["AlbumAudioID", "album_audio_id", "MixSongID", "mixsongid"]),
    }))
}

#[tauri::command]
pub async fn search_kugou_catalog(state: State<'_, KugouState>, keyword: String, kind: String) -> Result<Vec<Value>, String> {
    kugou_search_items(&state, &keyword, &kind).await
}

#[tauri::command]
pub async fn kugou_hot_search(state: State<'_, KugouState>) -> Result<Vec<String>, String> {
    let session = state.session.lock().expect("session").clone();
    let mut params = tracker_params(&state, &session, CLIENTVER);
    params.extend([("navid".into(), "1".into()), ("plat".into(), "2".into())]);
    let value: Value = tracker_request(&state, "https://gateway.kugou.com/api/v3/search/hot_tab",
        "msearch.kugou.com", params, "").send().await.map_err(|error| error.to_string())?
        .json().await.map_err(|error| error.to_string())?;
    fn collect(value: &Value, terms: &mut Vec<String>) {
        if let Some(items) = value.as_array() {
            for item in items { collect(item, terms); }
        } else if let Some(fields) = value.as_object() {
            if let Some(term) = ["keyword", "key", "search_word"].iter()
                .find_map(|name| fields.get(*name)?.as_str()).filter(|term| !term.trim().is_empty()) {
                if !terms.iter().any(|known| known == term) { terms.push(term.to_owned()); }
            }
            for field in fields.values() {
                if field.is_array() || field.is_object() { collect(field, terms); }
            }
        }
    }
    let mut terms = Vec::new();
    collect(&value["data"], &mut terms);
    Ok(terms)
}

#[tauri::command]
pub async fn kugou_search_suggestions(state: State<'_, KugouState>, keyword: String) -> Result<Vec<String>, String> {
    let session = state.session.lock().expect("session").clone();
    let mut params = tracker_params(&state, &session, CLIENTVER);
    params.push(("keyword".into(), keyword.trim().into()));
    params.extend(["AlbumTipCount", "CorrectTipCount", "MVTipCount", "MusicTipCount"]
        .map(|key| (key.into(), "10".into())));
    params.push(("radiotip".into(), "1".into()));
    let body: Value = tracker_request(&state, "https://gateway.kugou.com/v2/getSearchTip",
        "searchtip.kugou.com", params, "").send().await.map_err(|error| error.to_string())?
        .json().await.map_err(|error| error.to_string())?;
    fn collect(value: &Value, terms: &mut Vec<String>) {
        if let Some(items) = value.as_array() {
            for item in items { collect(item, terms); }
        } else if let Some(fields) = value.as_object() {
            if let Some(term) = ["HintInfo", "Tip", "tip", "keyword", "Keyword", "Suggestion"]
                .iter().find_map(|key| fields.get(*key)?.as_str()) {
                terms.push(term.to_owned());
            }
            for field in fields.values() {
                if field.is_object() || field.is_array() { collect(field, terms); }
            }
        }
    }
    let mut terms = Vec::new();
    collect(&body["data"], &mut terms);
    Ok(terms)
}

#[tauri::command]
pub async fn kugou_catalog_tracks(state: State<'_, KugouState>, id: String, kind: String) -> Result<Vec<Value>, String> {
    let session = state.session.lock().expect("session").clone();
    let mut params = tracker_params(&state, &session, CLIENTVER);
    let (path, route, tid, body) = match kind.as_str() {
        "album" => ("v1/album_audio/lite", "openapi.kugou.com", "255",
            json!({ "album_id": id.parse::<u64>().map_err(|_| "专辑编号无效")?, "is_buy": "", "page": 1, "pagesize": 50 }).to_string()),
        "artist" => {
            params.extend([("author_id".into(), id), ("area_code".into(), "all".into()),
                ("sort".into(), "1".into()), ("page".into(), "1".into()), ("pagesize".into(), "50".into()),
                ("replace_api_version".into(), "1".into()), ("mvdata_need".into(), "1".into()),
                ("show_audio_honor".into(), "1".into()), ("show_audio_tag".into(), "1".into()), ("replace_need".into(), "1".into())]);
            ("openapi/kmr/v2/audio_group/author", "", "36", String::new())
        }
        "playlist" => {
            params.extend([("global_collection_id".into(), id), ("area_code".into(), "1".into()),
                ("begin_idx".into(), "0".into()), ("plat".into(), "1".into()), ("type".into(), "1".into()),
                ("mode".into(), "1".into()), ("personal_switch".into(), "1".into()),
                ("extend_fields".into(), "abtags,hot_cmt,popularization".into()), ("pagesize".into(), "50".into())]);
            ("pubsongs/v2/get_other_list_file_nofilt", "", "", String::new())
        }
        _ => return Err("未知的内容类型".into()),
    };
    let mut request = tracker_request(&state, &format!("https://gateway.kugou.com/{path}"), route, params, &body);
    if !tid.is_empty() { request = request.header("kg-tid", tid); }
    if !body.is_empty() { request = request.header(reqwest::header::CONTENT_TYPE, "application/json"); }
    let data: Value = request.send().await.map_err(|error| error.to_string())?
        .json().await.map_err(|error| error.to_string())?;
    let items = ["/data/lists", "/data/info", "/data/list", "/data/songlist", "/data/songs", "/data/audio_list", "/data/song_list", "/data/musiclist", "/data"]
        .iter().find_map(|path| data.pointer(path).and_then(Value::as_array)).ok_or("暂时无法读取歌曲")?;
    Ok(items.iter().filter_map(|item| kugou_catalog_song(item.get("audio_info").unwrap_or(item))).collect())
}

fn secure(url: &str) -> String {
    match url.strip_prefix("http://") {
        Some(rest) => format!("https://{rest}"),
        None => url.to_string(),
    }
}

fn playable_tracker_url(value: &Value) -> Option<&str> {
    let valid = |url: &str| url.starts_with("https://") || url.starts_with("http://");
    ["/url", "/backupUrl", "/data/url", "/data/backupUrl"].iter().find_map(|path| {
        let urls = value.pointer(path)?;
        if let Some(url) = urls.as_str().filter(|url| valid(url)) {
            return Some(url);
        }
        urls.as_array()?.iter().filter_map(Value::as_str).find(|url| valid(url))
    })
}

async fn register_tracker_device(state: &KugouState, session: &Session) -> Result<Option<String>, String> {
    if !session.dfid.is_empty() && session.dfid != "-" && session.dfid.len() != 48 {
        return Ok(None);
    }
    let secret = random_hex(3);
    let digest = md5_hex(&secret);
    let cipher = Aes128::new_from_slice(&digest.as_bytes()[..16]).map_err(|error| error.to_string())?;
    let iv: [u8; 16] = digest.as_bytes()[16..].try_into().expect("MD5 IV");
    let mut data = json!({
        "availableRamSize": 4983533568u64, "availableRomSize": 48114719,
        "availableSDSize": 48114717, "basebandVer": "", "batteryLevel": 100,
        "batteryStatus": 3, "brand": "Redmi", "buildSerial": "unknown",
        "device": "marble", "imei": session.guid, "imsi": "",
        "manufacturer": "Xiaomi", "uuid": session.guid,
    });
    for sensor in ["accelerometer", "gravity", "gyroscope", "light", "orientation", "pressure", "step_counter", "temperature"] {
        data[sensor] = Value::Bool(false);
        data[format!("{sensor}Value")] = Value::String(String::new());
    }
    let mut encrypted = data.to_string().into_bytes();
    let padding = 16 - encrypted.len() % 16;
    encrypted.extend(std::iter::repeat_n(padding as u8, padding));
    let mut previous = iv;
    for block in encrypted.chunks_exact_mut(16) {
        for (byte, previous) in block.iter_mut().zip(previous) { *byte ^= previous; }
        cipher.encrypt_block(block.into());
        previous.copy_from_slice(block);
    }
    let body = base64::engine::general_purpose::STANDARD.encode(encrypted);

    let metadata = json!({
        "aes": secret,
        "uid": session.userid.parse::<u64>().unwrap_or(0),
        "token": session.token,
    }).to_string();
    let mut padded = [0u8; 128];
    if metadata.len() > padded.len() - 11 {
        return Err("酷狗设备注册参数过长".into());
    }
    padded[1] = 2;
    let data_start = padded.len() - metadata.len();
    for byte in &mut padded[2..data_start - 1] {
        *byte = rand::thread_rng().gen_range(1..=255);
    }
    padded[data_start..].copy_from_slice(metadata.as_bytes());
    let modulus = BigUint::parse_bytes(RSA_MODULUS.as_bytes(), 16).expect("modulus");
    let encrypted_key = BigUint::from_bytes_be(&padded).modpow(&BigUint::from(65537u32), &modulus);
    let mut params = tracker_params(state, session, CLIENTVER);
    params.extend([("part".into(), "1".into()), ("platid".into(), "1".into()),
        ("p".into(), format!("{encrypted_key:0256x}"))]);
    let response = tracker_request(state, "https://userservice.kugou.com/risk/v3/r_register_dev",
        "", params, &body).body(body).send().await.map_err(|error| error.to_string())?;
    let mut response = response.bytes().await.map_err(|error| error.to_string())?.to_vec();
    if response.is_empty() || response.len() % 16 != 0 {
        return Err("酷狗设备注册返回了无效数据".into());
    }
    let mut previous = iv;
    for block in response.chunks_exact_mut(16) {
        let next: [u8; 16] = block.try_into().expect("AES block");
        cipher.decrypt_block(block.into());
        for (byte, previous) in block.iter_mut().zip(previous) { *byte ^= previous; }
        previous = next;
    }
    let padding = usize::from(*response.last().unwrap_or(&0));
    if !(1..=16).contains(&padding) || !response[response.len() - padding..].iter().all(|byte| usize::from(*byte) == padding) {
        return Err("酷狗设备注册响应解密失败".into());
    }
    response.truncate(response.len() - padding);
    let value: Value = serde_json::from_slice(&response).map_err(|error| error.to_string())?;
    Ok(value.pointer("/data/dfid").and_then(Value::as_str).filter(|value| !value.is_empty()).map(str::to_owned))
}

#[tauri::command]
pub async fn kugou_url(
    state: State<'_, KugouState>,
    hash: String,
    album_id: i64,
    album_audio_id: i64,
    quality: Option<String>,
) -> Result<String, String> {
    let hash = hash.trim().to_ascii_lowercase();
    if hash.len() != 32 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("酷狗音乐 缺少有效的歌曲 hash".into());
    }

    let quality = quality.as_deref().unwrap_or("128");
    let qualities: &[&str] = match quality {
        "128" => &["128"],
        "320" => &["320", "128"],
        "flac" => &["flac", "320", "128"],
        "high" => &["high", "flac", "320", "128"],
        "multitrack" | "viper_atmos" | "viper_tape" | "viper_clear" | "super" =>
            &[quality, "high", "flac", "320", "128"],
        _ => &["128"],
    };
    let mut session = state.session.lock().expect("session").clone();
    if let Ok(Some(dfid)) = register_tracker_device(&state, &session).await {
        session.dfid = dfid.clone();
        state.session.lock().expect("session").dfid = dfid;
        state.save();
    }
    let userid = if session.userid.is_empty() { "0" } else { &session.userid };
    let key = md5_hex(&format!("{hash}57ae12eb6890223e355ccfcb74edf70d{APPID}{}{userid}", session.mid));
    let mut authorization = None;

    if !session.token.is_empty() {
        let mut verify = tracker_params(&state, &session, CLIENTVER);
        verify.push(("module_id".into(), "51".into()));
        if let Ok(response) = tracker_request(&state, "https://gateway.kugou.com/v1/user_verify", "trackercdngz.kugou.com", verify, "").send().await {
            if let Ok(value) = response.json::<Value>().await {
                if let Some(auth) = value.pointer("/data/auth").and_then(Value::as_str).filter(|auth| !auth.is_empty()) {
                    let mut params = tracker_params(&state, &session, 11561);
                    params.extend([
                        ("authorization".into(), auth.into()), ("module_id".into(), "51".into()),
                        ("album_audio_id".into(), album_audio_id.to_string()), ("hash".into(), hash.clone()),
                    ]);
                    if let Ok(response) = tracker_request(&state, "https://gateway.kugou.com/v1/authorization", "trackercdngz.kugou.com", params, "").send().await {
                        if let Ok(value) = response.json::<Value>().await {
                            if let Some(auth) = value.pointer("/data/auth").and_then(Value::as_str).filter(|auth| !auth.is_empty()) {
                                let open_time = value.pointer("/data/open_time").map(|time|
                                    time.as_str().map(str::to_owned).unwrap_or_else(|| time.to_string()))
                                    .unwrap_or_else(|| "0".into());
                                authorization = Some((auth.to_string(), open_time));
                            }
                        }
                    }
                }
            }
        }
    }

    for attempt in qualities {
        for auth in [None, authorization.as_ref()] {
            let mut params = tracker_params(&state, &session, if auth.is_some() { 11561 } else { 11430 });
            params.extend([
                ("album_id".into(), album_id.to_string()), ("area_code".into(), "1".into()),
                ("hash".into(), hash.clone()), ("ssa_flag".into(), "is_fromtrack".into()),
                ("version".into(), "11430".into()), ("page_id".into(), "151369488".into()),
                ("quality".into(), (*attempt).into()), ("album_audio_id".into(), album_audio_id.to_string()),
                ("behavior".into(), "play".into()), ("pid".into(), "2".into()), ("cmd".into(), "26".into()),
                ("pidversion".into(), "3001".into()), ("IsFreePart".into(), "0".into()),
                ("ppage_id".into(), "463467626,350369493,788954147".into()),
                ("cdnBackup".into(), "1".into()), ("module".into(), String::new()), ("key".into(), key.clone()),
            ]);
            let (endpoint, router) = if let Some((auth, open_time)) = auth {
                params.extend([
                    ("module_id".into(), "51".into()), ("need_m".into(), "0".into()),
                    ("ptype".into(), "0".into()), ("need_ogg".into(), "1".into()),
                    ("mtype".into(), "0".into()), ("auth".into(), auth.clone()),
                    ("open_time".into(), open_time.clone()),
                ]);
                ("https://gateway.kugou.com/tracker/v5/url", "trackercdngz.kugou.com")
            } else {
                ("https://gateway.kugou.com/v5/url", "trackercdn.kugou.com")
            };
            if let Ok(response) = tracker_request(&state, endpoint, router, params, "").send().await {
                if let Ok(value) = response.json::<Value>().await {
                    if let Some(url) = playable_tracker_url(&value) {
                        return Ok(secure(url));
                    }
                }
            }
            if authorization.is_none() { break; }
        }
    }
    Err("酷狗音乐 没有可用播放地址".into())
}
#[tauri::command]
pub async fn kugou_lyric(
    state: State<'_, KugouState>,
    hash: String,
    duration: Option<i64>,
) -> Result<String, String> {
    let search: Value = state
        .client
        .get("https://krcs.kugou.com/search")
        .query(&[
            ("ver", "1"),
            ("man", "yes"),
            ("client", "mobi"),
            ("keyword", ""),
            ("duration", &duration.unwrap_or(0).to_string()),
            ("hash", &hash),
        ])
        .header(reqwest::header::USER_AGENT, "Mozilla/5.0")
        .send()
        .await
        .map_err(|error| error.to_string())?
        .json()
        .await
        .map_err(|error| error.to_string())?;
    let candidate = search
        .get("candidates")
        .and_then(Value::as_array)
        .and_then(|items| items.first())
        .ok_or("没有歌词")?;
    let id = candidate.get("id").and_then(Value::as_str).unwrap_or("");
    let accesskey = candidate
        .get("accesskey")
        .and_then(Value::as_str)
        .unwrap_or("");
    if id.is_empty() || accesskey.is_empty() {
        return Err("没有歌词".into());
    }
    let download: Value = state
        .client
        .get("https://lyrics.kugou.com/download")
        .query(&[
            ("ver", "1"),
            ("client", "pc"),
            ("id", id),
            ("accesskey", accesskey),
            ("fmt", "lrc"),
            ("charset", "utf8"),
        ])
        .header(reqwest::header::USER_AGENT, "Mozilla/5.0")
        .send()
        .await
        .map_err(|error| error.to_string())?
        .json()
        .await
        .map_err(|error| error.to_string())?;
    let content = download
        .get("content")
        .and_then(Value::as_str)
        .unwrap_or("");
    if content.is_empty() {
        return Ok(String::new());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(content)
        .map_err(|error| error.to_string())?;
    Ok(String::from_utf8_lossy(&bytes).to_string())
}

#[tauri::command]
pub async fn kugou_playlist_tracks(
    state: State<'_, KugouState>,
    listid: i64,
) -> Result<Value, String> {
    let mut data = kugou_playlist_tracks_page(&state, listid, 1).await?;
    if let Some(tracks) = data.get_mut("tracks").and_then(Value::as_array_mut) {
        tracks.reverse();
    }
    Ok(data)
}

async fn kugou_playlist_tracks_page(
    state: &KugouState,
    listid: i64,
    page: u32,
) -> Result<Value, String> {
    let (userid, token) = {
        let session = state.session.lock().expect("session");
        (session.userid.clone(), session.token.clone())
    };
    let body = json!({
        "listid": listid,
        "userid": userid,
        "type": 0,
        "page": page,
        "pagesize": 300,
        "area_code": 1,
        "allplatform": 1,
        "show_cover": 1,
        "token": token
    })
    .to_string();
    let mut params = state.base_params();
    params.push(("appid".into(), APPID.to_string()));
    params.push(("userid".into(), userid));
    params.push(("token".into(), token));
    let signature = android_sign(&params, &body);
    params.push(("signature".into(), signature));
    let value: Value = state
        .client
        .post("https://gateway.kugou.com/v4/get_list_all_file_v3")
        .query(&params)
        .header("x-router", "cloudlist.service.kugou.com")
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .body(body)
        .send()
        .await
        .map_err(|error| error.to_string())?
        .json()
        .await
        .map_err(|error| error.to_string())?;
    let status = value.get("status").and_then(Value::as_i64);
    let error_code = value.get("error_code").and_then(Value::as_i64);
    if status.is_some_and(|code| code != 1) || error_code.is_some_and(|code| code != 0) {
        return Err(format!("酷狗歌单曲目读取失败（状态 {}，错误码 {}）",
            status.unwrap_or_default(), error_code.unwrap_or_default()));
    }
    let count = value.pointer("/data/count")
        .and_then(|count| count.as_u64().or_else(|| count.as_str()?.parse().ok()));
    let items = ["/data/info", "/data/songs", "/data/list_info"]
        .iter().find_map(|path| value.pointer(path).and_then(Value::as_array));
    let empty = Vec::new();
    let items = match items {
        Some(items) => items,
        None if status == Some(1) && count == Some(0) => &empty,
        None => return Err("酷狗响应缺少曲目列表，无法确认歌单内容".into()),
    };
    let songs: Vec<_> = items.iter().enumerate().filter_map(|(index, item)| {
        let mut song = kugou_catalog_song(item.get("audio_info").unwrap_or(item))?;
        song["id"] = json!(index + 1);
        song["fileId"] = json!(["fileid", "file_id"].iter().find_map(|key| {
            let value = item.get(key)?;
            value.as_u64().or_else(|| value.as_str()?.parse().ok()).filter(|id| *id > 0)
        }));
        Some(song)
    }).collect();
    Ok(json!({ "tracks": songs, "pageSize": items.len(), "total": count }))
}

#[tauri::command]
pub async fn kugou_daily(state: State<'_, KugouState>) -> Result<Value, String> {
    let (userid, token) = {
        let session = state.session.lock().expect("session");
        (session.userid.clone(), session.token.clone())
    };
    let body = json!({ "platform": "ios", "userid": userid }).to_string();
    let mut params = state.base_params();
    params.push(("appid".into(), APPID.to_string()));
    params.push(("platform".into(), "ios".into()));
    params.push(("userid".into(), userid));
    if !token.is_empty() {
        params.push(("token".into(), token));
    }
    let signature = android_sign(&params, &body);
    params.push(("signature".into(), signature));
    let value: Value = state
        .client
        .post("https://gateway.kugou.com/everyday_song_recommend")
        .query(&params)
        .header("x-router", "everydayrec.service.kugou.com")
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .body(body)
        .send()
        .await
        .map_err(|error| error.to_string())?
        .json()
        .await
        .map_err(|error| error.to_string())?;
    let songs = value
        .pointer("/data/song_list")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .enumerate()
                .filter_map(|(index, item)| {
                    let hash = item.get("hash").and_then(Value::as_str).unwrap_or("");
                    if hash.is_empty() {
                        return None;
                    }
                    Some(json!({
                        "id": index + 1,
                        "name": item.get("songname").and_then(Value::as_str).unwrap_or(""),
                        "artist": item.get("author_name").and_then(Value::as_str).unwrap_or(""),
                        "cover": secure(&item.get("sizable_cover").and_then(Value::as_str).unwrap_or("").replace("{size}", "240")),
                        "hash": hash,
                        "albumId": item.get("album_id").and_then(Value::as_str).unwrap_or("0").parse::<i64>().unwrap_or(0),
                        "albumAudioId": item.get("album_audio_id").and_then(Value::as_str).unwrap_or("0").parse::<i64>().unwrap_or(0)
                    }))
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    Ok(json!({ "tracks": songs }))
}

#[tauri::command]
pub async fn kugou_user_playlists(
    state: State<'_, KugouState>,
    page: Option<i64>,
) -> Result<Value, String> {
    let (userid, token) = {
        let session = state.session.lock().expect("session");
        (session.userid.clone(), session.token.clone())
    };
    if token.is_empty() {
        return Err("Kugou not logged in".into());
    }
    let page = page.unwrap_or(1);
    let body = json!({
        "userid": userid,
        "token": token,
        "total_ver": 979,
        "type": 2,
        "page": page,
        "pagesize": 30
    })
    .to_string();
    let mut params = state.base_params();
    params.push(("appid".into(), APPID.to_string()));
    params.push(("plat".into(), "1".into()));
    params.push(("userid".into(), userid));
    params.push(("token".into(), token));
    let signature = android_sign(&params, &body);
    params.push(("signature".into(), signature));
    let response = state
        .client
        .post("https://gateway.kugou.com/v7/get_all_list")
        .query(&params)
        .header("x-router", "cloudlist.service.kugou.com")
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .body(body)
        .send()
        .await
        .map_err(|error| error.to_string())?;
    let value: Value = response.json().await.map_err(|error| error.to_string())?;
    let playlists = value
        .pointer("/data/info")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let id = item.get("listid").and_then(Value::as_i64).unwrap_or(0);
                    if id <= 0 {
                        return None;
                    }
                    let cover = secure(
                        item.get("pic")
                            .and_then(Value::as_str)
                            .filter(|value| !value.is_empty())
                            .or_else(|| item.get("create_user_pic").and_then(Value::as_str))
                            .unwrap_or(""),
                    );
                    Some(json!({
                        "id": id,
                        "name": item.get("name").and_then(Value::as_str).unwrap_or(""),
                        "cover": secure(&cover.replace("{size}", "240")),
                        "count": item.get("count").and_then(Value::as_i64).unwrap_or(0),
                        "liked": item.get("is_def").and_then(Value::as_i64) == Some(2),
                        "gid": item.get("global_collection_id").and_then(Value::as_str).unwrap_or("")
                    }))
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    Ok(json!({ "playlists": playlists }))
}

#[tauri::command]
pub async fn kugou_liked_tracks(state: State<'_, KugouState>) -> Result<Value, String> {
    let list = kugou_favorite_list(&state).await?;
    let listid = list["id"].as_i64().ok_or("酷狗我喜欢缺少列表标识")?;
    let tracks = kugou_favorite_tracks(&state, listid).await?;
    Ok(json!({ "playlist": list, "tracks": tracks }))
}

async fn kugou_favorite_list(state: &State<'_, KugouState>) -> Result<Value, String> {
    let mut favorite = None;
    for page in 1..=100 {
        let data = kugou_user_playlists(state.clone(), Some(page)).await?;
        let playlists = data["playlists"].as_array().ok_or("酷狗歌单目录读取失败")?;
        for playlist in playlists.iter().filter(|item| item["liked"].as_bool() == Some(true)) {
            if favorite.replace(playlist.clone()).is_some() {
                return Err("酷狗返回了多个系统喜欢列表".into());
            }
        }
        if playlists.len() < 30 {
            return favorite.ok_or_else(|| "酷狗账号未返回系统喜欢列表".to_string());
        }
    }
    Err("酷狗歌单目录分页未完成".into())
}

async fn kugou_favorite_tracks(state: &KugouState, listid: i64) -> Result<Vec<Value>, String> {
    let mut tracks = Vec::new();
    for page in 1..=100 {
        let data = kugou_playlist_tracks_page(state, listid, page).await?;
        let songs = data["tracks"].as_array().ok_or("酷狗喜欢列表读取失败")?;
        if let Some(first) = songs.first().and_then(|song| song["fileId"].as_u64()) {
            if tracks.iter().any(|song: &Value| song["fileId"].as_u64() == Some(first)) {
                return Err("酷狗喜欢列表分页未推进".into());
            }
        }
        tracks.extend(songs.iter().cloned());
        let read = u64::from(page - 1) * 300 + data["pageSize"].as_u64().unwrap_or(0);
        if data["pageSize"].as_u64().unwrap_or(0) < 300 || data["total"].as_u64().is_some_and(|total| read >= total) {
    tracks.reverse();
    return Ok(tracks);
        }
    }
    Err("酷狗喜欢列表分页未完成".into())
}

#[tauri::command]
pub async fn kugou_set_track_liked(
    state: State<'_, KugouState>,
    hash: String,
    name: String,
    album_id: i64,
    album_audio_id: i64,
    liked: bool,
) -> Result<Vec<Value>, String> {
    if hash.is_empty() || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("酷狗歌曲缺少有效哈希".into());
    }
    let (userid, token) = {
        let session = state.session.lock().expect("session");
        (session.userid.clone(), session.token.clone())
    };
    if token.is_empty() { return Err("请先登录酷狗音乐".into()); }
    let list = kugou_favorite_list(&state).await?;
    let listid = list["id"].as_i64().ok_or("酷狗我喜欢缺少列表标识")?;
    let before = kugou_favorite_tracks(&state, listid).await?;
    let matches = |song: &Value| {
        (album_audio_id > 0 && song["albumAudioId"].as_i64() == Some(album_audio_id))
            || song["hash"].as_str().is_some_and(|value| value.eq_ignore_ascii_case(&hash))
    };
    if before.iter().any(matches) == liked { return Ok(before); }
    let (route, mut body) = if liked {
        ("/cloudlist.service/v6/add_song", json!({
            "slow_upload": 1, "scene": "false;null",
            "data": [{"number": 1, "name": name, "hash": hash, "size": 0,
                "sort": 0, "timelen": 0, "bitrate": 0, "album_id": album_id, "mixsongid": album_audio_id}]
        }))
    } else {
        let files = before.iter().filter(|song| matches(song))
            .map(|song| song["fileId"].as_u64().filter(|id| *id > 0)
                .map(|id| json!({ "fileid": id })).ok_or("酷狗喜欢条目缺少删除标识"))
            .collect::<Result<Vec<_>, _>>()?;
        ("/v4/delete_songs", json!({ "data": files }))
    };
    body["userid"] = json!(userid);
    body["token"] = json!(token);
    body["listid"] = json!(listid);
    body["type"] = json!(0);
    body["list_ver"] = json!(0);
    let body = body.to_string();
    let mut params = state.base_params();
    params.extend([("appid".into(), APPID.to_string()), ("userid".into(), userid.clone()), ("token".into(), token.clone())]);
    if liked {
        params.extend([("last_time".into(), (SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()).to_string()),
            ("last_area".into(), "gztx".into())]);
    }
    params.push(("signature".into(), android_sign(&params, &body)));
    {
        let session = state.session.lock().expect("session");
        if session.userid != userid || session.token != token { return Err("酷狗账号已切换".into()); }
    }
    let mut request = state.client.post(format!("https://gateway.kugou.com{route}"))
        .query(&params)
        .header(reqwest::header::USER_AGENT, "Android15-1070-11083-46-0-DiscoveryDRADProtocol-wifi")
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .body(body);
    // Adding already addresses the service in the path; deleting uses the service header.
    if !liked {
        request = request.header("x-router", "cloudlist.service.kugou.com");
    }
    let response: Value = request.send().await.map_err(|error| error.without_url().to_string())?
        .error_for_status().map_err(|error| error.without_url().to_string())?
        .json().await.map_err(|error| error.without_url().to_string())?;
    if response["status"].as_i64() != Some(1) {
        return Err("酷狗未确认红心操作".into());
    }
    // The cloud list may lag behind the write acknowledgement. Retry reads only.
    for delay in [0, 300, 650, 1_100] {
        if delay > 0 {
            tauri::async_runtime::spawn_blocking(move || std::thread::sleep(Duration::from_millis(delay)))
                .await.map_err(|_| "酷狗喜欢列表确认中断")?;
        }
        {
            let session = state.session.lock().expect("session");
            if session.userid != userid || session.token != token { return Err("酷狗账号已切换".into()); }
        }
        if let Ok(after) = kugou_favorite_tracks(&state, listid).await {
            if after.iter().any(matches) == liked { return Ok(after); }
        }
    }
    Err("酷狗已响应红心请求，但喜欢列表暂未同步，操作结果待确认".into())
}

#[tauri::command]
pub async fn kugou_qr(state: State<'_, KugouState>) -> Result<Value, String> {
    let mut params = state.base_params();
    params.push(("appid".into(), "1001".into()));
    params.push(("type".into(), "1".into()));
    params.push(("plat".into(), "4".into()));
    params.push((
        "qrcode_txt".into(),
        format!("https://h5.kugou.com/apps/loginQRCode/html/index.html?appid={APPID}&"),
    ));
    params.push(("srcappid".into(), SRCAPPID.to_string()));
    let value = state
        .get("https://login-user.kugou.com/v2/qrcode", params)
        .await?;
    let data = value.get("data").cloned().unwrap_or(Value::Null);
    Ok(json!({
        "key": data.get("qrcode").and_then(Value::as_str).unwrap_or(""),
        "image": data.get("qrcode_img").and_then(Value::as_str).unwrap_or("")
    }))
}

#[tauri::command]
pub async fn kugou_qr_check(
    state: State<'_, KugouState>,
    key: String,
) -> Result<Value, String> {
    let mut params = state.base_params();
    params.push(("plat".into(), "4".into()));
    params.push(("appid".into(), APPID.to_string()));
    params.push(("srcappid".into(), SRCAPPID.to_string()));
    params.push(("qrcode".into(), key));
    params.push(("dev".into(), {
        state.session.lock().expect("session").dev.clone()
    }));
    let value = state
        .get("https://login-user.kugou.com/v2/get_userinfo_qrcode", params)
        .await?;
    let data = value.get("data").cloned().unwrap_or(Value::Null);
    let status = data.get("status").and_then(Value::as_i64).unwrap_or(0);
    if status == 4 {
        let userid = data
            .get("userid")
            .map(|value| value.to_string().trim_matches('"').to_string())
            .unwrap_or_default();
        let token = data
            .get("token")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if let Ok(mut session) = state.session.lock() {
            session.userid = userid.clone();
            session.token = token.clone();
            for key in ["nickname", "nick_name", "user_name", "username"] {
                if let Some(value) = data.get(key).and_then(Value::as_str) {
                    if !value.is_empty() {
                        session.nickname = value.to_string();
                        break;
                    }
                }
            }
            for key in ["pic", "avatar", "headimg", "head_img", "img"] {
                if let Some(value) = data.get(key).and_then(Value::as_str) {
                    if !value.is_empty() {
                        session.avatar = secure(value);
                        break;
                    }
                }
            }
        }
        state.save();
    }
    Ok(json!({
        "status": status,
        "token": data.get("token").and_then(Value::as_str).unwrap_or(""),
        "userId": data.get("userid").cloned().unwrap_or(Value::Null)
    }))
}

fn refresh_encrypt(text: &str, key: &str) -> String {
    let cipher = Aes256::new_from_slice(key.as_bytes()).expect("refresh AES key");
    let mut previous: [u8; 16] = key.as_bytes()[16..].try_into().expect("refresh AES IV");
    let mut bytes = text.as_bytes().to_vec();
    let padding = 16 - bytes.len() % 16;
    bytes.extend(std::iter::repeat_n(padding as u8, padding));
    for block in bytes.chunks_exact_mut(16) {
        for (byte, prior) in block.iter_mut().zip(previous) { *byte ^= prior; }
        cipher.encrypt_block(block.into());
        previous.copy_from_slice(block);
    }
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn refresh_decrypt(text: &str, key: &str) -> Option<String> {
    if !text.is_ascii() || text.is_empty() || text.len() % 32 != 0 { return None; }
    let mut bytes = (0..text.len()).step_by(2)
        .map(|offset| u8::from_str_radix(&text[offset..offset + 2], 16))
        .collect::<Result<Vec<_>, _>>().ok()?;
    let cipher = Aes256::new_from_slice(key.as_bytes()).ok()?;
    let mut previous: [u8; 16] = key.as_bytes()[16..].try_into().ok()?;
    for block in bytes.chunks_exact_mut(16) {
        let encrypted: [u8; 16] = block.try_into().ok()?;
        cipher.decrypt_block(block.into());
        for (byte, prior) in block.iter_mut().zip(previous) { *byte ^= prior; }
        previous = encrypted;
    }
    let padding = *bytes.last()? as usize;
    if !(1..=16).contains(&padding) || !bytes[bytes.len() - padding..].iter().all(|byte| *byte as usize == padding) { return None; }
    bytes.truncate(bytes.len() - padding);
    String::from_utf8(bytes).ok()
}

impl KugouState {
    pub(crate) async fn renew_session(&self) {
        let previous = self.session.lock().expect("session").clone();
        if previous.token.is_empty() || previous.userid.is_empty() { return; }
        let millis = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
        let secret = crate::crypto::random_hex(8);
        let key = md5_hex(&secret);
        let token_payload = json!({ "clienttime": millis / 1000, "token": previous.token }).to_string();
        let metadata = json!({ "clienttime_ms": millis, "key": secret }).to_string();
        let payload = json!({
            "dfid": previous.dfid, "p3": refresh_encrypt(&token_payload, "90b8382a1bb4ccdcf063102053fd75b8"),
            "plat": 1, "t1": 0, "t2": 0, "t3": "MCwwLDAsMCwwLDAsMCwwLDA=", "pk": rsa_raw(&metadata).to_lowercase(),
            "params": refresh_encrypt("{}", &key), "userid": previous.userid, "clienttime_ms": millis
        }).to_string();
        let mut query = self.base_params();
        query.extend([("appid".into(), APPID.to_string()), ("token".into(), previous.token.clone()), ("userid".into(), previous.userid.clone())]);
        query.push(("signature".into(), android_sign(&query, &payload)));
        let Ok(response) = self.client.post("https://login.user.kugou.com/v5/login_by_token")
            .query(&query).header("Content-Type", "application/json")
            .header("dfid", &previous.dfid).header("mid", &previous.mid)
            .header("clienttime", (millis / 1000).to_string())
            .header("kg-rc", "1").header("kg-thash", "5d816a0").header("kg-rec", "1")
            .header("kg-rf", "B9EDA08A64250DEFFBCADDEE00F8F25F")
            .body(payload).send().await else { return };
        let Ok(response) = response.json::<Value>().await else { return };
        if response["status"].as_i64() != Some(1) { return; }
        let data = &response["data"];
        if data.get("userid").is_some_and(|id| id.as_str().map(str::to_owned).unwrap_or_else(|| id.to_string()) != previous.userid) { return; }
        let token = match data["secu_params"].as_str().filter(|value| !value.is_empty()) {
            Some(encrypted) => refresh_decrypt(encrypted, &key).and_then(|plain| match serde_json::from_str::<Value>(&plain) {
                Ok(value) => value.as_str().or_else(|| value["token"].as_str()).map(str::to_owned),
                Err(_) => Some(plain),
            }),
            None => data["token"].as_str().map(str::to_owned),
        };
        let Some(token) = token.filter(|value| !value.is_empty()) else { return };
        let mut session = self.session.lock().expect("session");
        if session.token != previous.token || session.userid != previous.userid { return; }
        session.token = token;
        crate::credentials::set("kugou", &*session);
    }

    async fn refresh_profile(&self) -> Option<(String, String)> {
        let (token, userid, mid, clienttime) = {
            let session = self.session.lock().ok()?;
            if session.token.is_empty() {
                return None;
            }
            (
                session.token.clone(),
                session.userid.clone(),
                session.mid.clone(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|value| value.as_millis())
                    .unwrap_or(0),
            )
        };
        let payload = serde_json::json!({ "clienttime": clienttime, "token": token }).to_string();
        let p = rsa_raw(&payload);
        let key = md5_hex(&format!("{APPID}{ANDROID_SALT}{CLIENTVER}{clienttime}"));
        let body = serde_json::json!({
            "p": p,
            "appid": APPID,
            "mid": mid,
            "clientver": CLIENTVER,
            "source": 0,
            "clienttime": clienttime,
            "uuid": "-",
            "userid": userid.parse::<u64>().unwrap_or(0),
            "key": key
        });
        let response = self
            .client
            .post("http://relation.user.kugou.com/v1/get_my_userinfo")
            .json(&body)
            .send()
            .await
            .ok()?;
        let value: Value = response.json().await.ok()?;
        let data = value.get("data").unwrap_or(&Value::Null);
        let nickname = ["nickname", "nick_name", "user_name"]
            .iter()
            .find_map(|key| data.get(*key).and_then(Value::as_str))
            .unwrap_or("")
            .to_string();
        let avatar = secure(
            ["pic", "avatar", "headimg", "head_img"]
                .iter()
                .find_map(|key| data.get(*key).and_then(Value::as_str))
                .unwrap_or(""),
        );
        if let Ok(mut session) = self.session.lock() {
            if !nickname.is_empty() {
                session.nickname = nickname.clone();
            }
            if !avatar.is_empty() {
                session.avatar = avatar.clone();
            }
        }
        self.save();
        Some((nickname, avatar))
    }
}

#[tauri::command]
pub async fn kugou_status(state: State<'_, KugouState>) -> Result<Value, String> {
    let mut session = {
        let lock = state.session.lock().expect("session");
        (lock.token.clone(), lock.userid.clone(), lock.nickname.clone(), lock.avatar.clone())
    };
    if !session.0.is_empty() && session.2.is_empty() {
        if let Some((nickname, avatar)) = state.refresh_profile().await {
            session.2 = nickname;
            session.3 = avatar;
        }
    }
    Ok(json!({
        "loggedIn": !session.0.is_empty(),
        "userId": session.1,
        "nickname": session.2,
        "avatar": session.3
    }))
}

#[tauri::command]
pub fn kugou_logout(state: State<'_, KugouState>) {
    if let Ok(mut session) = state.session.lock() {
        session.userid.clear();
        session.token.clear();
        session.nickname.clear();
        session.avatar.clear();
    }
    state.save();
}
