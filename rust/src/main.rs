// Bản release là GUI subsystem để Windows không mở kèm cửa sổ console (đóng console = kill app).
// Giữ console ở bản debug để còn đọc log/test.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// MindFlow - lõi Rust (wry + tao), thay cho main.py + pywebview.
// Giao diện nằm nguyên trong ui/index.html.
//
// Mọi WebView do vòng lặp sự kiện sở hữu; App (api.rs) chỉ giữ trạng thái và trả
// về danh sách Action, main.rs thực thi. IPC handler gửi UserEvent về vòng lặp.

use std::collections::HashMap;

use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget},
    window::{Window, WindowBuilder, WindowId},
};
use wry::WebViewBuilder;

mod api;
mod bridge;
mod dialogs;
mod doc;
mod history;
mod import;
mod opml;
mod paths;
mod store;
mod win;

/// Số phiên bản app, đọc từ version.txt (thiếu thì "0.0.0").
pub fn version() -> String {
    std::fs::read_to_string(paths::base().join("version.txt"))
        .ok()
        .map(|s| s.trim().trim_start_matches(['v', 'V']).to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "0.0.0".into())
}

enum UserEvent {
    /// Một lời gọi API từ JS trong cửa sổ `id`. `req_id` là id promise phía JS.
    Api { id: usize, req_id: u64, method: String, args: Vec<serde_json::Value> },
}

struct Win {
    window: Window,
    webview: wry::WebView,
    app_id: usize,
}

fn main() -> wry::Result<()> {
    std::env::set_var(
        "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
        store::wv_args(&store::load_settings()),
    );

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let mut app = api::App::new();
    let mut wins: HashMap<WindowId, Win> = HashMap::new();

    // Mở các file .mmap truyền qua tham số dòng lệnh; nếu không có thì mở cửa sổ home.
    let files: Vec<String> = std::env::args()
        .skip(1)
        .filter(|a| a.to_lowercase().ends_with(store::EXT) && std::path::Path::new(a).is_file())
        .collect();
    let mut opened_any = false;
    for f in &files {
        let id = app.add_map(serde_json::Value::Null, None);
        let (r, acts) = app.dispatch(id, "open_file", &[serde_json::json!(f)]);
        if r["ok"].as_bool() != Some(true) {
            win::msgbox(r["error"].as_str().unwrap_or("Không mở được file."), false);
            app.remove(id);
        } else {
            // open_file đẩy OpenMap -> tạo cửa sổ; bỏ cửa sổ map tạm vừa thêm.
            app.remove(id);
            apply_actions(&mut app, &acts, &event_loop, proxy.clone(), &mut wins);
            opened_any = true;
        }
    }
    if !opened_any && !app.has_windows() {
        let id = app.add_home();
        create_window(id, "MindFlow", 1040, 700, &event_loop, proxy.clone(), &mut wins);
    }

    event_loop.run(move |event, event_loop, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                window_id,
                ..
            } => {
                // Hỏi lưu nếu cửa sổ đang sửa dở.
                let app_id = wins.get(&window_id).map(|w| w.app_id);
                if let Some(id) = app_id {
                    let dirty = if app.wins.get(&id).map(|w| w.role == "home").unwrap_or(false) {
                        app.any_dirty()
                    } else {
                        app.wins.get(&id).map(|w| w.dirty).unwrap_or(false)
                    };
                    if dirty && !win::msgbox("Có thay đổi chưa lưu sẽ bị mất. Vẫn đóng?", true) {
                        return;
                    }
                }
                wins.remove(&window_id);
                if let Some(id) = app_id {
                    app.remove(id);
                }
                if wins.is_empty() {
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::UserEvent(UserEvent::Api { id, req_id, method, args }) => {
                let (result, acts) = app.dispatch(id, &method, &args);
                // Trả kết quả cho JS (id là app id; tìm cửa sổ theo app_id).
                if let Some(w) = wins.values().find(|w| w.app_id == id) {
                    let js = bridge::resolve_script(req_id, &result);
                    let _ = w.webview.evaluate_script(&js);
                }
                apply_actions(&mut app, &acts, event_loop, proxy.clone(), &mut wins);
            }
            Event::LoopDestroyed => std::process::exit(0),
            _ => {}
        }
    });
}

/// Thực thi danh sách Action do App trả về.
fn apply_actions(
    app: &mut api::App,
    acts: &[api::Action],
    event_loop: &EventLoopWindowTarget<UserEvent>,
    proxy: EventLoopProxy<UserEvent>,
    wins: &mut HashMap<WindowId, Win>,
) {
    for act in acts {
        match act {
            api::Action::OpenMap(doc, path) => {
                let id = app.add_map(doc.clone(), path.clone());
                let title = if let Some(p) = path {
                    std::path::Path::new(p)
                        .file_stem()
                        .map(|s| format!("{} - {}", s.to_string_lossy(), store::APP))
                        .unwrap_or_else(|| store::APP.to_string())
                } else {
                    format!("Sơ đồ mới - {}", store::APP)
                };
                create_window(id, &title, 1180, 760, event_loop, proxy.clone(), wins);
                app.running = true;
            }
            api::Action::Focus(id) => {
                if let Some(w) = wins.values().find(|w| w.app_id == *id) {
                    w.window.set_focus();
                }
            }
            api::Action::Title(id, t) => {
                if let Some(w) = wins.values().find(|w| w.app_id == *id) {
                    w.window.set_title(t);
                }
            }
            api::Action::Broadcast { js, skip, home_only } => {
                if !app.running {
                    continue;
                }
                for w in wins.values() {
                    if Some(w.app_id) == *skip {
                        continue;
                    }
                    if *home_only && app.wins.get(&w.app_id).map(|s| s.role != "home").unwrap_or(true) {
                        continue;
                    }
                    let _ = w.webview.evaluate_script(js);
                }
            }
            api::Action::Quit => std::process::exit(0),
        }
    }
}

/// Phục vụ file trong thư mục ui/ qua custom protocol "mindflow".
fn serve_ui(
    root: &std::path::Path,
    request: wry::http::Request<Vec<u8>>,
) -> wry::http::Response<std::borrow::Cow<'static, [u8]>> {
    use wry::http::{header::CONTENT_TYPE, Response};
    let path = request.uri().path();
    let rel = if path == "/" || path.is_empty() {
        "index.html"
    } else {
        path.trim_start_matches('/')
    };
    // Chặn thoát thư mục (../): chỉ phục vụ file nằm trong ui/.
    let bad = std::path::Path::new(rel)
        .components()
        .any(|c| !matches!(c, std::path::Component::Normal(_)));
    let full = root.join(rel);
    if bad || !full.is_file() {
        return Response::builder()
            .header(CONTENT_TYPE, "text/plain")
            .status(404)
            .body(std::borrow::Cow::Borrowed(&b"not found"[..]))
            .unwrap();
    }
    let mime = if rel.ends_with(".html") {
        "text/html"
    } else if rel.ends_with(".png") {
        "image/png"
    } else if rel.ends_with(".js") {
        "text/javascript"
    } else if rel.ends_with(".css") {
        "text/css"
    } else {
        "application/octet-stream"
    };
    match std::fs::read(&full) {
        Ok(bytes) => Response::builder()
            .header(CONTENT_TYPE, mime)
            .body(std::borrow::Cow::Owned(bytes))
            .unwrap(),
        Err(_) => Response::builder()
            .header(CONTENT_TYPE, "text/plain")
            .status(404)
            .body(std::borrow::Cow::Borrowed(&b"not found"[..]))
            .unwrap(),
    }
}

fn create_window(
    app_id: usize,
    title: &str,
    w: u32,
    h: u32,
    event_loop: &EventLoopWindowTarget<UserEvent>,
    proxy: EventLoopProxy<UserEvent>,
    wins: &mut HashMap<WindowId, Win>,
) {
    let window = WindowBuilder::new()
        .with_title(title)
        .with_inner_size(tao::dpi::LogicalSize::new(w as f64, h as f64))
        .build(event_loop)
        .unwrap();
    let wid = window.id();

    let ipc_proxy = proxy.clone();
    let ipc_app_id = app_id;
    let ui_root = paths::ui_root();
    let webview = WebViewBuilder::new()
        // Dùng custom protocol thay file://: wry dựng http::Uri từ Source URL, mà
        // file:// không parse được -> IPC bị bỏ im lặng (init() treo, trang trắng).
        .with_custom_protocol("mindflow".into(), move |_id, request| {
            serve_ui(&ui_root, request)
        })
        .with_url("mindflow://localhost/index.html")
        .with_initialization_script(bridge::SHIM)
        .with_ipc_handler(move |req| {
            let v: serde_json::Value = match serde_json::from_str(req.body()) {
                Ok(v) => v,
                Err(_) => return,
            };
            let method = v["method"].as_str().unwrap_or("").to_string();
            let req_id = v["id"].as_u64().unwrap_or(0);
            let args = v["args"].as_array().cloned().unwrap_or_default();
            let _ = ipc_proxy.send_event(UserEvent::Api {
                id: ipc_app_id,
                req_id,
                method,
                args,
            });
        })
        .build(&window)
        .unwrap();

    // Icon cửa sổ/taskbar và thanh tiêu đề tối (giống main.py: shown + titlebar).
    win::window_icon(&window);
    win::titlebar(&window, store::is_dark(&store::load_settings()));
    wins.insert(wid, Win { window, webview, app_id });
}
