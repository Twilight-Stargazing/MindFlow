// Hộp thoại chọn file/thư mục của OS (rfd). Port từ _dlg/create_file_dialog trong main.py.
use rfd::FileDialog;

/// Bộ lọc file dùng chung cho open/save .mmap.
fn mmap_filter() -> (String, Vec<String>) {
    ("Sơ đồ MindFlow (*.mmap)".into(), vec!["mmap".into()])
}

pub fn open_mmap() -> Option<String> {
    FileDialog::new().add_filter("mmap", &["mmap"]).pick_file().map(path_str)
}

pub fn open_import() -> Option<String> {
    FileDialog::new()
        .add_filter("Tất cả (*.*)", &["*"])
        .pick_file()
        .map(path_str)
}

/// Lưu .mmap; `dir` là thư mục gợi ý (thường là sync_dir), `name` là tên file gợi ý.
pub fn save_mmap(dir: Option<&str>, name: &str) -> Option<String> {
    let (label, ext) = mmap_filter();
    let mut d = FileDialog::new().add_filter(&label, &ext).set_file_name(name);
    if let Some(dir) = dir {
        if !dir.is_empty() {
            d = d.set_directory(dir);
        }
    }
    d.save_file().map(path_str)
}

pub fn save_opml(name: &str) -> Option<String> {
    FileDialog::new()
        .add_filter("OPML (*.opml)", &["opml"])
        .add_filter("Tất cả (*.*)", &["*"])
        .set_file_name(name)
        .save_file()
        .map(path_str)
}

pub fn pick_folder() -> Option<String> {
    FileDialog::new().pick_folder().map(path_str)
}

fn path_str(p: std::path::PathBuf) -> String {
    p.to_string_lossy().into_owned()
}
