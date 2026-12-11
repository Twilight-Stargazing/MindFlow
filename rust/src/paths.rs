// Đường dẫn file/dữ liệu của app. Trong bản dev, BASE là thư mục chứa ui/.
use std::path::PathBuf;

/// Thư mục gốc chứa tài nguyên (ui/, app.ico, version.txt).
pub fn base() -> PathBuf {
    // Cho phép ép thư mục gốc khi chạy dev/test.
    if let Ok(b) = std::env::var("MINDFLOW_BASE") {
        return PathBuf::from(b);
    }
    // Dò ngược từ exe lên tới thư mục có ui/index.html.
    // Bản dev: <base>/rust/target/<profile>/mindflow.exe -> <base>.
    // Bản đóng gói: exe cạnh ui/ -> chính thư mục exe.
    let exe = std::env::current_exe().unwrap_or_default();
    let mut p = exe.parent().map(|d| d.to_path_buf()).unwrap_or_default();
    for _ in 0..6 {
        if p.join("ui").join("index.html").is_file() {
            return p;
        }
        match p.parent() {
            Some(parent) => p = parent.to_path_buf(),
            None => break,
        }
    }
    // Không thấy: trả thư mục exe (để thông báo lỗi rõ ràng hơn).
    exe.parent().map(|d| d.to_path_buf()).unwrap_or_default()
}

/// Thư mục chứa UI (index.html, icon.png) — phục vụ qua custom protocol.
pub fn ui_root() -> PathBuf {
    base().join("ui")
}

/// %APPDATA%\MindFlow (hoặc ~/.config/MindFlow).
pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(dirs::data_dir)
        .or_else(dirs::home_dir)
        .unwrap_or_default();
    base.join("MindFlow")
}

pub fn settings_file() -> PathBuf {
    data_dir().join("settings.json")
}

pub fn history_dir() -> PathBuf {
    data_dir().join("history")
}

/// Khoá dùng chung cho các test đổi biến môi trường APPDATA (toàn tiến trình).
#[cfg(test)]
pub fn test_env_lock() -> std::sync::MutexGuard<'static, ()> {
    static L: std::sync::Mutex<()> = std::sync::Mutex::new(());
    L.lock().unwrap_or_else(|e| e.into_inner())
}
