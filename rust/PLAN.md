# Kế hoạch: Viết lại lõi MindFlow bằng Rust (wry + tao)

## Trạng thái (cập nhật khi làm)
- [x] Việc 1: khung project + cửa sổ (cargo check/build OK; cửa sổ mở được)
- [x] Việc 2: store + doc + settings (test xanh)
- [x] Việc 3: OPML + import (test xanh)
- [x] Việc 4: history + sync (test xanh)
- [x] Việc 5: IPC api + nhiều cửa sổ — 21/21 test xanh; đã kiểm chứng trực quan: trang home dựng đúng (`role=home`, DOM đầy đủ, hiển thị).
  - **Gốc rễ bug "cửa sổ trắng"**: nạp `file://` khiến wry dựng `http::Uri` từ Source URL thất bại (`InvalidFormat`) → IPC bị bỏ im lặng → `init()` treo. Sửa bằng custom protocol `mindflow` phục vụ `ui/`, nạp `mindflow://localhost/index.html`.
- [~] Việc 6: update + tiện ích OS
  - [x] `titlebar` (DwmSetWindowAttribute attr 20) + `window_icon` (LoadImage/SendMessage), gọi khi mở cửa sổ; `system_dark`/`is_dark` trong store.rs.
  - [x] `build.bat` build Rust → `dist\MindFlow.exe` + `ui\` + `app.ico` + `version.txt`; `installer.iss` copy/dọn các tài nguyên đó.
  - [ ] `update.rs` (check_update/install_update GitHub, toast) + 4 method còn stub (`check_update_now`, `start_update`, `dismiss_update`, `create_shortcut`) + `create_shortcut` (PowerShell) + hook hỏi lưu khi đóng cửa sổ map.
- [ ] Việc 7: kiểm tra tổng + build release

## Bối cảnh

- Bản gốc: `main.py` (786 dòng Python + pywebview) + `ui/index.html` (915 dòng UI).
- Đã khôi phục lại 2 file từ bundle build (đã verify bằng test).
- Mục tiêu: thay **Python backend bằng Rust**, giữ nguyên `ui/index.html`.
- Stack chốt: **wry + tao** ( cùng lớp native pywebview đang bọc: WebView2 trên Windows).

## Hợp đồng cần giữ (từ index.html)

JS gọi `window.pywebview.api.<method>(...)` → Promise. Các method dùng:
`init, set_state, new_map, open_file, save, autosave, history, restore,
import_file, open_link, choose_sync_dir, find_sync_dir, clear_sync_dir,
list_sync, export_opml, set_settings, check_update_now, start_update,
dismiss_update, create_shortcut, get_recent`.

Backend → JS (evaluate_js): `applySettings({...})`, `onRecent()`, toast update.

## Cấu trúc thư mục Rust (mới, không đụng code Python)

```
D:\MindFlow\rust\            <- project Rust mới
  Cargo.toml
  src/
    main.rs                  <- tao event loop + wry windows + IPC + custom protocol ui/
    api.rs                   <- App::dispatch (21 method) trả (Value, Vec<Action>)
    bridge.rs                <- shim JS window.pywebview.api + resolve_script
    store.rs                 <- settings.json, system_dark/is_dark, safe_name, wv_args
    doc.rs                   <- .mmap read/write
    paths.rs                 <- base/ui_root/data_dir
    opml.rs                  <- to_opml (xuất OPML)
    import.rs                <- XMind/MindMeister/FreeMind/OPML
    history.rs               <- snapshot + sync dir + list_sync + file_info
    dialogs.rs               <- hộp thoại mở/lưu (rfd)
    win.rs                   <- msgbox, titlebar, window_icon (extern trực tiếp)
```

## Thứ tự việc

### Việc 1: Khung project + cửa sổ
- `cargo new rust`, thêm `wry`, `tao`, `serde`, `serde_json`, `dirs`, `ureq` (HTTP update).
- Mở 1 cửa sổ home nạp `ui/index.html`, hiện WebView2.
- Kiểm tra: `cargo check`, chạy thử mở cửa sổ.

### Việc 2: Store + doc + settings
- `read_doc/write_doc` (.mmap, validate root, ghi qua .tmp + replace).
- `load_settings/save_settings`, `safe_name`, `wv_args`.
- Port test từ `tests/test_main.py` sang Rust (roundtrip tiếng Việt, file lỗi, settings mặc định).
- Kiểm tra: `cargo test`.

### Việc 3: OPML + Import
- `to_opml` (walk đệ quy, note, escape XML).
- Import `.xmind/.mind/.mm/.opml` (`_from_json`, `_from_xmind_xml`, `_from_freemind`, `_from_opml`, `_zip_read`).
- Port test từ `test_v2.py` (XMind/FreeMind/OPML, xuất OPML).
- Kiểm tra: `cargo test`.

### Việc 4: History + Sync
- `snapshot` (1 bản/phút, giữ KEEP=30), `_snap_disk`, `_hist_dir` (sha1 path).
- `detect_sync_dir`, `list_sync`, `_file_info`.
- Kiểm tra: `cargo test` + `cargo check`.

### Việc 5: IPC API + nhiều cửa sổ
- Bơm `window.pywebview.api` qua init script (wry `initialization_script`), hoặc shim JS.
- Cài từng method: init/set_state/new_map/open_file/save/autosave/history/restore/
  import_file/open_link/sync/export_opml/set_settings/get_recent.
- Nhiều cửa sổ (home + map), `_closing` hỏi lưu, `_broadcast` eval JS.
- Kiểm tra: `cargo check`, chạy thử thao tác.

### Việc 6: Update + tiện ích OS
- `check_update/install_update` (GitHub releases, tải .exe, chạy /SILENT).
- `titlebar` (DwmSetWindowAttribute), `window_icon` (LoadImage/SendMessage),
  `_msgbox` (MessageBoxW), `create_shortcut` (PowerShell).
- Kiểm tra: `cargo check`.

### Việc 7: Kiểm tra tổng + build
- `cargo test` toàn bộ; chạy app thử tay (mở file, lưu, import, cập nhật UI).
- Build: `cargo build --release`.
- Cập nhật `build.bat` để build Rust (giữ nhánh Python cũ nguyên).
- Ghi chú lỗi nếu thiếu công cụ ngoài.

## Kiểm tra sau mỗi 2-3 việc
- `cargo check` trong `D:\MindFlow\rust`.
- `cargo test` khi có test mới.
- Cuối cùng: app Python cũ vẫn chạy tốt (test Python không đổi) để đối chiếu.

## Rủi ro / cần xác nhận
- Cầu nối `pywebview.api`: giữ đúng tên method + kiểu trả về (dict có `ok`/`error`) để JS không phải sửa.
- Đa cửa sổ + `events.closing` (hỏi lưu khi đóng) cần wry hỗ trợ hook close.
- `webbrowser.open`, PowerShell shortcut, ctypes MessageBox/DWM: port bằng crate hoặc winapi.
- Không public app nên không cần giữ tương thích file cũ ngoài `.mmap`.
