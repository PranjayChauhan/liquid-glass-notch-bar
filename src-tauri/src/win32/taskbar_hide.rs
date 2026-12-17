//! Safe native Windows bottom taskbar hide/restore manager.
//!
//! Guarantees native taskbar restoration via:
//! - CLI / env safety override (`--keep-native-taskbar` or `LIQUID_NOTCH_KEEP_TASKBAR=1`)
//! - Panic hook (`install_panic_restore_hook`)
//! - RAII `TaskbarGuard` (`Drop`)
//! - Explicit restore on app exit and tray menu action

use std::sync::atomic::{AtomicBool, Ordering};

static TASKBAR_HIDDEN_BY_US: AtomicBool = AtomicBool::new(false);
static PANIC_HOOK_INSTALLED: AtomicBool = AtomicBool::new(false);

/// Returns `true` if the user or QA requested keeping the native Windows taskbar untouched.
pub fn should_keep_native_taskbar() -> bool {
    if let Ok(val) = std::env::var("LIQUID_NOTCH_KEEP_TASKBAR") {
        let lower = val.trim().to_ascii_lowercase();
        if matches!(lower.as_str(), "1" | "true" | "yes" | "on") {
            return true;
        }
    }
    std::env::args().any(|arg| arg == "--keep-native-taskbar")
}

/// Returns `true` if this process currently has the native taskbar hidden.
pub fn is_native_taskbar_hidden() -> bool {
    TASKBAR_HIDDEN_BY_US.load(Ordering::SeqCst)
}

/// RAII guard that automatically restores the native Windows taskbar if it was hidden by us.
pub struct TaskbarGuard;

impl Drop for TaskbarGuard {
    fn drop(&mut self) {
        if is_native_taskbar_hidden() {
            restore_native_taskbar_unconditional();
        }
    }
}

/// Install a process-wide panic hook that immediately restores the native Windows taskbar
/// before forwarding to the previous panic handler.
pub fn install_panic_restore_hook() {
    if PANIC_HOOK_INSTALLED.swap(true, Ordering::SeqCst) {
        return;
    }
    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore_native_taskbar_unconditional();
        prev_hook(info);
    }));
}

/// Hide or show the Windows native taskbar (`Shell_TrayWnd` + all `Shell_SecondaryTrayWnd`).
///
/// If `visible == false` and `--keep-native-taskbar` / `LIQUID_NOTCH_KEEP_TASKBAR=1` is active,
/// this is a safe no-op and leaves the native taskbar visible.
pub fn set_native_taskbar_visible(visible: bool) -> Result<bool, String> {
    if !visible && should_keep_native_taskbar() {
        TASKBAR_HIDDEN_BY_US.store(false, Ordering::SeqCst);
        return Ok(false);
    }

    set_native_taskbar_visible_raw(visible)?;
    TASKBAR_HIDDEN_BY_US.store(!visible, Ordering::SeqCst);
    Ok(!visible)
}

/// Toggle the native Windows taskbar visibility, respecting safety override when hiding.
pub fn toggle_native_taskbar() -> Result<bool, String> {
    let currently_hidden = is_native_taskbar_hidden();
    if currently_hidden {
        set_native_taskbar_visible(true)
    } else {
        set_native_taskbar_visible(false)
    }
}

/// Unconditionally restore `Shell_TrayWnd` and every `Shell_SecondaryTrayWnd` to `SW_SHOW`.
pub fn restore_native_taskbar_unconditional() {
    let _ = set_native_taskbar_visible_raw(true);
    TASKBAR_HIDDEN_BY_US.store(false, Ordering::SeqCst);
}

#[cfg(windows)]
fn set_native_taskbar_visible_raw(visible: bool) -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, FindWindowW, ShowWindow, SW_HIDE, SW_SHOW,
    };

    let cmd = if visible { SW_SHOW } else { SW_HIDE };
    let primary_class = crate::win32::to_wide("Shell_TrayWnd");
    let secondary_class = crate::win32::to_wide("Shell_SecondaryTrayWnd");

    unsafe {
        if let Ok(primary_hwnd) = FindWindowW(PCWSTR(primary_class.as_ptr()), PCWSTR::null()) {
            if !primary_hwnd.is_invalid() {
                let _ = ShowWindow(primary_hwnd, cmd);
            }
        }

        let mut prev = HWND::default();
        loop {
            match FindWindowExW(
                HWND::default(),
                prev,
                PCWSTR(secondary_class.as_ptr()),
                PCWSTR::null(),
            ) {
                Ok(hwnd) if !hwnd.is_invalid() => {
                    let _ = ShowWindow(hwnd, cmd);
                    prev = hwnd;
                }
                _ => break,
            }
        }
    }

    Ok(())
}

#[cfg(not(windows))]
fn set_native_taskbar_visible_raw(_visible: bool) -> Result<(), String> {
    Ok(())
}
