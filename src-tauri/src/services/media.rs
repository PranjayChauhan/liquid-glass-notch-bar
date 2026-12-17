//! Real Windows Global System Media Transport Controls (GSMTC / SMTC) service.
//!
//! Reads the active media session (Spotify, Chrome/YouTube, Edge, Media Player, etc.),
//! extracts album art thumbnail bytes as a base64 data URL, computes a vibrant dominant
//! color hex for the notch breathing glow, and executes Play/Pause, Next, and Previous commands.

use std::sync::Mutex;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use once_cell::sync::Lazy;

use crate::models::MediaState;

#[derive(Clone, Debug, Default)]
struct CachedArtwork {
    track_key: String,
    album_art_data_url: Option<String>,
    dominant_color_hex: Option<String>,
}

static ARTWORK_CACHE: Lazy<Mutex<CachedArtwork>> =
    Lazy::new(|| Mutex::new(CachedArtwork::default()));

/// Compute a vibrant dominant `#RRGGBB` color from raw RGBA pixel bytes.
///
/// Prioritizes saturated mid-luminance pixels (ideal for album-art breathing glows) and falls
/// back to the average opaque pixel color if the artwork is monochrome.
pub fn extract_dominant_color_from_rgba(rgba: &[u8]) -> Option<String> {
    if rgba.len() < 4 {
        return None;
    }

    let mut vib_r: f64 = 0.0;
    let mut vib_g: f64 = 0.0;
    let mut vib_b: f64 = 0.0;
    let mut vib_w: f64 = 0.0;

    let mut all_r: f64 = 0.0;
    let mut all_g: f64 = 0.0;
    let mut all_b: f64 = 0.0;
    let mut all_n: f64 = 0.0;

    for px in rgba.chunks_exact(4) {
        let a = px[3];
        if a < 128 {
            continue;
        }
        let r = px[0] as f64;
        let g = px[1] as f64;
        let b = px[2] as f64;

        all_r += r;
        all_g += g;
        all_b += b;
        all_n += 1.0;

        let max_c = r.max(g).max(b) / 255.0;
        let min_c = r.min(g).min(b) / 255.0;
        let lum = (max_c + min_c) * 0.5;
        let delta = max_c - min_c;
        let sat = if delta < 1e-6 {
            0.0
        } else {
            delta / (1.0 - (2.0 * lum - 1.0).abs()).max(1e-6)
        };

        if sat >= 0.22 && (0.14..=0.86).contains(&lum) {
            let weight = sat * sat + 0.1;
            vib_r += r * weight;
            vib_g += g * weight;
            vib_b += b * weight;
            vib_w += weight;
        }
    }

    if vib_w > 0.0 {
        let r = (vib_r / vib_w).round().clamp(0.0, 255.0) as u8;
        let g = (vib_g / vib_w).round().clamp(0.0, 255.0) as u8;
        let b = (vib_b / vib_w).round().clamp(0.0, 255.0) as u8;
        return Some(format!("#{r:02X}{g:02X}{b:02X}"));
    }

    if all_n > 0.0 {
        let r = (all_r / all_n).round().clamp(0.0, 255.0) as u8;
        let g = (all_g / all_n).round().clamp(0.0, 255.0) as u8;
        let b = (all_b / all_n).round().clamp(0.0, 255.0) as u8;
        return Some(format!("#{r:02X}{g:02X}{b:02X}"));
    }

    None
}

/// Normalize Windows SMTC `SourceAppUserModelId` into a clean display label.
pub fn friendly_source_app(aumid: &str) -> Option<String> {
    let trimmed = aumid.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("spotify") {
        return Some("Spotify".to_string());
    }
    if lower.contains("operagx") || lower.contains("opera") {
        return Some("Opera GX".to_string());
    }
    if lower.contains("chrome") {
        return Some("Chrome".to_string());
    }
    if lower.contains("msedge") || lower.contains("edge") {
        return Some("Edge".to_string());
    }
    if lower.contains("firefox") {
        return Some("Firefox".to_string());
    }
    if lower.contains("brave") {
        return Some("Brave".to_string());
    }
    if lower.contains("zunemusic") || lower.contains("mediaplayer") {
        return Some("Media Player".to_string());
    }
    if lower.contains("applemusic") || lower.contains("itunes") {
        return Some("Apple Music".to_string());
    }
    if lower.contains("vlc") {
        return Some("VLC".to_string());
    }
    if lower.contains("tidal") {
        return Some("TIDAL".to_string());
    }

    let cleaned = trimmed
        .rsplit('\\')
        .next()
        .unwrap_or(trimmed)
        .split('!')
        .next()
        .unwrap_or(trimmed)
        .split('_')
        .next()
        .unwrap_or(trimmed)
        .trim_end_matches(".exe");
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned.to_string())
    }
}

/// Detect MIME type from image magic bytes.
pub fn detect_image_mime(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "image/png"
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else if bytes.starts_with(b"RIFF") && bytes.len() >= 12 && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else if bytes.starts_with(b"BM") {
        "image/bmp"
    } else {
        "image/jpeg"
    }
}

/// Decode encoded image bytes (JPEG/PNG/BMP/GIF) via Windows GDI+ and sample a 16×16 grid
/// to compute the dominant color hex.
#[cfg(windows)]
pub fn extract_dominant_color_from_image_bytes(bytes: &[u8]) -> Option<String> {
    use std::ffi::c_void;

    #[repr(C)]
    struct GdiplusStartupInput {
        gdiplus_version: u32,
        debug_event_callback: usize,
        suppress_background_thread: i32,
        suppress_external_codecs: i32,
    }

    #[link(name = "gdiplus")]
    extern "system" {
        fn GdiplusStartup(
            token: *mut usize,
            input: *const GdiplusStartupInput,
            output: *mut c_void,
        ) -> i32;
        fn GdiplusShutdown(token: usize);
        fn GdipCreateBitmapFromStream(stream: *mut c_void, bitmap: *mut *mut c_void) -> i32;
        fn GdipGetImageWidth(image: *mut c_void, width: *mut u32) -> i32;
        fn GdipGetImageHeight(image: *mut c_void, height: *mut u32) -> i32;
        fn GdipBitmapGetPixel(bitmap: *mut c_void, x: i32, y: i32, color: *mut u32) -> i32;
        fn GdipDisposeImage(image: *mut c_void) -> i32;
    }

    #[link(name = "shlwapi")]
    extern "system" {
        fn SHCreateMemStream(p_init: *const u8, cb_init: u32) -> *mut c_void;
    }

    if bytes.is_empty() {
        return None;
    }

    unsafe {
        let mut token: usize = 0;
        let input = GdiplusStartupInput {
            gdiplus_version: 1,
            debug_event_callback: 0,
            suppress_background_thread: 0,
            suppress_external_codecs: 0,
        };
        if GdiplusStartup(&mut token, &input, std::ptr::null_mut()) != 0 {
            return None;
        }

        let stream = SHCreateMemStream(bytes.as_ptr(), bytes.len() as u32);
        if stream.is_null() {
            GdiplusShutdown(token);
            return None;
        }

        let mut bitmap: *mut c_void = std::ptr::null_mut();
        let created = GdipCreateBitmapFromStream(stream, &mut bitmap);

        let dominant = if created == 0 && !bitmap.is_null() {
            let mut w: u32 = 0;
            let mut h: u32 = 0;
            let _ = GdipGetImageWidth(bitmap, &mut w);
            let _ = GdipGetImageHeight(bitmap, &mut h);

            let res = if w > 0 && h > 0 {
                let grid = 16u32;
                let mut rgba = Vec::with_capacity((grid * grid * 4) as usize);
                for gy in 0..grid {
                    let py = ((gy * h) / grid).min(h - 1) as i32;
                    for gx in 0..grid {
                        let px = ((gx * w) / grid).min(w - 1) as i32;
                        let mut argb: u32 = 0;
                        if GdipBitmapGetPixel(bitmap, px, py, &mut argb) == 0 {
                            let a = ((argb >> 24) & 0xFF) as u8;
                            let r = ((argb >> 16) & 0xFF) as u8;
                            let g = ((argb >> 8) & 0xFF) as u8;
                            let b = (argb & 0xFF) as u8;
                            rgba.extend_from_slice(&[r, g, b, a]);
                        }
                    }
                }
                extract_dominant_color_from_rgba(&rgba)
            } else {
                None
            };

            GdipDisposeImage(bitmap);
            res
        } else {
            None
        };

        // Release COM IStream via vtable index 2 (IUnknown::Release).
        let vtable = *(stream as *const *const usize);
        let release_fn: extern "system" fn(*mut c_void) -> u32 =
            std::mem::transmute(*vtable.add(2));
        release_fn(stream);

        GdiplusShutdown(token);
        dominant
    }
}

#[cfg(not(windows))]
pub fn extract_dominant_color_from_image_bytes(_bytes: &[u8]) -> Option<String> {
    None
}

/// Read the active Windows SMTC media session state (blocking WinRT call; run inside a worker thread).
#[cfg(windows)]
pub fn read_media_state() -> MediaState {
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus,
    };

    let Ok(mgr_op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() else {
        return MediaState::default();
    };
    let Ok(manager) = mgr_op.get() else {
        return MediaState::default();
    };

    let session = manager.GetCurrentSession().ok().or_else(|| {
        let sessions = manager.GetSessions().ok()?;
        let count = sessions.Size().ok()?;
        for i in 0..count {
            if let Ok(s) = sessions.GetAt(i) {
                return Some(s);
            }
        }
        None
    });

    let Some(session) = session else {
        return MediaState::default();
    };

    let playback_status = session
        .GetPlaybackInfo()
        .ok()
        .and_then(|info| info.PlaybackStatus().ok());

    let playing = matches!(
        playback_status,
        Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
    );

    let source_app = session
        .SourceAppUserModelId()
        .ok()
        .and_then(|s| friendly_source_app(&s.to_string()));

    let props = session
        .TryGetMediaPropertiesAsync()
        .ok()
        .and_then(|op| op.get().ok());

    let (title, artist, thumbnail_ref) = match props {
        Some(p) => (
            p.Title().map(|s| s.to_string()).unwrap_or_default(),
            p.Artist().map(|s| s.to_string()).unwrap_or_default(),
            p.Thumbnail().ok(),
        ),
        None => (String::new(), String::new(), None),
    };

    if title.trim().is_empty() && artist.trim().is_empty() && !playing {
        return MediaState::default();
    }

    let track_key = format!(
        "{}|{}|{}",
        title,
        artist,
        source_app.as_deref().unwrap_or("")
    );

    let (album_art_data_url, dominant_color_hex) = {
        let cached = ARTWORK_CACHE
            .lock()
            .ok()
            .filter(|c| c.track_key == track_key)
            .map(|c| (c.album_art_data_url.clone(), c.dominant_color_hex.clone()));

        if let Some(hit) = cached {
            hit
        } else {
            let fetched = thumbnail_ref.and_then(read_thumbnail_art_and_color);
            let (art, color) = match fetched {
                Some((a, c)) => (Some(a), c),
                None => (None, None),
            };
            if let Ok(mut cache) = ARTWORK_CACHE.lock() {
                cache.track_key = track_key;
                cache.album_art_data_url = art.clone();
                cache.dominant_color_hex = color.clone();
            }
            (art, color)
        }
    };

    MediaState {
        playing,
        has_session: true,
        title: if title.trim().is_empty() {
            "Now Playing".to_string()
        } else {
            title
        },
        artist,
        album_art_data_url,
        dominant_color_hex,
        source_app,
    }
}

#[cfg(not(windows))]
pub fn read_media_state() -> MediaState {
    MediaState::default()
}

#[cfg(windows)]
fn read_thumbnail_art_and_color(
    thumb: windows::Storage::Streams::IRandomAccessStreamReference,
) -> Option<(String, Option<String>)> {
    use windows::Storage::Streams::DataReader;

    let stream = thumb.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()?;
    if size == 0 || size > 8 * 1024 * 1024 {
        return None;
    }

    let input = stream.GetInputStreamAt(0).ok()?;
    let reader = DataReader::CreateDataReader(&input).ok()?;
    let loaded = reader.LoadAsync(size as u32).ok()?.get().ok()?;
    if loaded == 0 {
        return None;
    }

    let mut bytes = vec![0u8; loaded as usize];
    reader.ReadBytes(&mut bytes).ok()?;

    let mime = detect_image_mime(&bytes);
    let data_url = format!("data:{mime};base64,{}", STANDARD.encode(&bytes));
    let dominant = extract_dominant_color_from_image_bytes(&bytes);
    Some((data_url, dominant))
}

/// Control action for Windows SMTC.
#[derive(Clone, Copy, Debug)]
pub enum MediaAction {
    PlayPause,
    Next,
    Previous,
}

/// Execute a media transport command on the active Windows SMTC session.
#[cfg(windows)]
pub fn execute_media_action(action: MediaAction) -> Result<MediaState, String> {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager;

    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .map_err(|e| format!("SMTC RequestAsync failed: {e}"))?
        .get()
        .map_err(|e| format!("SMTC manager unavailable: {e}"))?;

    let session = manager
        .GetCurrentSession()
        .map_err(|_| "No active media session".to_string())?;

    let op_res = match action {
        MediaAction::PlayPause => session.TryTogglePlayPauseAsync(),
        MediaAction::Next => session.TrySkipNextAsync(),
        MediaAction::Previous => session.TrySkipPreviousAsync(),
    };

    if let Ok(op) = op_res {
        let _ = op.get();
    }

    // Brief pause so the media player updates SMTC state cleanly before we snapshot it.
    std::thread::sleep(std::time::Duration::from_millis(90));
    Ok(read_media_state())
}

#[cfg(not(windows))]
pub fn execute_media_action(_action: MediaAction) -> Result<MediaState, String> {
    Ok(MediaState::default())
}
