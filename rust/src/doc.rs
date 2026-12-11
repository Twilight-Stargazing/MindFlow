// Đọc/ghi file sơ đồ .mmap. Port từ read_doc/write_doc trong main.py.
use std::path::Path;

use serde_json::Value;

/// Đọc .mmap: phải là JSON object có "root" là object.
pub fn read_doc(path: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let d: Value = serde_json::from_str(&text).map_err(|_| "không phải JSON".to_string())?;
    if !d.is_object() || !d.get("root").map(|r| r.is_object()).unwrap_or(false) {
        return Err("không phải file sơ đồ MindFlow".into());
    }
    Ok(d)
}

/// Ghi .mmap: kiểm tra JSON trước, ghi qua .tmp rồi replace (an toàn, không để file dở).
pub fn write_doc(path: &Path, text: &str) -> Result<(), String> {
    serde_json::from_str::<Value>(text).map_err(|_| "không phải JSON".to_string())?;
    let tmp = path.with_file_name(format!(
        "{}.tmp",
        path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
    ));
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn roundtrip_vietnamese() {
        let dir = std::env::temp_dir().join(format!("mf_doc_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("x.mmap");
        let doc = json!({"v":1,"root":{"id":"a","t":"Sơ đồ tư duy","c":[]}});
        let text = serde_json::to_string(&doc).unwrap();
        write_doc(&p, &text).unwrap();
        assert_eq!(read_doc(&p).unwrap(), doc);
        assert!(!dir.join("x.mmap.tmp").exists());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn bad_files_rejected() {
        let dir = std::env::temp_dir().join(format!("mf_bad_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("bad.mmap");
        std::fs::write(&p, r#"{"khong":"co root"}"#).unwrap();
        assert!(read_doc(&p).is_err());
        std::fs::write(&p, "khong phai json").unwrap();
        assert!(read_doc(&p).is_err());
        let y = dir.join("y.mmap");
        assert!(write_doc(&y, "khong phai json").is_err());
        assert!(!y.exists());
        std::fs::remove_dir_all(&dir).ok();
    }
}
