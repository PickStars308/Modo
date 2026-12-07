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
}

pub struct QqApeState {
    client: reqwest::Client,
}

fn wav_bytes(pcm: &[u8], sample_rate: u32, channels: u16, bits: u16) -> Vec<u8> {
    let block_align = channels.saturating_mul(bits / 8);
    let byte_rate = sample_rate.saturating_mul(block_align as u32);
    let data_len = pcm.len() as u32;
    let mut out = Vec::with_capacity(44 + pcm.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&bits.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(pcm);
    out
}

impl QqApeState {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::builder()
                .connect_timeout(Duration::from_secs(8))
                .timeout(Duration::from_secs(60))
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
        let body = json!({
            "comm": self.comm(),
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

#[tauri::command]
pub async fn qq_music_ape(state: State<'_, QqApeState>, mid: String) -> Result<String, String> {
    let detail = state
        .call(
            "music.pf_song_detail_svr",
            "get_song_detail_yqq",
            json!({ "song_type": 0, "song_mid": mid }),
        )
        .await
        .ok();
    let media = detail
        .as_ref()
        .and_then(|value| value.pointer("/req_0/data/track_info/file/media_mid"))
        .and_then(Value::as_str)
        .unwrap_or(&mid);
    let value = state
        .call(
            "music.vkey.GetVkey",
            "UrlGetVkey",
            json!({
                "filename": [format!("A000{mid}{media}.ape")],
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
        return Err("没有 APE 地址".into());
    }
    let mut urls: Vec<String> = Vec::new();
    if purl.starts_with("http") {
        let url = if let Some(rest) = purl.strip_prefix("http://") {
            format!("https://{rest}")
        } else {
            purl.to_string()
        };
        urls.push(url);
    }
    if let Some(sips) = value
        .pointer("/req_0/data/sip")
        .and_then(Value::as_array)
    {
        for sip in sips.iter().filter_map(Value::as_str) {
            let host = if let Some(rest) = sip.strip_prefix("http://") {
                format!("https://{rest}")
            } else {
                sip.to_string()
            };
            let host = host.trim_end_matches('/');
            let path = if purl.starts_with('/') {
                purl.to_string()
            } else {
                format!("/{purl}")
            };
            urls.push(format!("{host}{path}"));
        }
    }
    urls.push(format!("https://dl.stream.qqmusic.qq.com/{purl}"));
    urls.dedup();

    let mut bytes: Option<Vec<u8>> = None;
    for url in urls {
        let Ok(response) = state
            .client
            .get(url)
            .header(reqwest::header::USER_AGENT, UA)
            .send()
            .await
        else {
            continue;
        };
        if !response.status().is_success() {
            continue;
        }
        if let Ok(body) = response.bytes().await {
            bytes = Some(body.to_vec());
            break;
        }
    }
    let Some(bytes) = bytes else {
        return Err("APE 下载失败：404 Not Found".into());
    };
    let decoder = oxideav_ape::ApeDecoder::new(&bytes).map_err(|error| error.to_string())?;
    let info = decoder.info();
    let pcm = decoder
        .decode_all_bytes()
        .map_err(|error| error.to_string())?;
    let max = info.sample_rate as usize
        * info.channels as usize
        * (info.bits_per_sample as usize / 8)
        * 30;
    let pcm = if pcm.len() > max { &pcm[..max] } else { &pcm[..] };
    let wav = wav_bytes(pcm, info.sample_rate, info.channels, info.bits_per_sample);
    Ok(format!(
        "data:audio/wav;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(wav)
    ))
}
