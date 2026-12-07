use std::path::PathBuf;
use tauri::{AppHandle, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

const FLOATING_LABEL: &str = "floating-player";
const WIDTH: f64 = 420.0;
const HEIGHT: f64 = 146.0;

fn position_file(app: &AppHandle) -> Option<PathBuf> {
    let dir = app.path().app_data_dir().ok()?;
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("floating-player.json"))
}

fn load_position(app: &AppHandle) -> Option<PhysicalPosition<i32>> {
    let path = position_file(app)?;
    let raw = std::fs::read_to_string(path).ok()?;
    let value: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let x = value.get("x")?.as_i64()?;
    let y = value.get("y")?.as_i64()?;
    Some(PhysicalPosition::new(x as i32, y as i32))
}

fn save_position(app: &AppHandle, window: &WebviewWindow) {
    let Ok(position) = window.outer_position() else {
        return;
    };
    let Some(path) = position_file(app) else {
        return;
    };
    let payload = format!("{{\"x\":{},\"y\":{}}}", position.x, position.y);
    let _ = std::fs::write(path, payload);
}

#[tauri::command]
pub async fn open_floating_player(app: AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window(FLOATING_LABEL) {
        window.show().map_err(|error| error.to_string())?;
        return Ok(());
    }
    let mut builder = WebviewWindowBuilder::new(&app, FLOATING_LABEL, WebviewUrl::App("index.html".into()))
        .initialization_script("window.__MODO_FLOATING_PLAYER__ = true;")
        .title("MODO 悬浮播放器")
        .inner_size(WIDTH, HEIGHT)
        .resizable(false)
        .visible(true);
    // 无边框 / 透明 / 置顶 / 跳过任务栏这些是桌面专属 API：Tauri 在 Android/iOS
    // 上根本没有这些方法，直接链式调用会报 E0599。
    #[cfg(desktop)]
    {
        builder = builder
            .decorations(false)
            .shadow(false)
            .transparent(true)
            .always_on_top(false)
            .skip_taskbar(false)
            .maximizable(false)
            .minimizable(false);
    }
    let window = builder.build().map_err(|error| error.to_string())?;
    if let Some(position) = load_position(&app) {
        let _ = window.set_position(position);
        return Ok(());
    }
    if let Ok(Some(monitor)) = window.primary_monitor() {
        let scale = monitor.scale_factor();
        let size = monitor.size();
        let origin = monitor.position();
        let x = origin.x as f64 / scale + size.width as f64 / scale - WIDTH - 24.0;
        let y = origin.y as f64 / scale + size.height as f64 / scale - HEIGHT - 96.0;
        let _ = window.set_position(PhysicalPosition::new((x * scale) as i32, (y * scale) as i32));
    }
    Ok(())
}

#[tauri::command]
pub async fn close_floating_player(app: AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window(FLOATING_LABEL) {
        save_position(&app, &window);
        window.close().map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub async fn resize_floating_player(app: AppHandle, width: f64, height: f64) -> Result<(), String> {
    let Some(window) = app.get_webview_window(FLOATING_LABEL) else {
        return Ok(());
    };
    let anchor = window.outer_position().ok();
    window
        .set_size(tauri::LogicalSize::new(width, height))
        .map_err(|error| error.to_string())?;
    if let Some(mut anchor) = anchor {
        if let Ok(Some(monitor)) = window.current_monitor() {
            let area = monitor.work_area();
            let height = (height * monitor.scale_factor()).round() as i32;
            let bottom_aligned = area.position.y + area.size.height as i32 - height;
            anchor.y = anchor.y.min(bottom_aligned.max(area.position.y));
        }
        let _ = window.set_position(anchor);
    }
    Ok(())
}
