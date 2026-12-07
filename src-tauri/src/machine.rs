use std::sync::Mutex;

#[derive(Clone, Default)]
pub struct Report {
    pub screen: String,
    pub inner: String,
    pub outer: String,
    pub cores: u32,
    pub memory_mb: u64,
    pub heap_mb: u64,
    pub computer: String,
    pub os_name: String,
    pub os_release: String,
    pub os_version: String,
    pub os_edition: String,
    pub browser: String,
    pub user_agent: String,
    pub gpu_vendor: String,
    pub gpu_renderer: String,
    pub locale: String,
    pub language: String,
    pub storage_kb: u64,
    pub storage_usage: u64,
    pub storage_quota: u64,
    pub plugins: u32,
    pub notification: String,
    pub webdriver: bool,
    pub time_origin: f64,
    pub time_zone: String,
}

static REPORT: Mutex<Option<Report>> = Mutex::new(None);

fn text(value: &serde_json::Value, key: &str) -> String {
    value
        .get(key)
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn number(value: &serde_json::Value, key: &str) -> f64 {
    value
        .get(key)
        .and_then(serde_json::Value::as_f64)
        .unwrap_or(0.0)
}

pub fn store(payload: &serde_json::Value) {
    let mut next = Report {
        screen: text(payload, "screen"),
        inner: text(payload, "inner"),
        outer: text(payload, "outer"),
        cores: number(payload, "cores") as u32,
        memory_mb: number(payload, "memoryMb") as u64,
        heap_mb: number(payload, "heapMb") as u64,
        computer: text(payload, "computer"),
        os_name: text(payload, "osName"),
        os_release: text(payload, "osRelease"),
        os_version: text(payload, "osVersion"),
        os_edition: text(payload, "osEdition"),
        browser: text(payload, "browser"),
        user_agent: text(payload, "userAgent"),
        gpu_vendor: text(payload, "gpuVendor"),
        gpu_renderer: text(payload, "gpuRenderer"),
        locale: text(payload, "locale"),
        language: text(payload, "language"),
        storage_kb: number(payload, "storageKb") as u64,
        storage_usage: number(payload, "storageUsage") as u64,
        storage_quota: number(payload, "storageQuota") as u64,
        plugins: number(payload, "plugins") as u32,
        notification: text(payload, "notification"),
        webdriver: payload.get("webdriver").and_then(serde_json::Value::as_bool).unwrap_or(false),
        time_origin: number(payload, "timeOrigin"),
        time_zone: text(payload, "timeZone"),
    };
    if let Ok(mut guard) = REPORT.lock() {
        let previous = guard.clone().unwrap_or_default();
        next.screen = pick(next.screen, previous.screen);
        next.inner = pick(next.inner, previous.inner);
        next.outer = pick(next.outer, previous.outer);
        next.cores = if next.cores == 0 { previous.cores } else { next.cores };
        next.memory_mb = if next.memory_mb == 0 { previous.memory_mb } else { next.memory_mb };
        next.heap_mb = if next.heap_mb == 0 { previous.heap_mb } else { next.heap_mb };
        next.computer = pick(next.computer, previous.computer);
        next.os_name = pick(next.os_name, previous.os_name);
        next.os_release = pick(next.os_release, previous.os_release);
        next.os_version = pick(next.os_version, previous.os_version);
        next.os_edition = pick(next.os_edition, previous.os_edition);
        next.browser = pick(next.browser, previous.browser);
        next.user_agent = pick(next.user_agent, previous.user_agent);
        next.gpu_vendor = pick(next.gpu_vendor, previous.gpu_vendor);
        next.gpu_renderer = pick(next.gpu_renderer, previous.gpu_renderer);
        next.locale = pick(next.locale, previous.locale);
        next.language = pick(next.language, previous.language);
        next.storage_kb = if next.storage_kb == 0 { previous.storage_kb } else { next.storage_kb };
        next.storage_usage = if next.storage_usage == 0 { previous.storage_usage } else { next.storage_usage };
        next.storage_quota = if next.storage_quota == 0 { previous.storage_quota } else { next.storage_quota };
        next.plugins = if next.plugins == 0 { previous.plugins } else { next.plugins };
        next.notification = pick(next.notification, previous.notification);
        next.time_origin = if next.time_origin == 0.0 { previous.time_origin } else { next.time_origin };
        next.time_zone = pick(next.time_zone, previous.time_zone);
        *guard = Some(next);
    }
}

fn pick(value: String, fallback: String) -> String {
    if value.is_empty() {
        fallback
    } else {
        value
    }
}

pub fn report() -> Report {
    let stored = REPORT.lock().ok().and_then(|guard| guard.clone()).unwrap_or_default();
    let mut base = system();
    base.inner = pick(stored.inner, base.inner);
    base.outer = pick(stored.outer, base.outer);
    base.screen = pick(stored.screen, base.screen);
    base.cores = if stored.cores == 0 { base.cores } else { stored.cores };
    base.memory_mb = if stored.memory_mb == 0 { base.memory_mb } else { stored.memory_mb };
    base.heap_mb = if stored.heap_mb == 0 { base.heap_mb } else { stored.heap_mb };
    base.computer = pick(stored.computer, base.computer);
    base.os_name = pick(stored.os_name, base.os_name);
    base.os_release = pick(stored.os_release, base.os_release);
    base.os_version = pick(stored.os_version, base.os_version);
    base.os_edition = pick(stored.os_edition, base.os_edition);
    base.browser = pick(stored.browser, base.browser);
    base.user_agent = pick(stored.user_agent, base.user_agent);
    base.gpu_vendor = pick(stored.gpu_vendor, base.gpu_vendor);
    base.gpu_renderer = pick(stored.gpu_renderer, base.gpu_renderer);
    base.locale = pick(stored.locale, base.locale);
    base.language = pick(stored.language, base.language);
    base.storage_kb = if stored.storage_kb == 0 { base.storage_kb } else { stored.storage_kb };
    base.storage_usage = if stored.storage_usage == 0 { base.storage_usage } else { stored.storage_usage };
    base.storage_quota = if stored.storage_quota == 0 { base.storage_quota } else { stored.storage_quota };
    base.plugins = if stored.plugins == 0 { base.plugins } else { stored.plugins };
    base.notification = pick(stored.notification, base.notification);
    base.time_origin = if stored.time_origin == 0.0 { base.time_origin } else { stored.time_origin };
    base.time_zone = pick(stored.time_zone, base.time_zone);
    base
}

pub fn time_zone() -> String {
    let zone = report().time_zone;
    if zone.is_empty() {
        "Asia/Shanghai".to_string()
    } else {
        zone
    }
}

pub fn os_release() -> String {
    let release = report().os_release;
    if release.is_empty() {
        "10.0.19045".to_string()
    } else {
        release
    }
}

pub fn locale() -> String {
    let value = report().locale;
    if value.is_empty() {
        "zh-CN".to_string()
    } else {
        value
    }
}


pub fn hostname() -> String {
    let value = report().computer;
    if value.is_empty() {
        "MODO-PC".to_string()
    } else {
        value
    }
}



pub fn mac_address() -> String {
    #[cfg(windows)]
    {
        if let Some(value) = windows_mac() {
            return value;
        }
    }
    String::new()
}


pub fn device_model() -> String {
    #[cfg(windows)]
    {
        if let Some(value) = registry_value(
            "HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0",
            "ProcessorNameString",
        ) {
            let trimmed = value.trim().to_string();
            if !trimmed.is_empty() {
                return trimmed;
            }
        }
    }
    hostname()
}


pub fn system_product() -> String {
    #[cfg(windows)]
    {
        for (key, name) in [
            ("HARDWARE\\DESCRIPTION\\System\\BIOS", "SystemProductName"),
            ("HARDWARE\\DESCRIPTION\\System\\BIOS", "BaseBoardProduct"),
        ] {
            if let Some(value) = registry_value(key, name) {
                let trimmed = value.trim().to_string();
                let lower = trimmed.to_ascii_lowercase();
                if !trimmed.is_empty() && !lower.contains("to be filled") && !lower.contains("default string") {
                    return trimmed;
                }
            }
        }
    }
    device_model()
}


pub fn os_display_name() -> String {
    let report = report();
    if report.os_name.to_ascii_lowercase().contains("windows") || cfg!(windows) {
        let generation = match report
            .os_release
            .rsplit('.')
            .next()
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(0)
        {
            value if value >= 22000 => "11",
            _ => "10",
        };
        return format!("Windows {generation}");
    }
    if report.os_name.is_empty() {
        std::env::consts::OS.to_string()
    } else {
        report.os_name
    }
}



pub fn time_zone_offset_seconds() -> i64 {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::SYSTEMTIME;
        use windows_sys::Win32::System::SystemInformation::{GetLocalTime, GetSystemTime};
        let mut local: SYSTEMTIME = unsafe { std::mem::zeroed() };
        let mut utc: SYSTEMTIME = unsafe { std::mem::zeroed() };
        unsafe {
            GetLocalTime(&mut local);
            GetSystemTime(&mut utc);
        }
        return civil_seconds(&local) - civil_seconds(&utc);
    }
    #[cfg(not(windows))]
    {
        0
    }
}

#[cfg(windows)]
fn civil_seconds(time: &windows_sys::Win32::Foundation::SYSTEMTIME) -> i64 {
    let year = i64::from(time.wYear);
    let month = i64::from(time.wMonth);
    let day = i64::from(time.wDay);
    // Howard Hinnant 的 days_from_civil：把公历日期换算成 1970-01-01 起的天数。
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month_shift = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * month_shift + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146097 + day_of_era - 719468;
    days * 86400
        + i64::from(time.wHour) * 3600
        + i64::from(time.wMinute) * 60
        + i64::from(time.wSecond)
}


pub fn user_agent(fallback: &str) -> String {
    let value = report().user_agent;
    if value.is_empty() {
        fallback.to_string()
    } else {
        value
    }
}



pub fn device_seed() -> u64 {
    let material = device_material();
    if material.is_empty() {
        return 0;
    }
    let digest = md5_bytes(&material);
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(&digest[..8]);
    u64::from_be_bytes(bytes)
}


pub fn device_uuid() -> String {
    let material = device_material();
    if material.is_empty() {
        return String::new();
    }
    let mut bytes = md5_bytes(&material);
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}


fn device_material() -> String {
    let material = format!(
        "{}|{}|{}|{}",
        serial(),
        hostname(),
        mac_address(),
        system_product()
    );
    if material.trim_matches('|').is_empty() {
        String::new()
    } else {
        material
    }
}

fn md5_bytes(text: &str) -> [u8; 16] {
    use md5::{Digest, Md5};
    let digest = Md5::digest(text.as_bytes());
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest);
    bytes
}



pub fn device_hex(length: usize) -> String {
    use rand::Rng as _;
    let material = device_material();
    if material.is_empty() {
        let mut bytes = vec![0u8; (length + 1) / 2];
        rand::thread_rng().fill(&mut bytes[..]);
        let mut text: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        text.truncate(length);
        return text;
    }
    let mut out = String::with_capacity(length + 32);
    let mut round = 0u32;
    while out.len() < length {
        for byte in md5_bytes(&format!("{material}#{round}")) {
            out.push_str(&format!("{byte:02x}"));
        }
        round += 1;
    }
    out.truncate(length);
    out
}


pub fn device_digits(length: usize) -> String {
    use rand::Rng as _;
    if device_material().is_empty() {
        return (0..length)
            .map(|_| char::from(b'0' + rand::thread_rng().gen_range(0..10)))
            .collect();
    }
    device_hex(length * 2)
        .chars()
        .take(length)
        .map(|character| {
            let value = character.to_digit(16).unwrap_or(0) % 10;
            char::from(b'0' + value as u8)
        })
        .collect()
}

pub fn serial() -> String {
    #[cfg(windows)]
    {
        for (key, name) in [
            ("HARDWARE\\DESCRIPTION\\System\\BIOS", "SystemSerialNumber"),
            ("HARDWARE\\DESCRIPTION\\System\\BIOS", "BaseBoardSerialNumber"),
        ] {
            if let Some(value) = registry_value(key, name) {
                let trimmed = value.trim().to_string();
                let lower = trimmed.to_ascii_lowercase();
                if !trimmed.is_empty()
                    && !lower.contains("to be filled")
                    && !lower.contains("default string")
                    && !lower.contains("none")
                {
                    return trimmed;
                }
            }
        }
    }
    String::new()
}

pub fn resolution() -> String {
    let report = report();
    if report.screen.is_empty() {
        "1920x1080".to_string()
    } else {
        report.screen
    }
}

const OSVER_FALLBACK: &str = "Microsoft-Windows-10-Professional-build-19045-64bit";

pub fn osver() -> String {
    let report = report();
    if report.os_release.is_empty() {
        return OSVER_FALLBACK.to_string();
    }
    let build = report
        .os_release
        .rsplit('.')
        .next()
        .filter(|value| !value.is_empty())
        .unwrap_or("19045")
        .to_string();
    let generation = match build.parse::<u32>() {
        Ok(value) if value >= 22000 => "11",
        _ => "10",
    };
    let edition = if report.os_edition.is_empty() {
        "Professional".to_string()
    } else {
        report.os_edition
    };
    format!("Microsoft-Windows-{generation}-{edition}-build-{build}-64bit")
}

fn reversed_now() -> String {
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_millis())
        .unwrap_or(0);
    millis.to_string().chars().rev().collect()
}

fn xor_hex(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 2);
    for byte in text.as_bytes() {
        out.push_str(&format!("{:02x}", byte ^ 0x05));
    }
    out
}

fn pair(value: &str) -> Option<(u32, u32)> {
    let (left, right) = value.split_once(['x', 'X'])?;
    Some((left.trim().parse().ok()?, right.trim().parse().ok()?))
}

pub fn source_info() -> String {
    let report = report();
    let (screen_w, screen_h) = pair(&report.screen).unwrap_or((1920, 1080));
    let (inner_w, inner_h) = pair(&report.inner).unwrap_or((screen_w, screen_h));
    let (outer_w, outer_h) = pair(&report.outer).unwrap_or((inner_w, inner_h));
    let payload = serde_json::json!({
        "hardwareConcurrency": report.cores,
        "webdriver": report.webdriver,
        "chromedriver": false,
        "shelldriver": false,
        "plugins": report.plugins,
        "permissions": [{ "name": "notifications", "state": report.notification }],
        "innerHeight": inner_h,
        "innerWidth": inner_w,
        "outerHeight": outer_h,
        "outerWidth": outer_w,
        "stoargeStatus": {
            "indexedDB": { "idb": "object", "open": "function", "indexedDB": "object", "IDBKeyRange": "function", "openDatabase": "undefined", "isSafari": false, "hasFetch": false },
            "localStorage": { "isSupportLStorage": true, "size": report.storage_kb, "write": true },
            "storageQuotaStatus": {
                "usage": report.storage_usage,
                "quota": report.storage_quota,
                "isPrivate": report.storage_quota > 0 && report.storage_quota < 120000000u64
            }
        },
        "webgl": { "vendor": report.gpu_vendor, "renderer": report.gpu_renderer },
        "notificationPermission": report.notification,
        "performance": {
            "timeOrigin": report.time_origin,
            "usedJSHeapSize": if report.heap_mb == 0 {
                serde_json::json!("unsupport")
            } else {
                serde_json::json!((report.heap_mb as f64 * 1048576.0) as u64)
            },
            "navigationTiming": {
                "decodedBodySize": 2194,
                "entryType": "navigation",
                "initiatorType": "navigation",
                "name": "app://resources/main.asar/main.html",
                "renderBlockingStatus": "non-blocking",
                "serverTiming": "",
                "guleStart": "none",
                "guleDuration": "none"
            }
        },
        "request_host": "resources",
        "request_pathname": "/main.asar/main.html",
        "browser": { "t": reversed_now(), "bit_protocol": "false", "bit_helper": false }
    });
    xor_hex(&payload.to_string())
}

fn system() -> Report {
    let computer = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "MODO-PC".to_string());
    let locale = std::env::var("LANG").unwrap_or_else(|_| "zh-CN".to_string());
    let mut report = Report {
        computer,
        os_name: std::env::consts::OS.to_string(),
        locale: locale.clone(),
        language: locale,
        cores: std::thread::available_parallelism().map(|value| value.get() as u32).unwrap_or(1),
        screen: "1920x1080".to_string(),
        inner: "1100x720".to_string(),
        outer: "1100x720".to_string(),
        notification: "granted".to_string(),
        browser: String::new(),
        ..Report::default()
    };
    #[cfg(windows)]
    {
        if let Some((width, height)) = windows_screen() {
            report.screen = format!("{width}x{height}");
        }
        if let Some(memory) = windows_memory_mb() {
            report.memory_mb = memory;
        }
        if let Some(build) = registry_value(
            "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion",
            "CurrentBuildNumber",
        )
        .or_else(|| registry_value("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion", "CurrentBuild"))
        {
            report.os_release = format!("10.0.{build}");
        }
        if let Some(edition) = registry_value("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion", "EditionID") {
            report.os_edition = edition;
        }
        report.os_name = "Windows".to_string();
    }
    report
}

#[cfg(windows)]
fn windows_screen() -> Option<(i32, i32)> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
    let width = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let height = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    if width > 0 && height > 0 {
        Some((width, height))
    } else {
        None
    }
}

#[cfg(windows)]
fn windows_memory_mb() -> Option<u64> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    if unsafe { GlobalMemoryStatusEx(&mut status) } != 0 {
        Some(status.ullTotalPhys / 1024 / 1024)
    } else {
        None
    }
}

#[cfg(windows)]
fn windows_mac() -> Option<String> {
    use windows_sys::Win32::NetworkManagement::IpHelper::{GetAdaptersInfo, IP_ADAPTER_INFO};
    let mut size: u32 = 0;
    unsafe {
        GetAdaptersInfo(std::ptr::null_mut(), &mut size);
    }
    if size == 0 {
        return None;
    }
    let mut buffer = vec![0u8; size as usize];
    if unsafe { GetAdaptersInfo(buffer.as_mut_ptr() as *mut IP_ADAPTER_INFO, &mut size) } != 0 {
        return None;
    }
    let mut adapter = buffer.as_ptr() as *const IP_ADAPTER_INFO;
    while !adapter.is_null() {
        let info = unsafe { &*adapter };
        // 只接受 6 字节、非全零的物理网卡，跳过环回（Type 24）与隧道/虚拟空地址。
        if info.AddressLength == 6 && info.Type != 24 {
            let octets = &info.Address[..6];
            if octets.iter().any(|byte| *byte != 0) {
                return Some(
                    octets
                        .iter()
                        .map(|byte| format!("{byte:02X}"))
                        .collect::<Vec<_>>()
                        .join(":"),
                );
            }
        }
        adapter = info.Next;
    }
    None
}

#[cfg(windows)]
fn registry_value(subkey: &str, name: &str) -> Option<String> {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE,
    };
    let path: Vec<u16> = subkey.encode_utf16().chain([0]).collect();
    let key: Vec<u16> = name.encode_utf16().chain([0]).collect();
    unsafe {
        let mut handle: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, path.as_ptr(), 0, KEY_QUERY_VALUE, &mut handle) != 0 {
            return None;
        }
        let mut kind = 0u32;
        let mut size = 0u32;
        let mut result = None;
        if RegQueryValueExW(handle, key.as_ptr(), std::ptr::null_mut(), &mut kind, std::ptr::null_mut(), &mut size) == 0
            && size > 0
        {
            let mut buffer = vec![0u8; size as usize];
            if RegQueryValueExW(handle, key.as_ptr(), std::ptr::null_mut(), &mut kind, buffer.as_mut_ptr(), &mut size) == 0 {
                result = match kind {
                    4 => buffer
                        .get(..4)
                        .map(|slice| u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]).to_string()),
                    _ => {
                        let wide: Vec<u16> = buffer
                            .chunks_exact(2)
                            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                            .collect();
                        Some(String::from_utf16_lossy(&wide).trim_end_matches('\0').to_string())
                    }
                };
            }
        }
        RegCloseKey(handle);
        result
    }
}
