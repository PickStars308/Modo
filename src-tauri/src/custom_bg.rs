use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::{AppHandle, Manager};

static STORAGE: Mutex<()> = Mutex::new(());
const LEGACY_FILES: [(&str, &str); 8] = [
    ("jpg", "image/jpeg"),
    ("png", "image/png"),
    ("webp", "image/webp"),
    ("gif", "image/gif"),
    ("mp4", "video/mp4"),
    ("webm", "video/webm"),
    ("mov", "video/quicktime"),
    ("jpeg", "image/jpeg"),
];

fn background_path(app: &AppHandle, theme: &str) -> Result<PathBuf, String> {
    match theme {
        "ripple" | "flight" | "math" | "rail" | "ink" | "book" | "backlight" | "nightmarket"
        | "christmas" | "geometry" | "starfield" | "wandering-planet" | "cover-scan" | "retro-future"
        | "code-rain" | "sword-lake" | "blood-moon" | "neon-terminal" | "arc-weld" | "blob"
        | "contour" | "wisteria" => {}
        _ => return Err("无效的空间模式主题".into()),
    }
    let dir = app.path().app_data_dir().map_err(|error| error.to_string())?;
    Ok(dir.join(format!("custom-bg-{theme}.data")))
}

fn remove_if_present(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

#[tauri::command]
pub async fn save_custom_bg(app: AppHandle, theme: String, data_url: String) -> Result<(), String> {
    let path = background_path(&app, &theme)?;
    let (header, payload) = data_url.split_once(',').ok_or("自定义背景格式不正确")?;
    if !LEGACY_FILES
        .iter()
        .any(|(_, mime)| header == format!("data:{mime};base64"))
        || STANDARD.decode(payload).map_or(true, |bytes| bytes.is_empty())
    {
        return Err("自定义背景格式不受支持".into());
    }
    let _guard = STORAGE.lock().map_err(|error| error.to_string())?;
    fs::create_dir_all(path.parent().ok_or("背景目录不可用")?).map_err(|error| error.to_string())?;
    let pending = path.with_extension("tmp");
    fs::write(&pending, data_url).map_err(|error| error.to_string())?;
    fs::rename(&pending, &path).map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn load_custom_bg(app: AppHandle, theme: String) -> Result<Option<String>, String> {
    let path = background_path(&app, &theme)?;
    let _guard = STORAGE.lock().map_err(|error| error.to_string())?;
    match fs::read_to_string(&path) {
        Ok(value) => return Ok(Some(value)),
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(error.to_string()),
    }
    if theme == "backlight" {
        for (extension, mime) in LEGACY_FILES {
            match fs::read(path.with_file_name(format!("custom-bg.{extension}"))) {
                Ok(bytes) => return Ok(Some(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))),
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(error) => return Err(error.to_string()),
            }
        }
    }
    Ok(None)
}

#[tauri::command]
pub async fn clear_custom_bg(app: AppHandle, theme: String) -> Result<(), String> {
    let path = background_path(&app, &theme)?;
    let _guard = STORAGE.lock().map_err(|error| error.to_string())?;
    if theme == "backlight" {
        for (extension, _) in LEGACY_FILES {
            remove_if_present(&path.with_file_name(format!("custom-bg.{extension}")))?;
        }
    }
    remove_if_present(&path)
}
