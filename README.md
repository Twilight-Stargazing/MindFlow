# 🧠 MindFlow

**Tiếng Việt** | [English](#english)

MindFlow là ứng dụng desktop tạo **sơ đồ tư duy (mind map)** với giao diện tiếng Việt gọn nhẹ. Bạn có thể bắt đầu từ một sơ đồ trống hoặc từ các template có sẵn, rồi tự do thêm nhánh, chỉnh chữ và màu sắc. Ứng dụng dành cho tất cả mọi người.

- **Giao diện:** HTML + CSS + JS trong một file (`ui/index.html`), hiển thị bằng WebView2.
- **Lõi:** Rust (`rust/`, dùng `wry` + `tao`) — **chạy offline**, không cần mạng để soạn sơ đồ.
- Dữ liệu người dùng lưu ở `%APPDATA%\MindFlow\`.

## ✨ Tính năng

### 🏠 Trang chủ
- **Sơ đồ mới:** bắt đầu từ một chủ đề trống.
- **Mở file:** mở file `.mmap` có sẵn trên máy.
- **Gần đây:** danh sách file đã mở. File đã bị xoá khỏi máy sẽ không hiện.
- **Template có sẵn:** Brainstorm, Kế hoạch dự án, Ghi chép bài học, SWOT, Kế hoạch tuần.

### 🌿 Soạn sơ đồ
- Thêm nhánh con / nhánh cùng cấp, sửa chữ, xoá node, hoàn tác & làm lại.
- Định dạng chữ: in đậm, in nghiêng, màu chữ; đổi màu ô (node).
- **Gập/mở nhánh** (`Ctrl+E`), **việc cần làm** (`Space`, hiện tiến độ `2/5`), **liên kết chéo** (`Ctrl+L`), **nhóm khung** (`Ctrl+G`), **tập trung Zen** (`Alt+Z`), **trình bày như slide** (`Ctrl+P`).
- Thu phóng, nút **Vừa khung**.

### 💾 Lưu và chia sẻ
- Lưu sơ đồ vào file `.mmap` (định dạng riêng của MindFlow).
- Nhập XMind / MindMeister / FreeMind / OPML; xuất OPML.

### ✨ Glint
- Thanh giờ và ngày nổi, dùng chung với Focus Wind.

## 💻 Yêu cầu hệ thống

- Windows (đã dùng WebView2 có sẵn trong Windows 11).
- Bản cài đã đóng gói sẵn — không cần cài Python hay Rust để chạy.
- Hoạt động offline; chỉ cần mạng khi kiểm tra cập nhật.

## 📥 Cài đặt

Vào trang [Releases](https://github.com/Twilight-Stargazing/MindFlow/releases) và tải bộ cài (`MindFlow-Setup-<version>.exe`) hoặc file `.exe`.

## 🗂️ Cấu trúc mã nguồn (tóm tắt)

- `rust/` — lõi Rust (cửa sổ, IPC, đọc/ghi `.mmap`, nhập/xuất, lịch sử).
- `ui/index.html` — toàn bộ giao diện + logic sơ đồ.
- `tests/` — test Python (`unittest`) và test logic sơ đồ (Node).
- `build.bat` — build release + bộ cài + tự ghi `latest.json`.
- `VERSION` — xem `version.txt`.
- `main.py` — bản Python cũ (không còn dùng để đóng gói).

## 🛠️ Build

```bat
build.bat
```

Script lần lượt: build `rust/` (`cargo build --release -j 2`) → gom `dist\MindFlow.exe` + `dist\ui\` → Inno Setup → `dist\MindFlow-Setup-<version>.exe` → tự ghi `latest.json` (version + url + sha256).

Đổi phiên bản: sửa **`version.txt`** rồi chạy `build.bat`.

## 🗺️ Kế hoạch

- Xuất sơ đồ ra thêm nhiều định dạng khác.
- Bổ sung thêm phím tắt.
- Cập nhật tự động trong app.

## 🤝 Đóng góp

Mọi góp ý và báo lỗi đều được chào đón — mở [Issue](https://github.com/Twilight-Stargazing/MindFlow/issues) hoặc gửi Pull Request.

## 👤 Tác giả

Twilight-Stargazing

## 📄 Giấy phép

Chưa chọn giấy phép.

---

<a id="english"></a>

# 🧠 MindFlow (English)

[Tiếng Việt](#-mindflow) | **English**

MindFlow is a desktop **mind-mapping** app with a lightweight Vietnamese interface. Start from a blank map or a built-in template, then freely add branches and adjust text and colours. It is made for everyone.

- **UI:** HTML + CSS + JS in a single file (`ui/index.html`), rendered by WebView2.
- **Core:** Rust (`rust/`, using `wry` + `tao`) — **works offline**.
- User data is stored in `%APPDATA%\MindFlow\`.

## ✨ Features

- **Home:** new map, open `.mmap` files, recent files, built-in templates (Brainstorm, Project plan, Study notes, SWOT, Weekly plan).
- **Editing:** add child/sibling nodes, edit text, delete, undo/redo; bold/italic/text colour; node colour.
- **Branches:** fold/unfold (`Ctrl+E`), to-dos (`Space`, with `2/5` progress), cross-links (`Ctrl+L`), grouping (`Ctrl+G`), Zen focus (`Alt+Z`), slide presentation (`Ctrl+P`).
- **Saving & sharing:** save to `.mmap`; import XMind / MindMeister / FreeMind / OPML; export OPML.
- **Glint:** a floating time and date bar, shared with Focus Wind.

## 💻 Requirements

- Windows (WebView2, available on Windows 11).
- The installer is self-contained — no Python or Rust needed to run.
- Works offline; an internet connection is only needed to check for updates.

## 📥 Installation

Go to the [Releases](https://github.com/Twilight-Stargazing/MindFlow/releases) page and download the installer (`MindFlow-Setup-<version>.exe`) or the `.exe`.

## 🛠️ Build

```bat
build.bat
```

Builds `rust/`, packages with Inno Setup into `dist\MindFlow-Setup-<version>.exe`, and writes `latest.json`. Change the version in **`version.txt`**.

## 🗺️ Roadmap

- Export maps to more formats.
- More keyboard shortcuts.
- In-app auto-update.

## 👤 Author

Twilight-Stargazing

## 📄 License

No licence chosen yet.
