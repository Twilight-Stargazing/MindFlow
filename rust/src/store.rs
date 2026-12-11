// Cài đặt người dùng: settings.json, hằng số, wv_args. Port từ main.py.
use serde_json::{json, Map, Value};

use crate::paths;

pub const APP: &str = "MindFlow";
pub const EXT: &str = ".mmap";
pub const KEEP: usize = 30;

pub const OP_KEYS: [&str; 5] = ["fx", "gpu", "rp", "low", "hist"];

/// Cài đặt mặc định (khớp DEFAULTS trong main.py).
pub fn defaults() -> Map<String, Value> {
    let mut op = Map::new();
    for k in OP_KEYS {
        op.insert(k.to_string(), Value::Bool(false));
    }
    let mut m = Map::new();
    m.insert("theme".into(), json!("system"));
    m.insert("bg1".into(), Value::Null);
    m.insert("bg2".into(), Value::Null);
    m.insert("recent".into(), json!([]));
    m.insert("auto_update".into(), json!(true));
    m.insert("skip_version".into(), Value::Null);
    m.insert("autosave".into(), json!(true));
    m.insert("sync_dir".into(), Value::Null);
    m.insert("ram".into(), json!(false));
    m.insert("op".into(), Value::Object(op));
    m
}

/// Đọc settings.json; file hỏng/không có thì trả mặc định.
pub fn load_settings() -> Map<String, Value> {
    let mut s = defaults();
    if let Ok(text) = std::fs::read_to_string(paths::settings_file()) {
        if let Ok(Value::Object(parsed)) = serde_json::from_str::<Value>(&text) {
            for (k, v) in parsed {
                if s.contains_key(&k) {
                    s.insert(k, v);
                }
            }
        }
    }
    s
}

pub fn save_settings(s: &Map<String, Value>) -> std::io::Result<()> {
    let dir = paths::data_dir();
    std::fs::create_dir_all(&dir)?;
    let text = serde_json::to_string_pretty(s).unwrap_or_else(|_| "{}".into());
    std::fs::write(paths::settings_file(), text)
}

/// Đổi tên file an toàn (bỏ ký tự cấm), tối đa 80 ký tự.
pub fn safe_name(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\r' | '\n') {
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    let trimmed = out.trim();
    let cut: String = trimmed.chars().take(80).collect();
    if cut.is_empty() {
        "So do".into()
    } else {
        cut
    }
}

/// Cờ WebView2 cho app offline (khớp wv_args trong main.py).
pub fn wv_args(s: &Map<String, Value>) -> String {
    let mut a = vec![
        "--disable-background-networking",
        "--disable-breakpad",
        "--disable-domain-reliability",
        "--no-pings",
    ];
    let op = s.get("op").and_then(|v| v.as_object());
    if s.get("ram").and_then(|v| v.as_bool()).unwrap_or(false) {
        let mut extra: Vec<&str> = Vec::new();
        if let Some(op) = op {
            if op.get("gpu").and_then(|v| v.as_bool()).unwrap_or(false) {
                extra.push("--disable-gpu");
            }
            if op.get("rp").and_then(|v| v.as_bool()).unwrap_or(false) {
                extra.push("--renderer-process-limit=1");
            }
            if op.get("low").and_then(|v| v.as_bool()).unwrap_or(false) {
                extra.push("--enable-low-end-device-mode");
            }
        }
        a.extend(extra);
    }
    a.join(" ")
}

/// Windows đang dùng theme tối cho app? (AppsUseLightTheme == 0)
pub fn system_dark() -> bool {
    #[cfg(windows)]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;

        #[link(name = "advapi32")]
        extern "system" {
            fn RegGetValueW(
                hkey: isize,
                subkey: *const u16,
                value: *const u16,
                flags: u32,
                ptype: *mut u32,
                pdata: *mut std::ffi::c_void,
                pcb: *mut u32,
            ) -> i32;
        }
        const HKEY_CURRENT_USER: isize = 0x8000_0001u32 as isize;
        const RRF_RT_REG_DWORD: u32 = 0x10;
        fn wide(s: &str) -> Vec<u16> {
            OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
        }
        let sub = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
        let val = wide("AppsUseLightTheme");
        let mut data: u32 = 1;
        let mut size: u32 = 4;
        let rc = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                sub.as_ptr(),
                val.as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                &mut data as *mut u32 as *mut std::ffi::c_void,
                &mut size,
            )
        };
        return rc == 0 && data == 0;
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Theme tối hiệu dụng từ settings (khớp is_dark trong main.py).
pub fn is_dark(s: &Map<String, Value>) -> bool {
    match s.get("theme").and_then(|v| v.as_str()) {
        Some("dark") => true,
        Some("system") => system_dark(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_name_removes_forbidden() {
        assert_eq!(safe_name("a/b:c?"), "a b c");
        assert_eq!(safe_name("///"), "So do");
    }

    #[test]
    fn wv_args_static_flags_always_on() {
        let s = defaults();
        assert!(wv_args(&s).contains("--no-pings"));
    }

    #[test]
    fn wv_args_child_only_when_ram_on() {
        let mut s = defaults();
        s.insert("ram".into(), json!(false));
        let op = json!({"gpu": true});
        s.insert("op".into(), op);
        assert!(!wv_args(&s).contains("--disable-gpu"));

        s.insert("ram".into(), json!(true));
        assert!(wv_args(&s).contains("--disable-gpu"));
        assert!(!wv_args(&s).contains("--renderer-process-limit=1"));
    }

    #[test]
    fn settings_roundtrip_and_corrupt() {
        // Dùng thư mục tạm qua biến môi trường để không đụng dữ liệu thật.
        let _g = crate::paths::test_env_lock();
        let dir = std::env::temp_dir().join(format!("mf_set_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("APPDATA", &dir);
        let mut s = load_settings();
        assert_eq!(s["theme"], json!("system"));
        s.insert("theme".into(), json!("dark"));
        s.insert("bg1".into(), json!("#112233"));
        s.insert("recent".into(), json!(["a.mmap"]));
        save_settings(&s).unwrap();
        let again = load_settings();
        assert_eq!(again["theme"], json!("dark"));
        assert_eq!(again["bg1"], json!("#112233"));
        assert_eq!(again["bg2"], serde_json::Value::Null);
        std::fs::write(paths::settings_file(), "hỏng").unwrap();
        assert_eq!(load_settings()["theme"], json!("system"));
        std::fs::remove_dir_all(&dir).ok();
    }
}
