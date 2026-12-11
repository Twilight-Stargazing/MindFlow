# Changelog — MindFlow

<!-- Ghi thay đổi mới ở TRÊN CÙNG (mới nhất trước). Đăng update xong thì xoá hết nội dung, để lại khung này. -->

## [Chưa phát hành]

### 11/12/2026 — 1.1.0: README, .gitignore, tự ghi latest.json khi build
- **Thêm `README.md`** (tiếng Việt + English) mô tả đúng bản hiện tại (lõi Rust/wry, chạy offline), thay README cũ còn nói Python.
- **Thêm `.gitignore`** (bỏ `dist/`, `build/`, `venv/`, `rust/target/`, `__pycache__/`…) để không đẩy file thừa lên GitHub.
- **Tự ghi `latest.json` khi build:** `build.bat` sau khi tạo bộ cài sẽ gọi `scripts/write-latest.ps1` để ghi `version`, `url` (đúng repo) và `sha256` của bộ cài — phục vụ cập nhật tự động sau này.
- **Một nguồn version:** phiên bản nằm ở `version.txt` (build.bat đọc vào tên bộ cài). Bản này đánh dấu `1.1.0`.

### 11/12/2026 — Bỏ cửa sổ console, nhúng icon vào exe
- **Bỏ cửa sổ console đen:** exe bản release trước là console subsystem nên Windows mở kèm cửa sổ console; đóng cửa sổ đó là thoát luôn app. Nay bản release dùng `windows_subsystem = "windows"` (`rust/src/main.rs`) → chỉ còn cửa sổ app.
- **Nhúng icon vào exe:** thêm `rust/build.rs` nhúng `app.ico` vào `MindFlow.exe` bằng `rc.exe` của Windows SDK. Trước đây exe không có resource nên taskbar/thanh tiêu đề/Explorer/Start Menu hiện icon mặc định; nay hiện đúng icon MindFlow.
- **Lối tắt Start Menu:** thêm `MindFlow.lnk` trong `%APPDATA%\Microsoft\Windows\Start Menu\Programs` (cùng cách các app khác) để MindFlow hiện trong danh sách ứng dụng của Windows.

### 10/12/2026 — Gập nhánh, việc cần làm, liên kết chéo, nhóm, trình bày
- **Gập/mở nhánh**: bấm dấu `+/−` cạnh nhánh hoặc `Ctrl+E`; con cháu ẩn khỏi sơ đồ nhưng vẫn giữ nguyên trong file. Nhảy tới kết quả tìm kiếm tự mở nhánh cha đang gập.
- **Việc cần làm**: hộp `☐` trên nhánh (hiện khi trỏ chuột), bấm hoặc `Space` để đánh dấu xong → gạch ngang chữ; nhánh cha hiện tiến độ `2/5`. Bật/tắt trong hộp Ghi chú/icon.
- **Áp cả nhánh**: nút đổi màu nút cho toàn bộ nhánh con cháu.
- **Tập trung (Zen)**: `Alt+Z` ẩn thanh công cụ, `Esc` thoát.
- **Sắp xếp**: nút xếp lại toàn bộ nhánh về bố cục gọn (bỏ vị trí kéo tay).
- **Liên kết chéo**: `Ctrl+bấm` chọn 2 nhánh rồi `Ctrl+L` (hoặc nút "Nối chéo") để vẽ đường nối giữa hai nhánh bất kỳ; bấm lại để bỏ.
- **Nhóm / khung bao**: chọn các nhánh rồi `Ctrl+G` (hoặc nút "Nhóm") để gom vào một khung có tên riêng; đặt tên trong hộp Ghi chú, bấm lại để bỏ nhóm.
- **Trình bày**: `Ctrl+P` (hoặc nút "Trình bày") chiếu lần lượt từng nhánh như slide; `←`/`→` chuyển, `Home`/`End` nhảy đầu/cuối, `Esc` thoát.
