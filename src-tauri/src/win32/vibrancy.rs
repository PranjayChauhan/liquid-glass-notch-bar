//! Windows 11 DWM glass composition and frameless overlay styling.
//!
//! Configures the Tauri WebView2 overlay for razor-sharp per-pixel alpha transparency:
//! - Adds `WS_EX_TOOLWINDOW` so the top bar never clutters Alt+Tab / Win+Tab.
//! - Removes Windows 11 default system window border and corner rounding (`DWMWA_BORDER_COLOR = NONE`,
//!   `DWMWA_WINDOW_CORNER_PREFERENCE = DWMWCP_DONOTROUND`) so no ghost frame appears around the bar.
//! - Extends DWM transparent frame (`DwmExtendFrameIntoClientArea(-1)`) without painting a rectangular
//!   full-window acrylic box across the curved cutout gap or expanded transparent backdrop.

#[cfg(windows)]
pub fn configure_top_bar_window(hwnd_raw: isize) -> Result<(), String> {
    use std::ffi::c_void;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMNCRP_DISABLED, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE,
        DWMWA_NCRENDERING_POLICY, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
    };

    #[repr(C)]
    struct DwmMargins {
        cx_left_width: i32,
        cx_right_width: i32,
        cy_top_height: i32,
        cy_bottom_height: i32,
    }

    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmExtendFrameIntoClientArea(hwnd: *mut c_void, p_mar_inset: *const DwmMargins) -> i32;
    }

    if hwnd_raw == 0 {
        return Err("Cannot configure vibrancy on null HWND".to_string());
    }

    let hwnd = HWND(hwnd_raw as *mut _);

    unsafe {
        // Hide from Alt+Tab and Windows Task View switcher.
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let next_style = (ex_style | (WS_EX_TOOLWINDOW.0 as isize)) & !(WS_EX_APPWINDOW.0 as isize);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next_style);

        // Disable non-client DWM frame rendering and Win11 rounded corners/borders on the outer overlay.
        let nc_policy = DWMNCRP_DISABLED.0;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_NCRENDERING_POLICY,
            &nc_policy as *const _ as *const c_void,
            std::mem::size_of_val(&nc_policy) as u32,
        );

        let corner_pref = DWMWCP_DONOTROUND.0;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner_pref as *const _ as *const c_void,
            std::mem::size_of_val(&corner_pref) as u32,
        );

        let border_none: u32 = DWMWA_COLOR_NONE;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &border_none as *const _ as *const c_void,
            std::mem::size_of_val(&border_none) as u32,
        );

        // Enable clean per-pixel alpha glass compositing without a rectangular gray blur box.
        let margins = DwmMargins {
            cx_left_width: -1,
            cx_right_width: -1,
            cy_top_height: -1,
            cy_bottom_height: -1,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd.0, &margins);
    }

    Ok(())
}

#[cfg(not(windows))]
pub fn configure_top_bar_window(_hwnd_raw: isize) -> Result<(), String> {
    Ok(())
}
