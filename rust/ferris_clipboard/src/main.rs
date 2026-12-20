#![cfg_attr(not(test), windows_subsystem = "windows")]
#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

// ============================================================================
// Palette — Fluent 2 Dark + Rust Accent (Win32 COLORREF = 0x00BBGGRR)
// ============================================================================

const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

const fn lerp_rgb(bg: u32, fg: u32, alpha: u32) -> u32 {
    let br = bg & 0xFF;
    let bgc = (bg >> 8) & 0xFF;
    let bb = (bg >> 16) & 0xFF;
    let fr = fg & 0xFF;
    let fgc = (fg >> 8) & 0xFF;
    let fb = (fg >> 16) & 0xFF;
    let r = (br * (255 - alpha) + fr * alpha) / 255;
    let g = (bgc * (255 - alpha) + fgc * alpha) / 255;
    let b = (bb * (255 - alpha) + fb * alpha) / 255;
    r | (g << 8) | (b << 16)
}

const C_BG: u32 = rgb(0x19, 0x19, 0x19); // popup background (#191919)
const C_CARD: u32 = rgb(0x25, 0x25, 0x25); // card / search pill (#252525)
const C_CARD_HOVER: u32 = rgb(0x2E, 0x2E, 0x2E); // hovered / selected card
const C_BORDER: u32 = rgb(0x33, 0x33, 0x33); // subtle border (#333333)
const C_ACCENT: u32 = rgb(0xE0, 0x5A, 0x2B); // Ferris Rust accent (#E05A2B)
const C_ACCENT_SOFT: u32 = lerp_rgb(C_CARD, C_ACCENT, 48);
const C_TEXT: u32 = rgb(0xF3, 0xF3, 0xF3);
const C_TEXT_DIM: u32 = rgb(0xA6, 0xA6, 0xA6);
const C_TEXT_FAINT: u32 = rgb(0x70, 0x70, 0x70);
const C_DANGER: u32 = rgb(0xE0, 0x52, 0x52);
const C_DANGER_SOFT: u32 = lerp_rgb(C_CARD, C_DANGER, 52);
const C_SCROLL_THUMB: u32 = rgb(0x44, 0x44, 0x44);

// ============================================================================
// Pure Domain Logic (zero Win32 dependency — unit tested)
// ============================================================================

const MAX_ENTRIES: usize = 40;
const MAX_IMAGES: usize = 10;
const MAX_TEXT_CHARS: usize = 32_768;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipKind {
    Text,
    Image,
}

#[derive(Debug, Clone)]
pub struct ClipEntry {
    pub id: u64,
    pub kind: ClipKind,
    pub text: String,
    pub image_path: Option<PathBuf>,
    pub image_dims: Option<(u32, u32)>,
    pub size_bytes: u64,
    pub timestamp_unix: i64,
    pub pinned: bool,
}

impl ClipEntry {
    pub fn display_name(&self) -> String {
        match self.kind {
            ClipKind::Text => self.text.clone(),
            ClipKind::Image => self
                .image_path
                .as_deref()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .unwrap_or("image.png")
                .to_string(),
        }
    }

    pub fn matches_query(&self, lower_query: &str) -> bool {
        if lower_query.is_empty() {
            return true;
        }
        match self.kind {
            ClipKind::Text => self.text.to_lowercase().contains(lower_query),
            ClipKind::Image => {
                let name = self.display_name().to_lowercase();
                name.contains(lower_query)
                    || "image".contains(lower_query)
                    || "png".contains(lower_query)
                    || self
                        .image_dims
                        .map(|(w, h)| format!("{w}x{h}").contains(lower_query))
                        .unwrap_or(false)
            }
        }
    }
}

pub struct ClipStore {
    pub entries: Vec<ClipEntry>,
    next_id: u64,
    pub max_entries: usize,
    pub max_images: usize,
}

impl Default for ClipStore {
    fn default() -> Self {
        Self::new()
    }
}

impl ClipStore {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            next_id: 1,
            max_entries: MAX_ENTRIES,
            max_images: MAX_IMAGES,
        }
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        id
    }

    pub fn add_or_bump_text(&mut self, raw: &str, now_unix: i64) -> Option<u64> {
        if raw.trim().is_empty() {
            return None;
        }
        let text: String = if raw.chars().count() > MAX_TEXT_CHARS {
            raw.chars().take(MAX_TEXT_CHARS).collect()
        } else {
            raw.to_string()
        };

        if let Some(pos) = self
            .entries
            .iter()
            .position(|e| e.kind == ClipKind::Text && e.text == text)
        {
            let mut entry = self.entries.remove(pos);
            entry.timestamp_unix = now_unix;
            let id = entry.id;
            self.entries.insert(0, entry);
            return Some(id);
        }

        let id = self.alloc_id();
        let size_bytes = text.len() as u64;
        self.entries.insert(
            0,
            ClipEntry {
                id,
                kind: ClipKind::Text,
                text,
                image_path: None,
                image_dims: None,
                size_bytes,
                timestamp_unix: now_unix,
                pinned: false,
            },
        );
        self.enforce_limits();
        Some(id)
    }

    pub fn add_image_file(
        &mut self,
        path: PathBuf,
        size_bytes: u64,
        image_dims: Option<(u32, u32)>,
        modified_unix: i64,
    ) -> u64 {
        if let Some(pos) = self
            .entries
            .iter()
            .position(|e| e.kind == ClipKind::Image && e.image_path.as_deref() == Some(&path))
        {
            self.entries[pos].size_bytes = size_bytes;
            self.entries[pos].image_dims = image_dims.or(self.entries[pos].image_dims);
            if modified_unix > self.entries[pos].timestamp_unix {
                self.entries[pos].timestamp_unix = modified_unix;
            }
            return self.entries[pos].id;
        }

        let id = self.alloc_id();
        self.entries.push(ClipEntry {
            id,
            kind: ClipKind::Image,
            text: String::new(),
            image_path: Some(path),
            image_dims,
            size_bytes,
            timestamp_unix: modified_unix,
            pinned: false,
        });
        self.enforce_limits();
        id
    }

    pub fn enforce_limits(&mut self) {
        // Cap image entries separately, evicting oldest unpinned first.
        let mut img_count = self
            .entries
            .iter()
            .filter(|e| e.kind == ClipKind::Image)
            .count();
        while img_count > self.max_images {
            let remove_idx = self
                .entries
                .iter()
                .rposition(|e| e.kind == ClipKind::Image && !e.pinned)
                .or_else(|| self.entries.iter().rposition(|e| e.kind == ClipKind::Image));
            if let Some(idx) = remove_idx {
                self.entries.remove(idx);
                img_count -= 1;
            } else {
                break;
            }
        }

        // Evict oldest unpinned entries first.
        while self.entries.len() > self.max_entries {
            let remove_idx = self
                .entries
                .iter()
                .rposition(|e| !e.pinned)
                .unwrap_or(self.entries.len() - 1);
            self.entries.remove(remove_idx);
        }
    }

    pub fn toggle_pin(&mut self, id: u64) -> Option<bool> {
        let entry = self.entries.iter_mut().find(|e| e.id == id)?;
        entry.pinned = !entry.pinned;
        Some(entry.pinned)
    }

    pub fn bump_entry(&mut self, id: u64, now_unix: i64) {
        if let Some(pos) = self.entries.iter().position(|e| e.id == id) {
            let mut entry = self.entries.remove(pos);
            entry.timestamp_unix = now_unix;
            self.entries.insert(0, entry);
        }
    }

    pub fn delete(&mut self, id: u64) -> Option<ClipEntry> {
        let pos = self.entries.iter().position(|e| e.id == id)?;
        Some(self.entries.remove(pos))
    }

    pub fn clear_unpinned(&mut self) -> Vec<ClipEntry> {
        let mut removed = Vec::new();
        let mut kept = Vec::with_capacity(self.entries.len());
        for entry in self.entries.drain(..) {
            if entry.pinned {
                kept.push(entry);
            } else {
                removed.push(entry);
            }
        }
        self.entries = kept;
        removed
    }

    pub fn filtered_indices(&self, query: &str) -> Vec<usize> {
        let lower = query.trim().to_lowercase();
        let mut idxs: Vec<usize> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.matches_query(&lower))
            .map(|(i, _)| i)
            .collect();
        idxs.sort_by(|&a, &b| {
            let ea = &self.entries[a];
            let eb = &self.entries[b];
            eb.pinned
                .cmp(&ea.pinned)
                .then_with(|| eb.timestamp_unix.cmp(&ea.timestamp_unix))
                .then_with(|| a.cmp(&b))
        });
        idxs
    }

    pub fn serialize_history(&self) -> String {
        let mut out = String::new();
        for e in &self.entries {
            if e.kind != ClipKind::Text {
                continue;
            }
            let flag = if e.pinned { 'P' } else { 'T' };
            out.push(flag);
            out.push('\t');
            out.push_str(&e.timestamp_unix.to_string());
            out.push('\t');
            out.push_str(&escape_field(&e.text));
            out.push('\n');
        }
        out
    }

    pub fn load_history_str(&mut self, data: &str) {
        for line in data.lines() {
            if line.is_empty() {
                continue;
            }
            let mut parts = line.splitn(3, '\t');
            let Some(flag) = parts.next() else { continue };
            let Some(ts_str) = parts.next() else { continue };
            let Some(raw_text) = parts.next() else { continue };
            let pinned = flag == "P";
            let ts = ts_str.parse::<i64>().unwrap_or(0);
            let text = unescape_field(raw_text);
            if text.trim().is_empty() {
                continue;
            }
            if self
                .entries
                .iter()
                .any(|e| e.kind == ClipKind::Text && e.text == text)
            {
                continue;
            }
            let id = self.alloc_id();
            let size_bytes = text.len() as u64;
            self.entries.push(ClipEntry {
                id,
                kind: ClipKind::Text,
                text,
                image_path: None,
                image_dims: None,
                size_bytes,
                timestamp_unix: ts,
                pinned,
            });
        }
        self.enforce_limits();
    }

    pub fn save_history(&self, path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(path, self.serialize_history());
    }

    pub fn scan_cache_dir(&mut self, dir: &Path) {
        let history_path = dir.join("history.tsv");
        if let Ok(contents) = fs::read_to_string(&history_path) {
            self.load_history_str(&contents);
        }
        let Ok(read_dir) = fs::read_dir(dir) else {
            return;
        };
        let mut imgs: Vec<(PathBuf, u64, Option<(u32, u32)>, i64)> = Vec::new();
        for entry in read_dir.flatten() {
            let path = entry.path();
            if !path.is_file() || !is_image_ext(&path) {
                continue;
            }
            let meta = match entry.metadata() {
                Ok(m) => m,
                Err(_) => continue,
            };
            let modified_unix = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            let dims = read_png_dims(&path).or_else(|| {
                let is_bmp = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("bmp"))
                    .unwrap_or(false);
                if is_bmp {
                    read_bmp_dims(&path)
                } else {
                    None
                }
            });
            imgs.push((path, meta.len(), dims, modified_unix));
        }
        imgs.sort_by(|a, b| b.3.cmp(&a.3));
        for (path, size_bytes, dims, modified_unix) in imgs {
            self.add_image_file(path, size_bytes, dims, modified_unix);
        }
    }
}

pub fn cache_dir() -> PathBuf {
    env::temp_dir().join("ferris-clip-cache")
}

pub fn history_file(dir: &Path) -> PathBuf {
    dir.join("history.tsv")
}

pub fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn escape_field(s: &str) -> String {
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

pub fn unescape_field(s: &str) -> String {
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

pub fn is_image_ext(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "png" | "bmp" | "jpg" | "jpeg" | "gif" | "webp"
    )
}

/// Parses PNG width/height directly from the 24-byte header + IHDR chunk.
pub fn parse_png_dims(bytes: &[u8]) -> Option<(u32, u32)> {
    const SIG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    if bytes.len() < 24 || bytes[0..8] != SIG || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    if w == 0 || h == 0 {
        None
    } else {
        Some((w, h))
    }
}

fn read_png_dims(path: &Path) -> Option<(u32, u32)> {
    use std::io::Read;
    let mut f = fs::File::open(path).ok()?;
    let mut buf = [0u8; 24];
    f.read_exact(&mut buf).ok()?;
    parse_png_dims(&buf)
}

/// Parses BMP width/height directly from the BITMAPINFOHEADER at offsets 18..26.
pub fn parse_bmp_dims(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 26 || &bytes[0..2] != b"BM" {
        return None;
    }
    let w = i32::from_le_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]);
    let h = i32::from_le_bytes([bytes[22], bytes[23], bytes[24], bytes[25]]).unsigned_abs();
    if w <= 0 || h == 0 {
        None
    } else {
        Some((w as u32, h))
    }
}

/// Strips the 14-byte BITMAPFILEHEADER from raw `.bmp` bytes, returning the CF_DIB payload
/// (starting with the 40-byte BITMAPINFOHEADER or larger DIB header).
pub fn build_dib_from_bmp_bytes(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() < 14 + 40 || &bytes[0..2] != b"BM" {
        return None;
    }
    let dib = &bytes[14..];
    let header_size = u32::from_le_bytes([dib[0], dib[1], dib[2], dib[3]]) as usize;
    if header_size < 40 || dib.len() < header_size {
        return None;
    }
    Some(dib.to_vec())
}

fn read_bmp_dims(path: &Path) -> Option<(u32, u32)> {
    use std::io::Read;
    let mut f = fs::File::open(path).ok()?;
    let mut buf = [0u8; 26];
    f.read_exact(&mut buf).ok()?;
    parse_bmp_dims(&buf)
}

pub fn preview_text(text: &str, max_chars: usize) -> String {
    let mut out = String::new();
    let mut prev_ws = false;
    let mut count = 0usize;
    for ch in text.trim().chars() {
        let mapped = if ch == '\r' || ch == '\n' || ch == '\t' {
            ' '
        } else {
            ch
        };
        if mapped == ' ' {
            if prev_ws {
                continue;
            }
            prev_ws = true;
        } else {
            prev_ws = false;
        }
        if count >= max_chars {
            out.push('\u{2026}');
            break;
        }
        out.push(mapped);
        count += 1;
    }
    out
}

pub fn format_relative_time(unix: i64, now: i64) -> String {
    if unix <= 0 || now < unix {
        return "Just now".to_string();
    }
    let diff = now - unix;
    if diff < 60 {
        "Just now".to_string()
    } else if diff < 3600 {
        format!("{}m ago", diff / 60)
    } else if diff < 86_400 {
        format!("{}h ago", diff / 3600)
    } else if diff < 172_800 {
        "Yesterday".to_string()
    } else {
        format!("{}d ago", diff / 86_400)
    }
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

// ============================================================================
// Win32 Application (excluded from unit test binary noise)
// ============================================================================

#[cfg(not(test))]
mod app {
    use super::*;
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};
    use std::ptr::{null, null_mut};

    // Win32 types
    type BOOL = i32;
    type UINT = u32;
    type DWORD = u32;
    type WPARAM = usize;
    type LPARAM = isize;
    type LRESULT = isize;
    type ATOM = u16;
    type HANDLE = *mut c_void;
    type HINSTANCE = *mut c_void;
    type HWND = *mut c_void;
    type HMENU = *mut c_void;
    type HICON = *mut c_void;
    type HCURSOR = *mut c_void;
    type HBRUSH = *mut c_void;
    type HFONT = *mut c_void;
    type HPEN = *mut c_void;
    type HBITMAP = *mut c_void;
    type HDC = *mut c_void;
    type HGDIOBJ = *mut c_void;
    type HMONITOR = *mut c_void;

    type WNDPROC = Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct RECT {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct POINT {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct MSG {
        hwnd: HWND,
        message: UINT,
        wParam: WPARAM,
        lParam: LPARAM,
        time: DWORD,
        pt: POINT,
        lPrivate: DWORD,
    }

    #[repr(C)]
    struct WNDCLASSEXW {
        cbSize: UINT,
        style: UINT,
        lpfnWndProc: WNDPROC,
        cbClsExtra: i32,
        cbWndExtra: i32,
        hInstance: HINSTANCE,
        hIcon: HICON,
        hCursor: HCURSOR,
        hbrBackground: HBRUSH,
        lpszMenuName: *const u16,
        lpszClassName: *const u16,
        hIconSm: HICON,
    }

    #[repr(C)]
    struct PAINTSTRUCT {
        hdc: HDC,
        fErase: BOOL,
        rcPaint: RECT,
        fRestore: BOOL,
        fIncUpdate: BOOL,
        rgbReserved: [u8; 32],
    }

    #[repr(C)]
    struct MONITORINFO {
        cbSize: DWORD,
        rcMonitor: RECT,
        rcWork: RECT,
        dwFlags: DWORD,
    }

    #[repr(C)]
    struct TRACKMOUSEEVENT {
        cbSize: DWORD,
        dwFlags: DWORD,
        hwndTrack: HWND,
        dwHoverTime: DWORD,
    }

    // Constants
    const WS_POPUP: DWORD = 0x8000_0000;
    const WS_CLIPCHILDREN: DWORD = 0x0200_0000;
    const WS_EX_TOPMOST: DWORD = 0x0000_0008;
    const WS_EX_TOOLWINDOW: DWORD = 0x0000_0080;

    const SW_SHOW: i32 = 5;
    const SW_HIDE: i32 = 0;

    const WM_DESTROY: UINT = 0x0002;
    const WM_SIZE: UINT = 0x0005;
    const WM_ACTIVATE: UINT = 0x0006;
    const WM_SETFOCUS: UINT = 0x0007;
    const WM_PAINT: UINT = 0x000F;
    const WM_CLOSE: UINT = 0x0010;
    const WM_ERASEBKGND: UINT = 0x0014;
    const WM_KEYDOWN: UINT = 0x0100;
    const WM_CHAR: UINT = 0x0102;
    const WM_TIMER: UINT = 0x0113;
    const WM_MOUSEMOVE: UINT = 0x0200;
    const WM_LBUTTONDOWN: UINT = 0x0201;
    const WM_LBUTTONUP: UINT = 0x0202;
    const WM_MOUSEWHEEL: UINT = 0x020A;
    const WM_MOUSELEAVE: UINT = 0x02A3;
    const WM_NCCREATE: UINT = 0x0081;

    const WA_INACTIVE: WPARAM = 0;
    const TME_LEAVE: DWORD = 0x0000_0002;
    const IDC_ARROW: usize = 32512;
    const IDC_IBEAM: usize = 32513;
    const IDC_HAND: usize = 32649;

    const VK_BACK: WPARAM = 0x08;
    const VK_RETURN: WPARAM = 0x0D;
    const VK_CONTROL: i32 = 0x11;
    const VK_ESCAPE: WPARAM = 0x1B;
    const VK_PRIOR: WPARAM = 0x21;
    const VK_NEXT: WPARAM = 0x22;
    const VK_UP: WPARAM = 0x26;
    const VK_DOWN: WPARAM = 0x28;
    const VK_DELETE: WPARAM = 0x2E;

    const MONITOR_DEFAULTTONEAREST: DWORD = 2;

    const CF_DIB: UINT = 8;
    const CF_UNICODETEXT: UINT = 13;
    const GMEM_MOVEABLE: UINT = 0x0002;
    const BI_RGB: u32 = 0;
    const GDIPLUS_OK: i32 = 0;
    const IMAGE_LOCK_MODE_READ: u32 = 0x0001;
    const PIXEL_FORMAT_32BPP_ARGB: i32 = 0x0026_200A;

    const TRANSPARENT: i32 = 1;
    const DT_LEFT: UINT = 0x0000_0000;
    const DT_CENTER: UINT = 0x0000_0001;
    const DT_VCENTER: UINT = 0x0000_0004;
    const DT_WORDBREAK: UINT = 0x0000_0010;
    const DT_SINGLELINE: UINT = 0x0000_0020;
    const DT_NOPREFIX: UINT = 0x0000_0800;
    const DT_END_ELLIPSIS: UINT = 0x0000_8000;

    const FW_NORMAL: i32 = 400;
    const FW_SEMIBOLD: i32 = 600;
    const CLEARTYPE_QUALITY: u32 = 5;
    const DEFAULT_CHARSET: u32 = 1;
    const OUT_DEFAULT_PRECIS: u32 = 0;
    const CLIP_DEFAULT_PRECIS: u32 = 0;
    const DEFAULT_PITCH: u32 = 0;

    const PS_SOLID: i32 = 0;
    const NULL_BRUSH: i32 = 5;
    const SRCCOPY: DWORD = 0x00CC_0020;
    const HALFTONE: i32 = 4;
    const RGN_AND: i32 = 1;
    const IMAGE_BITMAP: UINT = 0;
    const LR_LOADFROMFILE: UINT = 0x0010;
    const LR_CREATEDIBSECTION: UINT = 0x2000;
    const MAX_THUMB_CACHE: usize = 24;

    #[repr(C)]
    #[derive(Default)]
    struct BITMAP {
        bmType: i32,
        bmWidth: i32,
        bmHeight: i32,
        bmWidthBytes: i32,
        bmPlanes: u16,
        bmBitsPixel: u16,
        bmBits: *mut c_void,
    }

    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWA_BORDER_COLOR: u32 = 34;
    const DWMWCP_ROUND: u32 = 2;

    const GWLP_USERDATA: i32 = -21;
    const TIMER_POLL_ID: usize = 1;
    const POLL_MS: UINT = 500;

    // Fluent glyphs (Segoe Fluent Icons)
    const GLYPH_CLIPBOARD: &str = "\u{E8C8}";
    const GLYPH_SEARCH: &str = "\u{E721}";
    const GLYPH_PIN: &str = "\u{E718}";
    const GLYPH_UNPIN: &str = "\u{E77A}";
    const GLYPH_DELETE: &str = "\u{E74D}";
    const GLYPH_CLEAR: &str = "\u{E75C}";
    const GLYPH_IMAGE: &str = "\u{E91B}";
    const GLYPH_CLOSE: &str = "\u{E8BB}";

    #[link(name = "user32")]
    extern "system" {
        fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> ATOM;
        fn CreateWindowExW(
            dwExStyle: DWORD,
            lpClassName: *const u16,
            lpWindowName: *const u16,
            dwStyle: DWORD,
            X: i32,
            Y: i32,
            nWidth: i32,
            nHeight: i32,
            hWndParent: HWND,
            hMenu: HMENU,
            hInstance: HINSTANCE,
            lpParam: *mut c_void,
        ) -> HWND;
        fn DefWindowProcW(hwnd: HWND, msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
        fn DestroyWindow(hwnd: HWND) -> BOOL;
        fn ShowWindow(hwnd: HWND, nCmdShow: i32) -> BOOL;
        fn SetForegroundWindow(hwnd: HWND) -> BOOL;
        fn SetFocus(hwnd: HWND) -> HWND;
        fn UpdateWindow(hwnd: HWND) -> BOOL;
        fn InvalidateRect(hwnd: HWND, lpRect: *const RECT, bErase: BOOL) -> BOOL;
        fn BeginPaint(hwnd: HWND, lpPaint: *mut PAINTSTRUCT) -> HDC;
        fn EndPaint(hwnd: HWND, lpPaint: *const PAINTSTRUCT) -> BOOL;
        fn GetClientRect(hwnd: HWND, lpRect: *mut RECT) -> BOOL;
        fn GetMessageW(lpMsg: *mut MSG, hwnd: HWND, min: UINT, max: UINT) -> BOOL;
        fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
        fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
        fn PostQuitMessage(nExitCode: i32);
        fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: *const u16) -> HCURSOR;
        fn SetCursor(hCursor: HCURSOR) -> HCURSOR;
        fn TrackMouseEvent(lpEventTrack: *mut TRACKMOUSEEVENT) -> BOOL;
        fn GetCursorPos(lpPoint: *mut POINT) -> BOOL;
        fn MonitorFromPoint(pt: POINT, dwFlags: DWORD) -> HMONITOR;
        fn GetMonitorInfoW(hMonitor: HMONITOR, lpmi: *mut MONITORINFO) -> BOOL;
        fn GetDpiForWindow(hwnd: HWND) -> UINT;
        fn SetWindowLongPtrW(hwnd: HWND, nIndex: i32, dwNewLong: isize) -> isize;
        fn GetWindowLongPtrW(hwnd: HWND, nIndex: i32) -> isize;
        fn SetTimer(hwnd: HWND, id: usize, elapse: UINT, func: *const c_void) -> usize;
        fn KillTimer(hwnd: HWND, id: usize) -> BOOL;
        fn GetKeyState(nVirtKey: i32) -> i16;
        fn DrawTextW(hdc: HDC, lpchText: *const u16, cchText: i32, lprc: *mut RECT, format: UINT) -> i32;
        fn FillRect(hdc: HDC, lprc: *const RECT, hbr: HBRUSH) -> i32;
        fn OpenClipboard(hwnd: HWND) -> BOOL;
        fn CloseClipboard() -> BOOL;
        fn EmptyClipboard() -> BOOL;
        fn GetClipboardData(format: UINT) -> HANDLE;
        fn SetClipboardData(format: UINT, mem: HANDLE) -> HANDLE;
        fn IsClipboardFormatAvailable(format: UINT) -> BOOL;
        fn GetClipboardSequenceNumber() -> DWORD;
        fn LoadImageW(
            hInst: HINSTANCE,
            name: *const u16,
            r#type: UINT,
            cx: i32,
            cy: i32,
            fuLoad: UINT,
        ) -> HANDLE;
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn CreateCompatibleDC(hdc: HDC) -> HDC;
        fn CreateCompatibleBitmap(hdc: HDC, cx: i32, cy: i32) -> HBITMAP;
        fn DeleteDC(hdc: HDC) -> BOOL;
        fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
        fn DeleteObject(ho: HGDIOBJ) -> BOOL;
        fn BitBlt(
            hdc: HDC,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            hdcSrc: HDC,
            x1: i32,
            y1: i32,
            rop: DWORD,
        ) -> BOOL;
        fn StretchBlt(
            hdcDest: HDC,
            xDest: i32,
            yDest: i32,
            wDest: i32,
            hDest: i32,
            hdcSrc: HDC,
            xSrc: i32,
            ySrc: i32,
            wSrc: i32,
            hSrc: i32,
            rop: DWORD,
        ) -> BOOL;
        fn SetStretchBltMode(hdc: HDC, mode: i32) -> i32;
        fn SetBrushOrgEx(hdc: HDC, x: i32, y: i32, lppt: *mut POINT) -> BOOL;
        fn GetObjectW(h: HANDLE, c: i32, pv: *mut c_void) -> i32;
        fn CreateRoundRectRgn(
            x1: i32,
            y1: i32,
            x2: i32,
            y2: i32,
            w: i32,
            h: i32,
        ) -> HANDLE;
        fn ExtSelectClipRgn(hdc: HDC, hrgn: HANDLE, mode: i32) -> i32;
        fn CreateSolidBrush(color: DWORD) -> HBRUSH;
        fn CreatePen(style: i32, width: i32, color: DWORD) -> HPEN;
        fn RoundRect(
            hdc: HDC,
            left: i32,
            top: i32,
            right: i32,
            bottom: i32,
            width: i32,
            height: i32,
        ) -> BOOL;
        fn GetStockObject(i: i32) -> HGDIOBJ;
        fn SetBkMode(hdc: HDC, mode: i32) -> i32;
        fn SetTextColor(hdc: HDC, color: DWORD) -> DWORD;
        fn CreateFontW(
            cHeight: i32,
            cWidth: i32,
            cEscapement: i32,
            cOrientation: i32,
            cWeight: i32,
            bItalic: DWORD,
            bUnderline: DWORD,
            bStrikeOut: DWORD,
            iCharSet: DWORD,
            iOutPrecision: DWORD,
            iClipPrecision: DWORD,
            iQuality: DWORD,
            iPitchAndFamily: DWORD,
            pszFaceName: *const u16,
        ) -> HFONT;
        fn IntersectClipRect(hdc: HDC, left: i32, top: i32, right: i32, bottom: i32) -> i32;
        fn SaveDC(hdc: HDC) -> i32;
        fn RestoreDC(hdc: HDC, saved: i32) -> BOOL;
    }

    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: HWND,
            dwAttribute: DWORD,
            pvAttribute: *const c_void,
            cbAttribute: DWORD,
        ) -> i32;
    }

    #[repr(C)]
    struct BITMAPINFOHEADER {
        biSize: u32,
        biWidth: i32,
        biHeight: i32,
        biPlanes: u16,
        biBitCount: u16,
        biCompression: u32,
        biSizeImage: u32,
        biXPelsPerMeter: i32,
        biYPelsPerMeter: i32,
        biClrUsed: u32,
        biClrImportant: u32,
    }

    #[repr(C)]
    struct GdiplusStartupInput {
        gdiplus_version: u32,
        debug_event_callback: *const c_void,
        suppress_background_thread: BOOL,
        suppress_external_codecs: BOOL,
    }

    #[repr(C)]
    struct GpRect {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    }

    #[repr(C)]
    struct GpBitmapData {
        width: u32,
        height: u32,
        stride: i32,
        pixel_format: i32,
        scan0: *mut c_void,
        reserved: usize,
    }

    #[link(name = "gdiplus")]
    extern "system" {
        fn GdiplusStartup(
            token: *mut usize,
            input: *const GdiplusStartupInput,
            output: *mut c_void,
        ) -> i32;
        fn GdiplusShutdown(token: usize);
        fn GdipCreateBitmapFromFile(filename: *const u16, bitmap: *mut *mut c_void) -> i32;
        fn GdipGetImageWidth(image: *mut c_void, width: *mut u32) -> i32;
        fn GdipGetImageHeight(image: *mut c_void, height: *mut u32) -> i32;
        fn GdipBitmapLockBits(
            bitmap: *mut c_void,
            rect: *const GpRect,
            flags: u32,
            format: i32,
            locked_data: *mut GpBitmapData,
        ) -> i32;
        fn GdipBitmapUnlockBits(bitmap: *mut c_void, locked_data: *mut GpBitmapData) -> i32;
        fn GdipDisposeImage(image: *mut c_void) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(lpModuleName: *const u16) -> HINSTANCE;
        fn GlobalAlloc(uFlags: UINT, dwBytes: usize) -> HANDLE;
        fn GlobalLock(hMem: HANDLE) -> *mut c_void;
        fn GlobalUnlock(hMem: HANDLE) -> BOOL;
        fn GlobalFree(hMem: HANDLE) -> HANDLE;
        fn GlobalSize(hMem: HANDLE) -> usize;
        fn Sleep(ms: DWORD);
    }

    fn to_wide(s: &str) -> Vec<u16> {
        let mut v: Vec<u16> = s.encode_utf16().collect();
        v.push(0);
        v
    }

    fn utf16_bytes_to_string(bytes: &[u8]) -> String {
        let mut units = Vec::with_capacity(bytes.len() / 2);
        for chunk in bytes.chunks_exact(2) {
            let u = u16::from_le_bytes([chunk[0], chunk[1]]);
            if u == 0 {
                break;
            }
            units.push(u);
        }
        String::from_utf16_lossy(&units)
    }

    fn ctrl_down() -> bool {
        unsafe { (GetKeyState(VK_CONTROL) as u16 & 0x8000) != 0 }
    }

    fn apply_dwm_fluent(hwnd: HWND) {
        unsafe {
            let dark: i32 = 1;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark as *const _ as *const c_void,
                size_of::<i32>() as u32,
            );
            let corner: u32 = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner as *const _ as *const c_void,
                size_of::<u32>() as u32,
            );
            let border = C_BORDER;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                &border as *const _ as *const c_void,
                size_of::<u32>() as u32,
            );
        }
    }

    // Clipboard helpers with short retry loop
    fn open_clipboard(hwnd: HWND) -> bool {
        for i in 0..10u32 {
            if unsafe { OpenClipboard(hwnd) } != 0 {
                return true;
            }
            unsafe { Sleep(4 + i * 2) };
        }
        false
    }

    fn read_clipboard_text(hwnd: HWND) -> Option<String> {
        if !open_clipboard(hwnd) {
            return None;
        }
        let result = unsafe {
            if IsClipboardFormatAvailable(CF_UNICODETEXT) == 0 {
                None
            } else {
                let h = GetClipboardData(CF_UNICODETEXT);
                if h.is_null() {
                    None
                } else {
                    let ptr = GlobalLock(h);
                    if ptr.is_null() {
                        None
                    } else {
                        let size = GlobalSize(h);
                        let slice = std::slice::from_raw_parts(ptr as *const u8, size);
                        let s = utf16_bytes_to_string(slice);
                        GlobalUnlock(h);
                        Some(s)
                    }
                }
            }
        };
        unsafe { CloseClipboard() };
        result
    }

    fn write_clipboard_text(hwnd: HWND, text: &str) -> bool {
        if !open_clipboard(hwnd) {
            return false;
        }
        let wide = to_wide(text);
        let bytes = wide.len() * size_of::<u16>();
        let ok = unsafe {
            let mem = GlobalAlloc(GMEM_MOVEABLE, bytes.max(2));
            if mem.is_null() {
                false
            } else {
                let dst = GlobalLock(mem);
                if dst.is_null() {
                    GlobalFree(mem);
                    false
                } else {
                    std::ptr::copy_nonoverlapping(wide.as_ptr(), dst as *mut u16, wide.len());
                    GlobalUnlock(mem);
                    if EmptyClipboard() == 0 {
                        GlobalFree(mem);
                        false
                    } else if SetClipboardData(CF_UNICODETEXT, mem).is_null() {
                        GlobalFree(mem);
                        false
                    } else {
                        // System now owns `mem`
                        true
                    }
                }
            }
        };
        unsafe { CloseClipboard() };
        ok
    }

    fn write_clipboard_dib(hwnd: HWND, dib: &[u8]) -> bool {
        if dib.is_empty() || !open_clipboard(hwnd) {
            return false;
        }
        let ok = unsafe {
            let mem = GlobalAlloc(GMEM_MOVEABLE, dib.len());
            if mem.is_null() {
                false
            } else {
                let dst = GlobalLock(mem);
                if dst.is_null() {
                    GlobalFree(mem);
                    false
                } else {
                    std::ptr::copy_nonoverlapping(dib.as_ptr(), dst as *mut u8, dib.len());
                    GlobalUnlock(mem);
                    if EmptyClipboard() == 0 {
                        GlobalFree(mem);
                        false
                    } else if SetClipboardData(CF_DIB, mem).is_null() {
                        GlobalFree(mem);
                        false
                    } else {
                        // System now owns `mem` — do NOT GlobalFree it.
                        true
                    }
                }
            }
        };
        unsafe { CloseClipboard() };
        ok
    }

    fn load_dib_with_gdiplus(path: &Path) -> Option<Vec<u8>> {
        let wide = to_wide(path.to_str()?);
        unsafe {
            let mut token: usize = 0;
            let input = GdiplusStartupInput {
                gdiplus_version: 1,
                debug_event_callback: std::ptr::null(),
                suppress_background_thread: 0,
                suppress_external_codecs: 0,
            };
            if GdiplusStartup(&mut token, &input, null_mut()) != GDIPLUS_OK {
                return None;
            }

            let result = (|| -> Option<Vec<u8>> {
                let mut bitmap: *mut c_void = null_mut();
                if GdipCreateBitmapFromFile(wide.as_ptr(), &mut bitmap) != GDIPLUS_OK
                    || bitmap.is_null()
                {
                    return None;
                }

                let mut w: u32 = 0;
                let mut h: u32 = 0;
                let dims_ok = GdipGetImageWidth(bitmap, &mut w) == GDIPLUS_OK
                    && GdipGetImageHeight(bitmap, &mut h) == GDIPLUS_OK
                    && w > 0
                    && h > 0
                    && w <= i32::MAX as u32
                    && h <= i32::MAX as u32;

                let dib = if dims_ok {
                    let row_bytes = (w as usize).checked_mul(4)?;
                    let img_bytes = row_bytes.checked_mul(h as usize)?;
                    let total_bytes = size_of::<BITMAPINFOHEADER>().checked_add(img_bytes)?;
                    let img_size_u32 = u32::try_from(img_bytes).ok()?;

                    let lock_rect = GpRect {
                        x: 0,
                        y: 0,
                        width: w as i32,
                        height: h as i32,
                    };
                    let mut locked = GpBitmapData {
                        width: 0,
                        height: 0,
                        stride: 0,
                        pixel_format: 0,
                        scan0: null_mut(),
                        reserved: 0,
                    };
                    if GdipBitmapLockBits(
                        bitmap,
                        &lock_rect,
                        IMAGE_LOCK_MODE_READ,
                        PIXEL_FORMAT_32BPP_ARGB,
                        &mut locked,
                    ) == GDIPLUS_OK
                        && !locked.scan0.is_null()
                    {
                        let header = BITMAPINFOHEADER {
                            biSize: size_of::<BITMAPINFOHEADER>() as u32,
                            biWidth: w as i32,
                            biHeight: h as i32, // positive => bottom-up DIB
                            biPlanes: 1,
                            biBitCount: 32,
                            biCompression: BI_RGB,
                            biSizeImage: img_size_u32,
                            biXPelsPerMeter: 0,
                            biYPelsPerMeter: 0,
                            biClrUsed: 0,
                            biClrImportant: 0,
                        };
                        let mut out = vec![0u8; total_bytes];
                        let header_bytes = std::slice::from_raw_parts(
                            &header as *const BITMAPINFOHEADER as *const u8,
                            size_of::<BITMAPINFOHEADER>(),
                        );
                        out[..size_of::<BITMAPINFOHEADER>()].copy_from_slice(header_bytes);

                        let dst_base = size_of::<BITMAPINFOHEADER>();
                        let stride = locked.stride as isize;
                        let scan0 = locked.scan0 as *const u8;
                        let h_usize = h as usize;
                        for y in 0..h_usize {
                            let src_y = h_usize - 1 - y;
                            let src_row = scan0.offset(src_y as isize * stride);
                            let dst_row = dst_base + y * row_bytes;
                            std::ptr::copy_nonoverlapping(
                                src_row,
                                out.as_mut_ptr().add(dst_row),
                                row_bytes,
                            );
                        }

                        let _ = GdipBitmapUnlockBits(bitmap, &mut locked);
                        Some(out)
                    } else {
                        None
                    }
                } else {
                    None
                };

                let _ = GdipDisposeImage(bitmap);
                dib
            })();

            GdiplusShutdown(token);
            result
        }
    }

    fn copy_image_file_to_clipboard(hwnd: HWND, path: &Path) -> bool {
        if let Some(dib) = load_dib_with_gdiplus(path) {
            return write_clipboard_dib(hwnd, &dib);
        }
        let is_bmp = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("bmp"))
            .unwrap_or(false);
        if is_bmp {
            if let Ok(raw) = fs::read(path) {
                if let Some(dib) = build_dib_from_bmp_bytes(&raw) {
                    return write_clipboard_dib(hwnd, &dib);
                }
            }
        }
        false
    }

    // Drawing helpers
    fn fill_rect(hdc: HDC, r: RECT, color: u32) {
        unsafe {
            let brush = CreateSolidBrush(color);
            FillRect(hdc, &r, brush);
            DeleteObject(brush as HGDIOBJ);
        }
    }

    fn draw_round_rect(hdc: HDC, r: RECT, radius: i32, fill: u32, stroke: Option<u32>) {
        unsafe {
            let brush = CreateSolidBrush(fill);
            let old_b = SelectObject(hdc, brush as HGDIOBJ);
            let (pen, old_p) = match stroke {
                Some(c) => {
                    let p = CreatePen(PS_SOLID, 1, c);
                    (Some(p), SelectObject(hdc, p as HGDIOBJ))
                }
                None => {
                    let p = CreatePen(PS_SOLID, 1, fill);
                    (Some(p), SelectObject(hdc, p as HGDIOBJ))
                }
            };
            RoundRect(hdc, r.left, r.top, r.right, r.bottom, radius, radius);
            SelectObject(hdc, old_p);
            if let Some(p) = pen {
                DeleteObject(p as HGDIOBJ);
            }
            SelectObject(hdc, old_b);
            DeleteObject(brush as HGDIOBJ);
        }
    }

    fn draw_text(hdc: HDC, text: &str, mut r: RECT, font: HFONT, color: u32, flags: UINT) {
        if text.is_empty() {
            return;
        }
        let wide = to_wide(text);
        unsafe {
            let old_f = SelectObject(hdc, font as HGDIOBJ);
            SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, color);
            DrawTextW(
                hdc,
                wide.as_ptr(),
                (wide.len() - 1) as i32,
                &mut r,
                flags | DT_NOPREFIX,
            );
            SelectObject(hdc, old_f);
        }
    }

    fn make_font(px: i32, weight: i32, face: &str) -> HFONT {
        let name = to_wide(face);
        unsafe {
            CreateFontW(
                -px,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                DEFAULT_PITCH,
                name.as_ptr(),
            )
        }
    }

    fn draw_thumb_cover(hdc: HDC, r: RECT, hbmp: HBITMAP, radius: i32) {
        let dst_w = r.right - r.left;
        let dst_h = r.bottom - r.top;
        if dst_w <= 0 || dst_h <= 0 || hbmp.is_null() {
            return;
        }
        let mut bm = BITMAP::default();
        let got = unsafe {
            GetObjectW(
                hbmp as HANDLE,
                size_of::<BITMAP>() as i32,
                &mut bm as *mut _ as *mut c_void,
            )
        };
        if got == 0 || bm.bmWidth <= 0 || bm.bmHeight <= 0 {
            return;
        }
        let src_w = bm.bmWidth;
        let src_h = bm.bmHeight;

        let dst_aspect = dst_w as f64 / dst_h as f64;
        let src_aspect = src_w as f64 / src_h as f64;
        let (crop_x, crop_y, crop_w, crop_h) = if src_aspect > dst_aspect {
            let cw = (src_h as f64 * dst_aspect).round().clamp(1.0, src_w as f64) as i32;
            ((src_w - cw) / 2, 0, cw, src_h)
        } else {
            let ch = (src_w as f64 / dst_aspect).round().clamp(1.0, src_h as f64) as i32;
            (0, (src_h - ch) / 2, src_w, ch)
        };

        unsafe {
            let mem_dc = CreateCompatibleDC(hdc);
            if mem_dc.is_null() {
                return;
            }
            let old_obj = SelectObject(mem_dc, hbmp as HGDIOBJ);
            let saved = SaveDC(hdc);
            let rgn = CreateRoundRectRgn(r.left, r.top, r.right + 1, r.bottom + 1, radius, radius);
            if !rgn.is_null() {
                ExtSelectClipRgn(hdc, rgn, RGN_AND);
            }
            SetStretchBltMode(hdc, HALFTONE);
            SetBrushOrgEx(hdc, 0, 0, null_mut());
            StretchBlt(
                hdc, r.left, r.top, dst_w, dst_h, mem_dc, crop_x, crop_y, crop_w, crop_h, SRCCOPY,
            );
            RestoreDC(hdc, saved);
            if !rgn.is_null() {
                DeleteObject(rgn as HGDIOBJ);
            }
            SelectObject(mem_dc, old_obj);
            DeleteDC(mem_dc);
        }
    }

    fn pt_in_rect(r: RECT, x: i32, y: i32) -> bool {
        x >= r.left && x < r.right && y >= r.top && y < r.bottom
    }

    // Cached backbuffer
    struct Backbuffer {
        mem_dc: HDC,
        mem_bmp: HBITMAP,
        old_bmp: HGDIOBJ,
        w: i32,
        h: i32,
    }

    impl Backbuffer {
        fn new() -> Self {
            Self {
                mem_dc: null_mut(),
                mem_bmp: null_mut(),
                old_bmp: null_mut(),
                w: 0,
                h: 0,
            }
        }

        fn ensure(&mut self, hdc: HDC, w: i32, h: i32) {
            if w <= 0 || h <= 0 {
                return;
            }
            if !self.mem_dc.is_null() && self.w == w && self.h == h {
                return;
            }
            self.release();
            unsafe {
                self.mem_dc = CreateCompatibleDC(hdc);
                self.mem_bmp = CreateCompatibleBitmap(hdc, w, h);
                self.old_bmp = SelectObject(self.mem_dc, self.mem_bmp as HGDIOBJ);
            }
            self.w = w;
            self.h = h;
        }

        fn release(&mut self) {
            unsafe {
                if !self.mem_dc.is_null() {
                    if !self.old_bmp.is_null() {
                        SelectObject(self.mem_dc, self.old_bmp);
                    }
                    if !self.mem_bmp.is_null() {
                        DeleteObject(self.mem_bmp as HGDIOBJ);
                    }
                    DeleteDC(self.mem_dc);
                }
            }
            self.mem_dc = null_mut();
            self.mem_bmp = null_mut();
            self.old_bmp = null_mut();
            self.w = 0;
            self.h = 0;
        }
    }

    impl Drop for Backbuffer {
        fn drop(&mut self) {
            self.release();
        }
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Hit {
        None,
        ClearBtn,
        CloseBtn,
        SearchBox,
        CardBody(u64),
        CardPin(u64),
        CardDelete(u64),
    }

    struct Fonts {
        title: HFONT,
        body: HFONT,
        meta: HFONT,
        badge: HFONT,
        icon: HFONT,
        icon_sm: HFONT,
    }

    impl Fonts {
        fn new(dpi: u32) -> Self {
            let s = |px: i32| (px * dpi as i32 + 48) / 96;
            Self {
                title: make_font(s(15), FW_SEMIBOLD, "Segoe UI"),
                body: make_font(s(13), FW_NORMAL, "Segoe UI"),
                meta: make_font(s(11), FW_NORMAL, "Segoe UI"),
                badge: make_font(s(11), FW_SEMIBOLD, "Segoe UI"),
                icon: make_font(s(15), FW_NORMAL, "Segoe Fluent Icons"),
                icon_sm: make_font(s(13), FW_NORMAL, "Segoe Fluent Icons"),
            }
        }
    }

    impl Drop for Fonts {
        fn drop(&mut self) {
            unsafe {
                for f in [
                    self.title,
                    self.body,
                    self.meta,
                    self.badge,
                    self.icon,
                    self.icon_sm,
                ] {
                    if !f.is_null() {
                        DeleteObject(f as HGDIOBJ);
                    }
                }
            }
        }
    }

    struct AppState {
        hwnd: HWND,
        cache_dir: PathBuf,
        store: ClipStore,
        filtered: Vec<usize>,
        query: String,
        selected: usize,
        scroll_y: i32,
        hover: Hit,
        tracking_mouse: bool,
        last_seq: DWORD,
        dpi: u32,
        width: i32,
        height: i32,
        backbuf: Backbuffer,
        fonts: Fonts,
        thumb_cache: HashMap<String, Option<HBITMAP>>,
        // Computed hit rects (updated on layout/paint)
        clear_rect: RECT,
        close_rect: RECT,
        search_rect: RECT,
        list_rect: RECT,
        card_rects: Vec<(u64, RECT, RECT, RECT)>, // (id, body, pin, delete)
    }

    impl AppState {
        fn scale(&self, px: i32) -> i32 {
            (px * self.dpi as i32 + 48) / 96
        }

        fn refilter(&mut self) {
            self.filtered = self.store.filtered_indices(&self.query);
            if self.filtered.is_empty() {
                self.selected = 0;
                self.scroll_y = 0;
            } else if self.selected >= self.filtered.len() {
                self.selected = self.filtered.len() - 1;
            }
            self.clamp_scroll();
        }

        fn card_pitch(&self) -> i32 {
            self.scale(72)
        }

        fn clamp_scroll(&mut self) {
            let list_h = (self.list_rect.bottom - self.list_rect.top).max(1);
            let total_h = self.filtered.len() as i32 * self.card_pitch();
            let max_scroll = (total_h - list_h).max(0);
            self.scroll_y = self.scroll_y.clamp(0, max_scroll);
        }

        fn ensure_selected_visible(&mut self) {
            if self.filtered.is_empty() {
                return;
            }
            let pitch = self.card_pitch();
            let list_h = (self.list_rect.bottom - self.list_rect.top).max(pitch);
            let top = self.selected as i32 * pitch;
            let bot = top + pitch;
            if top < self.scroll_y {
                self.scroll_y = top;
            } else if bot > self.scroll_y + list_h {
                self.scroll_y = bot - list_h;
            }
            self.clamp_scroll();
        }

        fn layout(&mut self) {
            let pad = self.scale(14);
            let header_h = self.scale(38);
            let search_h = self.scale(34);
            let gap = self.scale(10);

            let close_w = self.scale(28);
            let clear_w = self.scale(68);
            let btn_h = self.scale(26);
            let btn_y = pad + (header_h - btn_h) / 2;

            self.close_rect = RECT {
                left: self.width - pad - close_w,
                top: btn_y,
                right: self.width - pad,
                bottom: btn_y + btn_h,
            };
            self.clear_rect = RECT {
                left: self.close_rect.left - self.scale(6) - clear_w,
                top: btn_y,
                right: self.close_rect.left - self.scale(6),
                bottom: btn_y + btn_h,
            };

            let search_top = pad + header_h + self.scale(6);
            self.search_rect = RECT {
                left: pad,
                top: search_top,
                right: self.width - pad,
                bottom: search_top + search_h,
            };

            self.list_rect = RECT {
                left: pad,
                top: self.search_rect.bottom + gap,
                right: self.width - pad,
                bottom: self.height - pad,
            };
            self.clamp_scroll();
        }

        fn hit_test(&self, x: i32, y: i32) -> Hit {
            if pt_in_rect(self.close_rect, x, y) {
                return Hit::CloseBtn;
            }
            if pt_in_rect(self.clear_rect, x, y) {
                return Hit::ClearBtn;
            }
            if pt_in_rect(self.search_rect, x, y) {
                return Hit::SearchBox;
            }
            if pt_in_rect(self.list_rect, x, y) {
                for &(id, body, pin, del) in &self.card_rects {
                    if pt_in_rect(del, x, y) {
                        return Hit::CardDelete(id);
                    }
                    if pt_in_rect(pin, x, y) {
                        return Hit::CardPin(id);
                    }
                    if pt_in_rect(body, x, y) {
                        return Hit::CardBody(id);
                    }
                }
            }
            Hit::None
        }

        fn repaint(&self) {
            unsafe {
                InvalidateRect(self.hwnd, null(), 0);
            }
        }

        fn save_history(&self) {
            self.store.save_history(&history_file(&self.cache_dir));
        }

        fn poll_clipboard(&mut self) {
            let seq = unsafe { GetClipboardSequenceNumber() };
            if seq == self.last_seq {
                return;
            }
            self.last_seq = seq;
            if let Some(text) = read_clipboard_text(self.hwnd) {
                if self.store.add_or_bump_text(&text, now_unix_secs()).is_some() {
                    self.save_history();
                    self.refilter();
                    self.repaint();
                }
            }
        }

        fn restore_entry(&mut self, id: u64) {
            let Some(entry) = self.store.entries.iter().find(|e| e.id == id).cloned() else {
                return;
            };
            let ok = match entry.kind {
                ClipKind::Text => {
                    !entry.text.is_empty() && write_clipboard_text(self.hwnd, &entry.text)
                }
                ClipKind::Image => entry
                    .image_path
                    .as_deref()
                    .map(|p| copy_image_file_to_clipboard(self.hwnd, p))
                    .unwrap_or(false),
            };
            if ok {
                self.last_seq = unsafe { GetClipboardSequenceNumber() };
                self.store.bump_entry(id, now_unix_secs());
                self.save_history();
            }
            unsafe { DestroyWindow(self.hwnd) };
        }

        fn toggle_pin(&mut self, id: u64) {
            if self.store.toggle_pin(id).is_some() {
                self.save_history();
                self.refilter();
                self.repaint();
            }
        }

        fn clear_thumb_cache(cache: &mut HashMap<String, Option<HBITMAP>>) {
            for (_, val) in cache.drain() {
                if let Some(hbmp) = val {
                    if !hbmp.is_null() {
                        unsafe {
                            DeleteObject(hbmp as HGDIOBJ);
                        }
                    }
                }
            }
        }

        fn evict_thumb(cache: &mut HashMap<String, Option<HBITMAP>>, path: &Path) {
            let key = path.to_string_lossy().into_owned();
            if let Some(Some(hbmp)) = cache.remove(&key) {
                if !hbmp.is_null() {
                    unsafe {
                        DeleteObject(hbmp as HGDIOBJ);
                    }
                }
            }
        }

        fn load_bmp_file(path: &Path) -> Option<HBITMAP> {
            let wide = to_wide(path.to_str()?);
            let h = unsafe {
                LoadImageW(
                    null_mut(),
                    wide.as_ptr(),
                    IMAGE_BITMAP,
                    0,
                    0,
                    LR_LOADFROMFILE | LR_CREATEDIBSECTION,
                )
            };
            if h.is_null() {
                None
            } else {
                Some(h)
            }
        }

        fn get_or_load_thumb(
            cache: &mut HashMap<String, Option<HBITMAP>>,
            path: &Path,
        ) -> Option<HBITMAP> {
            let key = path.to_string_lossy().into_owned();
            if let Some(&cached) = cache.get(&key) {
                return cached;
            }
            let mut bmp = None;
            if let (Some(parent), Some(stem)) = (path.parent(), path.file_stem()) {
                let mut thumb_name = stem.to_os_string();
                thumb_name.push(".bmp");
                let thumb_path = parent.join("thumbs").join(thumb_name);
                if thumb_path.is_file() {
                    bmp = Self::load_bmp_file(&thumb_path);
                }
            }
            if bmp.is_none() {
                let is_bmp = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("bmp"))
                    .unwrap_or(false);
                if is_bmp {
                    bmp = Self::load_bmp_file(path);
                }
            }
            if cache.len() >= MAX_THUMB_CACHE {
                Self::clear_thumb_cache(cache);
            }
            cache.insert(key, bmp);
            bmp
        }

        fn delete_entry(&mut self, id: u64) {
            if let Some(removed) = self.store.delete(id) {
                if let Some(path) = removed.image_path {
                    Self::evict_thumb(&mut self.thumb_cache, &path);
                    let _ = fs::remove_file(path);
                }
                self.save_history();
                self.refilter();
                self.repaint();
            }
        }

        fn clear_unpinned(&mut self) {
            let removed = self.store.clear_unpinned();
            for entry in removed {
                if let Some(path) = entry.image_path {
                    Self::evict_thumb(&mut self.thumb_cache, &path);
                    let _ = fs::remove_file(path);
                }
            }
            self.save_history();
            self.refilter();
            self.repaint();
        }

        fn paint(&mut self, target_hdc: HDC) {
            self.layout();
            self.backbuf.ensure(target_hdc, self.width, self.height);
            let hdc = self.backbuf.mem_dc;
            if hdc.is_null() {
                return;
            }

            let full = RECT {
                left: 0,
                top: 0,
                right: self.width,
                bottom: self.height,
            };
            fill_rect(hdc, full, C_BG);

            let pad = self.scale(14);
            let header_y = pad;
            let header_h = self.scale(38);

            // Header icon & title
            draw_text(
                hdc,
                GLYPH_CLIPBOARD,
                RECT {
                    left: pad,
                    top: header_y,
                    right: pad + self.scale(22),
                    bottom: header_y + header_h,
                },
                self.fonts.icon,
                C_ACCENT,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
            draw_text(
                hdc,
                "Clipboard",
                RECT {
                    left: pad + self.scale(26),
                    top: header_y,
                    right: pad + self.scale(120),
                    bottom: header_y + header_h,
                },
                self.fonts.title,
                C_TEXT,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );

            // Count badge
            let count_txt = format!("{}", self.filtered.len());
            let badge_l = pad + self.scale(102);
            let badge_h = self.scale(20);
            let badge_y = header_y + (header_h - badge_h) / 2;
            let badge_r = RECT {
                left: badge_l,
                top: badge_y,
                right: badge_l + self.scale(30),
                bottom: badge_y + badge_h,
            };
            draw_round_rect(hdc, badge_r, self.scale(8), C_ACCENT_SOFT, None);
            draw_text(
                hdc,
                &count_txt,
                badge_r,
                self.fonts.badge,
                C_ACCENT,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );

            // Clear button
            let clear_bg = if self.hover == Hit::ClearBtn {
                C_DANGER_SOFT
            } else {
                C_CARD
            };
            let clear_fg = if self.hover == Hit::ClearBtn {
                C_DANGER
            } else {
                C_TEXT_DIM
            };
            draw_round_rect(
                hdc,
                self.clear_rect,
                self.scale(8),
                clear_bg,
                Some(C_BORDER),
            );
            draw_text(
                hdc,
                GLYPH_CLEAR,
                RECT {
                    left: self.clear_rect.left + self.scale(6),
                    top: self.clear_rect.top,
                    right: self.clear_rect.left + self.scale(22),
                    bottom: self.clear_rect.bottom,
                },
                self.fonts.icon_sm,
                clear_fg,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            draw_text(
                hdc,
                "Clear",
                RECT {
                    left: self.clear_rect.left + self.scale(22),
                    top: self.clear_rect.top,
                    right: self.clear_rect.right - self.scale(4),
                    bottom: self.clear_rect.bottom,
                },
                self.fonts.meta,
                clear_fg,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );

            // Close button
            let close_bg = if self.hover == Hit::CloseBtn {
                C_CARD_HOVER
            } else {
                C_BG
            };
            draw_round_rect(hdc, self.close_rect, self.scale(8), close_bg, None);
            draw_text(
                hdc,
                GLYPH_CLOSE,
                self.close_rect,
                self.fonts.icon_sm,
                if self.hover == Hit::CloseBtn {
                    C_TEXT
                } else {
                    C_TEXT_DIM
                },
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );

            // Search box
            let search_border = if self.hover == Hit::SearchBox || !self.query.is_empty() {
                C_ACCENT
            } else {
                C_BORDER
            };
            draw_round_rect(
                hdc,
                self.search_rect,
                self.scale(10),
                C_CARD,
                Some(search_border),
            );
            draw_text(
                hdc,
                GLYPH_SEARCH,
                RECT {
                    left: self.search_rect.left + self.scale(10),
                    top: self.search_rect.top,
                    right: self.search_rect.left + self.scale(28),
                    bottom: self.search_rect.bottom,
                },
                self.fonts.icon_sm,
                C_TEXT_DIM,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            let search_text_r = RECT {
                left: self.search_rect.left + self.scale(32),
                top: self.search_rect.top,
                right: self.search_rect.right - self.scale(10),
                bottom: self.search_rect.bottom,
            };
            if self.query.is_empty() {
                draw_text(
                    hdc,
                    "Search clipboard history...",
                    search_text_r,
                    self.fonts.body,
                    C_TEXT_FAINT,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );
            } else {
                let shown = format!("{}|", self.query);
                draw_text(
                    hdc,
                    &shown,
                    search_text_r,
                    self.fonts.body,
                    C_TEXT,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );
            }

            // Clip list region
            self.card_rects.clear();
            let now = now_unix_secs();
            let pitch = self.card_pitch();
            let card_h = self.scale(64);
            let list_h = self.list_rect.bottom - self.list_rect.top;
            let total_h = self.filtered.len() as i32 * pitch;
            let show_scrollbar = total_h > list_h;
            let card_right = if show_scrollbar {
                self.list_rect.right - self.scale(8)
            } else {
                self.list_rect.right
            };

            let saved = unsafe { SaveDC(hdc) };
            unsafe {
                IntersectClipRect(
                    hdc,
                    self.list_rect.left,
                    self.list_rect.top,
                    self.list_rect.right,
                    self.list_rect.bottom,
                );
            }

            if self.filtered.is_empty() {
                let msg = if self.query.is_empty() {
                    "Clipboard history is empty.\nCopy text or images to see them here."
                } else {
                    "No matching clipboard items."
                };
                draw_text(
                    hdc,
                    msg,
                    RECT {
                        left: self.list_rect.left,
                        top: self.list_rect.top + self.scale(60),
                        right: self.list_rect.right,
                        bottom: self.list_rect.top + self.scale(140),
                    },
                    self.fonts.body,
                    C_TEXT_FAINT,
                    DT_CENTER | DT_WORDBREAK,
                );
            } else {
                for (vis_idx, &entry_idx) in self.filtered.iter().enumerate() {
                    let y = self.list_rect.top + vis_idx as i32 * pitch - self.scroll_y;
                    if y + card_h < self.list_rect.top || y > self.list_rect.bottom {
                        continue;
                    }
                    let entry = &self.store.entries[entry_idx];
                    let card_r = RECT {
                        left: self.list_rect.left,
                        top: y,
                        right: card_right,
                        bottom: y + card_h,
                    };
                    let btn_sz = self.scale(24);
                    let del_r = RECT {
                        left: card_r.right - self.scale(8) - btn_sz,
                        top: card_r.top + self.scale(8),
                        right: card_r.right - self.scale(8),
                        bottom: card_r.top + self.scale(8) + btn_sz,
                    };
                    let pin_r = RECT {
                        left: del_r.left - self.scale(4) - btn_sz,
                        top: del_r.top,
                        right: del_r.left - self.scale(4),
                        bottom: del_r.bottom,
                    };
                    self.card_rects.push((entry.id, card_r, pin_r, del_r));

                    let is_hovered = matches!(
                        self.hover,
                        Hit::CardBody(id) | Hit::CardPin(id) | Hit::CardDelete(id) if id == entry.id
                    );
                    let is_selected = vis_idx == self.selected;
                    let fill = if is_hovered || is_selected {
                        C_CARD_HOVER
                    } else {
                        C_CARD
                    };
                    let stroke = if is_selected {
                        C_ACCENT
                    } else {
                        C_BORDER
                    };
                    draw_round_rect(hdc, card_r, self.scale(10), fill, Some(stroke));

                    // Left accent bar for pinned items
                    if entry.pinned {
                        let bar = RECT {
                            left: card_r.left + self.scale(1),
                            top: card_r.top + self.scale(10),
                            right: card_r.left + self.scale(4),
                            bottom: card_r.bottom - self.scale(10),
                        };
                        draw_round_rect(hdc, bar, self.scale(3), C_ACCENT, None);
                    }

                    let text_left = card_r.left + self.scale(12);
                    let text_right = pin_r.left - self.scale(6);

                    match entry.kind {
                        ClipKind::Text => {
                            let preview = preview_text(&entry.text, 120);
                            draw_text(
                                hdc,
                                &preview,
                                RECT {
                                    left: text_left,
                                    top: card_r.top + self.scale(9),
                                    right: text_right,
                                    bottom: card_r.top + self.scale(40),
                                },
                                self.fonts.body,
                                C_TEXT,
                                DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS,
                            );
                            let meta = format!(
                                "{}{}  \u{00B7}  {} chars",
                                if entry.pinned { "Pinned  \u{00B7}  " } else { "" },
                                format_relative_time(entry.timestamp_unix, now),
                                entry.text.chars().count()
                            );
                            draw_text(
                                hdc,
                                &meta,
                                RECT {
                                    left: text_left,
                                    top: card_r.bottom - self.scale(24),
                                    right: card_r.right - self.scale(10),
                                    bottom: card_r.bottom - self.scale(6),
                                },
                                self.fonts.meta,
                                C_TEXT_DIM,
                                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                            );
                        }
                        ClipKind::Image => {
                            let thumb_bmp = entry
                                .image_path
                                .as_deref()
                                .and_then(|p| Self::get_or_load_thumb(&mut self.thumb_cache, p));
                            let title = entry.display_name();
                            let dims = entry
                                .image_dims
                                .map(|(w, h)| format!("{w}\u{00D7}{h}  \u{00B7}  "))
                                .unwrap_or_default();
                            let meta = format!(
                                "{}{}{}  \u{00B7}  {}",
                                if entry.pinned { "Pinned  \u{00B7}  " } else { "" },
                                dims,
                                format_bytes(entry.size_bytes),
                                format_relative_time(entry.timestamp_unix, now),
                            );
                            if let Some(hbmp) = thumb_bmp {
                                let thumb_r = RECT {
                                    left: text_left,
                                    top: card_r.top + self.scale(12),
                                    right: text_left + self.scale(64),
                                    bottom: card_r.top + self.scale(52),
                                };
                                draw_round_rect(hdc, thumb_r, self.scale(6), C_BG, Some(C_BORDER));
                                let inner_r = RECT {
                                    left: thumb_r.left + 1,
                                    top: thumb_r.top + 1,
                                    right: thumb_r.right - 1,
                                    bottom: thumb_r.bottom - 1,
                                };
                                draw_thumb_cover(hdc, inner_r, hbmp, self.scale(5));
                                let info_left = thumb_r.right + self.scale(10);
                                draw_text(
                                    hdc,
                                    &title,
                                    RECT {
                                        left: info_left,
                                        top: card_r.top + self.scale(12),
                                        right: text_right,
                                        bottom: card_r.top + self.scale(34),
                                    },
                                    self.fonts.body,
                                    C_TEXT,
                                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                                );
                                draw_text(
                                    hdc,
                                    &meta,
                                    RECT {
                                        left: info_left,
                                        top: card_r.bottom - self.scale(26),
                                        right: card_r.right - self.scale(10),
                                        bottom: card_r.bottom - self.scale(8),
                                    },
                                    self.fonts.meta,
                                    C_TEXT_DIM,
                                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                                );
                            } else {
                                let icon_r = RECT {
                                    left: text_left,
                                    top: card_r.top + self.scale(10),
                                    right: text_left + self.scale(28),
                                    bottom: card_r.top + self.scale(38),
                                };
                                draw_round_rect(hdc, icon_r, self.scale(6), C_ACCENT_SOFT, None);
                                draw_text(
                                    hdc,
                                    GLYPH_IMAGE,
                                    icon_r,
                                    self.fonts.icon_sm,
                                    C_ACCENT,
                                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                                );
                                draw_text(
                                    hdc,
                                    &title,
                                    RECT {
                                        left: icon_r.right + self.scale(8),
                                        top: card_r.top + self.scale(12),
                                        right: text_right,
                                        bottom: card_r.top + self.scale(34),
                                    },
                                    self.fonts.body,
                                    C_TEXT,
                                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                                );
                                draw_text(
                                    hdc,
                                    &meta,
                                    RECT {
                                        left: text_left,
                                        top: card_r.bottom - self.scale(24),
                                        right: card_r.right - self.scale(10),
                                        bottom: card_r.bottom - self.scale(6),
                                    },
                                    self.fonts.meta,
                                    C_TEXT_DIM,
                                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                                );
                            }
                        }
                    }

                    // Pin & Delete icon buttons
                    let pin_hover = self.hover == Hit::CardPin(entry.id);
                    if pin_hover || entry.pinned {
                        draw_round_rect(
                            hdc,
                            pin_r,
                            self.scale(6),
                            if pin_hover { C_ACCENT_SOFT } else { fill },
                            None,
                        );
                    }
                    draw_text(
                        hdc,
                        if entry.pinned { GLYPH_UNPIN } else { GLYPH_PIN },
                        pin_r,
                        self.fonts.icon_sm,
                        if entry.pinned || pin_hover {
                            C_ACCENT
                        } else {
                            C_TEXT_FAINT
                        },
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                    );

                    let del_hover = self.hover == Hit::CardDelete(entry.id);
                    if del_hover {
                        draw_round_rect(hdc, del_r, self.scale(6), C_DANGER_SOFT, None);
                    }
                    draw_text(
                        hdc,
                        GLYPH_DELETE,
                        del_r,
                        self.fonts.icon_sm,
                        if del_hover { C_DANGER } else { C_TEXT_FAINT },
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                    );
                }
            }

            // Minimal scrollbar thumb
            if show_scrollbar {
                let track_w = self.scale(4);
                let track_l = self.list_rect.right - track_w;
                let thumb_h = ((list_h as f64 / total_h as f64) * list_h as f64)
                    .max(self.scale(24) as f64) as i32;
                let max_scroll = (total_h - list_h).max(1);
                let thumb_y = self.list_rect.top
                    + ((self.scroll_y as f64 / max_scroll as f64) * (list_h - thumb_h) as f64)
                        as i32;
                draw_round_rect(
                    hdc,
                    RECT {
                        left: track_l,
                        top: thumb_y,
                        right: track_l + track_w,
                        bottom: thumb_y + thumb_h,
                    },
                    track_w,
                    C_SCROLL_THUMB,
                    None,
                );
            }

            unsafe {
                RestoreDC(hdc, saved);
                BitBlt(
                    target_hdc,
                    0,
                    0,
                    self.width,
                    self.height,
                    hdc,
                    0,
                    0,
                    SRCCOPY,
                );
            }
        }
    }

    fn position_popup(hwnd: HWND, w: i32, h: i32) {
        let mut pt = POINT::default();
        unsafe { GetCursorPos(&mut pt) };
        let mon = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as DWORD,
            rcMonitor: RECT::default(),
            rcWork: RECT::default(),
            dwFlags: 0,
        };
        if unsafe { GetMonitorInfoW(mon, &mut mi) } != 0 {
            let work = mi.rcWork;
            let x = pt.x.clamp(work.left + 8, (work.right - w - 8).max(work.left + 8));
            let y = pt.y.clamp(work.top + 8, (work.bottom - h - 8).max(work.top + 8));
            unsafe {
                SetWindowPos_min(hwnd, x, y, w, h);
            }
        }
    }

    #[link(name = "user32")]
    extern "system" {
        fn SetWindowPos(
            hwnd: HWND,
            insert_after: HWND,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: UINT,
        ) -> BOOL;
    }

    unsafe fn SetWindowPos_min(hwnd: HWND, x: i32, y: i32, w: i32, h: i32) {
        let _ = SetWindowPos(hwnd, null_mut(), x, y, w, h, 0x0004 | 0x0010); // SWP_NOZORDER | SWP_NOACTIVATE
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: UINT,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_NCCREATE {
            let cs = lparam as *const CreateStructW;
            if !cs.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, (*cs).lpCreateParams as isize);
            }
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }

        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let state = &mut *ptr;

        match msg {
            WM_ERASEBKGND => 1,
            WM_SIZE => {
                let mut rc = RECT::default();
                GetClientRect(hwnd, &mut rc);
                state.width = rc.right - rc.left;
                state.height = rc.bottom - rc.top;
                state.layout();
                0
            }
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = zeroed();
                let hdc = BeginPaint(hwnd, &mut ps);
                state.paint(hdc);
                EndPaint(hwnd, &ps);
                0
            }
            WM_ACTIVATE => {
                if (wparam & 0xFFFF) == WA_INACTIVE {
                    DestroyWindow(hwnd);
                }
                0
            }
            WM_TIMER => {
                if wparam == TIMER_POLL_ID {
                    state.poll_clipboard();
                }
                0
            }
            WM_MOUSEMOVE => {
                let x = (lparam as i16) as i32;
                let y = ((lparam >> 16) as i16) as i32;
                if !state.tracking_mouse {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as DWORD,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut tme);
                    state.tracking_mouse = true;
                }
                let hit = state.hit_test(x, y);
                let cursor_id = match hit {
                    Hit::SearchBox => IDC_IBEAM,
                    Hit::None => IDC_ARROW,
                    _ => IDC_HAND,
                };
                SetCursor(LoadCursorW(null_mut(), cursor_id as *const u16));
                if hit != state.hover {
                    state.hover = hit;
                    state.repaint();
                }
                0
            }
            WM_MOUSELEAVE => {
                state.tracking_mouse = false;
                if state.hover != Hit::None {
                    state.hover = Hit::None;
                    state.repaint();
                }
                0
            }
            WM_LBUTTONDOWN => {
                SetFocus(hwnd);
                let x = (lparam as i16) as i32;
                let y = ((lparam >> 16) as i16) as i32;
                match state.hit_test(x, y) {
                    Hit::CloseBtn => {
                        DestroyWindow(hwnd);
                    }
                    Hit::ClearBtn => state.clear_unpinned(),
                    Hit::CardPin(id) => state.toggle_pin(id),
                    Hit::CardDelete(id) => state.delete_entry(id),
                    Hit::CardBody(id) => state.restore_entry(id),
                    Hit::SearchBox | Hit::None => {}
                }
                0
            }
            WM_LBUTTONUP => 0,
            WM_MOUSEWHEEL => {
                let delta = ((wparam >> 16) as i16) as i32;
                let step = state.scale(48);
                state.scroll_y -= (delta * step) / 120;
                state.clamp_scroll();
                state.repaint();
                0
            }
            WM_KEYDOWN => {
                match wparam {
                    VK_ESCAPE => {
                        DestroyWindow(hwnd);
                    }
                    VK_RETURN => {
                        if let Some(&idx) = state.filtered.get(state.selected) {
                            let id = state.store.entries[idx].id;
                            state.restore_entry(id);
                        }
                    }
                    VK_UP => {
                        if state.selected > 0 {
                            state.selected -= 1;
                            state.ensure_selected_visible();
                            state.repaint();
                        }
                    }
                    VK_DOWN => {
                        if state.selected + 1 < state.filtered.len() {
                            state.selected += 1;
                            state.ensure_selected_visible();
                            state.repaint();
                        }
                    }
                    VK_PRIOR => {
                        state.selected = state.selected.saturating_sub(5);
                        state.ensure_selected_visible();
                        state.repaint();
                    }
                    VK_NEXT => {
                        if !state.filtered.is_empty() {
                            state.selected = (state.selected + 5).min(state.filtered.len() - 1);
                            state.ensure_selected_visible();
                            state.repaint();
                        }
                    }
                    VK_DELETE => {
                        if state.query.is_empty() || ctrl_down() {
                            if let Some(&idx) = state.filtered.get(state.selected) {
                                let id = state.store.entries[idx].id;
                                state.delete_entry(id);
                            }
                        }
                    }
                    VK_BACK => {
                        if ctrl_down() {
                            state.query.clear();
                        } else {
                            state.query.pop();
                        }
                        state.selected = 0;
                        state.refilter();
                        state.repaint();
                    }
                    _ => {}
                }
                0
            }
            WM_CHAR => {
                let code = wparam as u32;
                if code >= 0x20 && code != 0x7F {
                    if let Some(ch) = char::from_u32(code) {
                        if !ctrl_down() && state.query.chars().count() < 120 {
                            state.query.push(ch);
                            state.selected = 0;
                            state.refilter();
                            state.repaint();
                        }
                    }
                }
                0
            }
            WM_SETFOCUS => 0,
            WM_CLOSE => {
                DestroyWindow(hwnd);
                0
            }
            WM_DESTROY => {
                KillTimer(hwnd, TIMER_POLL_ID);
                AppState::clear_thumb_cache(&mut state.thumb_cache);
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    #[repr(C)]
    struct CreateStructW {
        lpCreateParams: *mut c_void,
        hInstance: HINSTANCE,
        hMenu: HMENU,
        hwndParent: HWND,
        cy: i32,
        cx: i32,
        y: i32,
        x: i32,
        style: i32,
        lpszName: *const u16,
        lpszClass: *const u16,
        dwExStyle: DWORD,
    }

    pub fn run() {
        let dir = cache_dir();
        let _ = fs::create_dir_all(&dir);

        let mut store = ClipStore::new();
        store.scan_cache_dir(&dir);

        let hinst = unsafe { GetModuleHandleW(null()) };
        let class_name = to_wide("FerrisClipPopupClass");
        let title = to_wide("FerrisClipboard");

        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as UINT,
            style: 0x0003, // CS_HREDRAW | CS_VREDRAW
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: null_mut(),
            hCursor: unsafe { LoadCursorW(null_mut(), IDC_ARROW as *const u16) },
            hbrBackground: unsafe { GetStockObject(NULL_BRUSH) as HBRUSH },
            lpszMenuName: null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: null_mut(),
        };
        unsafe { RegisterClassExW(&wc) };

        let mut state = Box::new(AppState {
            hwnd: null_mut(),
            cache_dir: dir,
            store,
            filtered: Vec::new(),
            query: String::new(),
            selected: 0,
            scroll_y: 0,
            hover: Hit::None,
            tracking_mouse: false,
            last_seq: 0,
            dpi: 96,
            width: 380,
            height: 490,
            backbuf: Backbuffer::new(),
            fonts: Fonts::new(96),
            thumb_cache: HashMap::new(),
            clear_rect: RECT::default(),
            close_rect: RECT::default(),
            search_rect: RECT::default(),
            list_rect: RECT::default(),
            card_rects: Vec::new(),
        });

        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                class_name.as_ptr(),
                title.as_ptr(),
                WS_POPUP | WS_CLIPCHILDREN,
                0,
                0,
                380,
                490,
                null_mut(),
                null_mut(),
                hinst,
                (&mut *state as *mut AppState).cast::<c_void>(),
            )
        };
        if hwnd.is_null() {
            return;
        }
        state.hwnd = hwnd;

        let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
        if dpi != 96 {
            state.dpi = dpi;
            state.fonts = Fonts::new(dpi);
            state.width = state.scale(380);
            state.height = state.scale(490);
        }

        // Capture current live clipboard text immediately
        if let Some(live) = read_clipboard_text(hwnd) {
            if state
                .store
                .add_or_bump_text(&live, now_unix_secs())
                .is_some()
            {
                state.save_history();
            }
        }
        state.last_seq = unsafe { GetClipboardSequenceNumber() };
        state.layout();
        state.refilter();

        apply_dwm_fluent(hwnd);
        position_popup(hwnd, state.width, state.height);

        unsafe {
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
            SetFocus(hwnd);
            UpdateWindow(hwnd);
            SetTimer(hwnd, TIMER_POLL_ID, POLL_MS, null());
        }

        let mut msg: MSG = unsafe { zeroed() };
        while unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) } > 0 {
            unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        unsafe {
            ShowWindow(hwnd, SW_HIDE);
        }
    }
}

#[cfg(not(test))]
fn main() {
    app::run();
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_bump_and_dedupe_text() {
        let mut s = ClipStore::new();
        let id1 = s.add_or_bump_text("hello", 10).unwrap();
        let _id2 = s.add_or_bump_text("world", 11).unwrap();
        assert_eq!(s.entries.len(), 2);
        assert_eq!(s.entries[0].text, "world");

        let id1_again = s.add_or_bump_text("hello", 20).unwrap();
        assert_eq!(id1, id1_again);
        assert_eq!(s.entries.len(), 2);
        assert_eq!(s.entries[0].text, "hello");
        assert_eq!(s.entries[0].timestamp_unix, 20);
    }

    #[test]
    fn ignores_whitespace_only() {
        let mut s = ClipStore::new();
        assert!(s.add_or_bump_text("   \n\t  ", 10).is_none());
        assert!(s.entries.is_empty());
    }

    #[test]
    fn pin_prevents_eviction_and_clear() {
        let mut s = ClipStore::new();
        s.max_entries = 2;
        let pinned_id = s.add_or_bump_text("keep me", 1).unwrap();
        assert_eq!(s.toggle_pin(pinned_id), Some(true));
        s.add_or_bump_text("second", 2).unwrap();
        s.add_or_bump_text("third", 3).unwrap();
        assert_eq!(s.entries.len(), 2);
        assert!(s.entries.iter().any(|e| e.id == pinned_id));

        let removed = s.clear_unpinned();
        assert_eq!(removed.len(), 1);
        assert_eq!(s.entries.len(), 1);
        assert_eq!(s.entries[0].id, pinned_id);
    }

    #[test]
    fn filtered_orders_pinned_first_then_newest() {
        let mut s = ClipStore::new();
        let a = s.add_or_bump_text("alpha one", 10).unwrap();
        let _b = s.add_or_bump_text("beta two", 20).unwrap();
        let _c = s.add_or_bump_text("alpha three", 30).unwrap();
        s.toggle_pin(a);

        let all = s.filtered_indices("");
        assert_eq!(s.entries[all[0]].text, "alpha one");
        assert_eq!(s.entries[all[1]].text, "alpha three");
        assert_eq!(s.entries[all[2]].text, "beta two");

        let only_alpha = s.filtered_indices("ALPHA");
        assert_eq!(only_alpha.len(), 2);
        assert_eq!(s.entries[only_alpha[0]].text, "alpha one");
    }

    #[test]
    fn history_tsv_roundtrip_with_escapes() {
        let mut s = ClipStore::new();
        let id = s.add_or_bump_text("line1\nline2\t\\end", 100).unwrap();
        s.toggle_pin(id);
        s.add_or_bump_text("plain text", 101).unwrap();

        let serialized = s.serialize_history();
        let mut loaded = ClipStore::new();
        loaded.load_history_str(&serialized);

        assert_eq!(loaded.entries.len(), 2);
        let pinned = loaded.entries.iter().find(|e| e.pinned).unwrap();
        assert_eq!(pinned.text, "line1\nline2\t\\end");
        assert_eq!(pinned.timestamp_unix, 100);
    }

    #[test]
    fn parse_png_ihdr_dimensions() {
        let mut bytes = [0u8; 24];
        bytes[0..8].copy_from_slice(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        bytes[12..16].copy_from_slice(b"IHDR");
        bytes[16..20].copy_from_slice(&1920u32.to_be_bytes());
        bytes[20..24].copy_from_slice(&1080u32.to_be_bytes());
        assert_eq!(parse_png_dims(&bytes), Some((1920, 1080)));
        assert_eq!(parse_png_dims(&bytes[..10]), None);
    }

    #[test]
    fn parse_bmp_header_dimensions() {
        let mut bytes = [0u8; 26];
        bytes[0..2].copy_from_slice(b"BM");
        bytes[18..22].copy_from_slice(&320i32.to_le_bytes());
        bytes[22..26].copy_from_slice(&200i32.to_le_bytes());
        assert_eq!(parse_bmp_dims(&bytes), Some((320, 200)));

        // Top-down BMP uses negative height.
        bytes[22..26].copy_from_slice(&(-180i32).to_le_bytes());
        assert_eq!(parse_bmp_dims(&bytes), Some((320, 180)));

        assert_eq!(parse_bmp_dims(&bytes[..10]), None);
    }

    #[test]
    fn build_dib_from_bmp_bytes_strips_file_header() {
        let mut bmp = Vec::with_capacity(14 + 40 + 4);
        // 14-byte BITMAPFILEHEADER
        bmp.extend_from_slice(b"BM");
        bmp.extend_from_slice(&58u32.to_le_bytes()); // file size
        bmp.extend_from_slice(&0u32.to_le_bytes()); // reserved
        bmp.extend_from_slice(&54u32.to_le_bytes()); // pixel offset
        // 40-byte BITMAPINFOHEADER
        bmp.extend_from_slice(&40u32.to_le_bytes()); // biSize
        bmp.extend_from_slice(&1i32.to_le_bytes()); // biWidth
        bmp.extend_from_slice(&1i32.to_le_bytes()); // biHeight
        bmp.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
        bmp.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
        bmp.extend_from_slice(&0u32.to_le_bytes()); // biCompression
        bmp.extend_from_slice(&4u32.to_le_bytes()); // biSizeImage
        bmp.extend_from_slice(&[0u8; 16]); // pels + colors
        // 4-byte pixel payload (BGRA)
        bmp.extend_from_slice(&[0x11, 0x22, 0x33, 0xFF]);

        let dib = build_dib_from_bmp_bytes(&bmp).expect("valid BMP should produce DIB");
        assert_eq!(dib.len(), 44);
        assert_eq!(&dib[0..4], &40u32.to_le_bytes());
        assert_eq!(&dib[40..44], &[0x11, 0x22, 0x33, 0xFF]);
        assert_eq!(build_dib_from_bmp_bytes(&bmp[..30]), None);
    }

    #[test]
    fn preview_and_formatting_helpers() {
        assert_eq!(preview_text("  hello\r\n\tworld  ", 20), "hello world");
        assert_eq!(preview_text("abcdef", 3), "abc\u{2026}");
        assert_eq!(format_relative_time(100, 120), "Just now");
        assert_eq!(format_relative_time(100, 220), "2m ago");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2.0 KB");
        assert!(is_image_ext(Path::new("shot.PNG")));
        assert!(!is_image_ext(Path::new("notes.txt")));
    }
}
