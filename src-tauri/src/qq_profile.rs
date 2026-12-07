use std::time::Duration;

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

pub struct QqProfileState {
    client: reqwest::Client,
}

impl QqProfileState {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::builder()
                .connect_timeout(Duration::from_secs(6))
                .timeout(Duration::from_secs(15))
                .build()
                .expect("http client"),
        }
    }

    fn load(&self) -> Option<Stored> {
        crate::credentials::get("qq")
    }

    fn comm(&self, credential: &Stored) -> Value {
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
        comm.insert("rom".into(), json!("xiaomi/iarim/sagit:10/eomam.200122.001/0000000:user/release-keys"));
        comm.insert("qq".into(), credential.musicid.clone());
        comm.insert("authst".into(), json!(credential.musickey));
        comm.insert("tmeLoginType".into(), json!(credential.login_type));
        Value::Object(comm)
    }

    async fn call(&self, body: Value) -> Result<Value, String> {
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

    async fn vip(&self, credential: &Stored, uin: &str) -> i64 {
        let body = json!({
            "comm": self.comm(credential),
            "req_0": {
                "module": "userInfo.VipQueryServer",
                "method": "SRFVipQuery_V2",
                "param": { "uin_list": [uin] }
            }
        });
        let Ok(value) = self.call(body).await else { return 0 };
        let info = value
            .pointer("/req_0/data/infoMap")
            .and_then(|map| map.get(uin));
        let huge = info
            .and_then(|item| item.get("HugeVip"))
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let flag = info
            .and_then(|item| item.get("iVipFlag"))
            .and_then(Value::as_i64)
            .unwrap_or(0);
        if huge == 1 || flag == 1 { 1 } else { 0 }
    }
}

#[tauri::command]
pub async fn qq_music_profile(state: State<'_, QqProfileState>) -> Result<Value, String> {
    let credential = state.load().ok_or("QQ音乐 未登录")?;
    let uin = credential
        .musicid
        .as_str()
        .map(|value| value.to_string())
        .or_else(|| credential.musicid.as_i64().map(|value| value.to_string()))
        .unwrap_or_default();
    let body = json!({
        "comm": state.comm(&credential),
        "req_0": {
            "module": "music.UserInfo.userInfoServer",
            "method": "GetLoginUserInfo",
            "param": {}
        }
    });
    let value = state.call(body).await?;
    let info = value
        .pointer("/req_0/data/info")
        .cloned()
        .unwrap_or(Value::Null);
    let text = |keys: &[&str]| {
        keys.iter()
            .find_map(|key| info.get(*key).and_then(Value::as_str))
            .unwrap_or("")
            .to_string()
    };
    let nickname = text(&["nick", "nickname", "name"]);
    let avatar = text(&["logo", "avatarUrl", "headUrl", "headurl", "avatar"]);
    let vip_type = state.vip(&credential, &uin).await;
    Ok(json!({
        "userId": uin,
        "nickname": nickname,
        "avatar": avatar,
        "vipType": vip_type
    }))
}
