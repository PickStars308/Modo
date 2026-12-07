use std::sync::Mutex;

use serde_json::Value;
use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Emitter, Manager, Wry};
use tauri_plugin_global_shortcut::{
    GlobalShortcutExt, Shortcut, ShortcutEvent, ShortcutState,
};

#[derive(Default)]
pub struct GlobalShortcutState {
    bindings: Mutex<Vec<(Shortcut, String)>>,
}

pub fn plugin() -> TauriPlugin<Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(handle)
        .build()
}

fn handle(app: &AppHandle, shortcut: &Shortcut, event: ShortcutEvent) {
    if event.state != ShortcutState::Pressed {
        return;
    }
    let Some(state) = app.try_state::<GlobalShortcutState>() else {
        return;
    };
    let action = state
        .bindings
        .lock()
        .ok()
        .and_then(|bindings| {
            bindings
                .iter()
                .find(|(bound, _)| bound == shortcut)
                .map(|(_, action)| action.clone())
        });
    if let Some(action) = action {
        let _ = app.emit("modo-global-shortcut", action);
    }
}

fn has_modifier(accelerator: &str) -> bool {
    ["Ctrl", "Alt", "Shift", "Meta", "Super"]
        .iter()
        .any(|modifier| accelerator.contains(modifier))
}

pub fn set(app: &AppHandle, entries: Vec<Value>) -> Result<Vec<String>, String> {
    let manager = app.global_shortcut();
    let _ = manager.unregister_all();
    let mut registered = Vec::new();
    let mut bindings = Vec::new();
    for entry in entries {
        let accelerator = entry
            .get("accelerator")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let action = entry
            .get("action")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if accelerator.is_empty() || action.is_empty() || !has_modifier(&accelerator) {
            continue;
        }
        let Ok(shortcut) = accelerator.parse::<Shortcut>() else {
            continue;
        };
        if manager.register(accelerator.as_str()).is_err() {
            continue;
        }
        registered.push(accelerator);
        bindings.push((shortcut, action));
    }
    if let Some(state) = app.try_state::<GlobalShortcutState>() {
        if let Ok(mut current) = state.bindings.lock() {
            *current = bindings;
        }
    }
    Ok(registered)
}
