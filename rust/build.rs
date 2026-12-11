// build.rs — nhúng app.ico vào exe để Windows hiện icon ở Explorer/taskbar/Start Menu.
// Dùng rc.exe có sẵn trong Windows SDK; không thêm crate nào.
use std::path::PathBuf;
use std::process::Command;

fn find_rc() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("RC") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            let c = dir.join("rc.exe");
            if c.is_file() {
                return Some(c);
            }
        }
    }
    for root in [
        r"C:\Program Files (x86)\Windows Kits\10\bin",
        r"C:\Program Files\Windows Kits\10\bin",
    ] {
        if let Ok(rd) = std::fs::read_dir(root) {
            let mut vers: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
            vers.sort();
            for v in vers.iter().rev() {
                let c = v.join("x64").join("rc.exe");
                if c.is_file() {
                    return Some(c);
                }
            }
        }
    }
    None
}

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    // app.ico nằm ở thư mục app, cạnh rust/.
    let ico = manifest.parent().unwrap_or(&manifest).join("app.ico");
    println!("cargo:rerun-if-changed={}", ico.display());
    if !ico.is_file() {
        println!("cargo:warning=khong thay app.ico, bo qua nhung icon");
        return;
    }
    let Some(rc) = find_rc() else {
        println!("cargo:warning=khong thay rc.exe, bo qua nhung icon");
        return;
    };
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let rc_file = out.join("mindflow.rc");
    let res_file = out.join("mindflow.res");
    // forward slash: rc.exe (Windows) đọc được, tránh lỗi escape '\\' trong .rc.
    let ico_slash = ico.to_string_lossy().replace('\\', "/");
    std::fs::write(&rc_file, format!("1 ICON \"{ico_slash}\"\n")).unwrap();
    let status = Command::new(&rc)
        .arg("/nologo")
        .arg(format!("/fo{}", res_file.display()))
        .arg(&rc_file)
        .status();
    match status {
        Ok(s) if s.success() => println!("cargo:rustc-link-arg-bins={}", res_file.display()),
        _ => println!("cargo:warning=rc.exe loi, bo qua nhung icon"),
    }
}
