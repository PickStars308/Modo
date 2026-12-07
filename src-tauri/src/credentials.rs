use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use aes_gcm::aead::{Aead, KeyInit, OsRng, rand_core::RngCore};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

const MAGIC: &[u8; 5] = b"MODO2";
const PEPPER: &str = "MODO::CREDENTIAL::VAULT::2026";

struct Vault {
    path: PathBuf,
    salt: [u8; 16],
    key: [u8; 32],
    data: Mutex<Map<String, Value>>,
}

static VAULT: OnceLock<Vault> = OnceLock::new();

fn machine_seed() -> String {
    let mut parts = vec![PEPPER.to_string()];
    for name in [
        "COMPUTERNAME",
        "USERNAME",
        "USERDOMAIN",
        "PROCESSOR_IDENTIFIER",
        "APPDATA",
        "HOME",
        "USER",
        "ANDROID_DATA",
        "ANDROID_ROOT",
    ] {
        if let Ok(value) = std::env::var(name) {
            if !value.is_empty() {
                parts.push(value);
            }
        }
    }
    parts.join("|")
}

fn derive_key(salt: &[u8; 16]) -> [u8; 32] {
    let mut key = [0u8; 32];
    let params = Params::new(64 * 1024, 3, 1, Some(32)).expect("argon2 params");
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    argon
        .hash_password_into(machine_seed().as_bytes(), salt, &mut key)
        .expect("derive key");
    key
}

fn open(path: &PathBuf) -> Option<([u8; 16], [u8; 32], Map<String, Value>)> {
    let blob = std::fs::read(path).ok()?;
    if blob.len() < 5 + 16 + 12 + 16 || &blob[..5] != MAGIC {
        return None;
    }
    let salt: [u8; 16] = blob[5..21].try_into().ok()?;
    let nonce = &blob[21..33];
    let key = derive_key(&salt);
    let cipher = Aes256Gcm::new_from_slice(&key).ok()?;
    let plain = cipher.decrypt(Nonce::from_slice(nonce), &blob[33..]).ok()?;
    let data: Map<String, Value> = serde_json::from_slice(&plain).ok()?;
    Some((salt, key, data))
}

impl Vault {
    fn new(dir: PathBuf) -> Self {
        let path = dir.join("credentials.vault");
        if let Some((salt, key, data)) = open(&path) {
            return Self {
                path,
                salt,
                key,
                data: Mutex::new(data),
            };
        }
        let mut salt = [0u8; 16];
        OsRng.fill_bytes(&mut salt);
        let key = derive_key(&salt);
        Self {
            path,
            salt,
            key,
            data: Mutex::new(Map::new()),
        }
    }

    fn save(&self, data: &Map<String, Value>) {
        let Ok(plain) = serde_json::to_vec(data) else { return };
        let mut nonce = [0u8; 12];
        OsRng.fill_bytes(&mut nonce);
        let cipher = Aes256Gcm::new_from_slice(&self.key).expect("aes key");
        let Ok(body) = cipher.encrypt(Nonce::from_slice(&nonce), plain.as_slice()) else {
            return;
        };
        let mut blob = Vec::with_capacity(5 + 16 + 12 + body.len());
        blob.extend_from_slice(MAGIC);
        blob.extend_from_slice(&self.salt);
        blob.extend_from_slice(&nonce);
        blob.extend_from_slice(&body);
        if let Some(parent) = self.path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let temp = self.path.with_extension("vault.tmp");
        if std::fs::write(&temp, blob).is_ok() {
            if let Err(error) = std::fs::rename(&temp, &self.path) {
                eprintln!("Failed to replace credential vault: {error}");
            }
        }
    }
}

pub fn init(dir: PathBuf) {
    migrate_legacy(&dir);
    let _ = VAULT.set(Vault::new(dir));
}




fn migrate_legacy(dir: &PathBuf) {
    const LEGACY_ID: &str = "com.musicplayer.app";
    const FILES: [&str; 3] = ["credentials.vault", "kugou-session.json", "qqmusic-session.json"];
    let Some(new_base) = dir.parent() else { return };
    let Some(root) = new_base.parent() else { return };
    // 旧标识的目录可能同时存在于 Local 与 Roaming 下，两边都尝试一次。
    let mut candidates = vec![root.join("Local").join(LEGACY_ID)];
    if let Some(roaming) = std::env::var("APPDATA").ok().filter(|value| !value.is_empty()) {
        candidates.push(PathBuf::from(roaming).join(LEGACY_ID));
    }
    candidates.push(root.join(LEGACY_ID));
    for legacy in candidates {
        if !legacy.is_dir() || legacy == *dir {
            continue;
        }
        for name in FILES {
            let source = legacy.join(name);
            let target = dir.join(name);
            if source.is_file() && !target.exists() {
                let _ = std::fs::create_dir_all(dir);
                let _ = std::fs::copy(source, &target);
            }
        }
    }
    // 旧版酷狗会话写在 Local 下，而凭据目录在 Roaming，这里跨目录补一份。
    let local_legacy = root.join("Local").join(LEGACY_ID);
    for name in ["kugou-session.json", "qqmusic-session.json"] {
        let source = local_legacy.join(name);
        let target = dir.join(name);
        if source.is_file() && !target.exists() {
            let _ = std::fs::create_dir_all(dir);
            let _ = std::fs::copy(source, &target);
        }
    }
}

pub fn get<T: DeserializeOwned>(section: &str) -> Option<T> {
    let vault = VAULT.get()?;
    let data = vault.data.lock().ok()?;
    let value = data.get(section)?.clone();
    serde_json::from_value(value).ok()
}

pub fn set<T: Serialize>(section: &str, value: &T) {
    let Some(vault) = VAULT.get() else { return };
    let Ok(value) = serde_json::to_value(value) else { return };
    let mut data = match vault.data.lock() {
        Ok(data) => data,
        Err(_) => return,
    };
    data.insert(section.to_string(), value);
    vault.save(&data);
}

pub fn remove(section: &str) {
    let Some(vault) = VAULT.get() else { return };
    let mut data = match vault.data.lock() {
        Ok(data) => data,
        Err(_) => return,
    };
    data.remove(section);
    vault.save(&data);
}
