//! Top-edge Windows desktop work-area reservation (`SPI_SETWORKAREA`), maximized-window snapping,
//! precision GDI polygon/round-rect region clipping (`SetWindowRgn`), and fullscreen detection.

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};

use crate::models::{HitRect, NotchBoundsPayload};

/// Logical height (px at 96 DPI) reserved at the top edge of the primary monitor.
pub const TOP_BAR_LOGICAL_HEIGHT: f64 = 40.0;

/// Default collapsed overlay window logical height (matches sleek 40px top bar).
pub const COLLAPSED_WINDOW_LOGICAL_HEIGHT: f64 = 40.0;

/// Default logical center cutout and pill widths (must match frontend `useNotchState.ts`).
pub const DEFAULT_CUTOUT_LOGICAL_WIDTH: f64 = 200.0;
pub const DEFAULT_PILL_LOGICAL_WIDTH: f64 = 176.0;
const TOP_BRIDGE_LOGICAL_Y: f64 = 2.0;
const SCOOP_FLARE_LOGICAL: f64 = 16.0;
const PILL_TOP_LOGICAL_Y: f64 = 4.0;
const PILL_LOGICAL_HEIGHT: f64 = 32.0;

/// Physical hit region rectangle converted from logical frontend coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhysicalHitRegion {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub rounded_radius: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct SavedRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

static REGISTERED_HWND: Lazy<Mutex<Option<isize>>> = Lazy::new(|| Mutex::new(None));
static ORIGINAL_WORK_AREA: Lazy<Mutex<Option<SavedRect>>> = Lazy::new(|| Mutex::new(None));

fn workarea_backup_path() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.trim().is_empty() {
            return PathBuf::from(appdata)
                .join("LiquidGlassNotchBar")
                .join("workarea_backup.json");
        }
    }
    PathBuf::from("workarea_backup.json")
}

/// Evaluate a 1D cubic Bezier curve at parameter `t in [0.0, 1.0]`.
fn cubic_bezier(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let u = 1.0 - t;
    u * u * u * p0 + 3.0 * u * u * t * p1 + 3.0 * u * t * t * p2 + t * t * t * p3
}

/// Compute the polygon vertices (in physical pixels) for the connected top bar with its
/// exact inward-curved concave center cutout matching `TopBar.tsx`.
pub fn compute_topbar_scoop_polygon(
    screen_w: i32,
    bar_h_px: i32,
    cutout_width_logical: f64,
    scale: f64,
) -> Vec<(i32, i32)> {
    let w = screen_w.max(320) as f64;
    let h = bar_h_px.max(1) as f64;
    let cx = w / 2.0;
    let r = (cutout_width_logical * scale / 2.0)
        .max(64.0 * scale)
        .min(w * 0.36);
    let flare = SCOOP_FLARE_LOGICAL * scale;
    let top_y = TOP_BRIDGE_LOGICAL_Y * scale;
    let mid_y = (top_y + h) / 2.0;
    let c1 = 7.5 * scale;
    let c2 = 1.8 * scale;
    let c_dy = 10.5 * scale;

    let rx_out = cx + r + flare;
    let rx_in = cx + r - flare;
    let lx_out = cx - r - flare;
    let lx_in = cx - r + flare;

    let mut pts: Vec<(i32, i32)> = Vec::with_capacity(42);
    pts.push((0, 0));
    pts.push((w.round() as i32, 0));
    pts.push((w.round() as i32, h.round() as i32));
    pts.push((rx_out.round() as i32, h.round() as i32));

    // Right scoop bottom -> mid -> top
    let steps = 8;
    for i in 1..=steps {
        let t = i as f64 / steps as f64;
        let x = cubic_bezier(rx_out, cx + r + c1, cx + r + c2, cx + r, t);
        let y = cubic_bezier(h, h, mid_y + c_dy, mid_y, t);
        pts.push((x.round() as i32, y.round() as i32));
    }
    for i in 1..=steps {
        let t = i as f64 / steps as f64;
        let x = cubic_bezier(cx + r, cx + r - c2, cx + r - c1, rx_in, t);
        let y = cubic_bezier(mid_y, mid_y - c_dy, top_y, top_y, t);
        pts.push((x.round() as i32, y.round() as i32));
    }

    pts.push((lx_in.round() as i32, top_y.round() as i32));

    // Left scoop top -> mid -> bottom
    for i in 1..=steps {
        let t = i as f64 / steps as f64;
        let x = cubic_bezier(lx_in, cx - r + c1, cx - r + c2, cx - r, t);
        let y = cubic_bezier(top_y, top_y, mid_y - c_dy, mid_y, t);
        pts.push((x.round() as i32, y.round() as i32));
    }
    for i in 1..=steps {
        let t = i as f64 / steps as f64;
        let x = cubic_bezier(cx - r, cx - r - c2, cx - r - c1, lx_out, t);
        let y = cubic_bezier(mid_y, mid_y + c_dy, h, h, t);
        pts.push((x.round() as i32, y.round() as i32));
    }

    pts.push((0, h.round() as i32));
    pts
}

/// Compute clamped physical pixel hit-regions from a frontend `NotchBoundsPayload`.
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
            .clamp(TOP_BAR_LOGICAL_HEIGHT, 72.0)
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

        let is_top_strip = rect.y <= 2.0 && rect.height <= 56.0 && rect.width >= 300.0;
        let rounded_radius = if is_top_strip {
            0
        } else if rect.width <= 260.0 {
            (16.0 * scale).round() as i32
        } else {
            (24.0 * scale).round() as i32
        };

        regions.push(PhysicalHitRegion {
            left,
            top,
            right,
            bottom,
            rounded_radius,
        });
    }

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

/// Evaluate whether a foreground window's rectangle represents a true fullscreen window.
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

/// Register our overlay window at the top edge of the primary monitor and reserve exact
/// `bar_logical_height` px work area via `SPI_SETWORKAREA` (zero gap below the bar).
#[cfg(windows)]
pub fn register_top_appbar(hwnd_raw: isize, bar_logical_height: f64) -> Result<(), String> {
    if hwnd_raw == 0 {
        return Err("Cannot register AppBar with null HWND".to_string());
    }

    if let Ok(mut guard) = REGISTERED_HWND.lock() {
        *guard = Some(hwnd_raw);
    }

    capture_original_work_area_once(hwnd_raw);

    let keep_native = crate::win32::taskbar_hide::should_keep_native_taskbar();
    ensure_top_work_area(Some(hwnd_raw), bar_logical_height, !keep_native);

    let metrics = crate::win32::get_primary_monitor_metrics(Some(hwnd_raw));
    let default_bounds = NotchBoundsPayload {
        expanded: false,
        window_height: COLLAPSED_WINDOW_LOGICAL_HEIGHT,
        cutout_width: Some(DEFAULT_CUTOUT_LOGICAL_WIDTH),
        pill_width: Some(DEFAULT_PILL_LOGICAL_WIDTH),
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

#[cfg(windows)]
fn capture_original_work_area_once(hwnd_raw: isize) {
    use std::ffi::c_void;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GetWindowRect, SystemParametersInfoW, SPI_GETWORKAREA,
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    };

    if ORIGINAL_WORK_AREA
        .lock()
        .map(|g| g.is_some())
        .unwrap_or(false)
    {
        return;
    }

    let backup_path = workarea_backup_path();
    if let Ok(raw) = fs::read_to_string(&backup_path) {
        if let Ok(saved) = serde_json::from_str::<SavedRect>(&raw) {
            if saved.right > saved.left && saved.bottom > saved.top {
                if let Ok(mut g) = ORIGINAL_WORK_AREA.lock() {
                    *g = Some(saved);
                }
                return;
            }
        }
    }

    let metrics = crate::win32::get_primary_monitor_metrics(Some(hwnd_raw));
    let mut cur_wa = RECT::default();
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut cur_wa as *mut _ as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
    };

    let mut saved = if ok && cur_wa.right > cur_wa.left && cur_wa.bottom > cur_wa.top {
        SavedRect {
            left: cur_wa.left,
            top: cur_wa.top,
            right: cur_wa.right,
            bottom: cur_wa.bottom,
        }
    } else {
        SavedRect {
            left: metrics.left,
            top: metrics.top,
            right: metrics.right,
            bottom: metrics.bottom,
        }
    };

    // Sanitize leftover stacked gap from an earlier crashed run if Shell_TrayWnd is smaller.
    let tray_class = crate::win32::to_wide("Shell_TrayWnd");
    let mut tray_rc = RECT::default();
    let has_tray = unsafe {
        FindWindowW(PCWSTR(tray_class.as_ptr()), PCWSTR::null())
            .ok()
            .filter(|h| !h.is_invalid())
            .map(|h| GetWindowRect(h, &mut tray_rc).is_ok())
            .unwrap_or(false)
    };
    if has_tray && tray_rc.top <= metrics.top + 4 {
        let tray_h = (tray_rc.bottom - tray_rc.top).clamp(32, 72);
        if saved.top > metrics.top + tray_h + 12 {
            saved.top = metrics.top + tray_h;
        }
    } else if saved.top > metrics.top + 64 {
        saved.top = metrics.top;
    }

    if let Some(parent) = backup_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(&saved) {
        let _ = fs::write(&backup_path, json);
    }
    if let Ok(mut g) = ORIGINAL_WORK_AREA.lock() {
        *g = Some(saved);
    }
}

/// Ensure the primary monitor's top work area starts at the exact bottom pixel of our bar
/// (zero gap!), and snap any currently maximized windows flush to that edge.
#[cfg(windows)]
pub fn ensure_top_work_area(
    our_hwnd: Option<isize>,
    bar_logical_height: f64,
    hide_native_taskbar: bool,
) {
    use std::ffi::c_void;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GetWindowRect, SystemParametersInfoW, SPIF_SENDCHANGE, SPI_GETWORKAREA,
        SPI_SETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    };

    let metrics = crate::win32::get_primary_monitor_metrics(our_hwnd);
    let bar_height_px = (bar_logical_height * metrics.dpi_scale).round() as i32;

    let tray_class = crate::win32::to_wide("Shell_TrayWnd");
    let mut tray_rc = RECT::default();
    let has_tray = unsafe {
        FindWindowW(PCWSTR(tray_class.as_ptr()), PCWSTR::null())
            .ok()
            .filter(|h| !h.is_invalid())
            .map(|h| GetWindowRect(h, &mut tray_rc).is_ok())
            .unwrap_or(false)
    };

    let target_bottom = if hide_native_taskbar {
        metrics.bottom
    } else if has_tray && tray_rc.top > metrics.top + (metrics.height() / 2) {
        (tray_rc.top).clamp(metrics.top + bar_height_px + 200, metrics.bottom)
    } else {
        metrics.bottom
    };

    let mut target_rc = RECT {
        left: metrics.left,
        top: metrics.top + bar_height_px,
        right: metrics.right,
        bottom: target_bottom,
    };

    let mut cur_rc = RECT::default();
    let got = unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut cur_rc as *mut _ as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
    };

    if !got || cur_rc != target_rc {
        unsafe {
            let _ = SystemParametersInfoW(
                SPI_SETWORKAREA,
                0,
                Some(&mut target_rc as *mut _ as *mut c_void),
                SPIF_SENDCHANGE,
            );
        }
    }

    snap_maximized_windows_to_workarea(our_hwnd, target_rc);
}

#[cfg(not(windows))]
pub fn ensure_top_work_area(
    _our_hwnd: Option<isize>,
    _bar_logical_height: f64,
    _hide_native_taskbar: bool,
) {
}

/// Snap any maximized (`IsZoomed`) visible windows on the primary monitor directly to `target_rc`
/// so open maximized windows flush immediately underneath our 40px top bar with 0px gap.
#[cfg(windows)]
fn snap_maximized_windows_to_workarea(
    our_hwnd: Option<isize>,
    target_rc: windows::Win32::Foundation::RECT,
) {
    use std::ffi::c_void;
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetWindowRect, IsWindowVisible, IsZoomed, SetWindowPos,
        SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOZORDER,
    };

    struct SnapCtx {
        our_hwnd: Option<isize>,
        target: RECT,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &*(lparam.0 as *mut SnapCtx);
        if ctx.our_hwnd == Some(hwnd.0 as isize) {
            return BOOL(1);
        }
        if !IsWindowVisible(hwnd).as_bool() || !IsZoomed(hwnd).as_bool() {
            return BOOL(1);
        }

        let mut cloaked: u32 = 0;
        let _ = DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut _ as *mut c_void,
            std::mem::size_of::<u32>() as u32,
        );
        if cloaked != 0 {
            return BOOL(1);
        }

        let mut class_buf = [0u16; 64];
        let clen = GetClassNameW(hwnd, &mut class_buf);
        if clen > 0 {
            let cname = String::from_utf16_lossy(&class_buf[..clen as usize]);
            if matches!(
                cname.as_str(),
                "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
            ) {
                return BOOL(1);
            }
        }

        let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mon = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(hmon, &mut mon).as_bool() || (mon.dwFlags & 1) == 0 {
            return BOOL(1);
        }

        let mut win_rc = RECT::default();
        if GetWindowRect(hwnd, &mut win_rc).is_err() {
            return BOOL(1);
        }

        // Ignore borderless fullscreen windows covering the entire monitor
        if is_rect_covering_monitor(
            win_rc.left,
            win_rc.top,
            win_rc.right,
            win_rc.bottom,
            mon.rcMonitor.left,
            mon.rcMonitor.top,
            mon.rcMonitor.right,
            mon.rcMonitor.bottom,
        ) {
            return BOOL(1);
        }

        // Windows 11 maximized windows normally extend ~7-8px invisible frame border on left/right/bottom;
        // check `win_rc.top` against `target.top` (allowing invisible 8px top shadow overhang only if <=0).
        if (win_rc.top - ctx.target.top).abs() > 10 {
            let frame_pad = (ctx.target.left - win_rc.left).clamp(0, 12);
            let w = (ctx.target.right - ctx.target.left) + frame_pad * 2;
            let h = (ctx.target.bottom - ctx.target.top) + frame_pad;
            let _ = SetWindowPos(
                hwnd,
                None,
                ctx.target.left - frame_pad,
                ctx.target.top,
                w,
                h,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            );
        }

        BOOL(1)
    }

    let mut ctx = SnapCtx {
        our_hwnd,
        target: target_rc,
    };
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut ctx as *mut _ as isize));
    }
}

/// Remove the top work-area reservation so the desktop work-area returns cleanly to normal.
#[cfg(windows)]
pub fn unregister_top_appbar() {
    use std::ffi::c_void;
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPIF_SENDCHANGE, SPI_SETWORKAREA,
    };

    if let Ok(mut guard) = REGISTERED_HWND.lock() {
        *guard = None;
    }

    let saved_opt = ORIGINAL_WORK_AREA.lock().ok().and_then(|mut g| g.take());
    if let Some(saved) = saved_opt {
        let mut rc = RECT {
            left: saved.left,
            top: saved.top,
            right: saved.right,
            bottom: saved.bottom,
        };
        unsafe {
            let _ = SystemParametersInfoW(
                SPI_SETWORKAREA,
                0,
                Some(&mut rc as *mut _ as *mut c_void),
                SPIF_SENDCHANGE,
            );
        }
    }
    let _ = fs::remove_file(workarea_backup_path());
}

#[cfg(not(windows))]
pub fn unregister_top_appbar() {}

/// Dynamically resize the top overlay window and apply precision GDI `SetWindowRgn` matching
/// the exact sculpted top bar, center cutout scoop, floating pill, and expanded card so DWM
/// Acrylic blurs ONLY inside the glass surfaces and everything outside is 100% click-through.
#[cfg(windows)]
pub fn apply_notch_window_bounds(
    hwnd_raw: isize,
    bounds: &NotchBoundsPayload,
) -> Result<(), String> {
    use windows::Win32::Foundation::{HWND, POINT};
    use windows::Win32::Graphics::Gdi::{
        CombineRgn, CreatePolygonRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject,
        SetWindowRgn, RGN_OR, WINDING,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOOWNERZORDER,
    };

    if hwnd_raw == 0 {
        return Ok(());
    }

    let metrics = crate::win32::get_primary_monitor_metrics(Some(hwnd_raw));
    let screen_w = metrics.width();
    let scale = metrics.dpi_scale.clamp(1.0, 4.0);
    let (height_px, regions) = compute_physical_hit_regions(bounds, screen_w, scale);
    let hwnd = HWND(hwnd_raw as *mut _);

    let bar_h_px = (TOP_BAR_LOGICAL_HEIGHT * scale).round() as i32;
    let cutout_w = bounds.cutout_width.unwrap_or(DEFAULT_CUTOUT_LOGICAL_WIDTH);
    let pill_w_px = (bounds.pill_width.unwrap_or(DEFAULT_PILL_LOGICAL_WIDTH) * scale)
        .round()
        .max(120.0) as i32;
    let pill_top_px = (PILL_TOP_LOGICAL_Y * scale).round() as i32;
    let pill_h_px = (PILL_LOGICAL_HEIGHT * scale).round() as i32;
    let cx = screen_w / 2;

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

        let combined = CreateRectRgn(0, 0, 0, 0);

        // 1. Exact TopBar polygon with smooth inward-curved center scoop
        let poly_pts = compute_topbar_scoop_polygon(screen_w, bar_h_px, cutout_w, scale);
        let gdi_pts: Vec<POINT> = poly_pts
            .into_iter()
            .map(|(x, y)| POINT { x, y })
            .collect();
        let bar_rgn = CreatePolygonRgn(&gdi_pts, WINDING);
        if !bar_rgn.is_invalid() {
            let _ = CombineRgn(combined, combined, bar_rgn, RGN_OR);
            let _ = DeleteObject(bar_rgn);
        }

        // 2. Floating pill notch nestled inside the curved center scoop
        let pill_left = cx - pill_w_px / 2;
        let pill_right = pill_left + pill_w_px;
        let pill_rgn = CreateRoundRectRgn(
            pill_left,
            pill_top_px,
            pill_right,
            pill_top_px + pill_h_px,
            pill_h_px,
            pill_h_px,
        );
        if !pill_rgn.is_invalid() {
            let _ = CombineRgn(combined, combined, pill_rgn, RGN_OR);
            let _ = DeleteObject(pill_rgn);
        }

        // 3. Expanded card and/or context menu hit-regions (skip full-width top bar rect)
        if bounds.expanded {
            for r in &regions {
                let is_top_strip = r.rounded_radius == 0 && r.top <= 4 && (r.right - r.left) > screen_w / 2;
                if is_top_strip {
                    continue;
                }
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
        }

        // SetWindowRgn takes ownership of `combined` on success.
        if SetWindowRgn(hwnd, combined, true) == 0 {
            let _ = DeleteObject(combined);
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

/// User preference: the bar always stays visible (never auto-hides for fullscreen apps).
pub const FULLSCREEN_AUTOHIDE_ENABLED: bool = false;

/// Detect whether a fullscreen video, game, or presentation is currently active on the primary monitor.
#[cfg(windows)]
pub fn detect_fullscreen_active(our_hwnd: Option<isize>) -> bool {
    if !FULLSCREEN_AUTOHIDE_ENABLED {
        return false;
    }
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
        if let Ok(state) = SHQueryUserNotificationState() {
            if state == QUNS_RUNNING_D3D_FULL_SCREEN {
                return true;
            }
        }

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
