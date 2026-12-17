//! Top-edge Windows AppBar registration (`SHAppBarMessage`), dynamic click-through window region
//! management (`SetWindowRgn`), and fullscreen application detector.

use std::sync::Mutex;

use once_cell::sync::Lazy;

use crate::models::{HitRect, NotchBoundsPayload};

/// Logical height (px at 96 DPI) reserved at the top edge of the primary monitor.
pub const TOP_BAR_LOGICAL_HEIGHT: f64 = 48.0;

/// Default collapsed overlay window logical height (48px bar + subtle shadow clearance).
pub const COLLAPSED_WINDOW_LOGICAL_HEIGHT: f64 = 56.0;

/// Physical hit region rectangle converted from logical frontend coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhysicalHitRegion {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub rounded_radius: i32,
}

static REGISTERED_APPBAR_HWND: Lazy<Mutex<Option<isize>>> = Lazy::new(|| Mutex::new(None));

/// Compute clamped physical pixel hit-regions from a frontend `NotchBoundsPayload`.
///
/// Keeps top-bar strip rectangles crisp (`rounded_radius = 0`) and rounds floating expanded notch
/// cards (`rounded_radius = round(24 * dpi_scale)`) so transparent space outside the card is
/// 100% click-through and free of rectangular artifacts.
pub fn compute_physical_hit_regions(
    bounds: &NotchBoundsPayload,
    screen_width_px: i32,
    dpi_scale: f64,
) -> (i32, Vec<PhysicalHitRegion>) {
    let scale = dpi_scale.clamp(1.0, 4.0);
    let min_height_logical = if bounds.expanded {
        bounds.window_height.max(TOP_BAR_LOGICAL_HEIGHT)
    } else {
        bounds
            .window_height
            .clamp(TOP_BAR_LOGICAL_HEIGHT, 96.0)
    };
    let window_height_px = (min_height_logical * scale).ceil() as i32;

    let mut regions = Vec::with_capacity(bounds.hit_rects.len().max(1));

    for rect in &bounds.hit_rects {
        if rect.width <= 0.0 || rect.height <= 0.0 {
            continue;
        }
        let left = (rect.x * scale).floor().max(0.0) as i32;
        let top = (rect.y * scale).floor().max(0.0) as i32;
        let right = ((rect.x + rect.width) * scale)
            .ceil()
            .min(screen_width_px as f64) as i32;
        let bottom = ((rect.y + rect.height) * scale)
            .ceil()
            .min(window_height_px as f64) as i32;

        if right <= left || bottom <= top {
            continue;
        }

        // Top bar strip stays crisp rectangular; floating notch / expanded card uses rounded corners.
        let is_top_strip = rect.y <= 2.0 && rect.height <= 64.0 && rect.width >= 300.0;
        let rounded_radius = if is_top_strip {
            0
        } else {
            (26.0 * scale).round() as i32
        };

        regions.push(PhysicalHitRegion {
            left,
            top,
            right,
            bottom,
            rounded_radius,
        });
    }

    // Always ensure the top bar strip remains interactive if frontend sent an empty list.
    if regions.is_empty() {
        regions.push(PhysicalHitRegion {
            left: 0,
            top: 0,
            right: screen_width_px.max(1),
            bottom: (TOP_BAR_LOGICAL_HEIGHT * scale).ceil() as i32,
            rounded_radius: 0,
        });
    }

    (window_height_px, regions)
}

/// Evaluate whether a foreground window's rectangle represents a true fullscreen window
/// (distinct from normal maximized windows which stop at our 48px reserved AppBar edge).
pub fn is_rect_covering_monitor(
    win_left: i32,
    win_top: i32,
    win_right: i32,
    win_bottom: i32,
    mon_left: i32,
    mon_top: i32,
    mon_right: i32,
    mon_bottom: i32,
) -> bool {
    let tolerance = 2;
    win_left <= mon_left + tolerance
        && win_top <= mon_top + tolerance
        && win_right >= mon_right - tolerance
        && win_bottom >= mon_bottom - tolerance
}

/// Register our overlay window as a top-docked Windows AppBar reserving `bar_logical_height` px.
#[cfg(windows)]
pub fn register_top_appbar(hwnd_raw: isize, bar_logical_height: f64) -> Result<(), String> {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::UI::Shell::{
        SHAppBarMessage, ABE_TOP, ABM_NEW, ABM_QUERYPOS, ABM_SETPOS, APPBARDATA,
    };
    use windows::Win32::UI::WindowsAndMessaging::WM_USER;

    if hwnd_raw == 0 {
        return Err("Cannot register AppBar with null HWND".to_string());
    }

    let metrics = crate::win32::get_primary_monitor_metrics(Some(hwnd_raw));
    let bar_height_px = (bar_logical_height * metrics.dpi_scale).round() as i32;
    let hwnd = HWND(hwnd_raw as *mut _);

    let mut abd = APPBARDATA {
        cbSize: std::mem::size_of::<APPBARDATA>() as u32,
        hWnd: hwnd,
        uCallbackMessage: WM_USER + 42,
        uEdge: ABE_TOP,
        rc: RECT {
            left: metrics.left,
            top: metrics.top,
            right: metrics.right,
            bottom: metrics.top + bar_height_px,
        },
        ..Default::default()
    };

    unsafe {
        let already_registered = REGISTERED_APPBAR_HWND
            .lock()
            .map(|g| *g == Some(hwnd_raw))
            .unwrap_or(false);

        if !already_registered {
            let _ = SHAppBarMessage(ABM_NEW, &mut abd);
            if let Ok(mut guard) = REGISTERED_APPBAR_HWND.lock() {
                *guard = Some(hwnd_raw);
            }
        }

        let _ = SHAppBarMessage(ABM_QUERYPOS, &mut abd);
        abd.rc.left = metrics.left;
        abd.rc.right = metrics.right;
        abd.rc.bottom = abd.rc.top + bar_height_px;
        let _ = SHAppBarMessage(ABM_SETPOS, &mut abd);
    }

    // Position the overlay window cleanly at the top edge at collapsed height.
    let default_bounds = NotchBoundsPayload {
        expanded: false,
        window_height: COLLAPSED_WINDOW_LOGICAL_HEIGHT,
        hit_rects: vec![HitRect {
            x: 0.0,
            y: 0.0,
            width: metrics.width() as f64 / metrics.dpi_scale,
            height: COLLAPSED_WINDOW_LOGICAL_HEIGHT,
        }],
    };
    apply_notch_window_bounds(hwnd_raw, &default_bounds)
}

#[cfg(not(windows))]
pub fn register_top_appbar(_hwnd_raw: isize, _bar_logical_height: f64) -> Result<(), String> {
    Ok(())
}

/// Remove the registered Windows AppBar so desktop work-area returns to normal.
#[cfg(windows)]
pub fn unregister_top_appbar() {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Shell::{SHAppBarMessage, ABM_REMOVE, APPBARDATA};

    let hwnd_opt = REGISTERED_APPBAR_HWND
        .lock()
        .ok()
        .and_then(|mut g| g.take());

    if let Some(hwnd_raw) = hwnd_opt {
        if hwnd_raw != 0 {
            let mut abd = APPBARDATA {
                cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                hWnd: HWND(hwnd_raw as *mut _),
                ..Default::default()
            };
            unsafe {
                let _ = SHAppBarMessage(ABM_REMOVE, &mut abd);
            }
        }
    }
}

#[cfg(not(windows))]
pub fn unregister_top_appbar() {}

/// Dynamically resize the top overlay window and apply `SetWindowRgn` for crisp click-through.
#[cfg(windows)]
pub fn apply_notch_window_bounds(
    hwnd_raw: isize,
    bounds: &NotchBoundsPayload,
) -> Result<(), String> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::{
        CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, SetWindowRgn, HRGN, RGN_OR,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOOWNERZORDER,
    };

    if hwnd_raw == 0 {
        return Ok(());
    }

    let metrics = crate::win32::get_primary_monitor_metrics(Some(hwnd_raw));
    let screen_w = metrics.width();
    let (height_px, regions) = compute_physical_hit_regions(bounds, screen_w, metrics.dpi_scale);
    let hwnd = HWND(hwnd_raw as *mut _);

    unsafe {
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            metrics.left,
            metrics.top,
            screen_w,
            height_px,
            SWP_NOACTIVATE | SWP_NOOWNERZORDER,
        );

        if bounds.expanded && !regions.is_empty() {
            let combined = CreateRectRgn(0, 0, 0, 0);
            for r in &regions {
                let part = if r.rounded_radius > 0 {
                    CreateRoundRectRgn(
                        r.left,
                        r.top,
                        r.right,
                        r.bottom,
                        r.rounded_radius * 2,
                        r.rounded_radius * 2,
                    )
                } else {
                    CreateRectRgn(r.left, r.top, r.right, r.bottom)
                };
                if !part.is_invalid() {
                    let _ = CombineRgn(combined, combined, part, RGN_OR);
                    let _ = DeleteObject(part);
                }
            }
            // Note: SetWindowRgn takes ownership of `combined` on success.
            if SetWindowRgn(hwnd, combined, true) == 0 {
                let _ = DeleteObject(combined);
            }
        } else {
            // Collapsed: clear custom region so full 56px top bar + shadow renders cleanly.
            let _ = SetWindowRgn(hwnd, HRGN::default(), true);
        }
    }

    Ok(())
}

#[cfg(not(windows))]
pub fn apply_notch_window_bounds(
    _hwnd_raw: isize,
    _bounds: &NotchBoundsPayload,
) -> Result<(), String> {
    Ok(())
}

/// Temporarily hide/lower or restore our top overlay window when fullscreen apps are active.
#[cfg(windows)]
pub fn set_window_fullscreen_hidden(hwnd_raw: isize, hidden: bool) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, ShowWindow, HWND_BOTTOM, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE,
        SWP_NOOWNERZORDER, SWP_NOSIZE, SW_HIDE, SW_SHOWNOACTIVATE,
    };

    if hwnd_raw == 0 {
        return;
    }
    let hwnd = HWND(hwnd_raw as *mut _);
    unsafe {
        if hidden {
            let _ = SetWindowPos(
                hwnd,
                HWND_BOTTOM,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            );
            let _ = ShowWindow(hwnd, SW_HIDE);
        } else {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            );
        }
    }
}

#[cfg(not(windows))]
pub fn set_window_fullscreen_hidden(_hwnd_raw: isize, _hidden: bool) {}

/// Detect whether a fullscreen video, game, or presentation is currently active on the primary monitor.
#[cfg(windows)]
pub fn detect_fullscreen_active(our_hwnd: Option<isize>) -> bool {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::UI::Shell::{
        SHQueryUserNotificationState, QUNS_RUNNING_D3D_FULL_SCREEN,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetForegroundWindow, GetWindowRect, IsIconic, IsWindowVisible,
    };

    unsafe {
        // 1. Direct3D exclusive fullscreen check
        if let Ok(state) = SHQueryUserNotificationState() {
            if state == QUNS_RUNNING_D3D_FULL_SCREEN {
                return true;
            }
        }

        // 2. Borderless fullscreen foreground window check (YouTube fullscreen, games, VLC)
        let fg = GetForegroundWindow();
        if fg.is_invalid() || !IsWindowVisible(fg).as_bool() || IsIconic(fg).as_bool() {
            return false;
        }
        if let Some(ours) = our_hwnd {
            if fg == HWND(ours as *mut _) {
                return false;
            }
        }

        let mut class_buf = [0u16; 128];
        let len = GetClassNameW(fg, &mut class_buf);
        if len > 0 {
            let class_name = String::from_utf16_lossy(&class_buf[..len as usize]);
            if matches!(
                class_name.as_str(),
                "Progman"
                    | "WorkerW"
                    | "Shell_TrayWnd"
                    | "Shell_SecondaryTrayWnd"
                    | "Windows.UI.Core.CoreWindow"
                    | "XamlExplorerHostIslandWindow"
                    | "NotifyIconOverflowWindow"
            ) {
                return false;
            }
        }

        let mut win_rc = RECT::default();
        if GetWindowRect(fg, &mut win_rc).is_err() {
            return false;
        }

        let hmon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        let mut mon_info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(hmon, &mut mon_info).as_bool() {
            return false;
        }

        // Only hide our top bar when the fullscreen window is on the primary monitor (dwFlags == 1).
        if (mon_info.dwFlags & 1) == 0 {
            return false;
        }

        let m = mon_info.rcMonitor;
        is_rect_covering_monitor(
            win_rc.left,
            win_rc.top,
            win_rc.right,
            win_rc.bottom,
            m.left,
            m.top,
            m.right,
            m.bottom,
        )
    }
}

#[cfg(not(windows))]
pub fn detect_fullscreen_active(_our_hwnd: Option<isize>) -> bool {
    false
}
