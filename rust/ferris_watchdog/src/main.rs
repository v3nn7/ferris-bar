//! ferris-watchdog: tiny safety net for FerrisBar.
//!
//! Blocks (near 0% CPU) on the FerrisBar.exe process handle via WaitForSingleObject
//! with a 1s timeout. While FerrisBar.exe is alive, it also keeps companions alive
//! (with a 3s cooldown between restarts so updates/shutdowns never spam-loop):
//!   - ferris-desktop.exe when explorer.exe is NOT running and ferris-desktop.exe is missing
//!   - ferris-secbar.exe when multi-monitor (SM_CMONITORS > 1) and ferris-secbar.exe is missing
//!
//! When FerrisBar.exe ends - clean exit, `taskkill /f`, crash - it re-shows the
//! Windows taskbar (`Shell_TrayWnd` + every `Shell_SecondaryTrayWnd`), so the
//! user is never stranded without a taskbar.
//!
//! Usage:
//!   ferris-watchdog [--pid <PID>] [--name <EXE>] [--find-timeout <SECS>]
//!   ferris-watchdog --restore-now
//!   ferris-watchdog --status
//!   ferris-watchdog --help
//!
//! Exit codes: 0 ok, 1 bad args, 2 target process not found / not openable,
//!             3 wait failed (taskbar is still restored before exiting).

#![cfg_attr(not(test), windows_subsystem = "windows")]

use std::ffi::c_void;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// ---------------------------------------------------------------------------
// Minimal Win32 FFI (kernel32 + user32), no external crates.
// ---------------------------------------------------------------------------
#[allow(clippy::upper_case_acronyms)]
type HANDLE = *mut c_void;
#[allow(clippy::upper_case_acronyms)]
type HWND = *mut c_void;
#[allow(clippy::upper_case_acronyms)]
type BOOL = i32;

const INVALID_HANDLE_VALUE: HANDLE = -1isize as HANDLE;
const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
const SYNCHRONIZE: u32 = 0x0010_0000;
const WAIT_OBJECT_0: u32 = 0;
const WAIT_TIMEOUT: u32 = 0x0000_0102;
const SW_SHOW: i32 = 5;
const SM_CMONITORS: i32 = 80;
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const CF_DIB: u32 = 8;
const CF_UNICODETEXT: u32 = 13;
const MAX_PATH: usize = 260;

#[repr(C)]
#[allow(non_snake_case)]
struct PROCESSENTRY32W {
    dwSize: u32,
    cntUsage: u32,
    th32ProcessID: u32,
    th32DefaultHeapID: usize,
    th32ModuleID: u32,
    cntThreads: u32,
    th32ParentProcessID: u32,
    pcPriClassBase: i32,
    dwFlags: u32,
    szExeFile: [u16; MAX_PATH],
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateToolhelp32Snapshot(dwFlags: u32, th32ProcessID: u32) -> HANDLE;
    fn Process32FirstW(hSnapshot: HANDLE, lppe: *mut PROCESSENTRY32W) -> BOOL;
    fn Process32NextW(hSnapshot: HANDLE, lppe: *mut PROCESSENTRY32W) -> BOOL;
    fn OpenProcess(dwDesiredAccess: u32, bInheritHandle: BOOL, dwProcessId: u32) -> HANDLE;
    fn WaitForSingleObject(hHandle: HANDLE, dwMilliseconds: u32) -> u32;
    fn CloseHandle(hObject: HANDLE) -> BOOL;
    fn GetLastError() -> u32;
    fn Sleep(dwMilliseconds: u32);
    fn GlobalLock(hMem: HANDLE) -> *const c_void;
    fn GlobalUnlock(hMem: HANDLE) -> BOOL;
    fn GlobalSize(hMem: HANDLE) -> usize;
}

#[link(name = "user32")]
extern "system" {
    fn FindWindowW(lpClassName: *const u16, lpWindowName: *const u16) -> HWND;
    fn FindWindowExW(
        hWndParent: HWND,
        hWndChildAfter: HWND,
        lpszClass: *const u16,
        lpszWindow: *const u16,
    ) -> HWND;
    fn ShowWindow(hWnd: HWND, nCmdShow: i32) -> BOOL;
    fn IsWindowVisible(hWnd: HWND) -> BOOL;
    fn GetSystemMetrics(nIndex: i32) -> i32;
    fn GetClipboardSequenceNumber() -> u32;
    fn OpenClipboard(hWndNewOwner: HWND) -> BOOL;
    fn GetClipboardData(uFormat: u32) -> HANDLE;
    fn CloseClipboard() -> BOOL;
}

#[repr(C)]
#[derive(Clone, Copy)]
struct GUID {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[repr(C)]
struct GdiplusStartupInput {
    gdiplus_version: u32,
    debug_event_callback: *const c_void,
    suppress_background_thread: BOOL,
    suppress_external_codecs: BOOL,
}

// PNG encoder CLSID: {557CF406-1A04-11D3-9A73-0000F81EF32E}
const CLSID_PNG: GUID = GUID {
    data1: 0x557C_F406,
    data2: 0x1A04,
    data3: 0x11D3,
    data4: [0x9A, 0x73, 0x00, 0x00, 0xF8, 0x1E, 0xF3, 0x2E],
};

#[link(name = "gdiplus")]
extern "system" {
    fn GdiplusStartup(
        token: *mut usize,
        input: *const GdiplusStartupInput,
        output: *mut c_void,
    ) -> i32;
    fn GdiplusShutdown(token: usize);
    fn GdipCreateBitmapFromFile(filename: *const u16, bitmap: *mut *mut c_void) -> i32;
    fn GdipSaveImageToFile(
        image: *mut c_void,
        filename: *const u16,
        clsid_encoder: *const GUID,
        encoder_params: *const c_void,
    ) -> i32;
    fn GdipDisposeImage(image: *mut c_void) -> i32;
}

/// RAII wrapper so handles are always closed.
struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
            unsafe { CloseHandle(self.0) };
        }
    }
}

// ---------------------------------------------------------------------------
// Pure helpers (unit-tested)
// ---------------------------------------------------------------------------
const DEFAULT_TARGET: &str = "FerrisBar.exe";
const DEFAULT_FIND_TIMEOUT_SECS: u32 = 10;
const EXPLORER_EXE_NAME: &str = "explorer.exe";
const DESKTOP_EXE_NAME: &str = "ferris-desktop.exe";
const SECBAR_EXE_NAME: &str = "ferris-secbar.exe";
const DESKTOP_EXE_PATH: &str = r"C:\Users\v3nn7\.config\ferris-bar\ferris-desktop.exe";
const SECBAR_EXE_PATH: &str = r"C:\Users\v3nn7\.config\ferris-bar\ferris-secbar.exe";
const CLIPBOARD_POLL_INTERVAL_MS: u32 = 500;
const COMPANION_CHECK_INTERVAL_MS: u32 = 4000;
const COMPANION_RESTART_COOLDOWN: Duration = Duration::from_secs(3);
const CLIP_MAX_ENTRIES: usize = 40;
const CLIP_MAX_TEXT_CHARS: usize = 32_768;
const CLIP_IMAGE_KEEP_COUNT: usize = 12;
const CLIP_THUMB_MAX_W: usize = 120;
const CLIP_THUMB_MAX_H: usize = 72;

// ---------------------------------------------------------------------------
// Clipboard history watcher (matches ferris-clip-ui history.tsv format)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
struct ClipRecord {
    pinned: bool,
    timestamp_unix: i64,
    text: String,
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn escape_tsv_field(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

fn unescape_tsv_field(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn parse_history_tsv(data: &str) -> Vec<ClipRecord> {
    let mut out = Vec::new();
    for line in data.lines() {
        if line.is_empty() {
            continue;
        }
        let mut parts = line.splitn(3, '\t');
        let Some(flag) = parts.next() else { continue };
        let Some(ts_str) = parts.next() else { continue };
        let Some(raw_text) = parts.next() else { continue };
        let text = unescape_tsv_field(raw_text);
        if text.trim().is_empty() {
            continue;
        }
        if out.iter().any(|r: &ClipRecord| r.text == text) {
            continue;
        }
        out.push(ClipRecord {
            pinned: flag == "P",
            timestamp_unix: ts_str.parse::<i64>().unwrap_or(0),
            text,
        });
    }
    out
}

fn serialize_history_tsv(records: &[ClipRecord]) -> String {
    let mut out = String::new();
    for r in records {
        out.push(if r.pinned { 'P' } else { 'T' });
        out.push('\t');
        out.push_str(&r.timestamp_unix.to_string());
        out.push('\t');
        out.push_str(&escape_tsv_field(&r.text));
        out.push('\n');
    }
    out
}

fn record_clip_text(records: &mut Vec<ClipRecord>, raw: &str, now_unix: i64, max_entries: usize) -> bool {
    if raw.trim().is_empty() {
        return false;
    }
    let text: String = if raw.chars().count() > CLIP_MAX_TEXT_CHARS {
        raw.chars().take(CLIP_MAX_TEXT_CHARS).collect()
    } else {
        raw.to_string()
    };
    if let Some(pos) = records.iter().position(|r| r.text == text) {
        let mut existing = records.remove(pos);
        existing.timestamp_unix = now_unix;
        records.insert(0, existing);
    } else {
        records.insert(
            0,
            ClipRecord {
                pinned: false,
                timestamp_unix: now_unix,
                text,
            },
        );
    }
    while records.len() > max_entries {
        let remove_idx = records
            .iter()
            .rposition(|r| !r.pinned)
            .unwrap_or(records.len() - 1);
        records.remove(remove_idx);
    }
    true
}

fn clip_history_path() -> PathBuf {
    std::env::temp_dir()
        .join("ferris-clip-cache")
        .join("history.tsv")
}

fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn build_bmp_from_dib(dib: &[u8]) -> Option<Vec<u8>> {
    if dib.len() < 40 {
        return None;
    }
    let bi_size = u32::from_le_bytes([dib[0], dib[1], dib[2], dib[3]]) as usize;
    if bi_size < 40 || bi_size > dib.len() {
        return None;
    }
    let bit_count = u16::from_le_bytes([dib[14], dib[15]]) as usize;
    let compression = u32::from_le_bytes([dib[16], dib[17], dib[18], dib[19]]);
    let clr_used = u32::from_le_bytes([dib[32], dib[33], dib[34], dib[35]]) as usize;
    let palette_bytes = if clr_used > 0 {
        clr_used * 4
    } else if bit_count <= 8 {
        (1usize << bit_count) * 4
    } else if compression == 3 /* BI_BITFIELDS */ && bi_size == 40 {
        12
    } else {
        0
    };
    let bf_off_bits = (14 + bi_size + palette_bytes) as u32;
    let file_size = (14 + dib.len()) as u32;

    let mut bmp = Vec::with_capacity(14 + dib.len());
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&file_size.to_le_bytes());
    bmp.extend_from_slice(&0u16.to_le_bytes());
    bmp.extend_from_slice(&0u16.to_le_bytes());
    bmp.extend_from_slice(&bf_off_bits.to_le_bytes());
    bmp.extend_from_slice(dib);
    Some(bmp)
}

fn thumb_dimensions(src_w: usize, src_h: usize, max_w: usize, max_h: usize) -> (usize, usize) {
    if src_w == 0 || src_h == 0 || max_w == 0 || max_h == 0 {
        return (0, 0);
    }
    let scale = (max_w as f64 / src_w as f64)
        .min(max_h as f64 / src_h as f64)
        .min(1.0);
    let tw = ((src_w as f64 * scale).round() as usize).clamp(1, max_w);
    let th = ((src_h as f64 * scale).round() as usize).clamp(1, max_h);
    (tw, th)
}

/// Downscales a 24bpp or 32bpp uncompressed/bitfields DIB into a compact
/// bottom-up 24bpp Windows BMP thumbnail preserving aspect ratio.
fn render_dib_thumbnail_bmp(dib: &[u8], max_w: usize, max_h: usize) -> Option<Vec<u8>> {
    if dib.len() < 40 {
        return None;
    }
    let bi_size = u32::from_le_bytes([dib[0], dib[1], dib[2], dib[3]]) as usize;
    if bi_size < 40 || bi_size > dib.len() {
        return None;
    }
    let bi_width = i32::from_le_bytes([dib[4], dib[5], dib[6], dib[7]]);
    let bi_height = i32::from_le_bytes([dib[8], dib[9], dib[10], dib[11]]);
    let bit_count = u16::from_le_bytes([dib[14], dib[15]]) as usize;
    let compression = u32::from_le_bytes([dib[16], dib[17], dib[18], dib[19]]);
    let clr_used = u32::from_le_bytes([dib[32], dib[33], dib[34], dib[35]]) as usize;

    if bi_width <= 0 || bi_height == 0 {
        return None;
    }
    let bytes_per_px = match (bit_count, compression) {
        (24, 0) => 3usize,
        (32, 0) | (32, 3) => 4usize,
        _ => return None,
    };
    let palette_bytes = if clr_used > 0 {
        clr_used * 4
    } else if compression == 3 && bi_size == 40 {
        12
    } else {
        0
    };
    let pixel_offset = bi_size.checked_add(palette_bytes)?;
    let src_w = bi_width as usize;
    let src_h = bi_height.unsigned_abs() as usize;
    let top_down = bi_height < 0;
    let src_stride = (src_w.checked_mul(bytes_per_px)? + 3) & !3;
    let needed = pixel_offset.checked_add(src_stride.checked_mul(src_h)?)?;
    if dib.len() < needed {
        return None;
    }

    let (tw, th) = thumb_dimensions(src_w, src_h, max_w, max_h);
    if tw == 0 || th == 0 {
        return None;
    }

    let raw_row = tw * 3;
    let dst_stride = (raw_row + 3) & !3;
    let pixel_data_size = dst_stride * th;
    let file_size = 54 + pixel_data_size;
    let mut out = Vec::with_capacity(file_size);

    // BITMAPFILEHEADER (14 bytes)
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(file_size as u32).to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    // BITMAPINFOHEADER (40 bytes)
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(tw as i32).to_le_bytes());
    out.extend_from_slice(&(th as i32).to_le_bytes()); // positive = bottom-up
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    out.extend_from_slice(&(pixel_data_size as u32).to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());

    let pad = dst_stride - raw_row;
    let pad_bytes = [0u8; 3];
    for dy in (0..th).rev() {
        let sy_top = (dy * src_h) / th;
        let src_row = if top_down { sy_top } else { src_h - 1 - sy_top };
        let row_off = pixel_offset + src_row * src_stride;
        for dx in 0..tw {
            let sx = (dx * src_w) / tw;
            let p = row_off + sx * bytes_per_px;
            out.push(dib[p]);     // B
            out.push(dib[p + 1]); // G
            out.push(dib[p + 2]); // R
        }
        if pad > 0 {
            out.extend_from_slice(&pad_bytes[..pad]);
        }
    }
    Some(out)
}

/// Converts a BMP file to PNG using built-in `gdiplus.dll` and immediately shuts GDI+ down.
fn convert_bmp_to_png_gdiplus(src_bmp: &Path, dst_png: &Path) -> bool {
    let (Some(src_str), Some(dst_str)) = (src_bmp.to_str(), dst_png.to_str()) else {
        return false;
    };
    let wide_src = wide(src_str);
    let wide_dst = wide(dst_str);

    unsafe {
        let mut token: usize = 0;
        let input = GdiplusStartupInput {
            gdiplus_version: 1,
            debug_event_callback: std::ptr::null(),
            suppress_background_thread: 0,
            suppress_external_codecs: 0,
        };
        if GdiplusStartup(&mut token, &input, std::ptr::null_mut()) != 0 {
            return false;
        }

        let mut image: *mut c_void = std::ptr::null_mut();
        let load_status = GdipCreateBitmapFromFile(wide_src.as_ptr(), &mut image);
        let ok = if load_status == 0 && !image.is_null() {
            let save_status = GdipSaveImageToFile(
                image,
                wide_dst.as_ptr(),
                &CLSID_PNG,
                std::ptr::null(),
            );
            GdipDisposeImage(image);
            save_status == 0
        } else {
            false
        };

        GdiplusShutdown(token);
        ok
    }
}

fn prune_old_clip_images(cache_dir: &Path, keep: usize) {
    let thumbs_dir = cache_dir.join("thumbs");
    if let Ok(rd) = fs::read_dir(cache_dir) {
        let mut pngs: Vec<(u128, String, PathBuf)> = rd
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                let name = p.file_name()?.to_string_lossy().into_owned();
                if name.starts_with("clip_") && name.ends_with(".png") {
                    let m = e
                        .metadata()
                        .ok()?
                        .modified()
                        .ok()?
                        .duration_since(UNIX_EPOCH)
                        .ok()?
                        .as_nanos();
                    Some((m, name, p))
                } else {
                    None
                }
            })
            .collect();
        pngs.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
        for (_, name, old_p) in pngs.into_iter().skip(keep) {
            let _ = fs::remove_file(old_p);
            if let Some(stem) = name.strip_suffix(".png") {
                let _ = fs::remove_file(thumbs_dir.join(format!("{stem}.bmp")));
            }
        }
    }
}

fn save_dib_bytes_to_dir(dib: &[u8], cache_dir: &Path) -> Option<PathBuf> {
    let bmp = build_bmp_from_dib(dib)?;
    let _ = fs::create_dir_all(cache_dir);
    let thumbs_dir = cache_dir.join("thumbs");
    let _ = fs::create_dir_all(&thumbs_dir);

    let ts = now_unix_secs();
    let tmp_path = cache_dir.join(format!("clip_{ts}.bmp.tmp"));
    let png_path = cache_dir.join(format!("clip_{ts}.png"));
    let thumb_path = thumbs_dir.join(format!("clip_{ts}.bmp"));

    if fs::write(&tmp_path, &bmp).is_err() {
        return None;
    }
    let converted = convert_bmp_to_png_gdiplus(&tmp_path, &png_path);
    let _ = fs::remove_file(&tmp_path);
    if !converted {
        return None;
    }

    if let Some(thumb_bmp) = render_dib_thumbnail_bmp(dib, CLIP_THUMB_MAX_W, CLIP_THUMB_MAX_H) {
        let _ = fs::write(&thumb_path, &thumb_bmp);
    }

    prune_old_clip_images(cache_dir, CLIP_IMAGE_KEEP_COUNT);
    Some(png_path)
}

fn save_clipboard_dib_to_dir(cache_dir: &Path) -> Option<PathBuf> {
    let dib = unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return None;
        }
        let h_data = GetClipboardData(CF_DIB);
        let dib_bytes = if !h_data.is_null() {
            let size = GlobalSize(h_data);
            let ptr = GlobalLock(h_data) as *const u8;
            if !ptr.is_null() && size >= 40 && size <= 64 * 1024 * 1024 {
                let slice = std::slice::from_raw_parts(ptr, size);
                let out = slice.to_vec();
                GlobalUnlock(h_data);
                Some(out)
            } else {
                if !ptr.is_null() {
                    GlobalUnlock(h_data);
                }
                None
            }
        } else {
            None
        };
        CloseClipboard();
        dib_bytes?
    };

    save_dib_bytes_to_dir(&dib, cache_dir)
}

fn read_clipboard_text() -> Option<String> {
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return None;
        }
        let h_data = GetClipboardData(CF_UNICODETEXT);
        let text = if !h_data.is_null() {
            let size = GlobalSize(h_data);
            let ptr = GlobalLock(h_data) as *const u16;
            if !ptr.is_null() && size >= 2 {
                let max_u16 = (size / 2).min(CLIP_MAX_TEXT_CHARS * 2 + 1);
                let slice = std::slice::from_raw_parts(ptr, max_u16);
                let len = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
                let s = String::from_utf16_lossy(&slice[..len]);
                GlobalUnlock(h_data);
                Some(s)
            } else {
                if !ptr.is_null() {
                    GlobalUnlock(h_data);
                }
                None
            }
        } else {
            None
        };
        CloseClipboard();
        text
    }
}

fn save_history_atomic(path: &Path, records: &[ClipRecord]) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let data = serialize_history_tsv(records);
    let tmp = path.with_extension("tsv.tmp");
    if fs::write(&tmp, &data).is_ok() {
        if fs::rename(&tmp, path).is_err() {
            let _ = fs::remove_file(&tmp);
            let _ = fs::write(path, &data);
        }
    } else {
        let _ = fs::write(path, &data);
    }
}

struct ClipboardWatcher {
    history_path: PathBuf,
    last_seq: u32,
    last_hash: Option<u64>,
}

impl ClipboardWatcher {
    fn new() -> Self {
        let last_seq = unsafe { GetClipboardSequenceNumber() };
        Self {
            history_path: clip_history_path(),
            last_seq,
            last_hash: None,
        }
    }

    fn tick(&mut self) {
        let seq = unsafe { GetClipboardSequenceNumber() };
        if seq == self.last_seq {
            return;
        }
        self.last_seq = seq;

        let Some(text) = read_clipboard_text() else {
            if let Some(dir) = self.history_path.parent() {
                let _ = save_clipboard_dib_to_dir(dir);
            }
            return;
        };
        if text.trim().is_empty() {
            return;
        }
        let hash = fnv1a_64(text.as_bytes());
        if self.last_hash == Some(hash) {
            return;
        }
        self.last_hash = Some(hash);

        let mut records = fs::read_to_string(&self.history_path)
            .map(|s| parse_history_tsv(&s))
            .unwrap_or_default();
        if record_clip_text(&mut records, &text, now_unix_secs(), CLIP_MAX_ENTRIES) {
            save_history_atomic(&self.history_path, &records);
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
struct CompanionSnapshot {
    explorer_running: bool,
    desktop_running: bool,
    secbar_running: bool,
}

fn cooldown_elapsed(last_attempt: Option<Instant>, now: Instant, cooldown: Duration) -> bool {
    match last_attempt {
        None => true,
        Some(t) => now.saturating_duration_since(t) >= cooldown,
    }
}

fn should_restart_desktop(
    snap: &CompanionSnapshot,
    last_attempt: Option<Instant>,
    now: Instant,
    cooldown: Duration,
) -> bool {
    !snap.explorer_running && !snap.desktop_running && cooldown_elapsed(last_attempt, now, cooldown)
}

fn should_restart_secbar(
    snap: &CompanionSnapshot,
    monitor_count: i32,
    last_attempt: Option<Instant>,
    now: Instant,
    cooldown: Duration,
) -> bool {
    monitor_count > 1 && !snap.secbar_running && cooldown_elapsed(last_attempt, now, cooldown)
}

#[derive(Debug, PartialEq, Eq)]
enum Mode {
    Watch {
        pid: Option<u32>,
        name: String,
        find_timeout_secs: u32,
    },
    RestoreNow,
    Status,
    Help,
}

fn parse_args<I, S>(args: I) -> Result<Mode, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut pid = None;
    let mut name = DEFAULT_TARGET.to_string();
    let mut find_timeout_secs = DEFAULT_FIND_TIMEOUT_SECS;
    let mut restore = false;
    let mut status = false;
    let mut help = false;

    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        let arg = arg.as_ref();
        // Support both "--pid 123" and "--pid=123".
        let (key, inline) = match arg.split_once('=') {
            Some((k, v)) if k.starts_with("--") => (k, Some(v.to_string())),
            _ => (arg, None),
        };
        let mut value = |flag: &str| -> Result<String, String> {
            match inline.clone() {
                Some(v) => Ok(v),
                None => it
                    .next()
                    .map(|s| s.as_ref().to_string())
                    .ok_or_else(|| format!("{flag} requires a value")),
            }
        };
        match key {
            "--pid" | "-p" => {
                let v = value("--pid")?;
                let p = parse_pid(&v)?;
                pid = Some(p);
            }
            "--name" | "-n" => {
                let v = value("--name")?;
                if v.trim().is_empty() {
                    return Err("--name must not be empty".into());
                }
                name = v;
            }
            "--find-timeout" => {
                let v = value("--find-timeout")?;
                find_timeout_secs = v
                    .trim()
                    .parse()
                    .map_err(|_| format!("invalid --find-timeout value: {v:?}"))?;
            }
            "--restore-now" | "--restore" => restore = true,
            "--status" => status = true,
            "--help" | "-h" | "/?" => help = true,
            other => return Err(format!("unknown argument: {other:?}")),
        }
    }

    if help {
        return Ok(Mode::Help);
    }
    if restore && status {
        return Err("--restore-now and --status are mutually exclusive".into());
    }
    if restore {
        return Ok(Mode::RestoreNow);
    }
    if status {
        return Ok(Mode::Status);
    }
    Ok(Mode::Watch {
        pid,
        name,
        find_timeout_secs,
    })
}

fn parse_pid(s: &str) -> Result<u32, String> {
    match s.trim().parse::<u32>() {
        Ok(0) => Err("PID must be non-zero".into()),
        Ok(p) => Ok(p),
        Err(_) => Err(format!("invalid PID: {s:?}")),
    }
}

/// Null-terminated UTF-16 for Win32 W APIs.
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Decode a fixed, null-terminated UTF-16 buffer.
fn from_wide_buf(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

/// Case-insensitive exe name match (Windows file names are case-insensitive).
fn exe_matches(candidate: &str, target: &str) -> bool {
    candidate.eq_ignore_ascii_case(target)
        || candidate.to_lowercase() == target.to_lowercase()
}

// ---------------------------------------------------------------------------
// Win32 operations
// ---------------------------------------------------------------------------

/// All taskbar windows: primary Shell_TrayWnd + Shell_SecondaryTrayWnd (multi-monitor).
fn taskbar_windows() -> Vec<(&'static str, HWND)> {
    let mut out = Vec::new();
    let primary = wide("Shell_TrayWnd");
    let hwnd = unsafe { FindWindowW(primary.as_ptr(), std::ptr::null()) };
    if !hwnd.is_null() {
        out.push(("Shell_TrayWnd", hwnd));
    }
    let secondary = wide("Shell_SecondaryTrayWnd");
    let mut after: HWND = std::ptr::null_mut();
    loop {
        let h = unsafe {
            FindWindowExW(
                std::ptr::null_mut(),
                after,
                secondary.as_ptr(),
                std::ptr::null(),
            )
        };
        if h.is_null() {
            break;
        }
        out.push(("Shell_SecondaryTrayWnd", h));
        after = h;
    }
    out
}

/// Show every taskbar window. Returns number of windows found.
fn restore_taskbar() -> usize {
    let wins = taskbar_windows();
    for (_, h) in &wins {
        unsafe { ShowWindow(*h, SW_SHOW) };
    }
    wins.len()
}

fn restore_and_report() {
    let n = restore_taskbar();
    if n == 0 {
        eprintln!("[ferris-watchdog] WARNING: Shell_TrayWnd not found (is explorer.exe running?)");
    } else {
        println!("[ferris-watchdog] taskbar restored ({n} window(s))");
    }
}

fn find_process_by_name(name: &str) -> Option<u32> {
    let snap = OwnedHandle(unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) });
    if snap.0 == INVALID_HANDLE_VALUE {
        return None;
    }
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    let me = std::process::id();
    let mut ok = unsafe { Process32FirstW(snap.0, &mut entry) };
    while ok != 0 {
        if entry.th32ProcessID != me && exe_matches(&from_wide_buf(&entry.szExeFile), name) {
            return Some(entry.th32ProcessID);
        }
        ok = unsafe { Process32NextW(snap.0, &mut entry) };
    }
    None
}

fn snapshot_companions() -> CompanionSnapshot {
    let mut state = CompanionSnapshot::default();
    let snap = OwnedHandle(unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) });
    if snap.0 == INVALID_HANDLE_VALUE {
        return state;
    }
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    let me = std::process::id();
    let mut ok = unsafe { Process32FirstW(snap.0, &mut entry) };
    while ok != 0 {
        if entry.th32ProcessID != me {
            let exe = from_wide_buf(&entry.szExeFile);
            if exe_matches(&exe, EXPLORER_EXE_NAME) {
                state.explorer_running = true;
            } else if exe_matches(&exe, DESKTOP_EXE_NAME) {
                state.desktop_running = true;
            } else if exe_matches(&exe, SECBAR_EXE_NAME) {
                state.secbar_running = true;
            }
            if state.explorer_running && state.desktop_running && state.secbar_running {
                break;
            }
        }
        ok = unsafe { Process32NextW(snap.0, &mut entry) };
    }
    state
}

fn monitor_count() -> i32 {
    unsafe { GetSystemMetrics(SM_CMONITORS) }
}

fn spawn_detached(exe_path: &str) -> std::io::Result<u32> {
    let path = Path::new(exe_path);
    if !path.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("executable not found: {exe_path}"),
        ));
    }
    let mut cmd = Command::new(path);
    if let Some(parent) = path.parent() {
        cmd.current_dir(parent);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
    let child = cmd.spawn()?;
    Ok(child.id())
}

struct CompanionWatcher {
    last_desktop_attempt: Option<Instant>,
    last_secbar_attempt: Option<Instant>,
}

impl CompanionWatcher {
    fn new() -> Self {
        Self {
            last_desktop_attempt: None,
            last_secbar_attempt: None,
        }
    }

    fn tick(&mut self) {
        let now = Instant::now();
        let snap = snapshot_companions();

        if should_restart_desktop(
            &snap,
            self.last_desktop_attempt,
            now,
            COMPANION_RESTART_COOLDOWN,
        ) {
            self.last_desktop_attempt = Some(now);
            match spawn_detached(DESKTOP_EXE_PATH) {
                Ok(child_pid) => {
                    println!("[ferris-watchdog] restarted ferris-desktop.exe (PID {child_pid})");
                }
                Err(e) => {
                    eprintln!("[ferris-watchdog] failed to restart ferris-desktop.exe: {e}");
                }
            }
        }

        let monitors = monitor_count();
        if should_restart_secbar(
            &snap,
            monitors,
            self.last_secbar_attempt,
            now,
            COMPANION_RESTART_COOLDOWN,
        ) {
            self.last_secbar_attempt = Some(now);
            match spawn_detached(SECBAR_EXE_PATH) {
                Ok(child_pid) => {
                    println!(
                        "[ferris-watchdog] restarted ferris-secbar.exe (PID {child_pid}, monitors={monitors})"
                    );
                }
                Err(e) => {
                    eprintln!("[ferris-watchdog] failed to restart ferris-secbar.exe: {e}");
                }
            }
        }
    }
}

fn print_usage() {
    println!(
        "ferris-watchdog - restores the Windows taskbar when FerrisBar exits\n\n\
         USAGE:\n  \
           ferris-watchdog [--pid <PID>] [--name <EXE>] [--find-timeout <SECS>]\n  \
           ferris-watchdog --restore-now   show Shell_TrayWnd immediately and exit\n  \
           ferris-watchdog --status        print taskbar visibility\n\n\
         Without --pid, looks up {DEFAULT_TARGET} (retrying up to --find-timeout secs, default {DEFAULT_FIND_TIMEOUT_SECS})."
    );
}

fn run_status() -> ExitCode {
    let wins = taskbar_windows();
    if wins.is_empty() {
        println!("Shell_TrayWnd: NOT FOUND");
        return ExitCode::from(2);
    }
    for (class, h) in &wins {
        let vis = unsafe { IsWindowVisible(*h) } != 0;
        println!(
            "{class} hwnd=0x{:X}: {}",
            *h as usize,
            if vis { "VISIBLE" } else { "HIDDEN" }
        );
    }
    ExitCode::SUCCESS
}

fn run_watch(pid: Option<u32>, name: &str, find_timeout_secs: u32) -> ExitCode {
    let by_name = pid.is_none();
    let pid = match pid {
        Some(p) => p,
        None => {
            // FerrisBar may be launched in parallel with us; retry briefly (1 Hz, not a busy loop).
            let mut found = find_process_by_name(name);
            let mut waited = 0;
            while found.is_none() && waited < find_timeout_secs {
                unsafe { Sleep(1000) };
                waited += 1;
                found = find_process_by_name(name);
            }
            match found {
                Some(p) => p,
                None => {
                    eprintln!("[ferris-watchdog] {name} not found after {find_timeout_secs}s");
                    return ExitCode::from(2);
                }
            }
        }
    };

    let proc_handle = OwnedHandle(unsafe { OpenProcess(SYNCHRONIZE, 0, pid) });
    if proc_handle.0.is_null() {
        let err = unsafe { GetLastError() };
        eprintln!("[ferris-watchdog] OpenProcess(SYNCHRONIZE, {pid}) failed: error {err}");
        // Process may already be gone: restoring the taskbar is always the safe choice.
        restore_and_report();
        return ExitCode::from(2);
    }

    if by_name {
        println!("[ferris-watchdog] watching PID {pid} ({name})");
    } else {
        println!("[ferris-watchdog] watching PID {pid}");
    }
    let watch_companions = exe_matches(name, DEFAULT_TARGET);
    let mut companions = CompanionWatcher::new();
    let mut clipboard = ClipboardWatcher::new();
    let companion_interval = Duration::from_millis(COMPANION_CHECK_INTERVAL_MS as u64);
    let mut last_companion_check = Instant::now();
    let rc = loop {
        let rc = unsafe { WaitForSingleObject(proc_handle.0, CLIPBOARD_POLL_INTERVAL_MS) };
        if rc == WAIT_TIMEOUT {
            clipboard.tick();
            if watch_companions {
                let now = Instant::now();
                if now.saturating_duration_since(last_companion_check) >= companion_interval {
                    last_companion_check = now;
                    companions.tick();
                }
            }
            continue;
        }
        break rc;
    };
    drop(proc_handle);

    // Whatever happened, bring the taskbar back.
    restore_and_report();
    if rc == WAIT_OBJECT_0 {
        println!("[ferris-watchdog] PID {pid} exited");
        ExitCode::SUCCESS
    } else {
        let err = unsafe { GetLastError() };
        eprintln!("[ferris-watchdog] WaitForSingleObject returned {rc:#X} (error {err})");
        ExitCode::from(3)
    }
}

fn main() -> ExitCode {
    match parse_args(std::env::args().skip(1)) {
        Ok(Mode::Help) => {
            print_usage();
            ExitCode::SUCCESS
        }
        Ok(Mode::RestoreNow) => {
            let n = restore_taskbar();
            if n == 0 {
                eprintln!("Shell_TrayWnd not found (is explorer.exe running?)");
                ExitCode::from(2)
            } else {
                println!("taskbar restored ({n} window(s))");
                ExitCode::SUCCESS
            }
        }
        Ok(Mode::Status) => run_status(),
        Ok(Mode::Watch {
            pid,
            name,
            find_timeout_secs,
        }) => run_watch(pid, &name, find_timeout_secs),
        Err(e) => {
            eprintln!("error: {e}\n");
            print_usage();
            ExitCode::from(1)
        }
    }
}

// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;

    fn watch(pid: Option<u32>) -> Mode {
        Mode::Watch {
            pid,
            name: DEFAULT_TARGET.into(),
            find_timeout_secs: DEFAULT_FIND_TIMEOUT_SECS,
        }
    }

    #[test]
    fn no_args_is_watch_default() {
        assert_eq!(parse_args(Vec::<&str>::new()), Ok(watch(None)));
    }

    #[test]
    fn pid_forms() {
        assert_eq!(parse_args(["--pid", "1234"]), Ok(watch(Some(1234))));
        assert_eq!(parse_args(["--pid=42"]), Ok(watch(Some(42))));
        assert_eq!(parse_args(["-p", " 7 "]), Ok(watch(Some(7))));
    }

    #[test]
    fn pid_errors() {
        assert!(parse_args(["--pid"]).is_err());
        assert!(parse_args(["--pid", "abc"]).is_err());
        assert!(parse_args(["--pid", "0"]).is_err());
        assert!(parse_args(["--pid", "-5"]).is_err());
        assert!(parse_args(["--pid", "99999999999"]).is_err());
    }

    #[test]
    fn flags() {
        assert_eq!(parse_args(["--restore-now"]), Ok(Mode::RestoreNow));
        assert_eq!(parse_args(["--status"]), Ok(Mode::Status));
        assert_eq!(parse_args(["--help"]), Ok(Mode::Help));
        assert_eq!(parse_args(["--status", "-h"]), Ok(Mode::Help));
        assert!(parse_args(["--status", "--restore-now"]).is_err());
        assert!(parse_args(["--bogus"]).is_err());
    }

    #[test]
    fn name_and_timeout() {
        assert_eq!(
            parse_args(["--name", "Other.exe", "--find-timeout=3", "--pid", "9"]),
            Ok(Mode::Watch {
                pid: Some(9),
                name: "Other.exe".into(),
                find_timeout_secs: 3
            })
        );
        assert!(parse_args(["--name", ""]).is_err());
        assert!(parse_args(["--find-timeout", "x"]).is_err());
    }

    #[test]
    fn wide_roundtrip() {
        let w = wide("Shell_TrayWnd");
        assert_eq!(*w.last().unwrap(), 0);
        assert_eq!(from_wide_buf(&w), "Shell_TrayWnd");
        let mut buf = [0u16; MAX_PATH];
        for (i, c) in "FerrisBar.exe".encode_utf16().enumerate() {
            buf[i] = c;
        }
        assert_eq!(from_wide_buf(&buf), "FerrisBar.exe");
        assert_eq!(from_wide_buf(&[0x41, 0x42]), "AB"); // no terminator
    }

    #[test]
    fn exe_match_case_insensitive() {
        assert!(exe_matches("ferrisbar.EXE", "FerrisBar.exe"));
        assert!(!exe_matches("FerrisBar2.exe", "FerrisBar.exe"));
    }

    #[test]
    fn struct_layout_matches_win32() {
        // PROCESSENTRY32W is 568 bytes on x64, 556 on x86.
        let expected = if cfg!(target_pointer_width = "64") { 568 } else { 556 };
        assert_eq!(std::mem::size_of::<PROCESSENTRY32W>(), expected);
    }

    #[test]
    fn finds_own_test_process_excluded_and_missing_none() {
        assert_eq!(find_process_by_name("definitely-not-running-xyz.exe"), None);
    }

    #[test]
    fn desktop_restart_rules() {
        let now = Instant::now();
        let cd = Duration::from_secs(3);

        // explorer missing & desktop missing & no prior attempt => restart
        let missing_both = CompanionSnapshot {
            explorer_running: false,
            desktop_running: false,
            secbar_running: true,
        };
        assert!(should_restart_desktop(&missing_both, None, now, cd));

        // explorer running => never restart desktop
        let with_explorer = CompanionSnapshot {
            explorer_running: true,
            desktop_running: false,
            secbar_running: true,
        };
        assert!(!should_restart_desktop(&with_explorer, None, now, cd));

        // desktop already running => do not restart
        let with_desktop = CompanionSnapshot {
            explorer_running: false,
            desktop_running: true,
            secbar_running: true,
        };
        assert!(!should_restart_desktop(&with_desktop, None, now, cd));

        // cooldown respected
        assert!(!should_restart_desktop(
            &missing_both,
            Some(now),
            now + Duration::from_secs(2),
            cd
        ));
        assert!(should_restart_desktop(
            &missing_both,
            Some(now),
            now + Duration::from_secs(3),
            cd
        ));
    }

    #[test]
    fn secbar_restart_rules() {
        let now = Instant::now();
        let cd = Duration::from_secs(3);

        let missing_secbar = CompanionSnapshot {
            explorer_running: false,
            desktop_running: true,
            secbar_running: false,
        };
        // multi-monitor & missing => restart
        assert!(should_restart_secbar(&missing_secbar, 2, None, now, cd));
        // single monitor => never restart
        assert!(!should_restart_secbar(&missing_secbar, 1, None, now, cd));
        assert!(!should_restart_secbar(&missing_secbar, 0, None, now, cd));

        // already running => do not restart
        let with_secbar = CompanionSnapshot {
            explorer_running: false,
            desktop_running: true,
            secbar_running: true,
        };
        assert!(!should_restart_secbar(&with_secbar, 2, None, now, cd));

        // cooldown respected
        assert!(!should_restart_secbar(
            &missing_secbar,
            2,
            Some(now),
            now + Duration::from_secs(2),
            cd
        ));
        assert!(should_restart_secbar(
            &missing_secbar,
            2,
            Some(now),
            now + Duration::from_secs(3),
            cd
        ));
    }

    #[test]
    fn monitor_count_returns_positive_on_windows() {
        assert!(monitor_count() >= 1);
    }

    #[test]
    fn clipboard_tsv_roundtrip_and_escaping() {
        let input = vec![
            ClipRecord {
                pinned: true,
                timestamp_unix: 1_700_000_001,
                text: "line1\nline2\t\\path\r\nend".into(),
            },
            ClipRecord {
                pinned: false,
                timestamp_unix: 1_700_000_002,
                text: "hello world".into(),
            },
        ];
        let tsv = serialize_history_tsv(&input);
        assert_eq!(parse_history_tsv(&tsv), input);
    }

    #[test]
    fn clipboard_record_dedupes_bumps_and_evicts_unpinned_first() {
        let mut records = vec![
            ClipRecord {
                pinned: true,
                timestamp_unix: 10,
                text: "keep-me".into(),
            },
            ClipRecord {
                pinned: false,
                timestamp_unix: 9,
                text: "old".into(),
            },
        ];
        assert!(!record_clip_text(&mut records, "   \n  ", 20, 2));
        assert!(record_clip_text(&mut records, "new", 21, 2));
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].text, "new");
        assert_eq!(records[1].text, "keep-me");
        assert!(records[1].pinned);

        // Re-copying pinned text bumps it to top while preserving pinned flag.
        assert!(record_clip_text(&mut records, "keep-me", 22, 2));
        assert_eq!(records[0].text, "keep-me");
        assert!(records[0].pinned);
        assert_eq!(records[0].timestamp_unix, 22);
    }

    #[test]
    fn fnv1a_hash_is_stable_and_distinct() {
        assert_eq!(fnv1a_64(b"ferris"), fnv1a_64(b"ferris"));
        assert_ne!(fnv1a_64(b"ferris"), fnv1a_64(b"bar"));
    }

    fn make_test_dib_32bpp(w: i32, h: i32) -> Vec<u8> {
        let abs_h = h.unsigned_abs() as usize;
        let uw = w as usize;
        let mut dib = Vec::with_capacity(40 + uw * abs_h * 4);
        dib.extend_from_slice(&40u32.to_le_bytes()); // biSize
        dib.extend_from_slice(&w.to_le_bytes()); // biWidth
        dib.extend_from_slice(&h.to_le_bytes()); // biHeight
        dib.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
        dib.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
        dib.extend_from_slice(&0u32.to_le_bytes()); // biCompression (BI_RGB)
        dib.extend_from_slice(&((uw * abs_h * 4) as u32).to_le_bytes());
        dib.extend_from_slice(&0i32.to_le_bytes());
        dib.extend_from_slice(&0i32.to_le_bytes());
        dib.extend_from_slice(&0u32.to_le_bytes());
        dib.extend_from_slice(&0u32.to_le_bytes());
        for y in 0..abs_h {
            for x in 0..uw {
                dib.push((x & 0xFF) as u8);
                dib.push((y & 0xFF) as u8);
                dib.push(0xE0);
                dib.push(0xFF);
            }
        }
        dib
    }

    #[test]
    fn thumb_dimensions_preserves_aspect_ratio() {
        assert_eq!(thumb_dimensions(1920, 1080, 120, 72), (120, 68));
        assert_eq!(thumb_dimensions(100, 500, 120, 72), (14, 72));
        assert_eq!(thumb_dimensions(80, 40, 120, 72), (80, 40));
        assert_eq!(thumb_dimensions(0, 100, 120, 72), (0, 0));
    }

    #[test]
    fn save_dib_writes_real_png_and_thumb_bmp() {
        let dir = std::env::temp_dir().join(format!("ferris-watchdog-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let dib = make_test_dib_32bpp(240, 120);

        let saved = save_dib_bytes_to_dir(&dib, &dir).expect("should save PNG");
        assert_eq!(saved.extension().and_then(|s| s.to_str()), Some("png"));
        let png_bytes = fs::read(&saved).expect("read png");
        assert!(png_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));

        let stem = saved.file_stem().unwrap().to_string_lossy();
        let tmp = dir.join(format!("{stem}.bmp.tmp"));
        assert!(!tmp.exists(), "temp bmp should be deleted");

        let thumb = dir.join("thumbs").join(format!("{stem}.bmp"));
        let thumb_bytes = fs::read(&thumb).expect("read thumb bmp");
        assert!(thumb_bytes.starts_with(b"BM"));
        let tw = i32::from_le_bytes(thumb_bytes[18..22].try_into().unwrap());
        let th = i32::from_le_bytes(thumb_bytes[22..26].try_into().unwrap());
        assert_eq!((tw, th), (120, 60));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn prune_keeps_newest_pngs_and_matching_thumbs() {
        let dir = std::env::temp_dir().join(format!("ferris-watchdog-prune-{}", std::process::id()));
        let thumbs = dir.join("thumbs");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&thumbs).unwrap();

        for i in 0..15 {
            let png = dir.join(format!("clip_{:04}.png", i));
            let thumb = thumbs.join(format!("clip_{:04}.bmp", i));
            fs::write(&png, b"png").unwrap();
            fs::write(&thumb, b"bmp").unwrap();
        }
        prune_old_clip_images(&dir, 12);

        let kept_pngs = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("png"))
            .count();
        let kept_thumbs = fs::read_dir(&thumbs)
            .unwrap()
            .flatten()
            .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("bmp"))
            .count();
        assert_eq!(kept_pngs, 12);
        assert_eq!(kept_thumbs, 12);

        let _ = fs::remove_dir_all(&dir);
    }
}
