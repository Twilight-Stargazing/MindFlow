// Tiện ích Windows: hộp thoại, thanh tiêu đề, icon, shortcut. Port từ main.py.
// Dùng extern trực tiếp, không thêm crate winapi (chỉ vài hàm).

#[cfg(windows)]
mod ffi {
    #[link(name = "user32")]
    extern "system" {
        pub fn MessageBoxW(hwnd: isize, text: *const u16, caption: *const u16, u_type: u32) -> i32;
        pub fn SendMessageW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> isize;
        pub fn LoadImageW(
            hinst: isize,
            name: *const u16,
            u_type: u32,
            cx: i32,
            cy: i32,
            fu_load: u32,
        ) -> isize;
        pub fn GetSystemMetrics(index: i32) -> i32;
    }
    #[link(name = "dwmapi")]
    extern "system" {
        pub fn DwmSetWindowAttribute(
            hwnd: isize,
            attr: u32,
            value: *const std::ffi::c_void,
            size: u32,
        ) -> i32;
    }
}

/// HWND của cửa sổ tao (Windows).
#[cfg(windows)]
fn hwnd(window: &tao::window::Window) -> isize {
    use tao::platform::windows::WindowExtWindows;
    window.hwnd() as isize
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Hộp thoại Yes/No (hoặc OK). Trả true nếu bấm Yes (hoặc OK/info).
pub fn msgbox(text: &str, yes_no: bool) -> bool {
    #[cfg(windows)]
    {
        const MB_ICONQUESTION: u32 = 0x20;
        const MB_ICONINFORMATION: u32 = 0x40;
        const MB_YESNO: u32 = 0x04;
        const MB_TOPMOST: u32 = 0x0004_0000;
        const IDYES: i32 = 6;
        let t = wide(text);
        let c = wide(crate::store::APP);
        let flags = MB_TOPMOST | if yes_no { MB_YESNO | MB_ICONQUESTION } else { MB_ICONINFORMATION };
        let r = unsafe { ffi::MessageBoxW(0, t.as_ptr(), c.as_ptr(), flags) };
        return r == IDYES;
    }
    #[cfg(not(windows))]
    {
        let _ = (text, yes_no);
        true
    }
}

/// Thanh tiêu đề tối cho khớp giao diện (Win 10 2004+/Win 11). Lỗi thì bỏ qua.
pub fn titlebar(window: &tao::window::Window, dark: bool) {
    #[cfg(windows)]
    {
        const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
        let v: i32 = if dark { 1 } else { 0 };
        unsafe {
            ffi::DwmSetWindowAttribute(
                hwnd(window),
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &v as *const i32 as *const std::ffi::c_void,
                4,
            );
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (window, dark);
    }
}

/// Đặt icon app (app.ico) lên thanh tiêu đề + taskbar. Lỗi thì bỏ qua.
pub fn window_icon(window: &tao::window::Window) {
    #[cfg(windows)]
    {
        const IMAGE_ICON: u32 = 1;
        const LR_LOADFROMFILE: u32 = 0x10;
        const WM_SETICON: u32 = 128;
        // ICON_SMALL (0) và ICON_BIG (1); lấy kích cỡ chuẩn của hệ thống.
        const SM_CXSMICON: i32 = 49;
        const SM_CYSMICON: i32 = 50;
        const SM_CXICON: i32 = 11;
        const SM_CYICON: i32 = 12;

        let icon_path = crate::paths::base().join("app.ico");
        let p = wide(&icon_path.to_string_lossy());
        let h = hwnd(window);
        unsafe {
            let small_w = ffi::GetSystemMetrics(SM_CXSMICON);
            let small_h = ffi::GetSystemMetrics(SM_CYSMICON);
            let big_w = ffi::GetSystemMetrics(SM_CXICON);
            let big_h = ffi::GetSystemMetrics(SM_CYICON);
            let small = ffi::LoadImageW(0, p.as_ptr(), IMAGE_ICON, small_w, small_h, LR_LOADFROMFILE);
            let big = ffi::LoadImageW(0, p.as_ptr(), IMAGE_ICON, big_w, big_h, LR_LOADFROMFILE);
            if small != 0 {
                ffi::SendMessageW(h, WM_SETICON, 0, small);
            }
            if big != 0 {
                ffi::SendMessageW(h, WM_SETICON, 1, big);
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = window;
    }
}
