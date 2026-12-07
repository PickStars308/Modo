mod login;
mod credentials;
mod crypto;
mod qq;
mod qq_music;
mod qq_profile;
mod qq_catalog;
mod qq_tracks;
mod qq_ape;
mod kugou;
mod qishui;
mod machine;
mod custom_bg;
mod floating_player;
mod signing;
#[cfg(windows)]
mod desktop_wallpaper;
#[cfg(windows)]
mod desktop_icons;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod global_shortcuts;

#[tauri::command]
fn report_machine(payload: serde_json::Value) {
    crate::machine::store(&payload);
}

#[tauri::command]
fn set_global_shortcuts(
    app: tauri::AppHandle,
    bindings: Vec<serde_json::Value>,
) -> Result<Vec<String>, String> {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    return global_shortcuts::set(&app, bindings);
    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        let _ = (app, bindings);
        Err("快捷键仅支持桌面端。".into())
    }
}

#[tauri::command]
async fn start_wallpaper(app: tauri::AppHandle) -> Result<(), String> {
    #[cfg(windows)]
    return desktop_wallpaper::start_wallpaper(app).await;
    #[cfg(not(windows))]
    {
        let _ = app;
        Err("桌面模式仅支持 Windows。".into())
    }
}

#[tauri::command]
fn start_desktop_icon_animation() -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::sync::atomic::{AtomicBool, Ordering};
        static RUNNING: AtomicBool = AtomicBool::new(false);
        desktop_icons::ACTIVE.store(true, Ordering::Release);
        if RUNNING.swap(true, Ordering::AcqRel) {
            return Ok(());
        }
        std::thread::spawn(|| {
            desktop_icons::animate();
            RUNNING.store(false, Ordering::Release);
        });
        Ok(())
    }
    #[cfg(not(windows))]
    {
        Err("桌面图标动画仅支持 Windows。".into())
    }
}

#[tauri::command]
fn stop_desktop_icon_animation() {
    #[cfg(windows)]
    {
        use std::sync::atomic::Ordering;
        desktop_icons::ACTIVE.store(false, Ordering::Release);
    }
}

#[tauri::command]
fn stop_wallpaper(app: tauri::AppHandle) -> Result<(), String> {
    #[cfg(windows)]
    return desktop_wallpaper::stop_wallpaper(app);
    #[cfg(not(windows))]
    {
        let _ = app;
        Ok(())
    }
}

use tauri::Manager;

#[tauri::command]
async fn renew_music_sessions(
    netease: tauri::State<'_, login::LoginState>,
    qq: tauri::State<'_, qq_music::QqMusicState>,
    kugou: tauri::State<'_, kugou::KugouState>,
) -> Result<(), String> {
    netease.renew_session().await;
    qq.renew_session().await;
    kugou.renew_session().await;
    Ok(())
}


///





///

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn prepare_webview_data_dir() {
    const APP_ID: &str = "top.pickstars.modo";
    let Some(base) = dirs::data_local_dir().or_else(fallback_local_data_dir) else {
        log_data_dir_error("cannot resolve local data dir");
        return;
    };
    let dir = base.join(APP_ID);
    if dir.is_dir() {
        return;
    }
    if let Err(error) = std::fs::create_dir_all(&dir) {
        log_data_dir_error(&format!("{} -> {error}", dir.display()));
    }
}


#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn fallback_local_data_dir() -> Option<std::path::PathBuf> {
    if let Ok(value) = std::env::var("LOCALAPPDATA") {
        if !value.is_empty() {
            return Some(std::path::PathBuf::from(value));
        }
    }
    std::env::var("HOME")
        .ok()
        .filter(|value| !value.is_empty())
        .map(|value| std::path::PathBuf::from(value).join(".local").join("share"))
}


#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn log_data_dir_error(message: &str) {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or(0);
    let line = format!("[{stamp}] {message}\n");
    let path = std::env::temp_dir().join("modo-data-dir.log");
    let previous = std::fs::read_to_string(&path).unwrap_or_default();
    let _ = std::fs::write(path, format!("{previous}{line}"));
    eprintln!("[MODO] webview data dir: {message}");
}

#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    prepare_webview_data_dir();
    let builder = tauri::Builder::default().plugin(tauri_plugin_opener::init());
    // 必须在其它插件之前注册：单实例回调在应用启动时最先执行。
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
        // 第二个实例把参数交给第一个实例后立即退出，这里把已有窗口拉到前台。
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.show();
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
    }));
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let builder = builder.plugin(global_shortcuts::plugin());
    builder
        .on_window_event(|window, event| {
            #[cfg(windows)]
            if window.label() == "main" && matches!(event, tauri::WindowEvent::Destroyed) {
                let _ = desktop_wallpaper::stop_wallpaper(window.app_handle().clone());
            }
            #[cfg(not(windows))]
            let _ = (window, event);
        })
        .setup(|app| {
            // Windows: the window is created here (not from the config) so the WebView2
            // profile lives in its own folder. The legacy Wails build uses the same
            // identifier and therefore the same default WebView2 profile; sharing it
            // makes the second process fail with 0x800700AA ("resource in use").
            #[cfg(windows)]
            {
                use tauri::{WebviewUrl, WebviewWindowBuilder};
                if app.get_webview_window("main").is_none() {
                    // The legacy Wails build shares this identifier, so the WebView2 profile
                    // is moved to its own folder when that folder is actually usable. Both
                    // the directory creation and a write probe are checked: a profile left
                    // behind by an elevated run denies access to a normal user, which used
                    // to abort the whole setup hook with "Access is denied (os error 5)".
                    let base = app
                        .path()
                        .app_local_data_dir()
                        .ok()
                        .or_else(|| {
                            std::env::var_os("LOCALAPPDATA")
                                .map(|value| std::path::PathBuf::from(value).join("top.pickstars.modo"))
                        })
                        .or_else(|| std::env::var_os("TEMP").map(std::path::PathBuf::from));
                    let mut data_dir = None;
                    if let Some(base) = base {
                        let candidate = base.join("EBWebView-tauri2");
                        if std::fs::create_dir_all(&candidate).is_ok() {
                            let probe = candidate.join(".modo-write-test");
                            if std::fs::write(&probe, b"ok").is_ok() {
                                let _ = std::fs::remove_file(&probe);
                                data_dir = Some(candidate);
                            }
                        }
                    }
                    let handle = app.handle().clone();
                    let build_window = |dir: Option<std::path::PathBuf>| {
                        let mut builder =
                            WebviewWindowBuilder::new(&handle, "main", WebviewUrl::App("index.html".into()))
                                .title("MODO")
                                .inner_size(1180.0, 760.0)
                                .min_inner_size(720.0, 520.0)
                                // 窗口由代码创建（配置里 create:false），所以 tauri.windows.conf.json
                                // 的 center: true 不会生效，这里必须显式居中。
                                .center()
                                .resizable(true)
                                .decorations(false)
                                .transparent(true)
                                .shadow(false);
                        if let Some(dir) = dir {
                            builder = builder.data_directory(dir);
                        }
                        builder.build()
                    };
                    if let Err(error) = build_window(data_dir) {
                        eprintln!("[MODO] 独立 WebView2 目录不可用（{error}），改用默认目录重试");
                        if let Err(error) = build_window(None) {
                            // WebView2 refuses the profile when another process still owns it
                            // (usually msedgewebview2.exe left behind by an earlier run), so
                            // report what to do instead of dying with a bare panic.
                            eprintln!(
                                "[MODO] 无法创建窗口：{error}\n\
                                 [MODO] 常见原因：还有旧的 MODO / msedgewebview2.exe 进程占着 WebView2 配置目录。\n\
                                 [MODO] 处理办法（管理员权限的 PowerShell）：\n\
                                 [MODO]   taskkill /F /IM msedgewebview2.exe\n\
                                 [MODO]   taskkill /F /IM modo.exe\n\
                                 [MODO] 仍然不行就删除配置目录后重试：\n\
                                 [MODO]   rmdir /s /q \"%LOCALAPPDATA%\\top.pickstars.modo\\EBWebView\"\n\
                                 [MODO]   rmdir /s /q \"%LOCALAPPDATA%\\top.pickstars.modo\\EBWebView-tauri2\""
                            );
                            std::process::exit(1);
                        }
                    }
                }
            }
            if let Ok(dir) = app.path().app_data_dir() {
                credentials::init(dir);
            }
            signing::attach(app.handle());
            app.manage(login::LoginState::new(app.handle()));
            app.manage(qq::QqState::new(app.handle()));
            app.manage(qq_music::QqMusicState::new(app.handle()));
            app.manage(qq_profile::QqProfileState::new());
            app.manage(qq_catalog::QqCatalogState::new());
            app.manage(qq_tracks::QqTracksState::new());
            app.manage(qq_ape::QqApeState::new());
            app.manage(kugou::KugouState::new());
            app.manage(qishui::QishuiState::new());
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            app.manage(global_shortcuts::GlobalShortcutState::default());
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            if let Some(window) = app.get_webview_window("main") {
                if let Ok(icon) = tauri::image::Image::from_bytes(include_bytes!("../icons/128x128.png")) {
                    let _ = window.set_icon(icon);
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            greet,
            report_machine,
            signing::submit_signature,
            set_global_shortcuts,
            start_desktop_icon_animation,
            stop_desktop_icon_animation,
            start_wallpaper,
            stop_wallpaper,
            login::session_cached,
            renew_music_sessions,
            login::qr_login_key,
            login::qr_login_check,
            login::login_status,
            login::user_playlists,
            login::playlist_tracks,
            login::liked_tracks,
            login::like_track,
            login::playlist_tracks_edit,
            login::cover_color,
            login::image_data,
            login::song_url,
            login::play_state_submit,
            login::toplist,
            login::daily_recommend,
            login::playlist_rename,
            login::lyric,
            login::artist_songs,
            login::logout,
            qq::qq_login_key,
            qq::qq_login_check,
            qq::qq_login_status,
            qq::qq_logout,
            qq_music::qq_music_qr,
            qq_music::qq_music_exchange,
            qq_music::qq_music_status,
            qq_music::qq_music_logout,
            qq_profile::qq_music_profile,
            qq_catalog::qq_music_catalog,
            qq_tracks::qq_music_tracks,
            qq_tracks::qq_liked_tracks,
            qq_tracks::qq_set_track_liked,
            qq_tracks::search_qq,
            login::search_netease,
            kugou::search_kugou,
            login::search_netease_catalog,
            login::netease_hot_search,
            login::netease_album_tracks,
            qq_tracks::search_qq_catalog,
            qq_tracks::qq_hot_search,
            qq_tracks::qq_catalog_tracks,
            kugou::search_kugou_catalog,
            kugou::kugou_hot_search,
            kugou::kugou_catalog_tracks,
            login::netease_search_suggestions,
            qq_tracks::qq_search_suggestions,
            kugou::kugou_search_suggestions,
            qq_tracks::qq_music_url,
            qq_tracks::qq_music_lyric,
            qq_ape::qq_music_ape,
            kugou::kugou_qr,
            kugou::kugou_qr_check,
            kugou::kugou_user_playlists,
            kugou::kugou_rank_catalog,
            kugou::kugou_rank_tracks,
            kugou::kugou_daily,
            kugou::kugou_playlist_tracks,
            kugou::kugou_liked_tracks,
            kugou::kugou_set_track_liked,
            kugou::kugou_lyric,
            kugou::kugou_url,
            kugou::kugou_climax,
            qishui::qishui_catalog,
    custom_bg::save_custom_bg,
    custom_bg::load_custom_bg,
    custom_bg::clear_custom_bg,
    floating_player::open_floating_player,
    floating_player::close_floating_player,
    floating_player::resize_floating_player,
            qishui::qishui_my_playlists,
            qishui::qishui_car_probe,
            qishui::qishui_car_login_start,
            qishui::qishui_car_login_check,
            qishui::qishui_recent_played,
            qishui::qishui_car_playlist_tracks,
            qishui::qishui_recent_probe,
            qishui::qishui_tracks,
            qishui::qishui_url,
            qishui::qishui_audio,
            qishui::qishui_lyric,
            qishui::qishui_auth_identity,
            qishui::qishui_auth_request,
            qishui::qishui_auth_complete,
            qishui::qishui_qr,
            qishui::qishui_qr_check,
            qishui::qishui_status,
            qishui::qishui_logout,
            kugou::kugou_status,
            kugou::kugou_logout
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
