use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

static APP: OnceLock<AppHandle> = OnceLock::new();
static NEXT_ID: AtomicU64 = AtomicU64::new(1);
static PENDING: Mutex<Option<HashMap<u64, mpsc::Sender<String>>>> = Mutex::new(None);

pub fn attach(app: &AppHandle) {
    let _ = APP.set(app.clone());
}

pub fn resolve(id: u64, value: String) {
    if let Ok(mut guard) = PENDING.lock() {
        if let Some(map) = guard.as_mut() {
            if let Some(sender) = map.remove(&id) {
                let _ = sender.send(value);
            }
        }
    }
}

pub async fn sign(url: &str) -> Option<String> {
    let app = APP.get()?;
    let (sender, receiver) = mpsc::channel();
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut guard) = PENDING.lock() {
        guard.get_or_insert_with(HashMap::new).insert(id, sender);
    }
    if app
        .emit("modo:sign-request", serde_json::json!({ "id": id, "url": url }))
        .is_err()
    {
        return None;
    }
    let value = tauri::async_runtime::spawn_blocking(move || {
        receiver.recv_timeout(Duration::from_millis(4000)).ok()
    })
    .await
    .ok()
    .flatten();
    if let Ok(mut guard) = PENDING.lock() {
        if let Some(map) = guard.as_mut() {
            map.remove(&id);
        }
    }
    value.filter(|text| !text.is_empty())
}

#[tauri::command]
pub fn submit_signature(id: u64, value: String) {
    resolve(id, value);
}
