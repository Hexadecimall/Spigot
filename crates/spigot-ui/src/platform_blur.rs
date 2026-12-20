#[cfg(target_os = "macos")]
pub fn apply_window_blur(radius: i64) {
    use std::ffi::{CStr, c_void};

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGSMainConnectionID() -> *mut c_void;
        fn CGSSetWindowBackgroundBlurRadius(
            connection_id: *mut c_void,
            window_id: isize,
            radius: i64,
        ) -> i32;
    }

    #[link(name = "objc")]
    unsafe extern "C" {
        fn objc_getClass(name: *const i8) -> *mut c_void;
        fn sel_registerName(name: *const i8) -> *mut c_void;
        fn objc_msgSend();
    }

    unsafe {
        let msg_send_id: extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void =
            std::mem::transmute(objc_msgSend as *const ());
        let msg_send_usize: extern "C" fn(*mut c_void, *mut c_void) -> usize =
            std::mem::transmute(objc_msgSend as *const ());
        let msg_send_at: extern "C" fn(*mut c_void, *mut c_void, usize) -> *mut c_void =
            std::mem::transmute(objc_msgSend as *const ());
        let msg_send_isize: extern "C" fn(*mut c_void, *mut c_void) -> isize =
            std::mem::transmute(objc_msgSend as *const ());

        let ns_app_cls = objc_getClass(CStr::from_bytes_with_nul_unchecked(b"NSApplication\0").as_ptr());
        if ns_app_cls.is_null() {
            return;
        }
        let sel_shared = sel_registerName(CStr::from_bytes_with_nul_unchecked(b"sharedApplication\0").as_ptr());
        let app = msg_send_id(ns_app_cls, sel_shared);
        if app.is_null() {
            return;
        }
        let sel_windows = sel_registerName(CStr::from_bytes_with_nul_unchecked(b"windows\0").as_ptr());
        let windows = msg_send_id(app, sel_windows);
        if windows.is_null() {
            return;
        }
        let sel_count = sel_registerName(CStr::from_bytes_with_nul_unchecked(b"count\0").as_ptr());
        let sel_obj_at = sel_registerName(CStr::from_bytes_with_nul_unchecked(b"objectAtIndex:\0").as_ptr());
        let sel_win_num = sel_registerName(CStr::from_bytes_with_nul_unchecked(b"windowNumber\0").as_ptr());

        let count = msg_send_usize(windows, sel_count);
        let conn = CGSMainConnectionID();
        for i in 0..count {
            let win = msg_send_at(windows, sel_obj_at, i);
            if !win.is_null() {
                let win_num = msg_send_isize(win, sel_win_num);
                if win_num > 0 {
                    CGSSetWindowBackgroundBlurRadius(conn, win_num, radius);
                }
            }
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub fn apply_window_blur(_radius: i64) {}
