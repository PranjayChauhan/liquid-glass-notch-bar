//! Win32 and WinRT integration modules.

pub mod appbar;
pub mod icons;
pub mod taskbar_hide;
pub mod vibrancy;

#[cfg(windows)]
use std::ffi::OsStr;
#[cfg(windows)]
use std::os::windows::ffi::OsStrExt;
#[cfg(windows)]
use std::sync::Mutex;

#[cfg(windows)]
static INSTANCE_MUTEX_HANDLE: once_cell::sync::Lazy<Mutex<Option<isize>>> =
    once_cell::sync::Lazy::new(|| Mutex::new(None));

/// Acquire a process-wide named mutex so duplicate launches exit cleanly without stacking
/// desktop work-area reservations or fighting over the native Windows taskbar.
#[cfg(windows)]
pub fn acquire_single_instance_mutex() -> bool {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;

    let name_w = to_wide("Local\\LiquidGlassNotchBar_SingleInstance_v1");
    unsafe {
        match CreateMutexW(None, true, PCWSTR(name_w.as_ptr())) {
            Ok(handle) => {
                if GetLastError() == ERROR_ALREADY_EXISTS {
                    let _ = CloseHandle(handle);
                    return false;
                }
                if let Ok(mut guard) = INSTANCE_MUTEX_HANDLE.lock() {
                    *guard = Some(handle.0 as isize);
                }
                true
            }
            Err(_) => true,
        }
    }
}

#[cfg(not(windows))]
pub fn acquire_single_instance_mutex() -> bool {
    true
}

/// Convert a Rust `&str` into a null-terminated UTF-16 wide string for Win32 APIs.
#[cfg(windows)]
pub fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// Convert a null-terminated UTF-16 buffer into a Rust `String`.
#[cfg(windows)]
pub fn from_wide(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

/// Primary monitor physical pixel rectangle and DPI scale factor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MonitorMetrics {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub dpi_scale: f64,
}

impl MonitorMetrics {
    pub fn width(&self) -> i32 {
        (self.right - self.left).max(1)
    }

    pub fn height(&self) -> i32 {
        (self.bottom - self.top).max(1)
    }
}

/// Query the primary monitor's physical bounds and DPI scale factor.
#[cfg(windows)]
pub fn get_primary_monitor_metrics(hwnd: Option<isize>) -> MonitorMetrics {
    use windows::Win32::Foundation::{HWND, POINT};
    use windows::Win32::Graphics::Gdi::{
        GetDeviceCaps, GetDC, GetMonitorInfoW, MonitorFromPoint, ReleaseDC, LOGPIXELSX,
        MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
    };
    use windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics;
    use windows::Win32::UI::WindowsAndMessaging::{SM_CXSCREEN, SM_CYSCREEN};

    unsafe {
        let hmon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };

        let (left, top, right, bottom) = if GetMonitorInfoW(hmon, &mut info).as_bool() {
            (
                info.rcMonitor.left,
                info.rcMonitor.top,
                info.rcMonitor.right,
                info.rcMonitor.bottom,
            )
        } else {
            (
                0,
                0,
                GetSystemMetrics(SM_CXSCREEN).max(1280),
                GetSystemMetrics(SM_CYSCREEN).max(720),
            )
        };

        let mut dpi: u32 = 96;
        {
            use windows::core::{PCSTR, PCWSTR};
            use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};

            let user32_w = to_wide("user32.dll");
            if let Ok(hmod) = GetModuleHandleW(PCWSTR(user32_w.as_ptr())) {
                if let Some(raw) = hwnd.filter(|&h| h != 0) {
                    if let Some(proc) = GetProcAddress(hmod, PCSTR(c"GetDpiForWindow".as_ptr() as *const u8)) {
                        type GetDpiForWindowFn = unsafe extern "system" fn(*mut std::ffi::c_void) -> u32;
                        let f: GetDpiForWindowFn = std::mem::transmute(proc);
                        let win_dpi = f(raw as *mut std::ffi::c_void);
                        if win_dpi >= 96 {
                            dpi = win_dpi;
                        }
                    }
                }
                if dpi == 96 {
                    if let Some(proc) = GetProcAddress(hmod, PCSTR(c"GetDpiForSystem".as_ptr() as *const u8)) {
                        type GetDpiForSystemFn = unsafe extern "system" fn() -> u32;
                        let f: GetDpiForSystemFn = std::mem::transmute(proc);
                        let sys_dpi = f();
                        if sys_dpi >= 96 {
                            dpi = sys_dpi;
                        }
                    }
                }
            }
        }
        if dpi == 96 {
            let dc = GetDC(HWND::default());
            if !dc.is_invalid() {
                let px = GetDeviceCaps(dc, LOGPIXELSX);
                if px > 0 {
                    dpi = px as u32;
                }
                ReleaseDC(HWND::default(), dc);
            }
        }

        MonitorMetrics {
            left,
            top,
            right,
            bottom,
            dpi_scale: (dpi as f64 / 96.0).clamp(1.0, 4.0),
        }
    }
}

#[cfg(not(windows))]
pub fn get_primary_monitor_metrics(_hwnd: Option<isize>) -> MonitorMetrics {
    MonitorMetrics {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
        dpi_scale: 1.0,
    }
}

/// Synthesize a key combination (press all in order, then release in reverse order).
#[cfg(windows)]
pub fn send_key_combo(vks: &[u16]) -> Result<(), String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY,
    };

    if vks.is_empty() {
        return Ok(());
    }

    let mut inputs: Vec<INPUT> = Vec::with_capacity(vks.len() * 2);
    for &vk in vks {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(vk),
                    wScan: 0,
                    dwFlags: Default::default(),
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        });
    }
    for &vk in vks.iter().rev() {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(vk),
                    wScan: 0,
                    dwFlags: KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        });
    }

    let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent == 0 {
        return Err("SendInput failed to inject key combination".to_string());
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn send_key_combo(_vks: &[u16]) -> Result<(), String> {
    Ok(())
}

/// Open Windows Start Menu by tapping Left Windows key.
#[cfg(windows)]
pub fn trigger_start_menu() -> Result<(), String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_LWIN;
    send_key_combo(&[VK_LWIN.0])
}

#[cfg(not(windows))]
pub fn trigger_start_menu() -> Result<(), String> {
    Ok(())
}

/// Open Windows Notification Center (`Win + N`).
#[cfg(windows)]
pub fn trigger_notification_center() -> Result<(), String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_LWIN, VK_N};
    send_key_combo(&[VK_LWIN.0, VK_N.0])
}

#[cfg(not(windows))]
pub fn trigger_notification_center() -> Result<(), String> {
    Ok(())
}

/// Focus system tray / overflow (`Win + B`) or open Quick Settings (`Win + A`) if native taskbar is hidden.
#[cfg(windows)]
pub fn trigger_system_tray() -> Result<(), String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_A, VK_B, VK_LWIN};
    if taskbar_hide::is_native_taskbar_hidden() {
        // When the native taskbar is hidden, Win+A opens the Windows 11 Quick Settings / Tray flyout cleanly.
        send_key_combo(&[VK_LWIN.0, VK_A.0])
    } else {
        send_key_combo(&[VK_LWIN.0, VK_B.0])
    }
}

#[cfg(not(windows))]
pub fn trigger_system_tray() -> Result<(), String> {
    Ok(())
}

/// Launch a shell target (URI like `ms-settings:network-wifi`, shortcut, or executable) via `ShellExecuteW`.
#[cfg(windows)]
pub fn shell_execute_open(target: &str, args: Option<&str>) -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let verb_w = to_wide("open");
    let target_w = to_wide(target);
    let args_w = args.map(to_wide);

    let result = unsafe {
        ShellExecuteW(
            HWND::default(),
            PCWSTR(verb_w.as_ptr()),
            PCWSTR(target_w.as_ptr()),
            args_w
                .as_ref()
                .map(|w| PCWSTR(w.as_ptr()))
                .unwrap_or(PCWSTR::null()),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };

    if (result.0 as isize) <= 32 {
        return Err(format!(
            "ShellExecuteW failed for '{target}' with code {}",
            result.0 as isize
        ));
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn shell_execute_open(_target: &str, _args: Option<&str>) -> Result<(), String> {
    Ok(())
}

/// Focus (or optionally minimize if already focused) a window by HWND.
#[cfg(windows)]
pub fn focus_window_hwnd(hwnd_val: u64, toggle_minimize_if_focused: bool) -> Result<(), String> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU;
    use windows::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, BringWindowToTop, GetForegroundWindow,
        GetWindowThreadProcessId, IsIconic, IsWindow, SetForegroundWindow, ShowWindow,
        ASFW_ANY, SW_MINIMIZE, SW_RESTORE, SW_SHOW,
    };

    if hwnd_val == 0 {
        return Err("Invalid HWND (0)".to_string());
    }

    let target = HWND(hwnd_val as usize as *mut _);
    unsafe {
        if !IsWindow(target).as_bool() {
            return Err(format!("Window {hwnd_val} no longer exists"));
        }

        let fg = GetForegroundWindow();
        if toggle_minimize_if_focused && fg == target && !IsIconic(target).as_bool() {
            let _ = ShowWindow(target, SW_MINIMIZE);
            return Ok(());
        }

        if IsIconic(target).as_bool() {
            let _ = ShowWindow(target, SW_RESTORE);
        } else {
            let _ = ShowWindow(target, SW_SHOW);
        }

        let _ = AllowSetForegroundWindow(ASFW_ANY);

        let cur_thread = GetCurrentThreadId();
        let fg_thread = if !fg.is_invalid() {
            GetWindowThreadProcessId(fg, None)
        } else {
            0
        };
        let target_thread = GetWindowThreadProcessId(target, None);

        let attached_fg = fg_thread != 0 && fg_thread != cur_thread
            && AttachThreadInput(cur_thread, fg_thread, true).as_bool();
        let attached_target = target_thread != 0
            && target_thread != cur_thread
            && target_thread != fg_thread
            && AttachThreadInput(cur_thread, target_thread, true).as_bool();

        let _ = BringWindowToTop(target);
        let mut ok = SetForegroundWindow(target).as_bool();

        if !ok {
            // Brief Alt-key tap satisfies Windows foreground lock heuristics when called from an inactive overlay.
            let _ = send_key_combo(&[VK_MENU.0]);
            ok = SetForegroundWindow(target).as_bool();
        }

        if attached_target {
            let _ = AttachThreadInput(cur_thread, target_thread, false);
        }
        if attached_fg {
            let _ = AttachThreadInput(cur_thread, fg_thread, false);
        }

        if !ok {
            let _ = BringWindowToTop(target);
        }
    }

    Ok(())
}

#[cfg(not(windows))]
pub fn focus_window_hwnd(_hwnd_val: u64, _toggle_minimize_if_focused: bool) -> Result<(), String> {
    Ok(())
}

/// Gracefully close a window by posting `WM_CLOSE`.
#[cfg(windows)]
pub fn close_window_hwnd(hwnd_val: u64) -> Result<(), String> {
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{IsWindow, PostMessageW, WM_CLOSE};

    if hwnd_val == 0 {
        return Err("Invalid HWND (0)".to_string());
    }
    let hwnd = HWND(hwnd_val as usize as *mut _);
    unsafe {
        if !IsWindow(hwnd).as_bool() {
            return Ok(());
        }
        PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0))
            .map_err(|e| format!("Failed to post WM_CLOSE to {hwnd_val}: {e}"))?;
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn close_window_hwnd(_hwnd_val: u64) -> Result<(), String> {
    Ok(())
}
