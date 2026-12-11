# MindFlow — bản đồ dự án cho agent

> Đọc file này trước khi làm bất cứ việc gì. Nó thay cho việc quét thư mục.
> Nếu thông tin ở đây sai, sửa file này luôn — đừng để agent sau phải dò lại.

## 1. Quy tắc đọc

| Được đọc | Không đọc (rác / sinh tự động) |
|---|---|
| `main.py`, `ui/index.html`, `tests/*`, `build.bat`, `installer.iss`, `requirements.txt`, `version.txt` | `venv/` (~6000 file thư viện), `build/` (PyInstaller tạm), `dist/` (sản phẩm build: exe ~1,4 MB + bộ cài ~3 MB), `rust/target/` (cargo tạm, vài GB), `__pycache__/` |

- Repo đã có `README.md`, `.gitignore`, `scripts/`. Không có `docs/`, không có `tools/`.
- Tổng code thật: ~1.800 dòng trong 2 file. Không cần chia nhỏ thêm.

## 2. Kiến trúc một câu

App desktop offline: **`main.py` = backend Python (pywebview)**, **`ui/index.html` = toàn bộ giao diện (HTML + CSS + JS trong một file)**. Không framework, không build step cho UI, không bundler.

## 3. Bảng file

| File | Vai trò | Khi nào cần đọc |
|---|---|---|
| `main.py` (786 dòng) | **Hệ thống**: cửa sổ, đọc/ghi `.mmap`, tự lưu + lịch sử, đồng bộ, nhập/xuất, cài đặt, cập nhật | Việc gì chạm file, cửa sổ, API, packaging |
| `ui/index.html` (1034 dòng) | **UI**: CSS + DOM + JS, gồm cả logic sơ đồ | Việc gì chạm giao diện, thao tác sơ đồ, phím tắt |
| `tests/test_main.py` | `unittest` cho hàm thuần trong `main.py` | Sửa phần Python thuần |
| `tests/test_v2.py` | Script chạy trực tiếp (không phải unittest) cho nhập XMind/FreeMind/OPML, lịch sử, xuất OPML | Sửa phần Python thuần |
| `tests/test_model.js` | Node: trích `<script id="model">` từ `index.html` và test logic sơ đồ | Sửa logic sơ đồ (model) |
| `tests/test_v2.js` | Node: test tìm kiếm không dấu, dàn ý, sao chép | Sửa logic sơ đồ |
| `build.bat` | Đóng gói: `cargo build --release` (`rust/`) → gom `dist/` → Inno Setup → **ghi `latest.json`** | Sửa cách đóng gói |
| `installer.iss` | Script bộ cài Inno Setup, nhận `/DAppVersion` | Sửa bộ cài |
| `scripts/write-latest.ps1` | Ghi `latest.json` (version + url + sha256) sau khi build | Sửa cập nhật |
| `latest.json` | Thông tin bản mới nhất cho tự cập nhật (build.bat tự ghi) | Hiếm khi |
| `README.md` | Giới thiệu app (VI/EN) | Khi cập nhật mô tả |
| `.gitignore` | Bỏ `dist/`, `build/`, `venv/`, `rust/target/`… khỏi git | Hiếm khi |
| `requirements.txt` | `pywebview>=5.3`; `pillow>=11` chỉ để tạo lại icon, app không import | Thêm thư viện |
| `version.txt` | `1.1.0`, `build.bat` đọc vào tên bộ cài | Tăng version |
| `app.ico` | Icon file exe | Hiếm khi |
| `app.png` | Ảnh nguồn để tạo icon | Hiếm khi |
| `ui/icon.png` | Icon cửa sổ, `main.py: window_icon()` | Hiếm khi |

Dữ liệu người dùng **không** nằm trong repo: `%APPDATA%\MindFlow\` (`settings.json`, `history/`).

## 4. Bản đồ `main.py`

| Dòng | Nội dung |
|---|---|
| 1–6 | Docstring: mô tả trách nhiệm backend |
| 24–38 | Hằng số: `EXT='.mmap'`, `BASE` (xử lý `_MEIPASS`), `DATA`, `SETTINGS`, `HIST`, `KEEP=30`, regex |
| 45–528 | **Hàm thuần Python — đây là phần có test**: cài đặt, đọc/ghi file, OPML, import XMind/MindMeister/FreeMind/OPML, snapshot lịch sử, đồng bộ, theme/titlebar, messagebox, shortcut, broadcast JS, phiên bản + tự cập nhật |
| 530–741 | `class Api` — **cầu nối JS ↔ Python**, mỗi cửa sổ một instance. 21 method công khai |
| 742–780 | Tạo cửa sổ: `_make_window`, `_open_map`, `_open_path`, `_ready` |
| 782–786 | `main()` |

`Api` method (JS gọi `api.<tên>(...)`, trả dict, thường có `ok`/`error`):
`init`, `set_state`, `new_map`, `open_file`, `save`, `autosave`, `history`, `restore`,
`import_file`, `open_link`, `choose_sync_dir`, `find_sync_dir`, `clear_sync_dir`, `list_sync`,
`export_opml`, `set_settings`, `check_update_now`, `start_update`, `dismiss_update`,
`create_shortcut`, `get_recent`.

→ **Thêm tính năng backend = thêm method vào `Api` + gọi từ JS.** Không có router, không có REST.

## 5. Bản đồ `ui/index.html`

Một file chứa **hai màn hình**, chọn bằng `role` do `api.init()` trả về (`'home'` hoặc `'map'`):

| Dòng | Nội dung |
|---|---|
| 8–213 | `<style>` — biến sáng/tối kiểu Win11, nền tảng, cửa sổ chính, cài đặt, cửa sổ sơ đồ, hộp thoại, nhánh (☐ việc, `2/5` tiến độ, `+−` gập mở), zen, khung nhóm, liên kết chéo (nét đứt tím), thanh trình bày |
| 218–245 | `#home` — nav 3 trang: Trang chủ (nút tạo/mở/nhập + template), Gần đây, Cài đặt |
| 247–312 | `#map` — thanh công cụ 4 tab (Tệp/Sửa/Định dạng/Xem), canvas (3 lớp svg: khung nhóm, liên kết chéo, nhánh nối cây), hộp thoại, thanh trình bày |
| **314–366** | **`<script id="model">` — logic thuần, không DOM**: `mk, find, addChild, addSibling, remove, move, normalize, layoutTree, bounds, edgeD, docFrom, contrast, kids, taskProg, rectHit, pitchList` + `fold` (bỏ dấu để tìm — **không phải** gập nhánh), `searchTree, cloneTree, outlineText, parseOutline`. Test JS trích đúng khối này. `kids(n)` bỏ con cháu của nhánh `n.z`; `taskProg(n)` đếm `done` của con cháu; `rectHit` tính điểm chạm viền hộp cho liên kết chéo; `pitchList` liệt kê nhánh đang hiện cho chế độ trình bày |
| 368–1032 | `<script>` — UI, 16 mục có comment đánh dấu: template (380), cài đặt/theme (397), cửa sổ chính (489), trạng thái sơ đồ (535), dựng DOM + bố cục (584), canvas toạ độ tự do (633), vòng lặp hoạt ảnh (654), sửa chữ/định dạng (707), hộp thoại (747), tìm kiếm (792), clipboard (805), tự lưu (829), nút bấm (837), bàn phím (908), khởi tạo sơ đồ (978), khởi động (1019) |
| 1021–1025 | `MOCK` — mở thẳng `index.html` bằng trình duyệt vẫn chạy để chỉnh UI không cần Python |

Quy ước: mọi thao tác có DOM gắn vào `data-act="..."`; giao diện dùng biến CSS `--accent`, `--on-accent`...
Trường tuỳ chọn của nhánh (ngoài `id,t,c`): `s` phía, `b/i` đậm/nghiêng, `fg/bg` màu, `ic` icon, `link`, `note`, `x/y` vị trí tự do, `z`=1 đang gập, `done`=0/1 việc cần làm, `xl=[id…]` liên kết chéo (lưu cả hai đầu), `g` id khung nhóm. Ngoài nhánh, file còn có `groups={id:{n:tên,c:màu}}` ở cấp gốc doc (liệt kê trong `ser()`/`load()` cạnh `root,free`). Không trường nào bắt buộc; cả `main.py` lẫn Rust ghi/đọc JSON thô nên **thêm trường không cần đụng backend**. DOM nhánh: `.t` chữ, `.ni` icon, `.bd` huy hiệu, `.ck` hộp việc, `.pg` tiến độ, `.nz` dấu gập mở.
Thao tác đợt mới: `Ctrl+E` gập/mở nhánh · `Space` đánh dấu việc xong · `Alt+Z` tập trung (Zen, `Esc` thoát) · `Ctrl+L` nối/bỏ nối chéo 2 nhánh đang chọn (chọn bằng `Ctrl+bấm`) · `Ctrl+G` nhóm/bỏ nhóm các nhánh đang chọn (tên nhóm sửa trong hộp Ghi chú) · `Ctrl+P` trình bày như slide (`← →` chuyển, `Home`/`End`, `Esc` thoát). `ACT` mới: `done, fold, bgsub, tidy, zen, xlink, group, pitch, pexit, pnext, pprev`.

## 6. Chạy & kiểm tra

```
python -m unittest discover tests     # test_main.py (tự stub module webview)
python tests/test_v2.py               # script, không phải unittest
node tests/test_model.js              # test logic sơ đồ
node tests/test_v2.js                 # test tìm kiếm/dàn ý/sao chép
python main.py                        # chạy app (cần pywebview + WebView2)
```

## 7. Đóng gói

`build.bat` (bản Rust): `cargo build --release` trong `rust/` → gom `dist/MindFlow.exe` + `dist/ui/` + `dist/app.ico` + `dist/version.txt` → Inno Setup (`installer.iss`) → `dist/MindFlow-Setup-<version>.exe` → `scripts/write-latest.ps1` ghi `latest.json` (version + url + sha256).
`rust/build.rs` nhúng `app.ico` vào exe bằng `rc.exe` (tìm ở `RC`/PATH/Windows SDK) nên `dist/MindFlow.exe` có sẵn icon; bản release cũng là GUI subsystem (không có cửa sổ console).
`installer.iss` copy `MindFlow.exe`, `ui\*`, `app.ico`, `version.txt` vào `{app}` và dọn `ui\` khi gỡ. Bộ cài đè bản cũ cùng AppId; dữ liệu người dùng ở `%APPDATA%\MindFlow`.
(Bản Python cũ: PyInstaller onefile — không còn dùng.)

Build thử 10/12/2026 (`build.bat`, `version.txt`=1.0.0): **thành công sau 9m44s**, ra `dist/MindFlow.exe` (1,36 MB) + `dist/MindFlow-Setup-1.0.0.exe` (2,98 MB, Inno Setup 7.1.1). Inno Setup nằm ở `D:\file\Inno Setup 7\ISCC.exe` (đúng đường dẫn đầu tiên trong `build.bat`). Exe khởi động không crash. `cargo build` cảnh báo `ureq` chưa dùng — vì việc 6 (`update.rs`) chưa làm. Lần build release đầu tiên lâu (~10 phút, `aws-lc-rs` nặng); build sau nhanh hơn nhiều.

## 8. Lõi Rust (mới, thay Python) — `rust/`

Mục tiêu: thay `main.py` + pywebview bằng Rust (wry + tao), **giữ nguyên `ui/index.html`**.
Kế hoạch 7 việc: `rust/PLAN.md`. Toolchain: cargo/rustc 1.100.1. Deps: `wry 0.58`, `tao 0.38`, `serde`/`serde_json`, `dirs 7`, `ureq 3`, `sha1`, `zip 9`, `quick-xml 0.42`, `rfd 0.18`.

| File (`rust/src/`) | Vai trò | Việc |
|---|---|---|
| `main.rs` | Vòng lặp sự kiện tao, tạo cửa sổ wry, IPC handler, custom protocol `mindflow` phục vụ `ui/`, thực thi `Action`. Bản release đặt `windows_subsystem = "windows"` (không mở kèm cửa sổ console) | 1, 5 |
| `paths.rs` | `base()`, `ui_root()`, `data_dir()` (%APPDATA%\MindFlow), `settings_file`, `history_dir`, `test_env_lock` | 2 |
| `store.rs` | `settings.json`, hằng số (APP/EXT/KEEP/OP_KEYS), `safe_name`, `wv_args`, `system_dark`/`is_dark` | 2, 6 |
| `doc.rs` | Đọc/ghi `.mmap` (validate root, ghi qua .tmp) | 2 |
| `opml.rs` | `to_opml` | 3 |
| `import.rs` | XMind/MindMeister/FreeMind/OPML (+ XML tree tối giản trên quick-xml) | 3 |
| `history.rs` | `snapshot` (1 bản/phút, KEEP=30), `hist_dir` (sha1 path), `detect_sync_dir`, `list_sync`, `file_info` | 4 |
| `dialogs.rs` | Hộp thoại mở/lưu/thư mục (rfd) | 5 |
| `bridge.rs` | JS shim dựng `window.pywebview.api` + Promise/IPC; `resolve_script(id, result)` | 5 |
| `api.rs` | `App` giữ trạng thái cửa sổ, `dispatch()` trả `(kết quả, Vec<Action>)`; port 21 method `Api` trừ 4 method việc 6 | 5 |
| `win.rs` | `msgbox` (MessageBoxW), `titlebar` (DwmSetWindowAttribute), `window_icon` (LoadImage/SendMessage) | 5, 6 |
| `build.rs` | Nhúng `app.ico` vào exe qua `rc.exe` (Windows SDK) → icon Explorer/taskbar/Start Menu | 6 |

Cơ chế IPC: JS gọi `api.<method>(...args)` → `window.ipc.postMessage({id,method,args})` → `main.rs` gửi `UserEvent::Api` → `App::dispatch` → `evaluate_script(resolve_script(id,result))`. Đa cửa sổ: mỗi cửa sổ map giữ `app_id` riêng. Chạy: `cargo run` (dev), `cargo test` (20 test), `cargo build --release`.

**Bug đã sửa (việc 5)**: nạp `file://` làm wry dựng `http::Uri` từ Source URL thất bại → IPC bị bỏ im lặng → `init()` treo, cửa sổ trắng. Khắc phục: custom protocol `mindflow` + `with_url("mindflow://localhost/index.html")`.

Còn lại (việc 6–7): `update.rs` (GitHub releases) + 4 method stub + `create_shortcut` (PowerShell) + toast update + hook hỏi lưu khi đóng; chạy thử bản release.

