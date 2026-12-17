//! Real Windows system telemetry and controls:
//! - Windows theme (light/dark) & live accent color (Registry + WinRT `UISettings`)
//! - Battery status (`GetSystemPowerStatus`)
//! - Wi-Fi SSID & 0..=3 signal bar quality (`WlanOpenHandle` / `WlanQueryInterface`)
//! - Bluetooth radio state & toggle (WinRT `Radio::GetRadiosAsync`)
//! - Master volume / mute & microphone mute (Core Audio `IAudioEndpointVolume`)

use crate::models::{GlassMode, SystemStatus, ThemeState};

/// Map Windows WLAN signal quality percentage (`0..=100`) to strictly `0 | 1 | 2 | 3` bars.
pub fn signal_quality_to_bars(quality: u32) -> u8 {
    match quality {
        0 => 0,
        1..=33 => 1,
        34..=66 => 2,
        _ => 3,
    }
}

/// Convert a Windows DWM `AccentColor` DWORD (`0xAABBGGRR`) into `[r, g, b]` and `#RRGGBB`.
pub fn dwm_dword_to_rgb_hex(abgr: u32) -> ([u8; 3], String) {
    let r = (abgr & 0xFF) as u8;
    let g = ((abgr >> 8) & 0xFF) as u8;
    let b = ((abgr >> 16) & 0xFF) as u8;
    ([r, g, b], format!("#{r:02X}{g:02X}{b:02X}"))
}

/// Read the current Windows light/dark theme and accent color, combined with the user's `GlassMode`.
pub fn read_theme_state(glass_mode: GlassMode) -> ThemeState {
    let is_dark = read_windows_is_dark().unwrap_or(false);
    let (accent_rgb, accent_hex) = read_windows_accent_color()
        .unwrap_or_else(|| ([0, 120, 212], "#0078D4".to_string()));

    ThemeState {
        is_dark,
        accent_hex,
        accent_rgb,
        glass_mode,
    }
}

/// Read the complete live Windows `SystemStatus` snapshot.
pub fn read_system_status(fullscreen_active: bool) -> SystemStatus {
    let (wifi_connected, wifi_ssid, wifi_bars) = read_wifi_status();
    let bluetooth_enabled = read_bluetooth_enabled();
    let (battery_percent, battery_charging, battery_present) = read_battery_status();
    let (volume_percent, volume_muted, mic_muted) = read_audio_status();

    SystemStatus {
        wifi_connected,
        wifi_ssid,
        wifi_bars,
        bluetooth_enabled,
        battery_percent,
        battery_charging,
        battery_present,
        volume_percent,
        volume_muted,
        mic_muted,
        fullscreen_active,
    }
}

/// Open Windows Wi-Fi settings (`ms-settings:network-wifi`).
pub fn open_wifi_settings() -> Result<(), String> {
    crate::win32::shell_execute_open("ms-settings:network-wifi", None)
}

/// Open Windows Notification Center (`Win + N`).
pub fn open_notification_center() -> Result<(), String> {
    crate::win32::trigger_notification_center()
}

/// Open Windows System Tray / Quick Settings (`Win + B` or `Win + A` when native taskbar is hidden).
pub fn open_system_tray() -> Result<(), String> {
    crate::win32::trigger_system_tray()
}

// ============================================================================
// Windows Theme & Accent Color
// ============================================================================

#[cfg(windows)]
fn read_registry_dword(subkey: &str, value_name: &str) -> Option<u32> {
    use std::ffi::c_void;
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
        REG_VALUE_TYPE,
    };

    let subkey_w = crate::win32::to_wide(subkey);
    let value_w = crate::win32::to_wide(value_name);

    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey_w.as_ptr()),
            0,
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return None;
        }

        let mut data: u32 = 0;
        let mut data_size = std::mem::size_of::<u32>() as u32;
        let mut reg_type = REG_VALUE_TYPE(0);
        let ok = RegQueryValueExW(
            hkey,
            PCWSTR(value_w.as_ptr()),
            None,
            Some(&mut reg_type),
            Some(&mut data as *mut _ as *mut u8),
            Some(&mut data_size),
        )
        .is_ok();

        let _ = RegCloseKey(hkey);
        let _ = std::ptr::null::<c_void>();
        if ok {
            Some(data)
        } else {
            None
        }
    }
}

#[cfg(windows)]
fn read_windows_is_dark() -> Option<bool> {
    read_registry_dword(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
        "AppsUseLightTheme",
    )
    .map(|v| v == 0)
}

#[cfg(not(windows))]
fn read_windows_is_dark() -> Option<bool> {
    Some(false)
}

#[cfg(windows)]
fn read_windows_accent_color() -> Option<([u8; 3], String)> {
    // 1. Prefer WinRT UISettings::GetColorValue(Accent)
    if let Ok(ui) = windows::UI::ViewManagement::UISettings::new() {
        if let Ok(color) = ui.GetColorValue(windows::UI::ViewManagement::UIColorType::Accent) {
            let rgb = [color.R, color.G, color.B];
            return Some((rgb, format!("#{:02X}{:02X}{:02X}", color.R, color.G, color.B)));
        }
    }

    // 2. Fallback to DWM Registry AccentColor (0xAABBGGRR)
    read_registry_dword("Software\\Microsoft\\Windows\\DWM", "AccentColor")
        .map(dwm_dword_to_rgb_hex)
}

#[cfg(not(windows))]
fn read_windows_accent_color() -> Option<([u8; 3], String)> {
    None
}

// ============================================================================
// Battery Status
// ============================================================================

#[cfg(windows)]
fn read_battery_status() -> (u8, bool, bool) {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

    let mut sps = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut sps) }.is_ok() {
        let no_battery = (sps.BatteryFlag & 128) != 0 || sps.BatteryLifePercent == 255;
        let present = !no_battery;
        let percent = if sps.BatteryLifePercent <= 100 {
            sps.BatteryLifePercent
        } else {
            100
        };
        let charging = sps.ACLineStatus == 1 || (sps.BatteryFlag & 8) != 0;
        (percent, charging, present)
    } else {
        (100, false, false)
    }
}

#[cfg(not(windows))]
fn read_battery_status() -> (u8, bool, bool) {
    (100, false, false)
}

// ============================================================================
// Wi-Fi Status (WLAN API)
// ============================================================================

#[cfg(windows)]
fn read_wifi_status() -> (bool, String, u8) {
    use std::ffi::c_void;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::NetworkManagement::WiFi::{
        wlan_interface_state_connected, wlan_intf_opcode_current_connection, WlanCloseHandle,
        WlanEnumInterfaces, WlanFreeMemory, WlanOpenHandle, WlanQueryInterface,
        WLAN_CONNECTION_ATTRIBUTES, WLAN_INTERFACE_INFO_LIST, WLAN_OPCODE_VALUE_TYPE,
    };

    unsafe {
        let mut negotiated_version: u32 = 0;
        let mut client_handle = HANDLE::default();
        if WlanOpenHandle(2, None, &mut negotiated_version, &mut client_handle) != 0 {
            return (false, "Offline".to_string(), 0);
        }

        let mut list_ptr: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        let enum_res = WlanEnumInterfaces(client_handle, None, &mut list_ptr);
        if enum_res != 0 || list_ptr.is_null() {
            let _ = WlanCloseHandle(client_handle, None);
            return (false, "No Wi-Fi".to_string(), 0);
        }

        let mut connected = false;
        let mut ssid = "Disconnected".to_string();
        let mut bars: u8 = 0;

        let num_items = (*list_ptr).dwNumberOfItems as usize;
        let interfaces =
            std::slice::from_raw_parts((*list_ptr).InterfaceInfo.as_ptr(), num_items);

        for iface in interfaces {
            if iface.isState != wlan_interface_state_connected {
                continue;
            }
            let mut data_size: u32 = 0;
            let mut data_ptr: *mut c_void = std::ptr::null_mut();
            let mut opcode_type = WLAN_OPCODE_VALUE_TYPE::default();
            let qres = WlanQueryInterface(
                client_handle,
                &iface.InterfaceGuid,
                wlan_intf_opcode_current_connection,
                None,
                &mut data_size,
                &mut data_ptr,
                Some(&mut opcode_type),
            );
            if qres == 0 && !data_ptr.is_null() {
                let attrs = &*(data_ptr as *const WLAN_CONNECTION_ATTRIBUTES);
                let assoc = &attrs.wlanAssociationAttributes;
                let ssid_len = (assoc.dot11Ssid.uSSIDLength as usize)
                    .min(assoc.dot11Ssid.ucSSID.len());
                let parsed_ssid =
                    String::from_utf8_lossy(&assoc.dot11Ssid.ucSSID[..ssid_len]).to_string();
                connected = true;
                ssid = if parsed_ssid.trim().is_empty() {
                    "Wi-Fi".to_string()
                } else {
                    parsed_ssid
                };
                bars = signal_quality_to_bars(assoc.wlanSignalQuality);
                WlanFreeMemory(data_ptr);
                break;
            }
        }

        WlanFreeMemory(list_ptr as *const c_void);
        let _ = WlanCloseHandle(client_handle, None);
        (connected, ssid, bars)
    }
}

#[cfg(not(windows))]
fn read_wifi_status() -> (bool, String, u8) {
    (false, "Disconnected".to_string(), 0)
}

// ============================================================================
// Bluetooth Radio (WinRT)
// ============================================================================

#[cfg(windows)]
fn read_bluetooth_enabled() -> bool {
    use windows::Devices::Radios::{Radio, RadioKind, RadioState};

    let Ok(op) = Radio::GetRadiosAsync() else {
        return false;
    };
    let Ok(radios) = op.get() else {
        return false;
    };
    let count = radios.Size().unwrap_or(0);
    for idx in 0..count {
        if let Ok(radio) = radios.GetAt(idx) {
            if radio.Kind().ok() == Some(RadioKind::Bluetooth) {
                return radio.State().ok() == Some(RadioState::On);
            }
        }
    }
    false
}

#[cfg(not(windows))]
fn read_bluetooth_enabled() -> bool {
    false
}

/// Toggle the Windows Bluetooth radio on/off via WinRT `Radio` API.
#[cfg(windows)]
pub fn toggle_bluetooth_radio() -> Result<bool, String> {
    use windows::Devices::Radios::{Radio, RadioKind, RadioState};

    let _ = Radio::RequestAccessAsync().and_then(|op| op.get());
    let radios = Radio::GetRadiosAsync()
        .map_err(|e| format!("Failed to query Bluetooth radios: {e}"))?
        .get()
        .map_err(|e| format!("Failed to resolve Bluetooth radios: {e}"))?;

    let count = radios.Size().unwrap_or(0);
    for idx in 0..count {
        if let Ok(radio) = radios.GetAt(idx) {
            if radio.Kind().ok() == Some(RadioKind::Bluetooth) {
                let is_on = radio.State().ok() == Some(RadioState::On);
                let next_state = if is_on {
                    RadioState::Off
                } else {
                    RadioState::On
                };
                let _ = radio
                    .SetStateAsync(next_state)
                    .map_err(|e| format!("Failed to toggle Bluetooth radio: {e}"))?
                    .get()
                    .map_err(|e| format!("Failed awaiting Bluetooth state change: {e}"))?;
                return Ok(!is_on);
            }
        }
    }

    Err("No Bluetooth radio found on this PC".to_string())
}

#[cfg(not(windows))]
pub fn toggle_bluetooth_radio() -> Result<bool, String> {
    Ok(false)
}

// ============================================================================
// Core Audio Volume & Microphone Mute
// ============================================================================

#[cfg(windows)]
struct ComGuard(bool);

#[cfg(windows)]
impl ComGuard {
    fn init() -> Self {
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        // Only uninitialize if this call initialized COM (S_OK or S_FALSE), not RPC_E_CHANGED_MODE.
        Self(hr.is_ok())
    }
}

#[cfg(windows)]
impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                windows::Win32::System::Com::CoUninitialize();
            }
        }
    }
}

#[cfg(windows)]
fn get_endpoint_volume(
    flow: windows::Win32::Media::Audio::EDataFlow,
) -> Result<windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume, String> {
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{eConsole, IMMDeviceEnumerator, MMDeviceEnumerator};
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| format!("Failed to create IMMDeviceEnumerator: {e}"))?;
        let device = enumerator
            .GetDefaultAudioEndpoint(flow, eConsole)
            .map_err(|e| format!("Failed to get default audio endpoint: {e}"))?;
        device
            .Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
            .map_err(|e| format!("Failed to activate IAudioEndpointVolume: {e}"))
    }
}

#[cfg(windows)]
fn read_audio_status() -> (u8, bool, bool) {
    use windows::Win32::Media::Audio::{eCapture, eRender};

    let _com = ComGuard::init();

    let (vol, muted) = match get_endpoint_volume(eRender) {
        Ok(ep) => unsafe {
            let scalar = ep.GetMasterVolumeLevelScalar().unwrap_or(0.5);
            let percent = (scalar * 100.0).round().clamp(0.0, 100.0) as u8;
            let is_muted = ep.GetMute().map(|b| b.as_bool()).unwrap_or(false);
            (percent, is_muted)
        },
        Err(_) => (50, false),
    };

    let mic_muted = match get_endpoint_volume(eCapture) {
        Ok(ep) => unsafe { ep.GetMute().map(|b| b.as_bool()).unwrap_or(false) },
        Err(_) => false,
    };

    (vol, muted, mic_muted)
}

#[cfg(not(windows))]
fn read_audio_status() -> (u8, bool, bool) {
    (50, false, false)
}

/// Set Windows master output volume (`0..=100`). Unmutes if `percent > 0`.
#[cfg(windows)]
pub fn set_master_volume(percent: u8) -> Result<(u8, bool), String> {
    use windows::Win32::Foundation::BOOL;
    use windows::Win32::Media::Audio::eRender;

    let _com = ComGuard::init();
    let clamped = percent.min(100);
    let ep = get_endpoint_volume(eRender)?;
    unsafe {
        ep.SetMasterVolumeLevelScalar(clamped as f32 / 100.0, std::ptr::null())
            .map_err(|e| format!("SetMasterVolumeLevelScalar failed: {e}"))?;
        let should_mute = clamped == 0;
        let _ = ep.SetMute(BOOL::from(should_mute), std::ptr::null());
    }
    Ok((clamped, clamped == 0))
}

#[cfg(not(windows))]
pub fn set_master_volume(percent: u8) -> Result<(u8, bool), String> {
    let clamped = percent.min(100);
    Ok((clamped, clamped == 0))
}

/// Toggle Windows master output mute.
#[cfg(windows)]
pub fn toggle_master_mute() -> Result<bool, String> {
    use windows::Win32::Foundation::BOOL;
    use windows::Win32::Media::Audio::eRender;

    let _com = ComGuard::init();
    let ep = get_endpoint_volume(eRender)?;
    unsafe {
        let current = ep.GetMute().map(|b| b.as_bool()).unwrap_or(false);
        let next = !current;
        ep.SetMute(BOOL::from(next), std::ptr::null())
            .map_err(|e| format!("SetMute failed: {e}"))?;
        Ok(next)
    }
}

#[cfg(not(windows))]
pub fn toggle_master_mute() -> Result<bool, String> {
    Ok(false)
}

/// Toggle Windows default microphone capture mute.
#[cfg(windows)]
pub fn toggle_mic_mute() -> Result<bool, String> {
    use windows::Win32::Foundation::BOOL;
    use windows::Win32::Media::Audio::eCapture;

    let _com = ComGuard::init();
    let ep = get_endpoint_volume(eCapture)?;
    unsafe {
        let current = ep.GetMute().map(|b| b.as_bool()).unwrap_or(false);
        let next = !current;
        ep.SetMute(BOOL::from(next), std::ptr::null())
            .map_err(|e| format!("Mic SetMute failed: {e}"))?;
        Ok(next)
    }
}

#[cfg(not(windows))]
pub fn toggle_mic_mute() -> Result<bool, String> {
    Ok(false)
}
