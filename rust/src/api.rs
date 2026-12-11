// Trạng thái mỗi cửa sổ + xử lý lời gọi API từ JS. Port từ class Api trong main.py.
//
// Thiết kế: App chỉ giữ *trạng thái* và trả về danh sách Action cho main.rs thực thi
// (mở/đóng/đưa cửa sổ lên, eval JS, đặt tiêu đề). Nhờ vậy App thuần logic, test được,
// còn WebView vẫn do vòng lặp sự kiện sở hữu.
use std::collections::HashMap;
use std::path::Path;

use serde_json::{json, Map, Value};

use crate::doc;
use crate::history;
use crate::import;
use crate::opml;
use crate::store::{self, APP, EXT};

/// Hành động main.rs cần thực thi sau khi App xử lý xong một lời gọi.
pub enum Action {
    /// Mở cửa sổ map mới cho doc (path=None nghĩa là sơ đồ mới chưa lưu).
    OpenMap(Value, Option<String>),
    /// Đưa cửa sổ lên trước.
    Focus(usize),
    /// Đặt tiêu đề cửa sổ.
    Title(usize, String),
    /// Chạy JS ở mọi cửa sổ (home_only: chỉ cửa sổ home), trừ `skip`.
    Broadcast { js: String, skip: Option<usize>, home_only: bool },
    /// Đóng app (thoát vòng lặp sự kiện).
    Quit,
}

/// Trạng thái một cửa sổ.
pub struct Win {
    pub role: String,
    pub doc: Value,
    pub path: Option<String>,
    pub dirty: bool,
    mtime: Option<f64>,
    last: Option<String>,
}

impl Win {
    fn new(role: &str, doc: Option<Value>, path: Option<String>) -> Self {
        let mut w = Win {
            role: role.to_string(),
            doc: doc.unwrap_or(Value::Null),
            path: path.clone(),
            dirty: false,
            mtime: None,
            last: None,
        };
        if path.is_some() {
            w.stamp(None);
        }
        w
    }

    fn stamp(&mut self, text: Option<&str>) {
        let p = match &self.path {
            Some(p) => p.clone(),
            None => return,
        };
        match std::fs::metadata(&p).and_then(|m| m.modified()) {
            Ok(t) => {
                self.mtime = t
                    .duration_since(std::time::UNIX_EPOCH)
                    .ok()
                    .map(|d| d.as_secs_f64());
                self.last = match text {
                    Some(t) => Some(t.to_string()),
                    None => std::fs::read_to_string(&p).ok(),
                };
            }
            Err(_) => {
                self.mtime = None;
                self.last = None;
            }
        }
    }

    /// True nếu file trên đĩa khác lần app đọc/ghi gần nhất (máy khác sửa qua OneDrive...).
    fn outside(&self) -> bool {
        let p = match &self.path {
            Some(p) => p,
            None => return false,
        };
        let now = match std::fs::metadata(p).and_then(|m| m.modified()) {
            Ok(t) => t.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs_f64()),
            Err(_) => return false,
        };
        if self.mtime.is_none() || (now.unwrap_or(0.0) - self.mtime.unwrap_or(0.0)).abs() <= 1.0 {
            return false;
        }
        std::fs::read_to_string(p).ok().as_deref() != self.last.as_deref()
    }
}

/// Toàn bộ app: các cửa sổ đang mở, do vòng lặp sự kiện sở hữu.
pub struct App {
    pub wins: HashMap<usize, Win>,
    next_id: usize,
    pub running: bool,
}

impl App {
    pub fn new() -> Self {
        App { wins: HashMap::new(), next_id: 1, running: false }
    }

    pub fn add_home(&mut self) -> usize {
        self.add("home", None, None)
    }

    pub fn add_map(&mut self, doc: Value, path: Option<String>) -> usize {
        self.add("map", Some(doc), path)
    }

    fn add(&mut self, role: &str, doc: Option<Value>, path: Option<String>) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        self.wins.insert(id, Win::new(role, doc, path));
        id
    }

    pub fn remove(&mut self, id: usize) {
        self.wins.remove(&id);
    }

    pub fn has_windows(&self) -> bool {
        !self.wins.is_empty()
    }

    /// Có sơ đồ nào đang sửa dở không (dùng khi đóng app / cập nhật).
    pub fn any_dirty(&self) -> bool {
        self.wins.values().any(|w| w.dirty)
    }

    /// Xử lý một lời gọi API; trả (kết quả cho JS, các hành động cần làm).
    pub fn dispatch(&mut self, id: usize, method: &str, args: &[Value]) -> (Value, Vec<Action>) {
        let mut acts = Vec::new();
        let r = match method {
            "set_state" => self.set_state(id, args, &mut acts),
            "new_map" => {
                let doc = args.first().cloned().unwrap_or(Value::Null);
                acts.push(Action::OpenMap(doc, None));
                ok()
            }
            "open_file" => self.open_file(id, args, &mut acts),
            "save" => self.save(id, args, &mut acts),
            "autosave" => self.autosave(id, args, &mut acts),
            "import_file" => self.import_file(&mut acts),
            "restore" => self.restore(id, args),
            "set_settings" => self.set_settings(id, args, &mut acts),
            "clear_sync_dir" => self.set_sync(id, None, &mut acts),
            "choose_sync_dir" => match crate::dialogs::pick_folder() {
                Some(p) => self.set_sync(id, Some(&p), &mut acts),
                None => json!({"ok": false}),
            },
            "find_sync_dir" => self.find_sync_dir(id, &mut acts),
            "remember" => {
                if let Some(p) = args.first().and_then(|v| v.as_str()) {
                    self.remember(p, &mut acts);
                }
                ok()
            }
            _ => return (self.simple(id, method, args, &mut acts), acts),
        };
        (r, acts)
    }

    /// Các method không đổi trạng thái cửa sổ (đọc/tiện ích).
    fn simple(&mut self, id: usize, method: &str, args: &[Value], acts: &mut Vec<Action>) -> Value {
        match method {
            "init" => self.init(id),
            "history" => self.history(id),
            "open_link" => self.open_link(args),
            "list_sync" => self.list_sync(),
            "export_opml" => self.export_opml(args),
            "get_recent" => self.get_recent(),
            "close_window" => {
                acts.push(Action::Quit);
                ok()
            }
            _ => err(format!("không có method {method}")),
        }
    }

    /// init() không có trong `simple` để giữ App tách khỏi crate::version.
    fn init(&self, id: usize) -> Value {
        let w = &self.wins[&id];
        json!({
            "role": w.role,
            "doc": w.doc,
            "path": w.path,
            "settings": store::load_settings(),
            "version": crate::version(),
        })
    }

    fn set_state(&mut self, id: usize, args: &[Value], acts: &mut Vec<Action>) -> Value {
        let dirty = args.first().and_then(|v| v.as_bool()).unwrap_or(false);
        let name = args.get(1).and_then(|v| v.as_str()).unwrap_or("");
        if let Some(w) = self.wins.get_mut(&id) {
            w.dirty = dirty;
            if w.role == "map" {
                let n = if name.is_empty() { "Sơ đồ mới" } else { name };
                acts.push(Action::Title(id, format!("{n}{} - {APP}", if dirty { "*" } else { "" })));
            }
        }
        ok()
    }

    fn open_file(&mut self, id: usize, args: &[Value], acts: &mut Vec<Action>) -> Value {
        let path = args
            .first()
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        let path = match path {
            Some(p) => p,
            None => match crate::dialogs::open_mmap() {
                Some(p) => p,
                None => return json!({"ok": false}),
            },
        };
        self.open_path(&path, id, acts)
    }

    fn open_path(&mut self, path: &str, _id: usize, acts: &mut Vec<Action>) -> Value {
        // Đã mở thì đưa lên trước.
        let key = normcase(&abs(path));
        for (wid, w) in &self.wins {
            if let Some(p) = &w.path {
                if normcase(&abs(p)) == key {
                    acts.push(Action::Focus(*wid));
                    return ok();
                }
            }
        }
        let d = match doc::read_doc(Path::new(path)) {
            Ok(d) => d,
            Err(e) => return err(format!("Không mở được file: {e}")),
        };
        history::snap_disk(path);
        acts.push(Action::OpenMap(d, Some(path.to_string())));
        self.remember(path, acts);
        ok()
    }

    fn save(&mut self, id: usize, args: &[Value], acts: &mut Vec<Action>) -> Value {
        let text = args.first().and_then(|v| v.as_str()).unwrap_or("");
        let save_as = args.get(1).and_then(|v| v.as_bool()).unwrap_or(false);
        let name = serde_json::from_str::<Value>(text)
            .ok()
            .and_then(|d| d["root"]["t"].as_str().map(|s| s.to_string()))
            .unwrap_or_default();

        let cur = self.wins.get(&id).and_then(|w| w.path.clone());
        let path = if save_as || cur.is_none() {
            let sync = store::load_settings()
                .get("sync_dir")
                .and_then(|v| v.as_str().map(|s| s.to_string()));
            match crate::dialogs::save_mmap(sync.as_deref(), &format!("{}{EXT}", store::safe_name(&name))) {
                Some(p) => ensure_ext(p),
                None => return json!({"ok": false}),
            }
        } else {
            let p = cur.unwrap();
            if self.wins.get(&id).map(|w| w.outside()).unwrap_or(false) {
                if !crate::win::msgbox(
                    "File này vừa bị thay đổi ở nơi khác (có thể từ máy khác qua OneDrive/Google Drive).\n\nGhi đè bằng bản đang mở? Bản kia vẫn được giữ trong Lịch sử phiên bản.",
                    true,
                ) {
                    return json!({"ok": false});
                }
                history::snap_disk(&p);
            }
            p
        };
        if let Err(e) = doc::write_doc(Path::new(&path), text) {
            return err(format!("Không lưu được: {e}"));
        }
        if let Some(w) = self.wins.get_mut(&id) {
            w.path = Some(path.clone());
            w.stamp(Some(text));
        }
        history::snapshot(&path, text, true);
        self.remember(&path, acts);
        json!({"ok": true, "path": path})
    }

    fn autosave(&mut self, id: usize, args: &[Value], _acts: &mut Vec<Action>) -> Value {
        let text = args.first().and_then(|v| v.as_str()).unwrap_or("");
        let path = match self.wins.get(&id).and_then(|w| w.path.clone()) {
            Some(p) => p,
            None => return json!({"ok": false}),
        };
        if self.wins.get(&id).map(|w| w.outside()).unwrap_or(false) {
            return json!({"ok": false, "conflict": true});
        }
        if let Err(e) = doc::write_doc(Path::new(&path), text) {
            return err(format!("Không tự lưu được: {e}"));
        }
        if let Some(w) = self.wins.get_mut(&id) {
            w.stamp(Some(text));
        }
        history::snapshot(&path, text, false);
        ok()
    }

    fn history(&self, id: usize) -> Value {
        match self.wins.get(&id).and_then(|w| w.path.clone()) {
            Some(p) => Value::Array(history::history(&p)),
            None => json!([]),
        }
    }

    fn restore(&self, id: usize, args: &[Value]) -> Value {
        let name = args.first().and_then(|v| v.as_str()).unwrap_or("");
        let path = match self.wins.get(&id).and_then(|w| w.path.clone()) {
            Some(p) => p,
            None => return err("Không khôi phục được: chưa mở file"),
        };
        let f = history::hist_dir(&path).join(Path::new(name).file_name().unwrap_or_default());
        match std::fs::read_to_string(&f) {
            Ok(text) => match serde_json::from_str::<Value>(&text) {
                Ok(v) if v.get("root").map(|r| r.is_object()).unwrap_or(false) => {
                    json!({"ok": true, "text": text})
                }
                _ => err("Khôi phục được: bản lưu bị hỏng"),
            }
            Err(e) => err(format!("Không khôi phục được: {e}")),
        }
    }

    fn import_file(&mut self, acts: &mut Vec<Action>) -> Value {
        let path = match crate::dialogs::open_import() {
            Some(p) => p,
            None => return json!({"ok": false}),
        };
        match import::import_doc(Path::new(&path)) {
            Ok(d) => {
                acts.push(Action::OpenMap(d, None));
                ok()
            }
            Err(e) => err(format!("Không nhập được file: {e}")),
        }
    }

    fn open_link(&self, args: &[Value]) -> Value {
        let url = args.first().and_then(|v| v.as_str()).unwrap_or("");
        if !is_link(url) {
            return err("Liên kết không hợp lệ.");
        }
        open_url(url);
        ok()
    }

    fn set_sync(&mut self, _id: usize, dir: Option<&str>, acts: &mut Vec<Action>) -> Value {
        let dir = dir.filter(|d| !d.is_empty()).map(|d| d.to_string());
        if let Some(d) = &dir {
            if let Err(e) = std::fs::create_dir_all(d) {
                return err(format!("Không dùng được thư mục này: {e}"));
            }
        }
        let mut s = store::load_settings();
        let val = dir.map(Value::String).unwrap_or(Value::Null);
        s.insert("sync_dir".into(), val.clone());
        let _ = store::save_settings(&s);
        let js = format!(
            "window.applySettings && applySettings({})",
            serde_json::to_string(&json!({"sync_dir": val})).unwrap_or_default()
        );
        acts.push(Action::Broadcast { js, skip: None, home_only: false });
        json!({"ok": true, "sync_dir": val})
    }

    fn find_sync_dir(&mut self, id: usize, acts: &mut Vec<Action>) -> Value {
        match history::detect_sync_dir() {
            Some(d) => self.set_sync(id, Some(&d), acts),
            None => err("Không thấy OneDrive hay Google Drive trên máy. Hãy bấm \"Chọn…\" để chỉ một thư mục."),
        }
    }

    fn list_sync(&self) -> Value {
        let s = store::load_settings();
        let d = s.get("sync_dir").and_then(|v| v.as_str()).map(|s| s.to_string());
        Value::Array(history::list_sync(d.as_deref()))
    }

    fn export_opml(&self, args: &[Value]) -> Value {
        let text = args.first().and_then(|v| v.as_str()).unwrap_or("");
        let d: Value = match serde_json::from_str(text) {
            Ok(d) => d,
            Err(e) => return err(format!("Không xuất được: {e}")),
        };
        let name = format!("{}.opml", store::safe_name(d["root"]["t"].as_str().unwrap_or("")));
        let path = match crate::dialogs::save_opml(&name) {
            Some(p) => p,
            None => return json!({"ok": false}),
        };
        match std::fs::write(&path, opml::to_opml(&d)) {
            Ok(_) => json!({"ok": true, "path": path}),
            Err(e) => err(format!("Không xuất được: {e}")),
        }
    }

    fn set_settings(&mut self, id: usize, args: &[Value], acts: &mut Vec<Action>) -> Value {
        let s = args.first().cloned().unwrap_or(Value::Null);
        let mut cur = store::load_settings();
        if let Some(t) = s.get("theme").and_then(|v| v.as_str()) {
            if ["system", "light", "dark"].contains(&t) {
                cur.insert("theme".into(), json!(t));
            }
        }
        for k in ["bg1", "bg2"] {
            let v = match s.get(k).and_then(|x| x.as_str()) {
                Some(c) if is_color(c) => json!(c),
                _ => Value::Null,
            };
            cur.insert(k.into(), v);
        }
        for k in ["auto_update", "autosave", "ram"] {
            if let Some(b) = s.get(k).and_then(|v| v.as_bool()) {
                cur.insert(k.into(), json!(b));
            }
        }
        if let Some(op) = s.get("op").and_then(|v| v.as_object()) {
            let mut m = Map::new();
            for k in store::OP_KEYS {
                m.insert(k.into(), json!(op.get(k).and_then(|v| v.as_bool()).unwrap_or(false)));
            }
            cur.insert("op".into(), Value::Object(m));
        }
        let _ = store::save_settings(&cur);
        let out = json!({
            "theme": cur.get("theme"),
            "bg1": cur.get("bg1"),
            "bg2": cur.get("bg2"),
            "auto_update": cur.get("auto_update"),
            "autosave": cur.get("autosave"),
            "ram": cur.get("ram"),
            "op": cur.get("op"),
        });
        let js = format!(
            "window.applySettings && applySettings({})",
            serde_json::to_string(&out).unwrap_or_default()
        );
        acts.push(Action::Broadcast { js, skip: Some(id), home_only: false });
        ok()
    }

    fn get_recent(&self) -> Value {
        let s = store::load_settings();
        let out: Vec<Value> = s
            .get("recent")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|v| v.as_str()).filter_map(history::file_info).collect())
            .unwrap_or_default();
        Value::Array(out)
    }

    fn remember(&mut self, path: &str, acts: &mut Vec<Action>) {
        let mut s = store::load_settings();
        let mut recent = vec![json!(path)];
        if let Some(old) = s.get("recent").and_then(|v| v.as_array()) {
            for r in old {
                if let Some(rs) = r.as_str() {
                    if normcase(rs) != normcase(path) && recent.len() < 10 {
                        recent.push(json!(rs));
                    }
                }
            }
        }
        s.insert("recent".into(), Value::Array(recent));
        let _ = store::save_settings(&s);
        acts.push(Action::Broadcast {
            js: "window.onRecent && onRecent()".into(),
            skip: None,
            home_only: true,
        });
    }

    // --- Update (việc 6). Giữ chỗ để api.rs gọn; kiểm tra mạng ở update.rs. ---
}

fn ok() -> Value {
    json!({"ok": true})
}
fn err(msg: impl Into<String>) -> Value {
    json!({"ok": false, "error": msg.into()})
}

/// Chuẩn hoá đường dẫn để so sánh (thay / thành \, hạ chữ thường).
fn normcase(s: &str) -> String {
    s.replace('/', "\\").to_lowercase()
}

/// Đường dẫn tuyệt đối (không cần canonicalize, chỉ cần ổn định để so sánh).
fn abs(p: &str) -> String {
    let path = Path::new(p);
    if path.is_absolute() {
        p.to_string()
    } else {
        std::env::current_dir()
            .map(|d| d.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
            .to_string_lossy()
            .into_owned()
    }
}

fn ensure_ext(mut p: String) -> String {
    if !p.to_lowercase().ends_with(EXT) {
        p.push_str(EXT);
    }
    p
}

fn is_color(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 7 && b[0] == b'#' && b[1..].iter().all(|c| c.is_ascii_hexdigit())
}

fn is_link(s: &str) -> bool {
    (s.starts_with("http://") || s.starts_with("https://") || s.starts_with("mailto:"))
        && !s.chars().any(|c| c.is_whitespace())
}

fn open_url(url: &str) {
    let _ = std::process::Command::new("cmd").args(["/C", "start", "", url]).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir() -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!(
            "mf_api_{}_{:?}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        std::fs::create_dir_all(&d).unwrap();
        std::env::set_var("APPDATA", &d);
        d
    }

    #[test]
    fn init_returns_contract_shape() {
        let _g = crate::paths::test_env_lock();
        let tmp = tmpdir();
        let mut app = App::new();
        let id = app.add_home();
        let (r, _a) = app.dispatch(id, "init", &[]);
        assert_eq!(r["role"], "home");
        assert!(r["settings"].is_object());
        assert!(r.get("version").is_some());
        std::fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn save_writes_and_marks_recent() {
        let _g = crate::paths::test_env_lock();
        let tmp = tmpdir();
        let mut app = App::new();
        let id = app.add_map(json!({"root":{"t":"Sơ đồ","c":[]}}), None);
        app.wins.get_mut(&id).unwrap().path = Some(tmp.join("m.mmap").to_string_lossy().into_owned());
        let text = r#"{"v":1,"root":{"t":"Sơ đồ","c":[]}}"#;
        let (r, _a) = app.dispatch(id, "save", &[json!(text)]);
        assert_eq!(r["ok"], true);
        assert!(tmp.join("m.mmap").exists());
        let s = store::load_settings();
        assert_eq!(s["recent"][0], r["path"]);
        std::fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn open_file_missing_path_forces_save_as() {
        // Không có dialog trong test: save với path trống -> mở hộp thoại (không test được).
        // Chỉ kiểm tra autosave không path -> ok:false.
        let _g = crate::paths::test_env_lock();
        let tmp = tmpdir();
        let mut app = App::new();
        let id = app.add_map(json!({"root":{"t":"x","c":[]}}), None);
        let (r, _a) = app.dispatch(id, "autosave", &[json!("{}")]);
        assert_eq!(r["ok"], false);
        std::fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn set_settings_validates_theme_and_color() {
        let _g = crate::paths::test_env_lock();
        let tmp = tmpdir();
        let mut app = App::new();
        let id = app.add_home();
        app.dispatch(id, "set_settings", &[json!({"theme":"dark","bg1":"#aabbcc","bg2":"x","ram":true})]);
        let s = store::load_settings();
        assert_eq!(s["theme"], "dark");
        assert_eq!(s["bg1"], "#aabbcc");
        assert_eq!(s["bg2"], Value::Null);
        assert_eq!(s["ram"], true);
        std::fs::remove_dir_all(&tmp).ok();
    }
}
