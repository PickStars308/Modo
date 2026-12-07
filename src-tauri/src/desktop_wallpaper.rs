use std::ptr::null_mut;
use tauri::{window::Color, AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, POINT},
    Graphics::Gdi::MapWindowPoints,
    UI::WindowsAndMessaging::{
        EnumWindows, FindWindowExW, GetParent, GetWindowLongPtrW, SendMessageTimeoutW,
        SetLayeredWindowAttributes, SetParent, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE,
        GWL_STYLE, HWND_BOTTOM, LWA_ALPHA, SMTO_ABORTIFHUNG, SWP_FRAMECHANGED, SWP_NOACTIVATE,
        SWP_SHOWWINDOW, WS_CAPTION, WS_CHILD, WS_EX_APPWINDOW, WS_EX_CLIENTEDGE, WS_EX_DLGMODALFRAME,
        WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_STATICEDGE,
        WS_EX_TOOLWINDOW, WS_EX_WINDOWEDGE, WS_POPUP, WS_THICKFRAME,
    },
};
use windows_sys::core::w;

const WALLPAPER_LABEL: &str = "desktop-wallpaper";

struct DesktopLayer {
    parent: HWND,
    after: HWND,
    layered: bool,
}

unsafe extern "system" fn find_worker(window: HWND, result: LPARAM) -> i32 {
    unsafe {
        let icons = FindWindowExW(window, null_mut(), w!("SHELLDLL_DefView"), null_mut());
        if icons.is_null() {
            return 1;
        }
        let worker = FindWindowExW(null_mut(), window, w!("WorkerW"), null_mut());
        if !worker.is_null() {
            *(result as *mut HWND) = worker;
            return 0;
        }
    }
    1
}

fn desktop_layer() -> Result<DesktopLayer, String> {
    unsafe {
        let progman = FindWindowExW(null_mut(), null_mut(), w!("Progman"), null_mut());
        if progman.is_null() {
            return Err("找不到 Windows 桌面，请确认资源管理器正在运行。".into());
        }
        // Explorer exposes two desktop layouts. Ask it to prepare the layer behind the icons.
        SendMessageTimeoutW(progman, 0x052c, 0xD, 1, SMTO_ABORTIFHUNG, 1000, null_mut());
        let raised = GetWindowLongPtrW(progman, GWL_EXSTYLE) as u32 & WS_EX_NOREDIRECTIONBITMAP != 0;
        if raised {
            let icons = FindWindowExW(progman, null_mut(), w!("SHELLDLL_DefView"), null_mut());
            let worker = FindWindowExW(progman, null_mut(), w!("WorkerW"), null_mut());
            if !icons.is_null() && !worker.is_null() {
                return Ok(DesktopLayer { parent: progman, after: icons, layered: true });
            }
        }

        let mut worker: HWND = null_mut();
        EnumWindows(Some(find_worker), &mut worker as *mut HWND as LPARAM);
        if worker.is_null() && !raised {
            SendMessageTimeoutW(progman, 0x052c, 0, 0, SMTO_ABORTIFHUNG, 1000, null_mut());
            EnumWindows(Some(find_worker), &mut worker as *mut HWND as LPARAM);
        }
        if worker.is_null() {
            return Err("Windows 没有提供可用的壁纸层。".into());
        }
        Ok(DesktopLayer { parent: worker, after: HWND_BOTTOM, layered: false })
    }
}

pub async fn start_wallpaper(app: AppHandle) -> Result<(), String> {
    if app.get_webview_window(WALLPAPER_LABEL).is_some() {
        return Ok(());
    }

    let main = app.get_webview_window("main").ok_or("找不到播放器窗口。")?;
    let monitor = main.current_monitor().map_err(|error| error.to_string())?
        .or(main.primary_monitor().map_err(|error| error.to_string())?)
        .ok_or("找不到当前显示器。")?;
    let position = monitor.position();
    let size = monitor.size();
    let scale = monitor.scale_factor();
    let layer = desktop_layer()?;
    let wallpaper = WebviewWindowBuilder::new(&app, WALLPAPER_LABEL, WebviewUrl::App("index.html".into()))
        .initialization_script("window.__MODO_WALLPAPER__ = true;")
        .title("MODO Wallpaper")
        .decorations(false)
        .shadow(false)
        .background_color(Color(11, 11, 13, 255))
        .inner_size(f64::from(size.width) / scale, f64::from(size.height) / scale)
        .resizable(false)
        .focusable(false)
        .skip_taskbar(true)
        .visible(false)
        .build()
        .map_err(|error| error.to_string())?;

    let attached = (|| -> Result<(), String> {
        let window = wallpaper.hwnd().map_err(|error| error.to_string())?.0;
        unsafe {
            let style = GetWindowLongPtrW(window, GWL_STYLE) as u32;
            let framed = WS_POPUP | WS_CAPTION | WS_THICKFRAME;
            SetWindowLongPtrW(window, GWL_STYLE, ((style & !framed) | WS_CHILD) as isize);
            let extended = GetWindowLongPtrW(window, GWL_EXSTYLE) as u32;
            let extended_frame = WS_EX_APPWINDOW | WS_EX_CLIENTEDGE | WS_EX_WINDOWEDGE
                | WS_EX_STATICEDGE | WS_EX_DLGMODALFRAME;
            let mut extended = (extended & !extended_frame) | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
            if layer.layered {
                extended |= WS_EX_LAYERED;
            }
            SetWindowLongPtrW(window, GWL_EXSTYLE, extended as isize);
            if layer.layered && SetLayeredWindowAttributes(window, 0, 255, LWA_ALPHA) == 0 {
                return Err("无法初始化 Windows 壁纸窗口。".into());
            }
            SetParent(window, layer.parent);
            if GetParent(window) != layer.parent {
                return Err("无法将画面放到桌面图标后面。".into());
            }
            let mut origin = POINT { x: position.x, y: position.y };
            MapWindowPoints(null_mut(), layer.parent, &mut origin, 1);
            if SetWindowPos(window, layer.after, origin.x, origin.y, size.width as i32,
                size.height as i32, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED) == 0 {
                return Err("无法调整动态壁纸的位置。".into());
            }
        }
        Ok(())
    })();
    if attached.is_err() {
        let _ = wallpaper.destroy();
    }
    attached
}

pub fn stop_wallpaper(app: AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window(WALLPAPER_LABEL) {
        window.destroy().map_err(|error| error.to_string())?;
    }
    Ok(())
}
