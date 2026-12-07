use std::time::Duration;

use base64::Engine;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use tauri::State;

const MUSICU: &str = "https://u.y.qq.com/cgi-bin/musicu.fcg";
const UA: &str = "QQMusic 14090008(android 10)";
const VERSION: i64 = 14090008;

#[derive(Deserialize)]
struct Stored {
    musicid: Value,
    musickey: String,
    login_type: i64,
    #[serde(default)]
    encrypt_uin: String,
}

pub struct QqTracksState {
    client: reqwest::Client,
}

impl QqTracksState {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::builder()
                .connect_timeout(Duration::from_secs(6))
                .timeout(Duration::from_secs(15))
                .build()
                .expect("http client"),
        }
    }

    fn credential(&self) -> Option<Stored> {
        crate::credentials::get("qq")
    }

    fn uin(&self) -> String {
        let Some(credential) = self.credential() else {
            return "0".into();
        };
        credential
            .musicid
            .as_str()
            .map(|value| value.to_string())
            .or_else(|| credential.musicid.as_i64().map(|value| value.to_string()))
            .unwrap_or_else(|| "0".into())
    }

    fn comm(&self) -> Value {
        let open_udid = crate::machine::device_hex(32);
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
        comm.insert("aid".into(), json!(crate::machine::device_hex(16)));
        comm.insert("os_ver".into(), json!("10"));
        comm.insert("phonetype".into(), json!("MI 6"));
        comm.insert("devicelevel".into(), json!("29"));
        comm.insert("newdevicelevel".into(), json!("29"));
        comm.insert(
            "rom".into(),
            json!("xiaomi/iarim/sagit:10/eomam.200122.001/0000000:user/release-keys"),
        );
        if let Some(credential) = self.credential() {
            comm.insert("qq".into(), credential.musicid);
            comm.insert("authst".into(), json!(credential.musickey));
            comm.insert("tmeLoginType".into(), json!(credential.login_type));
        }
        Value::Object(comm)
    }

    async fn call(&self, module: &str, method: &str, param: Value) -> Result<Value, String> {
        self.call_with_profile(module, method, param, false).await
    }

    async fn call_with_profile(&self, module: &str, method: &str, param: Value, anonymous_lite: bool) -> Result<Value, String> {
        let comm = if anonymous_lite {
            json!({ "ct": 11, "cv": "1003006", "v": "1003006", "tmeAppID": "qqmusiclight",
                "nettype": "NETWORK_WIFI", "udid": "0", "uid": "0" })
        } else {
            self.comm()
        };
        let body = json!({
            "comm": comm,
            "req_0": { "module": module, "method": method, "param": param }
        });
        let request = self
            .client
            .post(MUSICU)
            .header(reqwest::header::USER_AGENT, if anonymous_lite { "okhttp/3.14.9" } else { UA })
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body.to_string());
        let request = if anonymous_lite { request.header(reqwest::header::COOKIE, "tmeLoginType=-1") } else { request };
        let response = request
            .send()
            .await
            .map_err(|error| error.to_string())?;
        // 比 reqwest 的 .json() 更能说明问题：空 body、非 JSON、异常编码时
        // 会带上状态码、Content-Encoding 与响应开头，而不是笼统的
        // "error decoding response body"。
        let status = response.status();
        let code = status.as_u16();
        let headers = response.headers().clone();
        let bytes = response
            .bytes()
            .await
            .map_err(|error| format!("QQ音乐 读取响应失败（HTTP {code}）：{error}"))?;
        if bytes.is_empty() {
            return Err(format!("QQ音乐 响应体为空（HTTP {code}）"));
        }
        // 上游偶尔会在 JSON 里夹带非法 UTF-8 字节（腾讯老接口的 GBK 残留），
        // 严格解析会整个失败，但那是「文本有脏字节」而不是「回包不可用」。
        // 先严格试，失败再用有损解码重试；我们只取结构化字段，个别脏字符无影响。
        if let Ok(value) = serde_json::from_slice(&bytes) {
            return Ok(value);
        }
        let text = String::from_utf8_lossy(&bytes);
        match serde_json::from_str::<Value>(&text) {
            Ok(value) => Ok(value),
            Err(error) => {
                let encoding = headers
                    .get(reqwest::header::CONTENT_ENCODING)
                    .and_then(|value| value.to_str().ok())
                    .unwrap_or("(none)");
                let head = text.chars().take(160).collect::<String>().replace('\n', " ");
                Err(format!(
                    "QQ音乐 响应不是合法 JSON（HTTP {code}，Content-Encoding: {encoding}，{} 字节）：{error}｜{head}",
                    bytes.len()
                ))
            }
        }
    }
}

fn text(value: Option<&Value>) -> String {
    value.and_then(Value::as_str).unwrap_or("").to_string()
}

fn cover_of(song: &Value) -> String {
    let album_mid = text(song.pointer("/album/mid"));
    if album_mid.is_empty() {
        return String::new();
    }
    format!("https://y.gtimg.cn/music/photo_new/T002R300x300M000{album_mid}.jpg")
}

fn map_song(song: &Value) -> Value {
    let mid = text(song.get("mid").or_else(|| song.get("songmid")));
    let singers = song.get("singer").and_then(Value::as_array);
    let artist = singers
        .and_then(|list| list.first())
        .map(|item| text(item.get("name")))
        .unwrap_or_default();
    let artist_mid = singers
        .and_then(|list| list.first())
        .map(|item| text(item.get("mid")))
        .unwrap_or_default();
    json!({
        "mid": mid,
        "name": text(song.get("name").or_else(|| song.get("title")).or_else(|| song.get("songname"))),
        "artist": artist,
        "artistMid": artist_mid,
        "cover": cover_of(song)
    })
}

#[tauri::command]
pub async fn search_qq(state: State<'_, QqTracksState>, keyword: String) -> Result<Vec<Value>, String> {
    Ok(qq_search_items(&state, &keyword, "song").await?.iter().map(map_song)
        .filter(|song| song["mid"].as_str().is_some_and(|mid| !mid.is_empty())).collect())
}

async fn qq_search_items(state: &QqTracksState, keyword: &str, kind: &str) -> Result<Vec<Value>, String> {
    let anonymous = state.uin() == "0";
    let (code, field) = match kind {
        "song" => (if anonymous { 7 } else { 0 }, "item_song"),
        "artist" => (1, "singer"),
        "album" => (2, "item_album"),
        "playlist" => (3, "item_songlist"),
        _ => return Err("未知的搜索类型".into()),
    };
    let result = state.call_with_profile("music.search.SearchCgiService", "DoSearchForQQMusicLite", json!({
        "search_id": rand::random::<u64>().to_string(),
        "remoteplace": "search.android.keyboard", "query": keyword.trim(),
        "search_type": code,
        "num_per_page": 20, "page_num": 1, "highlight": 0, "nqc_flag": 0, "page_id": 1, "grp": 1,
    }), anonymous).await?;
    if result.pointer("/req_0/code").and_then(Value::as_i64) != Some(0) {
        return Err("QQ 音乐搜索请求失败".into());
    }
    Ok(result["req_0"]["data"]["body"][field].as_array().cloned().unwrap_or_default())
}

#[tauri::command]
pub async fn search_qq_catalog(state: State<'_, QqTracksState>, keyword: String, kind: String) -> Result<Vec<Value>, String> {
    qq_search_items(&state, &keyword, &kind).await
}

#[tauri::command]
pub async fn qq_hot_search(state: State<'_, QqTracksState>) -> Result<Vec<String>, String> {
    let body: Value = state.client.get("https://c.y.qq.com/splcloud/fcgi-bin/gethotkey.fcg")
        .header(reqwest::header::REFERER, "https://y.qq.com/")
        .query(&[("format", "json"), ("outCharset", "utf-8"), ("hostUin", "0"), ("needNewCode", "0")])
        .send().await.map_err(|error| error.to_string())?
        .json().await.map_err(|error| error.to_string())?;
    let items = body.pointer("/data/hotkey").and_then(Value::as_array).ok_or("热搜暂不可用")?;
    Ok(items.iter().filter_map(|item| item["k"].as_str().map(str::to_owned)).collect())
}

#[tauri::command]
pub async fn qq_search_suggestions(state: State<'_, QqTracksState>, keyword: String) -> Result<Vec<String>, String> {
    let request = json!({
        "comm": { "ct": 24, "cv": 0 },
        "req_0": { "module": "music.smartboxCgi.SmartBoxCgi", "method": "GetSmartBoxResult",
            "param": { "search_id": rand::random::<u64>().to_string(), "query": keyword.trim(), "num_per_page": 0, "page_idx": 0 } }
    });
    let body: Value = state.client.post(MUSICU).header(reqwest::header::REFERER, "https://y.qq.com/")
        .json(&request).send().await.map_err(|error| error.to_string())?
        .json().await.map_err(|error| error.to_string())?;
    Ok(body.pointer("/req_0/data/items").and_then(Value::as_array).into_iter().flatten()
        .filter(|item| item["type"].as_i64() == Some(0))
        .filter_map(|item| item["hint"].as_str().map(str::to_owned)).collect())
}

#[tauri::command]
pub async fn qq_catalog_tracks(state: State<'_, QqTracksState>, id: String, kind: String) -> Result<Vec<Value>, String> {
    let (body, path) = match kind.as_str() {
        "album" => {
            let body: Value = state.client.get("https://c.y.qq.com/v8/fcg-bin/fcg_v8_album_info_cp.fcg")
                .header(reqwest::header::REFERER, "https://y.qq.com/")
                .query(&[("albummid", id.as_str()), ("format", "json"), ("outCharset", "utf-8")])
                .send().await.map_err(|error| error.to_string())?
                .json().await.map_err(|error| error.to_string())?;
            (body, "/data/list")
        }
        "artist" => (state.call("musichall.song_list_server", "GetSingerSongList",
            json!({ "singerMid": id, "order": 1, "number": 50, "begin": 0 })).await?,
            "/req_0/data/songList"),
        _ => return Err("未知的内容类型".into()),
    };
    let items = body.pointer(path).and_then(Value::as_array).ok_or("暂时无法读取歌曲")?;
    Ok(items.iter().map(|item| map_song(item.get("songInfo").or_else(|| item.get("songinfo")).unwrap_or(item)))
        .filter(|song| song["mid"].as_str().is_some_and(|mid| !mid.is_empty())).collect())
}

#[tauri::command]
pub async fn qq_liked_tracks(state: State<'_, QqTracksState>) -> Result<Vec<Value>, String> {
    let credential = state.credential().ok_or("请先登录 QQ 音乐")?;
    let numeric = |value: &Value| value.as_u64().or_else(|| value.as_str()?.parse().ok());
    let mut encrypt_uin = credential.encrypt_uin;
    // 「我喜欢」是账号内置目录，目录号固定 201，直接按 dirid 读取即可，
    // 不需要先列账号目录（参考实现的 getLikedSongs 就是直调）。
    // 只有直调读不到时才回退去目录里找它的 tid。
    let mut playlist_id = 0;
    let mut direct = state.call("music.srfDissInfo.DissInfo", "CgiGetDiss", json!({
        "disstid": 0, "dirid": 201, "tag": true, "song_begin": 0,
        "song_num": 100, "userinfo": true, "orderlist": true,
        "enc_host_uin": encrypt_uin
    })).await;
    let direct_ok = direct
        .as_ref()
        .ok()
        .and_then(|value| value.pointer("/req_0/data/songlist"))
        .and_then(Value::as_array)
        .is_some();
    if !direct_ok && encrypt_uin.is_empty() {
        // 直调失败且没有 enc_host_uin 时，才去账号目录补齐读取标识。
        let uid = numeric(&credential.musicid).filter(|id| *id > 0)
            .ok_or("QQ 音乐登录凭证缺少账号标识")?;
        let data = state.call("music.musicasset.PlaylistBaseRead", "GetPlaylistByUin", json!({ "uin": uid })).await?;
        let favorite = data.pointer("/req_0/data/v_playlist").and_then(Value::as_array)
            .and_then(|lists| lists.iter().find(|list| {
                ["dirId", "dirid", "dir_id"].iter()
                    .find_map(|key| list.get(*key).and_then(numeric)) == Some(201)
            })).ok_or("QQ 音乐账号目录未返回「我喜欢」")?;
        playlist_id = ["tid", "disstid", "dissid"].iter()
            .find_map(|key| favorite.get(*key).and_then(numeric)).unwrap_or(0);
        encrypt_uin = ["encrypt_uin", "encryptUin", "enc_host_uin"].iter()
            .find_map(|key| favorite.get(*key).and_then(Value::as_str).filter(|value| !value.is_empty()))
            .unwrap_or_default().to_string();
        direct = state.call("music.srfDissInfo.DissInfo", "CgiGetDiss", json!({
            "disstid": playlist_id, "dirid": 201, "tag": true, "song_begin": 0,
            "song_num": 100, "userinfo": true, "orderlist": true,
            "enc_host_uin": encrypt_uin
        })).await;
    }
    let mut tracks = Vec::new();
    let mut first_page = Some(direct.map_err(|error| format!("QQ 音乐「我喜欢」读取失败：{error}"))?);
    loop {
        let offset = tracks.len();
        let value = match first_page.take() {
            Some(value) => value,
            None => state.call("music.srfDissInfo.DissInfo", "CgiGetDiss", json!({
                "disstid": playlist_id, "dirid": 201, "tag": true, "song_begin": offset,
                "song_num": 100, "userinfo": true, "orderlist": true,
                "enc_host_uin": encrypt_uin
            })).await?,
        };
        let songs = value.pointer("/req_0/data/songlist").and_then(Value::as_array)
            .ok_or("QQ 音乐喜欢的歌曲读取失败")?;
        if songs.is_empty() { break; }
        let page: Vec<_> = songs.iter().map(|item| map_song(item.get("songInfo")
            .or_else(|| item.get("songinfo")).unwrap_or(item))).collect();
        if offset > 0 && page.first().is_some_and(|item| tracks.contains(item)) {
            return Err("QQ 音乐歌单分页未推进".into());
        }
        tracks.extend(page);
        let has_more = value.pointer("/req_0/data/hasmore")
            .is_some_and(|flag| flag.as_bool() == Some(true) || flag.as_u64() == Some(1));
        let total = value.pointer("/req_0/data/total_song_num").and_then(Value::as_u64);
        if !has_more && total.map_or(songs.len() < 100, |count| tracks.len() as u64 >= count) {
            break;
        }
    }
    Ok(tracks)
}

#[tauri::command]
pub async fn qq_set_track_liked(state: State<'_, QqTracksState>, mid: String, liked: bool) -> Result<(), String> {
    if state.credential().is_none() || mid.is_empty() || !mid.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err("QQ 音乐缺少登录凭证或歌曲标识".into());
    }
    let details = state.call("music.pf_song_detail_svr", "get_song_detail_yqq",
        json!({ "song_type": 0, "song_mid": mid })).await?;
    let id = details.pointer("/req_0/data/track_info/id").and_then(Value::as_u64)
        .filter(|id| *id > 0 && details.pointer("/req_0/data/track_info/mid").and_then(Value::as_str) == Some(mid.as_str()))
        .ok_or("无法确认 QQ 音乐歌曲标识")?;
    let response = state.call("music.musicasset.PlaylistDetailWrite",
        if liked { "AddSonglist" } else { "DelSonglist" },
        json!({ "dirId": 201, "v_songInfo": [{ "songId": id, "songType": 0 }] })).await?;
    if response.pointer("/req_0/code").and_then(Value::as_i64) != Some(0)
        || response.pointer("/req_0/data/retCode").and_then(Value::as_i64) != Some(0) {
        return Err("QQ 音乐红心操作失败".into());
    }
    let status = state.call("music.musicasset.SongFavRead", "IsSongFanByMid",
        json!({ "v_songMid": [mid] })).await?;
    if status.pointer("/req_0/data/m_fan").and_then(|data| data.get(&mid))
        .and_then(Value::as_bool) != Some(liked) {
        return Err("QQ 音乐未确认红心状态".into());
    }
    Ok(())
}

#[tauri::command]
pub async fn qq_music_tracks(
    state: State<'_, QqTracksState>,
    id: u64,
    chart: bool,
) -> Result<Value, String> {
    let songs: Vec<Value>;
    if chart {
        let value = state
            .call(
                "musicToplist.ToplistInfoServer",
                "GetDetail",
                json!({ "topid": id, "offset": 0, "num": 100, "period": "" }),
            )
            .await?;
        let list = value
            .pointer("/req_0/data/songInfoList")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        songs = list.iter().map(map_song).collect();
    } else {
        let value = state
            .call(
                "music.srfDissInfo.aiDissInfo",
                "uniform_get_Dissinfo",
                json!({
                    "disstid": id,
                    "userinfo": 1,
                    "tag": 1,
                    "orderlist": 1,
                    "song_begin": 0,
                    "song_num": 100,
                    "onlysonglist": 0,
                    "enc_host_uin": ""
                }),
            )
            .await?;
        let list = value
            .pointer("/req_0/data/songlist")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        songs = list.iter().map(map_song).collect();
    }
    if songs.is_empty() {
        return Err("QQ音乐 歌曲列表为空".into());
    }
    Ok(json!({ "songs": songs }))
}

#[tauri::command]
pub async fn qq_music_url(
    state: State<'_, QqTracksState>,
    mid: String,
    quality: Option<String>,
) -> Result<String, String> {
    let wanted = quality.unwrap_or_else(|| "320".into());
    let detail = state
        .call(
            "music.pf_song_detail_svr",
            "get_song_detail_yqq",
            json!({ "song_type": 0, "song_mid": mid }),
        )
        .await
        .ok();
    let file = detail
        .as_ref()
        .and_then(|value| value.pointer("/req_0/data/track_info/file"));
    let media = file
        .and_then(|value| value.get("media_mid"))
        .and_then(Value::as_str)
        .unwrap_or(&mid)
        .to_string();
    let size = |key: &str| {
        file.and_then(|value| value.get(key))
            .and_then(Value::as_u64)
            .unwrap_or(0)
    };
    let has_flac = size("size_flac") > 0;
    let has_320 = size("size_320mp3") > 0;
    let mut attempts: Vec<(&str, &str)> = Vec::new();
    match wanted.as_str() {
        "flac" => {
            if has_flac {
                attempts.push(("F000", "flac"));
            }
            if has_320 {
                attempts.push(("M800", "mp3"));
            }
        }
        "320" => {
            if has_320 {
                attempts.push(("M800", "mp3"));
            }
        }
        _ => {}
    }
    attempts.push(("M500", "mp3"));

    for (prefix, extension) in attempts {
        let filename = format!("{prefix}{mid}{media}.{extension}");
        let value = state
            .call(
                "music.vkey.GetVkey",
                "UrlGetVkey",
                json!({
                    "filename": [filename],
                    "guid": "10000",
                    "songmid": [mid],
                    "songtype": [0],
                    "uin": state.uin(),
                    "loginflag": 1,
                    "platform": "20"
                }),
            )
            .await?;
        let purl = value
            .pointer("/req_0/data/midurlinfo/0/purl")
            .and_then(Value::as_str)
            .unwrap_or("");
        if purl.is_empty() {
            continue;
        }
        if purl.starts_with("http") {
            return Ok(purl.to_string());
        }
        let host = value
            .pointer("/req_0/data/sip")
            .and_then(Value::as_array)
            .and_then(|list| {
                list.iter()
                    .filter_map(Value::as_str)
                    .find(|host| !host.contains("ws."))
            })
            .unwrap_or("https://dl.stream.qqmusic.qq.com/");
        let path = if purl.starts_with('/') {
            purl.to_string()
        } else {
            format!("/{purl}")
        };
        let host = if let Some(rest) = host.strip_prefix("http://") {
            format!("https://{rest}")
        } else {
            host.to_string()
        };
        return Ok(format!("{}{}", host.trim_end_matches('/'), path));
    }
    Err("QQ音乐 没有可用播放地址".into())
}

#[tauri::command]
pub async fn qq_music_lyric(state: State<'_, QqTracksState>, mid: String) -> Result<String, String> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_millis())
        .unwrap_or(0);
    let url = format!(
        "https://c.y.qq.com/lyric/fcgi-bin/fcg_query_lyric_new.fcg?songmid={mid}&format=json&outCharset=utf-8&pcachetime={now}"
    );
    let response = state
        .client
        .get(url)
        .header(reqwest::header::USER_AGENT, UA)
        .header(reqwest::header::REFERER, "https://y.qq.com/")
        .send()
        .await
        .map_err(|error| error.to_string())?;
    let value: Value = response.json().await.map_err(|error| error.to_string())?;
    let encoded = value.get("lyric").and_then(Value::as_str).unwrap_or("");
    if encoded.is_empty() {
        return Ok(String::new());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .map_err(|error| error.to_string())?;
    Ok(String::from_utf8_lossy(&bytes).to_string())
}
