//! Windows native application icon extraction (`HICON` -> RGBA -> PNG -> base64 data URL)
//! with process-wide in-memory caching.

use std::collections::HashMap;
use std::sync::Mutex;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use once_cell::sync::Lazy;

static ICON_CACHE: Lazy<Mutex<HashMap<String, Option<String>>>> =
    Lazy::new(|| Mutex::new(HashMap::new()));

/// Encode an RGBA pixel buffer (`width * height * 4` bytes) into a valid PNG byte stream.
///
/// Uses uncompressed DEFLATE stored blocks with CRC-32 + Adler-32 so it requires zero external
/// image crates and runs in microseconds for 32x32 / 48x48 taskbar icons.
pub fn encode_rgba_to_png(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    if width == 0 || height == 0 || rgba.len() != (width as usize) * (height as usize) * 4 {
        return None;
    }

    let row_bytes = (width as usize) * 4;
    let raw_len = (height as usize) * (row_bytes + 1);
    let mut raw = Vec::with_capacity(raw_len);
    for y in 0..height as usize {
        raw.push(0u8); // Filter type 0 (None)
        let start = y * row_bytes;
        raw.extend_from_slice(&rgba[start..start + row_bytes]);
    }

    // Wrap raw scanlines in zlib (CMF=0x78, FLG=0x01) + stored DEFLATE blocks + Adler-32.
    let mut zlib = Vec::with_capacity(raw.len() + 64);
    zlib.push(0x78);
    zlib.push(0x01);

    let mut offset = 0usize;
    while offset < raw.len() {
        let chunk_len = (raw.len() - offset).min(65_535);
        let is_final = offset + chunk_len >= raw.len();
        zlib.push(if is_final { 0x01 } else { 0x00 });
        let len_u16 = chunk_len as u16;
        let nlen_u16 = !len_u16;
        zlib.extend_from_slice(&len_u16.to_le_bytes());
        zlib.extend_from_slice(&nlen_u16.to_le_bytes());
        zlib.extend_from_slice(&raw[offset..offset + chunk_len]);
        offset += chunk_len;
    }

    let adler = adler32(&raw);
    zlib.extend_from_slice(&adler.to_be_bytes());

    let mut png = Vec::with_capacity(zlib.len() + 64);
    png.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(6); // color type RGBA
    ihdr.push(0); // compression
    ihdr.push(0); // filter
    ihdr.push(0); // interlace
    write_png_chunk(&mut png, *b"IHDR", &ihdr);
    write_png_chunk(&mut png, *b"IDAT", &zlib);
    write_png_chunk(&mut png, *b"IEND", &[]);

    Some(png)
}

fn write_png_chunk(out: &mut Vec<u8>, chunk_type: [u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(&chunk_type);
    out.extend_from_slice(data);
    let mut crc_input = Vec::with_capacity(4 + data.len());
    crc_input.extend_from_slice(&chunk_type);
    crc_input.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
}

fn adler32(data: &[u8]) -> u32 {
    const MOD_ADLER: u32 = 65_521;
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for &byte in data {
        a = (a + byte as u32) % MOD_ADLER;
        b = (b + a) % MOD_ADLER;
    }
    (b << 16) | a
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

/// Convert RGBA pixels to a `data:image/png;base64,...` data URL.
pub fn rgba_to_data_url(width: u32, height: u32, rgba: &[u8]) -> Option<String> {
    let png = encode_rgba_to_png(width, height, rgba)?;
    Some(format!("data:image/png;base64,{}", STANDARD.encode(&png)))
}

/// Extract (and cache) an application's real Windows icon as a base64 PNG data URL.
pub fn extract_icon_data_url(exe_path: &str, hwnd: Option<u64>) -> Option<String> {
    let cache_key = if !exe_path.is_empty() {
        exe_path.to_ascii_lowercase()
    } else if let Some(h) = hwnd {
        format!("hwnd:{h}")
    } else {
        return None;
    };

    if let Ok(cache) = ICON_CACHE.lock() {
        if let Some(cached) = cache.get(&cache_key) {
            return cached.clone();
        }
    }

    let extracted = extract_icon_uncached(exe_path, hwnd);

    if let Ok(mut cache) = ICON_CACHE.lock() {
        cache.insert(cache_key, extracted.clone());
    }
    extracted
}

#[cfg(windows)]
fn extract_icon_uncached(exe_path: &str, hwnd: Option<u64>) -> Option<String> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL;
    use windows::Win32::UI::Shell::{
        ExtractIconExW, SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        DestroyIcon, GetClassLongPtrW, SendMessageTimeoutW, GCLP_HICON, HICON, ICON_BIG,
        ICON_SMALL2, SMTO_ABORTIFHUNG, WM_GETICON,
    };

    // 0. Prefer high-DPI 48x48 Shell item icon factory (handles .lnk, shell:AppsFolder\..., and .exe).
    if !exe_path.is_empty() && !exe_path.contains("://") && !exe_path.starts_with("ms-") {
        let resolved_shell = if exe_path.to_ascii_lowercase().starts_with("shell:")
            || exe_path.to_ascii_lowercase().ends_with(".lnk")
        {
            exe_path.to_string()
        } else {
            resolve_exe_for_icon(exe_path)
        };
        if let (Some(url), _) = extract_shell_item_icon_and_name(&resolved_shell) {
            return Some(url);
        }
    }

    // 1. Try file-based extraction via SHGetFileInfoW first (highest quality for pinned & running EXEs).
    if !exe_path.is_empty() && !exe_path.contains("://") && !exe_path.starts_with("ms-") && !exe_path.to_ascii_lowercase().starts_with("shell:") {
        let resolved = resolve_exe_for_icon(exe_path);
        let wide = crate::win32::to_wide(&resolved);
        let mut shfi = SHFILEINFOW::default();
        let res = unsafe {
            SHGetFileInfoW(
                PCWSTR(wide.as_ptr()),
                FILE_ATTRIBUTE_NORMAL,
                Some(&mut shfi),
                std::mem::size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | SHGFI_LARGEICON,
            )
        };
        if res != 0 && !shfi.hIcon.is_invalid() {
            let data_url = hicon_to_data_url(shfi.hIcon);
            unsafe {
                let _ = DestroyIcon(shfi.hIcon);
            }
            if data_url.is_some() {
                return data_url;
            }
        }

        // 2. Fallback: ExtractIconExW
        let mut large = HICON::default();
        let count = unsafe { ExtractIconExW(PCWSTR(wide.as_ptr()), 0, Some(&mut large), None, 1) };
        if count > 0 && !large.is_invalid() {
            let data_url = hicon_to_data_url(large);
            unsafe {
                let _ = DestroyIcon(large);
            }
            if data_url.is_some() {
                return data_url;
            }
        }
    }

    // 3. Fallback: Query live window HICON via WM_GETICON / GCLP_HICON
    if let Some(h) = hwnd {
        if h != 0 {
            let target = HWND(h as usize as *mut _);
            let mut out: usize = 0;
            for icon_kind in [ICON_BIG as usize, ICON_SMALL2 as usize] {
                let ok = unsafe {
                    SendMessageTimeoutW(
                        target,
                        WM_GETICON,
                        WPARAM(icon_kind),
                        LPARAM(0),
                        SMTO_ABORTIFHUNG,
                        120,
                        Some(&mut out),
                    )
                };
                if ok.0 != 0 && out != 0 {
                    // Do NOT DestroyIcon for handles owned by the target window.
                    if let Some(url) = hicon_to_data_url(HICON(out as *mut _)) {
                        return Some(url);
                    }
                }
            }
            let class_icon = unsafe { GetClassLongPtrW(target, GCLP_HICON) };
            if class_icon != 0 {
                if let Some(url) = hicon_to_data_url(HICON(class_icon as *mut _)) {
                    return Some(url);
                }
            }
        }
    }

    None
}

#[cfg(not(windows))]
fn extract_icon_uncached(_exe_path: &str, _hwnd: Option<u64>) -> Option<String> {
    None
}

/// Extract a crisp 48x48 PNG data URL icon and localized display name from any Windows Shell
/// parsing path (`shell:AppsFolder\<AUMID>`, `.lnk` shortcut, or `.exe`) via `IShellItemImageFactory`.
#[cfg(windows)]
pub fn extract_shell_item_icon_and_name(parsing_name: &str) -> (Option<String>, Option<String>) {
    use std::ffi::c_void;
    use windows::core::{Interface, PCWSTR};
    use windows::Win32::Foundation::{HWND, SIZE};
    use windows::Win32::Graphics::Gdi::{
        DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP,
    };
    use windows::Win32::System::Com::{
        CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{
        IShellItem, IShellItemImageFactory, SHCreateItemFromParsingName, SIGDN_NORMALDISPLAY,
        SIIGBF_BIGGERSIZEOK,
    };

    if parsing_name.trim().is_empty() {
        return (None, None);
    }

    let wide = crate::win32::to_wide(parsing_name);
    unsafe {
        let com_hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let did_init = com_hr.is_ok();

        let (icon_url, display_name) = (|| {
            let item: IShellItem =
                match SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None) {
                    Ok(it) => it,
                    Err(_) => return (None, None),
                };

            let name = item.GetDisplayName(SIGDN_NORMALDISPLAY).ok().and_then(|pw| {
                let slice_ptr = pw.0;
                if slice_ptr.is_null() {
                    return None;
                }
                let mut len = 0usize;
                while *slice_ptr.add(len) != 0 {
                    len += 1;
                }
                let text = String::from_utf16_lossy(std::slice::from_raw_parts(slice_ptr, len));
                CoTaskMemFree(Some(slice_ptr as *const c_void));
                let trimmed = text.trim().to_string();
                if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed)
                }
            });

            let factory: IShellItemImageFactory = match item.cast() {
                Ok(f) => f,
                Err(_) => return (None, name),
            };

            let hbmp: HBITMAP = match factory.GetImage(SIZE { cx: 48, cy: 48 }, SIIGBF_BIGGERSIZEOK)
            {
                Ok(b) if !b.is_invalid() => b,
                _ => return (None, name),
            };

            let mut bm = BITMAP::default();
            let got = GetObjectW(
                hbmp,
                std::mem::size_of::<BITMAP>() as i32,
                Some(&mut bm as *mut _ as *mut c_void),
            );
            if got == 0 || bm.bmWidth <= 0 || bm.bmHeight <= 0 {
                let _ = DeleteObject(hbmp);
                return (None, name);
            }

            let width = bm.bmWidth as u32;
            let height = bm.bmHeight.unsigned_abs();
            let hdc = GetDC(HWND::default());
            if hdc.is_invalid() {
                let _ = DeleteObject(hbmp);
                return (None, name);
            }

            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width as i32,
                    biHeight: -(height as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };

            let pixel_count = (width as usize) * (height as usize);
            let mut bgra = vec![0u8; pixel_count * 4];
            let lines = GetDIBits(
                hdc,
                hbmp,
                0,
                height,
                Some(bgra.as_mut_ptr() as *mut c_void),
                &mut bmi,
                DIB_RGB_COLORS,
            );
            ReleaseDC(HWND::default(), hdc);
            let _ = DeleteObject(hbmp);

            if lines == 0 {
                return (None, name);
            }

            let any_alpha = bgra.chunks_exact(4).any(|px| px[3] != 0);
            let mut rgba = vec![0u8; pixel_count * 4];
            for i in 0..pixel_count {
                rgba[i * 4] = bgra[i * 4 + 2];
                rgba[i * 4 + 1] = bgra[i * 4 + 1];
                rgba[i * 4 + 2] = bgra[i * 4];
                rgba[i * 4 + 3] = if any_alpha { bgra[i * 4 + 3] } else { 255 };
            }

            (rgba_to_data_url(width, height, &rgba), name)
        })();

        if did_init {
            CoUninitialize();
        }

        (icon_url, display_name)
    }
}

#[cfg(not(windows))]
pub fn extract_shell_item_icon_and_name(_parsing_name: &str) -> (Option<String>, Option<String>) {
    (None, None)
}

#[cfg(windows)]
fn resolve_exe_for_icon(exe_path: &str) -> String {
    let p = std::path::Path::new(exe_path);
    if p.exists() {
        return exe_path.to_string();
    }
    // Check common Windows directories or PATH for bare executable names like `wt.exe` or `code.exe`.
    if let Ok(path_env) = std::env::var("PATH") {
        for dir in path_env.split(';') {
            let candidate = std::path::Path::new(dir).join(exe_path);
            if candidate.exists() {
                return candidate.to_string_lossy().to_string();
            }
        }
    }
    exe_path.to_string()
}

#[cfg(windows)]
fn hicon_to_data_url(hicon: windows::Win32::UI::WindowsAndMessaging::HICON) -> Option<String> {
    use std::ffi::c_void;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::{
        DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetIconInfo, ICONINFO};

    unsafe {
        let mut info = ICONINFO::default();
        if GetIconInfo(hicon, &mut info).is_err() {
            return None;
        }

        let color_bmp = info.hbmColor;
        let mask_bmp = info.hbmMask;

        let result = (|| {
            let target_bmp = if !color_bmp.is_invalid() {
                color_bmp
            } else if !mask_bmp.is_invalid() {
                mask_bmp
            } else {
                return None;
            };

            let mut bm = BITMAP::default();
            let got = GetObjectW(
                target_bmp,
                std::mem::size_of::<BITMAP>() as i32,
                Some(&mut bm as *mut _ as *mut c_void),
            );
            if got == 0 || bm.bmWidth <= 0 || bm.bmHeight <= 0 {
                return None;
            }

            let width = bm.bmWidth as u32;
            let height = if color_bmp.is_invalid() {
                (bm.bmHeight / 2).max(1) as u32
            } else {
                bm.bmHeight as u32
            };

            let hdc = GetDC(HWND::default());
            if hdc.is_invalid() {
                return None;
            }

            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width as i32,
                    biHeight: -(height as i32), // top-down
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };

            let pixel_count = (width as usize) * (height as usize);
            let mut bgra = vec![0u8; pixel_count * 4];
            let lines = GetDIBits(
                hdc,
                target_bmp,
                0,
                height,
                Some(bgra.as_mut_ptr() as *mut c_void),
                &mut bmi,
                DIB_RGB_COLORS,
            );

            // If icon has zeroed alpha channel (legacy 24-bit icon), recover alpha from mask bitmap.
            let any_alpha = bgra.chunks_exact(4).any(|px| px[3] != 0);
            if lines > 0 && !any_alpha && !mask_bmp.is_invalid() {
                let mut mask_bgra = vec![0u8; pixel_count * 4];
                let mask_lines = GetDIBits(
                    hdc,
                    mask_bmp,
                    0,
                    height,
                    Some(mask_bgra.as_mut_ptr() as *mut c_void),
                    &mut bmi,
                    DIB_RGB_COLORS,
                );
                if mask_lines > 0 {
                    for i in 0..pixel_count {
                        // White mask pixel (255) = transparent; black mask pixel (0) = opaque.
                        bgra[i * 4 + 3] = if mask_bgra[i * 4] == 0 { 255 } else { 0 };
                    }
                } else {
                    for px in bgra.chunks_exact_mut(4) {
                        px[3] = 255;
                    }
                }
            }

            ReleaseDC(HWND::default(), hdc);

            if lines == 0 {
                return None;
            }

            // Convert BGRA -> RGBA
            let mut rgba = vec![0u8; pixel_count * 4];
            for i in 0..pixel_count {
                rgba[i * 4] = bgra[i * 4 + 2];
                rgba[i * 4 + 1] = bgra[i * 4 + 1];
                rgba[i * 4 + 2] = bgra[i * 4];
                rgba[i * 4 + 3] = bgra[i * 4 + 3];
            }

            rgba_to_data_url(width, height, &rgba)
        })();

        if !color_bmp.is_invalid() {
            let _ = DeleteObject(color_bmp);
        }
        if !mask_bmp.is_invalid() {
            let _ = DeleteObject(mask_bmp);
        }

        result
    }
}
