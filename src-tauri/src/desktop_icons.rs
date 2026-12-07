#![allow(unsafe_op_in_unsafe_fn)]

use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::sleep;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BitBlt, ClientToScreen, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC,
    ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HGDIOBJ,
    SRCCOPY,
};
use windows_sys::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{
    VirtualAllocEx, VirtualFreeEx, MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_OPERATION,
    PROCESS_VM_READ, PROCESS_VM_WRITE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, FindWindowExW, FindWindowW,
    GetSystemMetrics, GetWindowThreadProcessId, PeekMessageW, RegisterClassW, SendMessageW,
    ShowWindow, UpdateLayeredWindow, MSG, PM_REMOVE, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA,
    WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, WS_POPUP, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
    SM_YVIRTUALSCREEN,
};
use windows_sys::Win32::Graphics::Gdi::{AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION};

const LVM_GETITEMCOUNT: u32 = 0x1004;
const LVM_GETITEMRECT: u32 = 0x100E;
const LVM_SETITEMPOSITION: u32 = 0x100F;
const LVIR_BOUNDS: i32 = 0;

pub static ACTIVE: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

struct IconShot {
    index: i32,
    client_x: i32,
    client_y: i32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    source: *mut c_void,
    bitmap: *mut c_void,
    bits: *mut u8,
}

impl Drop for IconShot {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.bitmap as HGDIOBJ);
            DeleteDC(self.source);
        }
    }
}

struct RestoreList(HWND);

impl Drop for RestoreList {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { ShowWindow(self.0, SW_SHOWNOACTIVATE) };
        }
    }
}

fn find_listview() -> HWND {
    unsafe {
        let progman = FindWindowW(windows_sys::w!("Progman"), null());
        if !progman.is_null() {
            let view = FindWindowExW(
                progman,
                null_mut(),
                windows_sys::w!("SHELLDLL_DefView"),
                null(),
            );
            if !view.is_null() {
                let list = FindWindowExW(
                    view,
                    null_mut(),
                    windows_sys::w!("SysListView32"),
                    null(),
                );
                if !list.is_null() {
                    return list;
                }
            }
        }
        let mut worker = null_mut();
        loop {
            worker = FindWindowExW(
                null_mut(),
                worker,
                windows_sys::w!("WorkerW"),
                null(),
            );
            if worker.is_null() {
                break;
            }
            let view = FindWindowExW(
                worker,
                null_mut(),
                windows_sys::w!("SHELLDLL_DefView"),
                null(),
            );
            if view.is_null() {
                continue;
            }
            let list = FindWindowExW(
                view,
                null_mut(),
                windows_sys::w!("SysListView32"),
                null(),
            );
            if !list.is_null() {
                return list;
            }
        }
        null_mut()
    }
}

unsafe fn create_dib(
    screen: *mut c_void,
    width: i32,
    height: i32,
) -> (*mut c_void, *mut c_void, *mut u8) {
    let dc = CreateCompatibleDC(screen);
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        },
        bmiColors: [Default::default(); 1],
    };
    let mut bits: *mut c_void = null_mut();
    let bitmap = CreateDIBSection(dc, &mut info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    SelectObject(dc, bitmap);
    (dc, bitmap, bits as *mut u8)
}

unsafe fn strip_wallpaper(shot: &mut IconShot, screen: *mut c_void) {
    let (dc, bitmap, bits) = create_dib(screen, shot.width, shot.height);
    BitBlt(
        dc,
        0,
        0,
        shot.width,
        shot.height,
        screen,
        shot.x,
        shot.y,
        SRCCOPY,
    );
    let length = (shot.width * shot.height) as usize;
    let source = std::slice::from_raw_parts_mut(shot.bits, length * 4);
    let background = std::slice::from_raw_parts(bits, length * 4);
    for index in 0..length {
        let offset = index * 4;
        let diff = (source[offset] as i32 - background[offset] as i32).abs()
            + (source[offset + 1] as i32 - background[offset + 1] as i32).abs()
            + (source[offset + 2] as i32 - background[offset + 2] as i32).abs();
        if diff > 24 {
            source[offset + 3] = 255;
        } else {
            source[offset] = 0;
            source[offset + 1] = 0;
            source[offset + 2] = 0;
            source[offset + 3] = 0;
        }
    }
    DeleteObject(bitmap as HGDIOBJ);
    DeleteDC(dc);
}

unsafe fn icon_shots(list: HWND, screen: *mut c_void) -> Vec<IconShot> {
    let mut pid = 0u32;
    GetWindowThreadProcessId(list, &mut pid);
    if pid == 0 || pid == GetCurrentProcessId() {
        return Vec::new();
    }
    let process = OpenProcess(
        PROCESS_VM_OPERATION | PROCESS_VM_READ | PROCESS_VM_WRITE | PROCESS_QUERY_INFORMATION,
        0,
        pid,
    );
    if process.is_null() {
        return Vec::new();
    }
    let size = std::mem::size_of::<RECT>();
    let remote = VirtualAllocEx(
        process,
        null_mut(),
        size,
        MEM_COMMIT | MEM_RESERVE,
        PAGE_READWRITE,
    );
    if remote.is_null() {
        CloseHandle(process);
        return Vec::new();
    }

    let count = SendMessageW(list, LVM_GETITEMCOUNT, 0, 0) as i32;
    let mut origin = POINT { x: 0, y: 0 };
    ClientToScreen(list, &mut origin);
    let mut shots = Vec::new();
    for index in 0..count {
        let mut rect = RECT {
            left: LVIR_BOUNDS,
            top: 0,
            right: 0,
            bottom: 0,
        };
        let mut written = 0usize;
        let _ = WriteProcessMemory(
            process,
            remote,
            &rect as *const RECT as *const c_void,
            size,
            &mut written,
        );
        SendMessageW(list, LVM_GETITEMRECT, index as usize, remote as isize);
        let mut read = 0usize;
        let _ = ReadProcessMemory(
            process,
            remote,
            &mut rect as *mut RECT as *mut c_void,
            size,
            &mut read,
        );
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        if width <= 0 || height <= 0 || width > 400 || height > 400 {
            continue;
        }
        let x = origin.x + rect.left;
        let y = origin.y + rect.top;
        let (source, bitmap, bits) = create_dib(screen, width, height);
        BitBlt(source, 0, 0, width, height, screen, x, y, SRCCOPY);
        shots.push(IconShot {
            index,
            client_x: rect.left,
            client_y: rect.top,
            x,
            y,
            width,
            height,
            source,
            bitmap,
            bits,
        });
    }

    VirtualFreeEx(process, remote, 0, MEM_RELEASE);
    CloseHandle(process);
    shots
}

unsafe fn pump() {
    let mut msg = std::mem::zeroed::<MSG>();
    while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
        DispatchMessageW(&msg);
    }
}

pub fn animate() {
    unsafe {
        let class = windows_sys::w!("ModoDesktopIconDemo");
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class,
        };
        RegisterClassW(&wc);

        sleep(Duration::from_millis(200));

        let left = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let top = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let width = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1);
        let height = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1);

        let overlay = CreateWindowExW(
            WS_EX_LAYERED
                | WS_EX_TRANSPARENT
                | WS_EX_NOACTIVATE
                | WS_EX_TOOLWINDOW
                | WS_EX_TOPMOST,
            class,
            windows_sys::w!("Modo Icon Demo"),
            WS_POPUP,
            left,
            top,
            width,
            height,
            null_mut(),
            null_mut(),
            instance,
            null_mut(),
        );
        if overlay.is_null() {
            return;
        }

        let list = RestoreList(find_listview());
        if list.0.is_null() {
            windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(overlay);
            return;
        }

        let screen = GetDC(null_mut());
        ShowWindow(list.0, SW_SHOWNOACTIVATE);
        sleep(Duration::from_millis(80));
        let mut shots = icon_shots(list.0, screen);
        if shots.is_empty() {
            ReleaseDC(null_mut(), screen);
            windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(overlay);
            return;
        }
        ShowWindow(list.0, SW_HIDE);
        sleep(Duration::from_millis(80));
        for shot in &mut shots {
            strip_wallpaper(shot, screen);
        }

        let target = CreateCompatibleDC(screen);
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [Default::default(); 1],
        };
        let mut bits: *mut c_void = null_mut();
        let target_bitmap =
            CreateDIBSection(target, &mut info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        SelectObject(target, target_bitmap);

        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let point = POINT { x: left, y: top };
        let size = windows_sys::Win32::Foundation::SIZE {
            cx: width,
            cy: height,
        };
        let src = POINT { x: 0, y: 0 };

        ShowWindow(overlay, SW_SHOWNOACTIVATE);
        UpdateLayeredWindow(
            overlay,
            screen,
            &point,
            &size,
            target,
            &src,
            0,
            &blend,
            ULW_ALPHA,
        );

        let start = Instant::now();
        let buffer =
            std::slice::from_raw_parts_mut(bits as *mut u8, (width * height * 4) as usize);
        while ACTIVE.load(Ordering::Acquire) {
            let phase = (start.elapsed().as_secs_f32() * 2.5) % 1.3;
            let curve = (phase * std::f32::consts::PI).sin();
            buffer.fill(0);
            for shot in &shots {
                let inset = (shot.height as f32 * 0.45 * curve) as i32;
                let dest_y = shot.y + inset;
                let dest_h = shot.height - inset;
                if dest_h <= 0 {
                    continue;
                }
                let source = std::slice::from_raw_parts(
                    shot.bits,
                    (shot.width * shot.height * 4) as usize,
                );
                for dy in 0..dest_h {
                    let sy = dy * shot.height / dest_h;
                    for dx in 0..shot.width {
                        let source_offset = ((sy * shot.width + dx) * 4) as usize;
                        if source[source_offset + 3] == 0 {
                            continue;
                        }
                        let px = shot.x - left + dx;
                        let py = dest_y - top + dy;
                        if px < 0 || py < 0 || px >= width || py >= height {
                            continue;
                        }
                        let target_offset = ((py * width + px) * 4) as usize;
                        buffer[target_offset] = source[source_offset];
                        buffer[target_offset + 1] = source[source_offset + 1];
                        buffer[target_offset + 2] = source[source_offset + 2];
                        buffer[target_offset + 3] = 255;
                    }
                }
            }
            UpdateLayeredWindow(
                overlay,
                screen,
                &point,
                &size,
                target,
                &src,
                0,
                &blend,
                ULW_ALPHA,
            );
            pump();
            sleep(Duration::from_millis(16));
        }

        for shot in &shots {
            let x = shot.client_x & 0xffff;
            let y = shot.client_y & 0xffff;
            let position = ((y as isize) << 16) | x as isize;
            SendMessageW(
                list.0,
                LVM_SETITEMPOSITION,
                shot.index as usize,
                position,
            );
        }
        drop(shots);
        DeleteObject(target_bitmap as HGDIOBJ);
        DeleteDC(target);
        ReleaseDC(null_mut(), screen);
        windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(overlay);
        ACTIVE.store(false, Ordering::Release);
    }
}
