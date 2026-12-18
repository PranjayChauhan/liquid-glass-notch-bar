//! Windows 11 frameless DirectComposition overlay styling.
//!
//! Important Windows 11 DWM stability notes:
//! - Strips `WS_CAPTION | WS_THICKFRAME | WS_BORDER | WS_SYSMENU` from `GWL_STYLE` so Windows
//!   never paints a classic titlebar caption ("Liquid Glass Notch Taskbar") behind the bar.
//! - Keeps DWM non-client rendering intact (no `DWMNCRP_DISABLED` and no `SetWindowRgn`), and
//!   avoids the legacy Win10 `ACCENT_ENABLE_ACRYLICBLURBEHIND` API which causes system-wide
//!   DWM compositor stalls on wide topmost windows.

#[cfg(windows)]
pub fn configure_top_bar_window(hwnd_raw: isize) -> Result<(), String> {
    use std::ffi::c_void;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE,
        DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, GWL_STYLE,
        SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER,
        WS_BORDER, WS_CAPTION, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, WS_POPUP, WS_SYSMENU,
        WS_THICKFRAME,
    };

    if hwnd_raw == 0 {
        return Err("Cannot configure overlay window on null HWND".to_string());
    }

    let hwnd = HWND(hwnd_raw as *mut _);

    unsafe {
        // Strip every non-client window frame/caption bit so no Win32 titlebar can ever appear.
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let strip_mask = (WS_CAPTION.0 | WS_THICKFRAME.0 | WS_BORDER.0 | WS_SYSMENU.0) as isize;
        let clean_style = (style & !strip_mask) | (WS_POPUP.0 as isize);
        SetWindowLongPtrW(hwnd, GWL_STYLE, clean_style);

        // Hide from Alt+Tab and Windows Task View switcher.
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let next_ex = (ex_style | (WS_EX_TOOLWINDOW.0 as isize)) & !(WS_EX_APPWINDOW.0 as isize);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next_ex);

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

        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_NOMOVE
                | SWP_NOSIZE
                | SWP_NOZORDER
                | SWP_NOACTIVATE
                | SWP_NOOWNERZORDER
                | SWP_FRAMECHANGED,
        );
    }

    Ok(())
}

/// Intentionally a zero-cost no-op: legacy Win10 `SetWindowCompositionAttribute(ACCENT_ENABLE_ACRYLICBLURBEHIND)`
/// causes severe Windows 11 DWM compositor lag and double-frame ghosting on wide topmost bars.
/// Visual Liquid Glass translucency is rendered cleanly via hardware-accelerated WebView2 alpha.
pub fn apply_window_acrylic_tint(_hwnd_raw: isize, _is_dark: bool) -> Result<(), String> {
    Ok(())
}

#[cfg(not(windows))]
pub fn configure_top_bar_window(_hwnd_raw: isize) -> Result<(), String> {
    Ok(())
}
