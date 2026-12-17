//! Windows 11 DWM glass composition, behind-window Acrylic blur (`SetWindowCompositionAttribute`),
//! and frameless overlay styling.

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

        // Enable clean per-pixel alpha glass compositing.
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

/// Apply real behind-window DWM Acrylic blur (`ACCENT_ENABLE_ACRYLICBLURBEHIND`) via
/// `SetWindowCompositionAttribute`. Combined with `SetWindowRgn` in `appbar.rs`, Windows blurs
/// desktop wallpaper and windows *only* inside the sculpted top bar, floating pill, and expanded card.
#[cfg(windows)]
pub fn apply_window_acrylic_tint(hwnd_raw: isize, is_dark: bool) -> Result<(), String> {
    use std::ffi::c_void;
    use windows::core::{PCSTR, PCWSTR};
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};

    #[repr(C)]
    struct AccentPolicy {
        accent_state: u32,
        accent_flags: u32,
        gradient_color: u32, // 0xAABBGGRR
        animation_id: u32,
    }

    #[repr(C)]
    struct WindowCompositionAttribData {
        attrib: u32, // WCA_ACCENT_POLICY = 19
        pv_data: *mut c_void,
        cb_data: u32,
    }

    type SetWindowCompositionAttributeFn =
        unsafe extern "system" fn(*mut c_void, *mut WindowCompositionAttribData) -> i32;

    if hwnd_raw == 0 {
        return Ok(());
    }

    // 0xAABBGGRR: Smoked dark crystal vs bright crystal frost behind-window Acrylic tint
    let gradient_color: u32 = if is_dark { 0x6616_100E } else { 0x44FF_F9F5 };
    let mut policy = AccentPolicy {
        accent_state: 4, // ACCENT_ENABLE_ACRYLICBLURBEHIND
        accent_flags: 2, // Use custom gradient color
        gradient_color,
        animation_id: 0,
    };

    let mut data = WindowCompositionAttribData {
        attrib: 19,
        pv_data: &mut policy as *mut _ as *mut c_void,
        cb_data: std::mem::size_of::<AccentPolicy>() as u32,
    };

    let user32_w = crate::win32::to_wide("user32.dll");
    unsafe {
        if let Ok(hmod) = GetModuleHandleW(PCWSTR(user32_w.as_ptr())) {
            if let Some(proc) = GetProcAddress(hmod, PCSTR(c"SetWindowCompositionAttribute".as_ptr() as *const u8)) {
                let func: SetWindowCompositionAttributeFn = std::mem::transmute(proc);
                let _ = func(hwnd_raw as *mut c_void, &mut data);
            }
        }
    }

    Ok(())
}

#[cfg(not(windows))]
pub fn configure_top_bar_window(_hwnd_raw: isize) -> Result<(), String> {
    Ok(())
}

#[cfg(not(windows))]
pub fn apply_window_acrylic_tint(_hwnd_raw: isize, _is_dark: bool) -> Result<(), String> {
    Ok(())
}
