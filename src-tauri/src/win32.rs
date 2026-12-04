//! Các thao tác cửa sổ con Win32 và quản lý năng lượng WebView2.

#[cfg(target_os = "windows")]
pub fn win32_hide_hwnd(raw_hwnd: isize) {
    #[link(name = "user32")]
    extern "system" {
        fn ShowWindow(hWnd: *mut std::ffi::c_void, nCmdShow: i32) -> i32;
        fn SetWindowPos(
            hWnd: *mut std::ffi::c_void,
            hWndInsertAfter: *mut std::ffi::c_void,
            X: i32,
            Y: i32,
            cx: i32,
            cy: i32,
            uFlags: u32,
        ) -> i32;
    }
    if raw_hwnd == 0 {
        return;
    }
    unsafe {
        let hwnd_ptr = raw_hwnd as *mut std::ffi::c_void;
        // SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_HIDEWINDOW
        let _ = SetWindowPos(
            hwnd_ptr,
            std::ptr::null_mut(),
            -32000,
            -32000,
            0,
            0,
            0x0001 | 0x0004 | 0x0010 | 0x0080,
        );
        // SW_HIDE = 0
        let _ = ShowWindow(hwnd_ptr, 0);
    }
}

#[cfg(not(target_os = "windows"))]
pub fn win32_hide_hwnd(_raw_hwnd: isize) {}

#[cfg(target_os = "windows")]
pub fn win32_show_hwnd(raw_hwnd: isize, x: i32, y: i32, w: u32, h: u32) {
    #[link(name = "user32")]
    extern "system" {
        fn ShowWindow(hWnd: *mut std::ffi::c_void, nCmdShow: i32) -> i32;
        fn SetWindowPos(
            hWnd: *mut std::ffi::c_void,
            hWndInsertAfter: *mut std::ffi::c_void,
            X: i32,
            Y: i32,
            cx: i32,
            cy: i32,
            uFlags: u32,
        ) -> i32;
    }
    if raw_hwnd == 0 {
        return;
    }
    unsafe {
        let hwnd_ptr = raw_hwnd as *mut std::ffi::c_void;
        // SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW
        // Tránh SWP_FRAMECHANGED để không ép WebView2 tính lại layout khi kéo cửa sổ
        let _ = SetWindowPos(
            hwnd_ptr,
            std::ptr::null_mut(),
            x,
            y,
            w as i32,
            h as i32,
            0x0004 | 0x0010 | 0x0040,
        );
        // SW_SHOWNOACTIVATE = 4
        let _ = ShowWindow(hwnd_ptr, 4);
    }
}

#[cfg(not(target_os = "windows"))]
pub fn win32_show_hwnd(_raw_hwnd: isize, _x: i32, _y: i32, _w: u32, _h: u32) {}

#[cfg(target_os = "windows")]
pub fn win32_allow_drag_drop_messages(raw_hwnd: isize) {
    #[link(name = "user32")]
    extern "system" {
        fn ChangeWindowMessageFilterEx(
            hWnd: *mut std::ffi::c_void,
            message: u32,
            action: u32,
            pChangeFilterStruct: *mut std::ffi::c_void,
        ) -> i32;
    }
    #[link(name = "shell32")]
    extern "system" {
        fn DragAcceptFiles(hWnd: *mut std::ffi::c_void, fAccept: i32);
    }
    if raw_hwnd == 0 {
        return;
    }
    unsafe {
        let hwnd_ptr = raw_hwnd as *mut std::ffi::c_void;
        // MSGFLT_ALLOW = 1
        // WM_DROPFILES = 0x0233, WM_COPYDATA = 0x004A, WM_COPYGLOBALDATA = 0x0049
        let _ = ChangeWindowMessageFilterEx(hwnd_ptr, 0x0233, 1, std::ptr::null_mut());
        let _ = ChangeWindowMessageFilterEx(hwnd_ptr, 0x004A, 1, std::ptr::null_mut());
        let _ = ChangeWindowMessageFilterEx(hwnd_ptr, 0x0049, 1, std::ptr::null_mut());
        DragAcceptFiles(hwnd_ptr, 1);
    }
}

#[cfg(not(target_os = "windows"))]
pub fn win32_allow_drag_drop_messages(_raw_hwnd: isize) {}

/// Biến cửa sổ chat thành cửa sổ CON thật sự (WS_CHILD) của cửa sổ chính.
#[cfg(target_os = "windows")]
pub fn win32_attach_as_child(raw_hwnd: isize, raw_parent: isize) {
    #[link(name = "user32")]
    extern "system" {
        fn SetParent(
            hWnd: *mut std::ffi::c_void,
            hWndNewParent: *mut std::ffi::c_void,
        ) -> *mut std::ffi::c_void;
        fn GetWindowLongPtrW(hWnd: *mut std::ffi::c_void, nIndex: i32) -> isize;
        fn SetWindowLongPtrW(hWnd: *mut std::ffi::c_void, nIndex: i32, dwNewLong: isize) -> isize;
        fn SetWindowPos(
            hWnd: *mut std::ffi::c_void,
            hWndInsertAfter: *mut std::ffi::c_void,
            X: i32,
            Y: i32,
            cx: i32,
            cy: i32,
            uFlags: u32,
        ) -> i32;
    }
    if raw_hwnd == 0 || raw_parent == 0 {
        return;
    }

    const GWL_STYLE: i32 = -16;
    const WS_CHILD: isize = 0x4000_0000;
    const WS_POPUP: isize = 0x8000_0000u32 as isize;

    unsafe {
        let hwnd_ptr = raw_hwnd as *mut std::ffi::c_void;
        let parent_ptr = raw_parent as *mut std::ffi::c_void;
        let style = GetWindowLongPtrW(hwnd_ptr, GWL_STYLE);
        let new_style = (style & !WS_POPUP) | WS_CHILD;
        SetWindowLongPtrW(hwnd_ptr, GWL_STYLE, new_style);
        SetParent(hwnd_ptr, parent_ptr);
        // SWP_FRAMECHANGED | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE
        let _ = SetWindowPos(
            hwnd_ptr,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            0x0020 | 0x0004 | 0x0010 | 0x0002 | 0x0001,
        );
    }
}

#[cfg(not(target_os = "windows"))]
pub fn win32_attach_as_child(_raw_hwnd: isize, _raw_parent: isize) {}

/// Đặt chế độ tiết kiệm cho WebView2 của một tài khoản.
#[cfg(target_os = "windows")]
pub fn set_webview_power(win: &tauri::WebviewWindow, sleep: bool, low_memory: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_19, ICoreWebView2_3, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    };
    use windows::core::Interface;

    let _ = win.with_webview(move |pw| unsafe {
        let controller = pw.controller();
        let Ok(core) = controller.CoreWebView2() else {
            return;
        };
        let set_memory_level = || {
            if let Ok(core19) = core.cast::<ICoreWebView2_19>() {
                let level = if low_memory {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
                } else {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
                };
                let _ = core19.SetMemoryUsageTargetLevel(level);
            }
        };
        let core3 = core.cast::<ICoreWebView2_3>().ok();
        if sleep {
            set_memory_level();
            let _ = controller.SetIsVisible(false);
            if let Some(core3) = core3 {
                let handler =
                    webview2_com::TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(())));
                let _ = core3.TrySuspend(&handler);
            }
        } else {
            // Resume đặt lại mức bộ nhớ về Normal, nên phải đặt mức sau khi đã đánh thức.
            let _ = controller.SetIsVisible(true);
            if let Some(core3) = core3 {
                let _ = core3.Resume();
            }
            set_memory_level();
        }
    });
}

#[cfg(not(target_os = "windows"))]
pub fn set_webview_power(_win: &tauri::WebviewWindow, _sleep: bool, _low_memory: bool) {}

/// Ép WebView2 vẽ lại bằng cách tắt/bật `IsVisible` của controller.
#[cfg(target_os = "windows")]
pub fn repaint_webview(win: &tauri::WebviewWindow) {
    let _ = win.with_webview(|pw| unsafe {
        let controller = pw.controller();
        let _ = controller.SetIsVisible(false);
        let _ = controller.SetIsVisible(true);
    });
}

#[cfg(not(target_os = "windows"))]
pub fn repaint_webview(_win: &tauri::WebviewWindow) {}
