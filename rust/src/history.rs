// Lịch sử phiên bản + thư mục đồng bộ. Port từ main.py.
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};
use sha1::{Digest, Sha1};

use crate::paths;
use crate::store::{APP, EXT, KEEP};

/// Thư mục lịch sử riêng cho mỗi đường dẫn file (sha1 normcase path, 10 ký tự).
pub fn hist_dir(path: &str) -> PathBuf {
    let key = normcase(&std::fs::canonicalize(path).map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|_| abspath(path)));
    let mut h = Sha1::new();
    h.update(key.as_bytes());
    let digest = h.finalize();
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    paths::history_dir().join(&hex[..10])
}

fn normcase(s: &str) -> String {
    s.replace('/', "\\").to_lowercase()
}

fn abspath(p: &str) -> String {
    let path = Path::new(p);
    if path.is_absolute() {
        p.to_string()
    } else {
        std::env::current_dir()
            .map(|d| d.join(p))
            .unwrap_or_else(|_| path.to_path_buf())
            .to_string_lossy()
            .into_owned()
    }
}

fn now_ns() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
}

/// Thêm một bản chụp lịch sử. Trùng bản mới nhất thì bỏ; auto (force=false) tối đa 1 bản/phút.
pub fn snapshot(path: &str, text: &str, force: bool) {
    let d = hist_dir(path);
    let _ = std::fs::create_dir_all(&d);

    let mut files: Vec<PathBuf> = list_mmap(&d);
    files.sort();
    let last = files.last().cloned();
    if let Some(l) = &last {
        if std::fs::read_to_string(l).ok().as_deref() == Some(text) {
            return;
        }
        if !force {
            if let Some(stem) = l.file_stem().and_then(|s| s.to_str()) {
                if let Ok(ts) = stem.parse::<u128>() {
                    let secs = (now_ns().saturating_sub(ts)) / 1_000_000_000;
                    if secs < 60 {
                        return;
                    }
                }
            }
        }
    }
    // Đảm bảo tên file (mốc thời gian ns) không trùng: vài lần gọi liền nhau
    // có thể cho cùng mốc thời gian trên Windows -> tăng dần tới khi trống.
    let mut ts = now_ns();
    let mut f = d.join(format!("{ts}.mmap"));
    while f.exists() {
        ts += 1;
        f = d.join(format!("{ts}.mmap"));
    }
    if std::fs::write(&f, text).is_err() {
        return;
    }
    let mut all: Vec<PathBuf> = list_mmap(&d);
    all.sort();
    if all.len() > KEEP {
        for old in &all[..all.len() - KEEP] {
            let _ = std::fs::remove_file(old);
        }
    }
}

pub fn snap_disk(path: &str) {
    if let Ok(text) = std::fs::read_to_string(path) {
        snapshot(path, &text, true);
    }
}

fn list_mmap(d: &Path) -> Vec<PathBuf> {
    match std::fs::read_dir(d) {
        Ok(rd) => rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().map(|e| e == "mmap").unwrap_or(false))
            .collect(),
        Err(_) => Vec::new(),
    }
}

pub fn history(path: &str) -> Vec<Value> {
    let mut out: Vec<Value> = list_mmap(&hist_dir(path))
        .into_iter()
        .filter_map(|f| {
            let name = f.file_name()?.to_string_lossy().into_owned();
            let stem: f64 = f.file_stem()?.to_string_lossy().parse().ok()?;
            let size = std::fs::metadata(&f).ok()?.len();
            Some(json!({"name": name, "time": stem / 1_000_000_000.0, "size": size}))
        })
        .collect();
    out.sort_by(|a, b| {
        let ta = a["time"].as_f64().unwrap_or(0.0);
        let tb = b["time"].as_f64().unwrap_or(0.0);
        tb.partial_cmp(&ta).unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

/// Tìm thư mục OneDrive / Google Drive -> <thư mục>\MindFlow.
pub fn detect_sync_dir() -> Option<String> {
    let home = dirs::home_dir()?;
    let mut cands: Vec<String> = Vec::new();
    for k in ["OneDriveConsumer", "OneDrive", "OneDriveCommercial"] {
        if let Ok(v) = std::env::var(k) {
            if !v.is_empty() {
                cands.push(v);
            }
        }
    }
    for n in ["OneDrive", "Google Drive", "My Drive"] {
        cands.push(home.join(n).to_string_lossy().into_owned());
    }
    for letter in "GHDEFIJKLMNOPQRSTUVWXYZ".chars() {
        for n in ["My Drive", "Drive của tôi"] {
            cands.push(format!("{letter}:\\{n}"));
        }
    }
    cands
        .into_iter()
        .find(|c| !c.is_empty() && Path::new(c).is_dir())
        .map(|c| Path::new(&c).join(APP).to_string_lossy().into_owned())
}

/// Thông tin 1 file để hiển thị (None nếu lỗi).
pub fn file_info(p: &str) -> Option<Value> {
    let path = Path::new(p);
    let meta = std::fs::metadata(path).ok()?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);
    Some(json!({
        "path": p,
        "name": path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
        "dir": path.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default(),
        "mtime": mtime,
    }))
}

pub fn list_sync(dir: Option<&str>) -> Vec<Value> {
    let d = match dir {
        Some(d) if !d.is_empty() => d,
        _ => return Vec::new(),
    };
    let mut out: Vec<Value> = match std::fs::read_dir(d) {
        Ok(rd) => rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().map(|e| format!(".{}", e.to_string_lossy()) == EXT).unwrap_or(false))
            .filter_map(|p| file_info(&p.to_string_lossy()))
            .collect(),
        Err(_) => return Vec::new(),
    };
    out.sort_by(|a, b| {
        let ma = a["mtime"].as_f64().unwrap_or(0.0);
        let mb = b["mtime"].as_f64().unwrap_or(0.0);
        mb.partial_cmp(&ma).unwrap_or(std::cmp::Ordering::Equal)
    });
    out.truncate(50);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // APPDATA là biến toàn tiến trình; test đổi nó phải chạy tuần tự.
    fn env_lock() -> std::sync::MutexGuard<'static, ()> {
        crate::paths::test_env_lock()
    }

    fn tmpdir() -> PathBuf {
        let d = std::env::temp_dir().join(format!("mf_hist_{}_{:?}", std::process::id(), now_ns()));
        std::fs::create_dir_all(&d).unwrap();
        std::env::set_var("APPDATA", &d);
        d
    }

    #[test]
    fn snapshot_dedup_throttle_force_keep() {
        let _g = env_lock();
        let tmp = tmpdir();
        let f = tmp.join("m.mmap");
        let fp = f.to_string_lossy().into_owned();

        snapshot(&fp, "v1", false);
        snapshot(&fp, "v1", false); // trùng -> bỏ
        snapshot(&fp, "v2", false); // < 60s -> bỏ
        assert_eq!(list_mmap(&hist_dir(&fp)).len(), 1);

        snapshot(&fp, "v2", true); // force -> ghi
        assert_eq!(list_mmap(&hist_dir(&fp)).len(), 2);

        for i in 0..(KEEP + 5) {
            snapshot(&fp, &format!("x{i}"), true);
        }
        let mut files = list_mmap(&hist_dir(&fp));
        files.sort();
        assert_eq!(files.len(), KEEP);
        assert_eq!(std::fs::read_to_string(files.last().unwrap()).unwrap(), format!("x{}", KEEP + 4));

        std::fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn sync_dir_list() {
        let _g = env_lock();
        let tmp = tmpdir();
        std::fs::write(tmp.join("a.mmap"), r#"{"root":{"t":"a","c":[]}}"#).unwrap();
        std::fs::write(tmp.join("b.txt"), "x").unwrap();
        let list = list_sync(Some(&tmp.to_string_lossy()));
        assert_eq!(list.len(), 1);
        assert_eq!(list[0]["name"], "a");
        std::fs::remove_dir_all(&tmp).ok();
    }
}
