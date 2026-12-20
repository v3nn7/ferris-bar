#![cfg_attr(not(test), windows_subsystem = "windows")]
#![allow(non_snake_case, dead_code)]

use std::collections::VecDeque;
use std::env;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const BUF_SIZE: usize = 1024 * 1024; // 1 MiB streaming buffer

// ---------------------------------------------------------------------------
// Formatting & pure helpers
// ---------------------------------------------------------------------------

fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    const TB: f64 = GB * 1024.0;
    let b = bytes as f64;
    if b < KB {
        format!("{bytes} B")
    } else if b < MB {
        format!("{:.1} KB", b / KB)
    } else if b < GB {
        format!("{:.1} MB", b / MB)
    } else if b < TB {
        format!("{:.2} GB", b / GB)
    } else {
        format!("{:.2} TB", b / TB)
    }
}

fn format_speed(bytes_per_sec: f64) -> String {
    if !bytes_per_sec.is_finite() || bytes_per_sec <= 0.0 {
        return "-- MB/s".to_string();
    }
    const MB: f64 = 1024.0 * 1024.0;
    const KB: f64 = 1024.0;
    if bytes_per_sec < KB {
        format!("{:.0} B/s", bytes_per_sec)
    } else if bytes_per_sec < MB {
        format!("{:.1} KB/s", bytes_per_sec / KB)
    } else {
        format!("{:.1} MB/s", bytes_per_sec / MB)
    }
}

fn format_eta(seconds: f64) -> String {
    if !seconds.is_finite() || seconds < 0.0 {
        return "Obliczanie...".to_string();
    }
    if seconds < 1.0 {
        return "< 1 s".to_string();
    }
    let total = seconds.round() as u64;
    if total < 60 {
        format!("{total} s")
    } else if total < 3600 {
        let m = total / 60;
        let s = total % 60;
        if s == 0 {
            format!("{m} min")
        } else {
            format!("{m} min {s} s")
        }
    } else {
        let h = total / 3600;
        let m = (total % 3600) / 60;
        if m == 0 {
            format!("{h} godz.")
        } else {
            format!("{h} godz. {m} min")
        }
    }
}

fn compute_eta(remaining_bytes: u64, speed_bps: f64) -> Option<f64> {
    if remaining_bytes == 0 {
        return Some(0.0);
    }
    if !speed_bps.is_finite() || speed_bps <= 1.0 {
        return None;
    }
    Some(remaining_bytes as f64 / speed_bps)
}

fn polish_items_genitive(count: u64) -> &'static str {
    if count == 1 {
        "elementu"
    } else {
        "elementów"
    }
}

fn display_name(path: &Path) -> String {
    path.file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            let s = path.to_string_lossy();
            s.trim_end_matches(['\\', '/']).to_string()
        })
}

fn format_header_text(is_move: bool, count: u64, src_name: &str, dst_name: &str) -> String {
    let verb = if is_move {
        "Przenoszenie"
    } else {
        "Kopiowanie"
    };
    let n = count.max(1);
    format!(
        "{verb} {n} {} z {src_name} do {dst_name}",
        polish_items_genitive(n)
    )
}

fn percent_complete(copied: u64, total: u64) -> u32 {
    if total == 0 {
        return 100;
    }
    let pct = (copied as f64 / total as f64 * 100.0).clamp(0.0, 100.0);
    pct.floor() as u32
}

// ---------------------------------------------------------------------------
// CLI parsing
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
struct CliOptions {
    src: Option<PathBuf>,
    dst: Option<PathBuf>,
    is_move: bool,
    no_gui: bool,
    demo: bool,
    help: bool,
}

fn parse_args<I, S>(args: I) -> Result<CliOptions, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut is_move = false;
    let mut no_gui = false;
    let mut demo = false;
    let mut help = false;
    let mut positional: Vec<String> = Vec::new();

    for raw in args {
        let arg = raw.as_ref();
        match arg {
            "--move" | "-m" => is_move = true,
            "--no-gui" | "--nogui" => no_gui = true,
            "--demo" => demo = true,
            "--help" | "-h" => help = true,
            other if other.starts_with('-') && !other.starts_with("\\\\") => {
                return Err(format!("Nieznana opcja: {other}"));
            }
            other => positional.push(other.to_string()),
        }
    }

    if help {
        return Ok(CliOptions {
            src: None,
            dst: None,
            is_move,
            no_gui,
            demo,
            help: true,
        });
    }

    if demo {
        return Ok(CliOptions {
            src: None,
            dst: None,
            is_move,
            no_gui: false,
            demo: true,
            help: false,
        });
    }

    if positional.len() != 2 {
        return Err(
            "Użycie: ferris-copy <src> <dst> [--move] [--no-gui]\n   lub: ferris-copy --demo"
                .to_string(),
        );
    }

    Ok(CliOptions {
        src: Some(PathBuf::from(&positional[0])),
        dst: Some(PathBuf::from(&positional[1])),
        is_move,
        no_gui,
        demo: false,
        help: false,
    })
}

// ---------------------------------------------------------------------------
// File scanning & 1 MiB buffered streaming copy/move engine
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
struct FileEntry {
    src: PathBuf,
    rel: PathBuf,
    size: u64,
}

#[derive(Debug, Default, Clone)]
struct ScanResult {
    files: Vec<FileEntry>,
    dirs: Vec<PathBuf>,
    total_bytes: u64,
    is_single_file: bool,
}

fn scan_source(src: &Path) -> io::Result<ScanResult> {
    let cancel = AtomicBool::new(false);
    scan_source_with_cancel(src, &cancel)
}

fn scan_source_with_cancel(src: &Path, cancel: &AtomicBool) -> io::Result<ScanResult> {
    let meta = fs::metadata(src)?;
    let mut result = ScanResult::default();

    if meta.is_file() {
        let name = src
            .file_name()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Brak nazwy pliku źródłowego"))?;
        result.total_bytes = meta.len();
        result.is_single_file = true;
        result.files.push(FileEntry {
            src: src.to_path_buf(),
            rel: PathBuf::from(name),
            size: meta.len(),
        });
        return Ok(result);
    }

    if !meta.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Źródło nie jest plikiem ani katalogiem",
        ));
    }

    let mut stack: VecDeque<(PathBuf, PathBuf)> = VecDeque::new();
    stack.push_back((src.to_path_buf(), PathBuf::new()));

    while let Some((abs_dir, rel_dir)) = stack.pop_back() {
        if cancel.load(Ordering::Relaxed) {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "Anulowano"));
        }
        for entry in fs::read_dir(&abs_dir)? {
            if cancel.load(Ordering::Relaxed) {
                return Err(io::Error::new(io::ErrorKind::Interrupted, "Anulowano"));
            }
            let entry = entry?;
            let path = entry.path();
            let file_type = entry.file_type()?;
            let rel = if rel_dir.as_os_str().is_empty() {
                PathBuf::from(entry.file_name())
            } else {
                rel_dir.join(entry.file_name())
            };

            if file_type.is_dir() {
                result.dirs.push(rel.clone());
                stack.push_back((path, rel));
            } else if file_type.is_file() {
                let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                result.total_bytes = result.total_bytes.saturating_add(size);
                result.files.push(FileEntry {
                    src: path,
                    rel,
                    size,
                });
            }
        }
    }

    Ok(result)
}

fn resolve_file_destination(dst: &Path, file_name: &OsStr) -> PathBuf {
    if dst.is_dir() {
        dst.join(file_name)
    } else {
        dst.to_path_buf()
    }
}

fn is_same_or_subdirectory(parent: &Path, candidate: &Path) -> bool {
    let Ok(parent_abs) = fs::canonicalize(parent) else {
        return false;
    };
    let mut cur = Some(candidate);
    while let Some(p) = cur {
        if let Ok(p_abs) = fs::canonicalize(p) {
            return p_abs.starts_with(&parent_abs);
        }
        cur = p.parent();
    }
    false
}

struct SharedState {
    copied_bytes: AtomicU64,
    total_bytes: AtomicU64,
    files_done: AtomicU64,
    total_files: AtomicU64,
    paused: AtomicBool,
    cancelled: AtomicBool,
    finished: AtomicBool,
    succeeded: AtomicBool,
    is_move: bool,
    is_demo: bool,
    src_name: Mutex<String>,
    dst_name: Mutex<String>,
    current_file: Mutex<String>,
    error_text: Mutex<Option<String>>,
    speed_bps: AtomicU64,
    start_time: Mutex<Instant>,
}

impl SharedState {
    fn new(src_name: String, dst_name: String, is_move: bool, is_demo: bool) -> Arc<Self> {
        Arc::new(Self {
            copied_bytes: AtomicU64::new(0),
            total_bytes: AtomicU64::new(0),
            files_done: AtomicU64::new(0),
            total_files: AtomicU64::new(0),
            paused: AtomicBool::new(false),
            cancelled: AtomicBool::new(false),
            finished: AtomicBool::new(false),
            succeeded: AtomicBool::new(false),
            is_move,
            is_demo,
            src_name: Mutex::new(src_name),
            dst_name: Mutex::new(dst_name),
            current_file: Mutex::new("Skanowanie plików...".to_string()),
            error_text: Mutex::new(None),
            speed_bps: AtomicU64::new(0),
            start_time: Mutex::new(Instant::now()),
        })
    }

    fn set_current_file(&self, s: impl Into<String>) {
        if let Ok(mut guard) = self.current_file.lock() {
            *guard = s.into();
        }
    }

    fn get_current_file(&self) -> String {
        self.current_file
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    fn get_src_name(&self) -> String {
        self.src_name
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    fn get_dst_name(&self) -> String {
        self.dst_name
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    fn set_error(&self, msg: String) {
        if let Ok(mut guard) = self.error_text.lock() {
            *guard = Some(msg);
        }
    }

    fn get_error(&self) -> Option<String> {
        self.error_text.lock().ok().and_then(|g| g.clone())
    }
}

fn wait_while_paused(state: &SharedState) -> bool {
    while state.paused.load(Ordering::Relaxed) {
        if state.cancelled.load(Ordering::Relaxed) {
            return false;
        }
        thread::sleep(Duration::from_millis(25));
    }
    !state.cancelled.load(Ordering::Relaxed)
}

fn copy_file_streaming(
    src: &Path,
    dst: &Path,
    buf: &mut [u8],
    state: &SharedState,
) -> io::Result<()> {
    if let Some(parent) = dst.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    let mut reader = File::open(src)?;
    let mut writer = File::create(dst)?;

    loop {
        if !wait_while_paused(state) {
            drop(writer);
            let _ = fs::remove_file(dst);
            return Err(io::Error::new(io::ErrorKind::Interrupted, "Anulowano"));
        }

        let n = reader.read(buf)?;
        if n == 0 {
            break;
        }
        writer.write_all(&buf[..n])?;
        state.copied_bytes.fetch_add(n as u64, Ordering::Relaxed);
    }

    writer.flush()?;
    Ok(())
}

fn execute_transfer(src: &Path, dst: &Path, is_move: bool, state: &SharedState) -> io::Result<()> {
    if !src.exists() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("Nie znaleziono źródła: {}", src.display()),
        ));
    }

    if src.is_dir() && is_same_or_subdirectory(src, dst) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Nie można skopiować katalogu do samego siebie.",
        ));
    }

    let scan = scan_source_with_cancel(src, &state.cancelled)?;
    state.total_bytes.store(scan.total_bytes, Ordering::Relaxed);
    state
        .total_files
        .store(scan.files.len() as u64, Ordering::Relaxed);
    if let Ok(mut t) = state.start_time.lock() {
        *t = Instant::now();
    }

    // Fast path for --move: attempt atomic fs::rename first (O(1) on same volume).
    if is_move {
        let target = if scan.is_single_file {
            let name = scan.files[0].rel.as_os_str();
            resolve_file_destination(dst, name)
        } else {
            dst.to_path_buf()
        };

        if let Some(parent) = target.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = fs::create_dir_all(parent);
            }
        }

        if fs::rename(src, &target).is_ok() {
            state
                .copied_bytes
                .store(scan.total_bytes, Ordering::Relaxed);
            state
                .files_done
                .store(scan.files.len() as u64, Ordering::Relaxed);
            state.set_current_file("Przeniesiono (rename)");
            return Ok(());
        }
    }

    if !scan.is_single_file {
        fs::create_dir_all(dst)?;
        for rel_dir in &scan.dirs {
            if !wait_while_paused(state) {
                return Err(io::Error::new(io::ErrorKind::Interrupted, "Anulowano"));
            }
            fs::create_dir_all(dst.join(rel_dir))?;
        }
    }

    let mut buf = vec![0u8; BUF_SIZE];

    for entry in &scan.files {
        if !wait_while_paused(state) {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "Anulowano"));
        }

        state.set_current_file(entry.rel.to_string_lossy().into_owned());

        let target_path = if scan.is_single_file {
            resolve_file_destination(dst, entry.rel.as_os_str())
        } else {
            dst.join(&entry.rel)
        };

        if is_move && fs::rename(&entry.src, &target_path).is_ok() {
            state.copied_bytes.fetch_add(entry.size, Ordering::Relaxed);
        } else {
            copy_file_streaming(&entry.src, &target_path, &mut buf, state)?;
            if is_move {
                fs::remove_file(&entry.src)?;
            }
        }

        state.files_done.fetch_add(1, Ordering::Relaxed);
    }

    if is_move && !scan.is_single_file {
        // Remove empty source directories bottom-up.
        let mut dirs = scan.dirs;
        dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
        for rel_dir in dirs {
            let _ = fs::remove_dir(src.join(rel_dir));
        }
        let _ = fs::remove_dir(src);
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// Console output helper for --no-gui
// ---------------------------------------------------------------------------

fn print_no_gui(line: &str) {
    let mut out = io::stdout();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}

fn run_no_gui(opts: &CliOptions) -> i32 {
    let (Some(src), Some(dst)) = (&opts.src, &opts.dst) else {
        return 1;
    };

    unsafe {
        // If started interactively without redirected stdout, attach to parent console.
        if GetStdHandle(STD_OUTPUT_HANDLE).is_null() {
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }

    let state = SharedState::new(display_name(src), display_name(dst), opts.is_move, false);
    let src_owned = src.clone();
    let dst_owned = dst.clone();
    let state_worker = Arc::clone(&state);

    let handle = thread::spawn(move || {
        match execute_transfer(&src_owned, &dst_owned, state_worker.is_move, &state_worker) {
            Ok(()) => {
                state_worker.succeeded.store(true, Ordering::Relaxed);
            }
            Err(e) => {
                state_worker.set_error(e.to_string());
                state_worker.succeeded.store(false, Ordering::Relaxed);
            }
        }
        state_worker.finished.store(true, Ordering::Release);
    });

    let _ = handle.join();

    if state.succeeded.load(Ordering::Relaxed) {
        let copied = state.copied_bytes.load(Ordering::Relaxed);
        let files = state.files_done.load(Ordering::Relaxed);
        let verb = if opts.is_move {
            "Przeniesiono"
        } else {
            "Skopiowano"
        };
        print_no_gui(&format!(
            "Ukończono 100% — {verb} {files} {} ({})",
            polish_items_genitive(files.max(1)),
            format_bytes(copied)
        ));
        0
    } else {
        let err = state
            .get_error()
            .unwrap_or_else(|| "Nieznany błąd".to_string());
        print_no_gui(&format!("Błąd: {err}"));
        1
    }
}

// ---------------------------------------------------------------------------
// Win32 FFI bindings (zero external crates)
// ---------------------------------------------------------------------------

type HWND = *mut core::ffi::c_void;
type HDC = *mut core::ffi::c_void;
type HBITMAP = *mut core::ffi::c_void;
type HBRUSH = *mut core::ffi::c_void;
type HPEN = *mut core::ffi::c_void;
type HFONT = *mut core::ffi::c_void;
type HGDIOBJ = *mut core::ffi::c_void;
type HINSTANCE = *mut core::ffi::c_void;
type HICON = *mut core::ffi::c_void;
type HCURSOR = *mut core::ffi::c_void;
type HMENU = *mut core::ffi::c_void;
type HANDLE = *mut core::ffi::c_void;
type WPARAM = usize;
type LPARAM = isize;
type LRESULT = isize;
type BOOL = i32;
type UINT = u32;
type DWORD = u32;
type COLORREF = u32;

type WndProc = unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT;

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct POINT {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct RECT {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct WNDCLASSEXW {
    cbSize: UINT,
    style: UINT,
    lpfnWndProc: WndProc,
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
struct MSG {
    hwnd: HWND,
    message: UINT,
    wParam: WPARAM,
    lParam: LPARAM,
    time: DWORD,
    pt: POINT,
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
struct TRACKMOUSEEVENT {
    cbSize: DWORD,
    dwFlags: DWORD,
    hwndTrack: HWND,
    dwHoverTime: DWORD,
}

const STD_OUTPUT_HANDLE: DWORD = 0xFFFF_FFF5;
const ATTACH_PARENT_PROCESS: DWORD = 0xFFFF_FFFF;

const WS_OVERLAPPED: DWORD = 0x0000_0000;
const WS_CAPTION: DWORD = 0x00C0_0000;
const WS_SYSMENU: DWORD = 0x0008_0000;
const WS_MINIMIZEBOX: DWORD = 0x0002_0000;
const WS_VISIBLE: DWORD = 0x1000_0000;

const CS_HREDRAW: UINT = 0x0002;
const CS_VREDRAW: UINT = 0x0001;

const SW_SHOW: i32 = 5;
const CW_USEDEFAULT: i32 = -2147483648;
const SWP_NOMOVE: UINT = 0x0002;
const SWP_NOZORDER: UINT = 0x0004;

const WM_DESTROY: UINT = 0x0002;
const WM_CLOSE: UINT = 0x0010;
const WM_ERASEBKGND: UINT = 0x0014;
const WM_PAINT: UINT = 0x000F;
const WM_TIMER: UINT = 0x0113;
const WM_MOUSEMOVE: UINT = 0x0200;
const WM_LBUTTONDOWN: UINT = 0x0201;
const WM_LBUTTONUP: UINT = 0x0202;
const WM_MOUSELEAVE: UINT = 0x02A3;
const WM_SETCURSOR: UINT = 0x0020;

const TME_LEAVE: DWORD = 0x0000_0002;
const IDC_ARROW: usize = 32512;
const IDC_HAND: usize = 32649;
const HTCLIENT: LRESULT = 1;

const PS_SOLID: i32 = 0;
const TRANSPARENT: i32 = 1;
const CLEARTYPE_QUALITY: DWORD = 5;
const FW_NORMAL: i32 = 400;
const FW_SEMIBOLD: i32 = 600;
const DEFAULT_CHARSET: DWORD = 1;
const OUT_DEFAULT_PRECIS: DWORD = 0;
const CLIP_DEFAULT_PRECIS: DWORD = 0;
const DEFAULT_PITCH: DWORD = 0;
const FF_DONTCARE: DWORD = 0;

const DT_LEFT: UINT = 0x0000;
const DT_RIGHT: UINT = 0x0002;
const DT_VCENTER: UINT = 0x0004;
const DT_SINGLELINE: UINT = 0x0020;
const DT_NOPREFIX: UINT = 0x0800;
const DT_END_ELLIPSIS: UINT = 0x8000;
const DT_PATH_ELLIPSIS: UINT = 0x4000;

const SRCCOPY: DWORD = 0x00CC_0020;
const LOGPIXELSX: i32 = 88;
const SM_CXSCREEN: i32 = 0;
const SM_CYSCREEN: i32 = 1;

const DWMWA_USE_IMMERSIVE_DARK_MODE: DWORD = 20;
const DWMWA_USE_IMMERSIVE_DARK_MODE_OLD: DWORD = 19;

const TIMER_ID: usize = 1;
const TIMER_INTERVAL_MS: UINT = 50;

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

// Theme palette
const COL_BG: COLORREF = rgb(0x16, 0x1B, 0x1D);          // #161B1D
const COL_TRACK: COLORREF = rgb(0x1F, 0x27, 0x2A);       // #1F272A
const COL_BORDER: COLORREF = rgb(0x2C, 0x36, 0x3A);      // #2C363A
const COL_ACCENT: COLORREF = rgb(0xE0, 0x5A, 0x2B);      // #E05A2B (Rust orange)
const COL_PAUSED: COLORREF = rgb(0xC9, 0x93, 0x3B);      // amber when paused
const COL_BTN_BG: COLORREF = rgb(0x20, 0x28, 0x2B);      // #20282B
const COL_BTN_HOVER: COLORREF = rgb(0x2B, 0x36, 0x3B);   // #2B363B
const COL_CANCEL_HOVER: COLORREF = rgb(0x52, 0x24, 0x24);// #522424
const COL_TEXT: COLORREF = rgb(0xEB, 0xF0, 0xF2);        // #EBF0F2
const COL_MUTED: COLORREF = rgb(0x96, 0xA4, 0xAA);       // #96A4AA
const COL_DIM: COLORREF = rgb(0x6D, 0x7B, 0x82);         // #6D7B82
const COL_ERROR: COLORREF = rgb(0xF0, 0x6A, 0x6A);       // #F06A6A

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lpModuleName: *const u16) -> HINSTANCE;
    fn GetStdHandle(nStdHandle: DWORD) -> HANDLE;
    fn AttachConsole(dwProcessId: DWORD) -> BOOL;
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: HWND,
        dwAttribute: DWORD,
        pvAttribute: *const core::ffi::c_void,
        cbAttribute: DWORD,
    ) -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> u16;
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
        lpParam: *mut core::ffi::c_void,
    ) -> HWND;
    fn DefWindowProcW(hwnd: HWND, msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    fn ShowWindow(hwnd: HWND, nCmdShow: i32) -> BOOL;
    fn UpdateWindow(hwnd: HWND) -> BOOL;
    fn GetMessageW(lpMsg: *mut MSG, hwnd: HWND, wMsgFilterMin: UINT, wMsgFilterMax: UINT) -> BOOL;
    fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    fn PostQuitMessage(nExitCode: i32);
    fn DestroyWindow(hwnd: HWND) -> BOOL;
    fn BeginPaint(hwnd: HWND, lpPaint: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hwnd: HWND, lpPaint: *const PAINTSTRUCT) -> BOOL;
    fn InvalidateRect(hwnd: HWND, lpRect: *const RECT, bErase: BOOL) -> BOOL;
    fn GetClientRect(hwnd: HWND, lpRect: *mut RECT) -> BOOL;
    fn AdjustWindowRectEx(lpRect: *mut RECT, dwStyle: DWORD, bMenu: BOOL, dwExStyle: DWORD) -> BOOL;
    fn SetWindowPos(
        hwnd: HWND,
        hWndInsertAfter: HWND,
        X: i32,
        Y: i32,
        cx: i32,
        cy: i32,
        uFlags: UINT,
    ) -> BOOL;
    fn SetTimer(hwnd: HWND, nIDEvent: usize, uElapse: UINT, lpTimerFunc: usize) -> usize;
    fn KillTimer(hwnd: HWND, uIDEvent: usize) -> BOOL;
    fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: *const u16) -> HCURSOR;
    fn SetCursor(hCursor: HCURSOR) -> HCURSOR;
    fn DrawTextW(hdc: HDC, lpchText: *const u16, cchText: i32, lprc: *mut RECT, format: UINT) -> i32;
    fn FillRect(hdc: HDC, lprc: *const RECT, hbr: HBRUSH) -> i32;
    fn TrackMouseEvent(lpEventTrack: *mut TRACKMOUSEEVENT) -> BOOL;
    fn GetSystemMetrics(nIndex: i32) -> i32;
    fn GetDC(hwnd: HWND) -> HDC;
    fn ReleaseDC(hwnd: HWND, hdc: HDC) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateSolidBrush(color: COLORREF) -> HBRUSH;
    fn CreatePen(iStyle: i32, cWidth: i32, color: COLORREF) -> HPEN;
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn CreateCompatibleBitmap(hdc: HDC, cx: i32, cy: i32) -> HBITMAP;
    fn DeleteDC(hdc: HDC) -> BOOL;
    fn DeleteObject(ho: HGDIOBJ) -> BOOL;
    fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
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
    fn RoundRect(
        hdc: HDC,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        width: i32,
        height: i32,
    ) -> BOOL;
    fn MoveToEx(hdc: HDC, x: i32, y: i32, lppt: *mut POINT) -> BOOL;
    fn LineTo(hdc: HDC, x: i32, y: i32) -> BOOL;
    fn Polygon(hdc: HDC, apt: *const POINT, cpt: i32) -> BOOL;
    fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    fn SetTextColor(hdc: HDC, color: COLORREF) -> COLORREF;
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
    fn GetDeviceCaps(hdc: HDC, index: i32) -> i32;
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn pt_in_rect(r: &RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

fn make_rect(left: i32, top: i32, width: i32, height: i32) -> RECT {
    RECT {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

// ---------------------------------------------------------------------------
// GUI state & layout
// ---------------------------------------------------------------------------

#[derive(Copy, Clone, PartialEq, Eq)]
enum HitTarget {
    None,
    Pause,
    Cancel,
    ToggleDetails,
}

const DEMO_TOTAL_BYTES: u64 = 1_850_000_000;
const DEMO_TOTAL_FILES: u64 = 42;
const DEMO_FILES: &[&str] = &[
    "Projekty\\ferris-bar\\target\\release\\ferris-copy.exe",
    "Dokumenty\\Raport_Q4_2026_final.pdf",
    "Zdjęcia\\Wakacje_2026\\IMG_4821.RAW",
    "Muzyka\\LoFi_Focus\\track_07.flac",
    "Kopie\\backup_database_2026.tar.zst",
    "Wideo\\Demo_reel_4K.mp4",
    "Notatki\\architektura_systemu.md",
];

struct GuiContext {
    state: Arc<SharedState>,
    dpi: i32,
    expanded: bool,
    hover: HitTarget,
    tracking_mouse: bool,
    last_sample_time: Instant,
    last_sample_bytes: u64,
    smoothed_speed: f64,
    done_ticks: u32,
    exit_code: i32,
    demo_tick: u32,
    demo_pause_reset_ticks: u32,
    font_header: HFONT,
    font_percent: HFONT,
    font_body: HFONT,
    font_small: HFONT,
    cursor_arrow: HCURSOR,
    cursor_hand: HCURSOR,
}

static mut GUI_CTX: *mut GuiContext = ptr::null_mut();

impl GuiContext {
    fn sc(&self, px: i32) -> i32 {
        (px * self.dpi + 48) / 96
    }

    fn client_width(&self) -> i32 {
        self.sc(468)
    }

    fn client_height(&self) -> i32 {
        if self.expanded {
            self.sc(246)
        } else {
            self.sc(150)
        }
    }

    fn pause_rect(&self) -> RECT {
        let w = self.client_width();
        let pad = self.sc(20);
        let btn = self.sc(28);
        let y = self.sc(76);
        make_rect(w - pad - btn * 2 - self.sc(8), y, btn, btn)
    }

    fn cancel_rect(&self) -> RECT {
        let w = self.client_width();
        let pad = self.sc(20);
        let btn = self.sc(28);
        let y = self.sc(76);
        make_rect(w - pad - btn, y, btn, btn)
    }

    fn progress_rect(&self) -> RECT {
        let pad = self.sc(20);
        let pause_r = self.pause_rect();
        let y = self.sc(81);
        let h = self.sc(18);
        make_rect(pad, y, pause_r.left - pad - self.sc(12), h)
    }

    fn toggle_rect(&self) -> RECT {
        let pad = self.sc(20);
        let y = self.sc(114);
        make_rect(pad, y, self.sc(170), self.sc(24))
    }

    fn hit_test(&self, x: i32, y: i32) -> HitTarget {
        if pt_in_rect(&self.pause_rect(), x, y) {
            HitTarget::Pause
        } else if pt_in_rect(&self.cancel_rect(), x, y) {
            HitTarget::Cancel
        } else if pt_in_rect(&self.toggle_rect(), x, y) {
            HitTarget::ToggleDetails
        } else {
            HitTarget::None
        }
    }

    unsafe fn resize_window(&self, hwnd: HWND) {
        let mut r = make_rect(0, 0, self.client_width(), self.client_height());
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        AdjustWindowRectEx(&mut r, style, 0, 0);
        SetWindowPos(
            hwnd,
            ptr::null_mut(),
            0,
            0,
            r.right - r.left,
            r.bottom - r.top,
            SWP_NOMOVE | SWP_NOZORDER,
        );
    }

    fn update_speed_and_demo(&mut self) -> bool {
        if self.state.is_demo {
            if self.state.cancelled.load(Ordering::Relaxed) {
                self.exit_code = 2;
                return true;
            }
            if self.state.finished.load(Ordering::Relaxed) {
                self.demo_pause_reset_ticks += 1;
                if self.demo_pause_reset_ticks >= 40 {
                    // Reset demo smoothly after ~2 seconds at 100%
                    self.demo_pause_reset_ticks = 0;
                    self.state.copied_bytes.store(0, Ordering::Relaxed);
                    self.state.files_done.store(0, Ordering::Relaxed);
                    self.state.finished.store(false, Ordering::Relaxed);
                    self.state.succeeded.store(false, Ordering::Relaxed);
                    self.demo_tick = 0;
                }
                return false;
            }
            if !self.state.paused.load(Ordering::Relaxed) {
                self.demo_tick = self.demo_tick.wrapping_add(1);
                // Smooth varying speed ~120 - 185 MB/s
                let wave = ((self.demo_tick as f64) * 0.14).sin();
                let mb_s = 152.0 + 32.0 * wave;
                let bps = mb_s * 1024.0 * 1024.0;
                self.smoothed_speed = bps;
                self.state.speed_bps.store(bps as u64, Ordering::Relaxed);

                let step_bytes = (bps * (TIMER_INTERVAL_MS as f64 / 1000.0)) as u64;
                let copied = self
                    .state
                    .copied_bytes
                    .fetch_add(step_bytes, Ordering::Relaxed)
                    .saturating_add(step_bytes);

                let idx = (copied as f64 / DEMO_TOTAL_BYTES as f64 * DEMO_FILES.len() as f64)
                    .min((DEMO_FILES.len() - 1) as f64) as usize;
                self.state.set_current_file(DEMO_FILES[idx]);

                let done = ((copied as f64 / DEMO_TOTAL_BYTES as f64) * DEMO_TOTAL_FILES as f64)
                    .round() as u64;
                self.state
                    .files_done
                    .store(done.min(DEMO_TOTAL_FILES), Ordering::Relaxed);

                if copied >= DEMO_TOTAL_BYTES {
                    self.state
                        .copied_bytes
                        .store(DEMO_TOTAL_BYTES, Ordering::Relaxed);
                    self.state
                        .files_done
                        .store(DEMO_TOTAL_FILES, Ordering::Relaxed);
                    self.state.finished.store(true, Ordering::Relaxed);
                    self.state.succeeded.store(true, Ordering::Relaxed);
                }
            }
            return false;
        }

        // Real transfer mode: compute exponentially smoothed MB/s
        let now = Instant::now();
        let dt = now.duration_since(self.last_sample_time).as_secs_f64();
        if dt >= 0.2 {
            let cur_bytes = self.state.copied_bytes.load(Ordering::Relaxed);
            if !self.state.paused.load(Ordering::Relaxed) && !self.state.finished.load(Ordering::Relaxed) {
                let delta = cur_bytes.saturating_sub(self.last_sample_bytes);
                let inst_speed = delta as f64 / dt;
                if self.smoothed_speed <= 0.0 {
                    self.smoothed_speed = inst_speed;
                } else {
                    self.smoothed_speed = self.smoothed_speed * 0.65 + inst_speed * 0.35;
                }
                self.state
                    .speed_bps
                    .store(self.smoothed_speed as u64, Ordering::Relaxed);
            }
            self.last_sample_time = now;
            self.last_sample_bytes = cur_bytes;
        }

        if self.state.finished.load(Ordering::Acquire) {
            if self.state.succeeded.load(Ordering::Relaxed) {
                self.exit_code = 0;
                self.done_ticks += 1;
                if self.done_ticks >= 8 {
                    return true;
                }
            } else if self.state.cancelled.load(Ordering::Relaxed) {
                self.exit_code = 2;
                return true;
            } else {
                self.exit_code = 1;
                // Keep window visible on error so user can read the message.
            }
        }
        false
    }

    unsafe fn paint(&self, hdc: HDC, width: i32, height: i32) {
        let mem_dc = CreateCompatibleDC(hdc);
        let mem_bmp = CreateCompatibleBitmap(hdc, width, height);
        let old_bmp = SelectObject(mem_dc, mem_bmp);

        // Background
        let bg_brush = CreateSolidBrush(COL_BG);
        let full = RECT {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        };
        FillRect(mem_dc, &full, bg_brush);
        DeleteObject(bg_brush);

        SetBkMode(mem_dc, TRANSPARENT);

        let pad = self.sc(20);
        let copied = self.state.copied_bytes.load(Ordering::Relaxed);
        let total = self.state.total_bytes.load(Ordering::Relaxed);
        let files_done = self.state.files_done.load(Ordering::Relaxed);
        let total_files = self.state.total_files.load(Ordering::Relaxed);
        let paused = self.state.paused.load(Ordering::Relaxed);
        let finished = self.state.finished.load(Ordering::Relaxed);
        let succeeded = self.state.succeeded.load(Ordering::Relaxed);
        let cancelled = self.state.cancelled.load(Ordering::Relaxed);
        let err_opt = self.state.get_error();

        let pct = if finished && succeeded {
            100
        } else {
            percent_complete(copied, total)
        };

        // Header line: "Kopiowanie N elementów z <srcName> do <dstName>"
        let header = format_header_text(
            self.state.is_move,
            total_files,
            &self.state.get_src_name(),
            &self.state.get_dst_name(),
        );
        let old_font = SelectObject(mem_dc, self.font_header);
        SetTextColor(mem_dc, COL_MUTED);
        let mut r_header = make_rect(pad, self.sc(14), width - pad * 2, self.sc(20));
        let w_header = to_wide(&header);
        DrawTextW(
            mem_dc,
            w_header.as_ptr(),
            -1,
            &mut r_header,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );

        // Big percentage: "Ukończono XX%"
        let pct_text = if finished && !succeeded && !cancelled {
            "Błąd operacji".to_string()
        } else if cancelled {
            "Anulowano".to_string()
        } else {
            format!("Ukończono {pct}%")
        };
        SelectObject(mem_dc, self.font_percent);
        SetTextColor(
            mem_dc,
            if finished && !succeeded && !cancelled {
                COL_ERROR
            } else {
                COL_TEXT
            },
        );
        let mut r_pct = make_rect(pad, self.sc(36), self.sc(260), self.sc(30));
        let w_pct = to_wide(&pct_text);
        DrawTextW(
            mem_dc,
            w_pct.as_ptr(),
            -1,
            &mut r_pct,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );

        // Right-aligned live status badge (speed or state)
        let speed_val = self.smoothed_speed;
        let status_right = if finished && succeeded {
            "Gotowe".to_string()
        } else if paused {
            "Wstrzymano".to_string()
        } else if cancelled {
            "".to_string()
        } else if finished && err_opt.is_some() {
            "".to_string()
        } else if self.state.is_demo {
            format!("DEMO · {}", format_speed(speed_val))
        } else if total == 0 && !finished {
            "Skanowanie...".to_string()
        } else {
            format_speed(speed_val)
        };
        if !status_right.is_empty() {
            SelectObject(mem_dc, self.font_body);
            SetTextColor(
                mem_dc,
                if paused {
                    COL_PAUSED
                } else if finished && succeeded {
                    COL_ACCENT
                } else {
                    COL_MUTED
                },
            );
            let mut r_status = make_rect(width - pad - self.sc(180), self.sc(42), self.sc(180), self.sc(22));
            let w_status = to_wide(&status_right);
            DrawTextW(
                mem_dc,
                w_status.as_ptr(),
                -1,
                &mut r_status,
                DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
        }

        // Progress bar track
        let bar = self.progress_rect();
        let rad = self.sc(6);
        let track_pen = CreatePen(PS_SOLID, 1, COL_BORDER);
        let track_brush = CreateSolidBrush(COL_TRACK);
        let old_pen = SelectObject(mem_dc, track_pen);
        let old_brush = SelectObject(mem_dc, track_brush);
        RoundRect(mem_dc, bar.left, bar.top, bar.right, bar.bottom, rad, rad);

        // Progress fill (Rust-orange #E05A2B, amber when paused)
        let frac = if finished && succeeded {
            1.0
        } else if total > 0 {
            (copied as f64 / total as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let fill_w = ((bar.right - bar.left) as f64 * frac).round() as i32;
        if fill_w > 0 {
            let fill_color = if paused { COL_PAUSED } else { COL_ACCENT };
            let fill_pen = CreatePen(PS_SOLID, 1, fill_color);
            let fill_brush = CreateSolidBrush(fill_color);
            SelectObject(mem_dc, fill_pen);
            SelectObject(mem_dc, fill_brush);
            let clipped_w = fill_w.max(self.sc(4)).min(bar.right - bar.left);
            RoundRect(
                mem_dc,
                bar.left,
                bar.top,
                bar.left + clipped_w,
                bar.bottom,
                rad,
                rad,
            );
            SelectObject(mem_dc, track_pen);
            SelectObject(mem_dc, track_brush);
            DeleteObject(fill_pen);
            DeleteObject(fill_brush);
        }

        // Pause/Resume button (|| / ▶)
        let pr = self.pause_rect();
        let btn_bg = if self.hover == HitTarget::Pause {
            COL_BTN_HOVER
        } else {
            COL_BTN_BG
        };
        let btn_pen = CreatePen(PS_SOLID, 1, COL_BORDER);
        let btn_brush = CreateSolidBrush(btn_bg);
        SelectObject(mem_dc, btn_pen);
        SelectObject(mem_dc, btn_brush);
        RoundRect(mem_dc, pr.left, pr.top, pr.right, pr.bottom, self.sc(6), self.sc(6));
        DeleteObject(btn_brush);

        let icon_color = if paused { COL_ACCENT } else { COL_TEXT };
        let icon_brush = CreateSolidBrush(icon_color);
        let icon_pen = CreatePen(PS_SOLID, 1, icon_color);
        SelectObject(mem_dc, icon_brush);
        SelectObject(mem_dc, icon_pen);
        let cx = (pr.left + pr.right) / 2;
        let cy = (pr.top + pr.bottom) / 2;
        if paused {
            // Crisp play triangle ▶
            let pts = [
                POINT {
                    x: cx - self.sc(4),
                    y: cy - self.sc(6),
                },
                POINT {
                    x: cx + self.sc(6),
                    y: cy,
                },
                POINT {
                    x: cx - self.sc(4),
                    y: cy + self.sc(6),
                },
            ];
            Polygon(mem_dc, pts.as_ptr(), 3);
        } else {
            // Crisp pause bars ||
            let bw = self.sc(3);
            let bh = self.sc(10);
            let gap = self.sc(3);
            let left_bar = make_rect(cx - gap / 2 - bw, cy - bh / 2, bw, bh);
            let right_bar = make_rect(cx + gap / 2 + 1, cy - bh / 2, bw, bh);
            FillRect(mem_dc, &left_bar, icon_brush);
            FillRect(mem_dc, &right_bar, icon_brush);
        }
        DeleteObject(icon_brush);
        DeleteObject(icon_pen);

        // Cancel button (×)
        let cr = self.cancel_rect();
        let cancel_bg = if self.hover == HitTarget::Cancel {
            COL_CANCEL_HOVER
        } else {
            COL_BTN_BG
        };
        let cancel_brush = CreateSolidBrush(cancel_bg);
        SelectObject(mem_dc, btn_pen);
        SelectObject(mem_dc, cancel_brush);
        RoundRect(mem_dc, cr.left, cr.top, cr.right, cr.bottom, self.sc(6), self.sc(6));
        DeleteObject(cancel_brush);
        DeleteObject(btn_pen);

        let x_pen = CreatePen(
            PS_SOLID,
            self.sc(2).max(1),
            if self.hover == HitTarget::Cancel {
                rgb(0xFF, 0x9A, 0x9A)
            } else {
                COL_TEXT
            },
        );
        SelectObject(mem_dc, x_pen);
        let ccx = (cr.left + cr.right) / 2;
        let ccy = (cr.top + cr.bottom) / 2;
        let d = self.sc(5);
        MoveToEx(mem_dc, ccx - d, ccy - d, ptr::null_mut());
        LineTo(mem_dc, ccx + d + 1, ccy + d + 1);
        MoveToEx(mem_dc, ccx + d, ccy - d, ptr::null_mut());
        LineTo(mem_dc, ccx - d - 1, ccy + d + 1);
        DeleteObject(x_pen);

        SelectObject(mem_dc, old_pen);
        SelectObject(mem_dc, old_brush);
        DeleteObject(track_pen);
        DeleteObject(track_brush);

        // Toggle link: "∨ Więcej szczegółów" / "∧ Mniej szczegółów"
        let toggle_label = if self.expanded {
            "∧  Mniej szczegółów"
        } else {
            "∨  Więcej szczegółów"
        };
        SelectObject(mem_dc, self.font_body);
        SetTextColor(
            mem_dc,
            if self.hover == HitTarget::ToggleDetails {
                COL_TEXT
            } else {
                COL_MUTED
            },
        );
        let mut r_toggle = self.toggle_rect();
        let w_toggle = to_wide(toggle_label);
        DrawTextW(
            mem_dc,
            w_toggle.as_ptr(),
            -1,
            &mut r_toggle,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );

        // Expanded details panel
        if self.expanded {
            let line_y = self.sc(146);
            let sep_rect = make_rect(pad, line_y, width - pad * 2, 1);
            let sep_brush = CreateSolidBrush(COL_BORDER);
            FillRect(mem_dc, &sep_rect, sep_brush);
            DeleteObject(sep_brush);

            let label_w = self.sc(110);
            let val_x = pad + label_w;
            let val_w = width - pad - val_x;
            let row_h = self.sc(20);
            let y0 = self.sc(156);

            let eta_str = if finished && succeeded {
                "0 s".to_string()
            } else if paused {
                "Wstrzymano".to_string()
            } else {
                let rem = total.saturating_sub(copied);
                match compute_eta(rem, speed_val) {
                    Some(secs) => format_eta(secs),
                    None => "Obliczanie...".to_string(),
                }
            };

            let cur_file = if let Some(ref e) = err_opt {
                e.clone()
            } else {
                self.state.get_current_file()
            };

            let bytes_line = format!(
                "{} / {}  ({} / {} plik.)",
                format_bytes(copied),
                format_bytes(total),
                files_done,
                total_files
            );

            let rows: [(&str, String, bool); 4] = [
                ("Plik:", cur_file, true),
                ("Szybkość:", format_speed(speed_val), false),
                ("Pozostały czas:", eta_str, false),
                ("Przesłano:", bytes_line, false),
            ];

            SelectObject(mem_dc, self.font_small);
            for (i, (label, val, is_path)) in rows.iter().enumerate() {
                let ry = y0 + (i as i32) * row_h;
                SetTextColor(mem_dc, COL_DIM);
                let mut rl = make_rect(pad, ry, label_w, row_h);
                let wl = to_wide(label);
                DrawTextW(
                    mem_dc,
                    wl.as_ptr(),
                    -1,
                    &mut rl,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );

                SetTextColor(
                    mem_dc,
                    if i == 0 && err_opt.is_some() {
                        COL_ERROR
                    } else {
                        COL_TEXT
                    },
                );
                let mut rv = make_rect(val_x, ry, val_w, row_h);
                let wv = to_wide(val);
                let flags = DT_LEFT
                    | DT_VCENTER
                    | DT_SINGLELINE
                    | DT_NOPREFIX
                    | if *is_path {
                        DT_PATH_ELLIPSIS
                    } else {
                        DT_END_ELLIPSIS
                    };
                DrawTextW(mem_dc, wv.as_ptr(), -1, &mut rv, flags);
            }
        }

        SelectObject(mem_dc, old_font);
        BitBlt(hdc, 0, 0, width, height, mem_dc, 0, 0, SRCCOPY);
        SelectObject(mem_dc, old_bmp);
        DeleteObject(mem_bmp);
        DeleteDC(mem_dc);
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: UINT,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    let ctx_ptr = GUI_CTX;
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps = std::mem::zeroed::<PAINTSTRUCT>();
            let hdc = BeginPaint(hwnd, &mut ps);
            if !ctx_ptr.is_null() {
                let mut cr = RECT::default();
                GetClientRect(hwnd, &mut cr);
                (*ctx_ptr).paint(hdc, cr.right - cr.left, cr.bottom - cr.top);
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_TIMER => {
            if !ctx_ptr.is_null() {
                let should_close = (*ctx_ptr).update_speed_and_demo();
                InvalidateRect(hwnd, ptr::null(), 0);
                if should_close {
                    DestroyWindow(hwnd);
                }
            }
            0
        }
        WM_MOUSEMOVE => {
            if !ctx_ptr.is_null() {
                let ctx = &mut *ctx_ptr;
                if !ctx.tracking_mouse {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as DWORD,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut tme);
                    ctx.tracking_mouse = true;
                }
                let x = (l_param & 0xFFFF) as i16 as i32;
                let y = ((l_param >> 16) & 0xFFFF) as i16 as i32;
                let hit = ctx.hit_test(x, y);
                if hit != ctx.hover {
                    ctx.hover = hit;
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            }
            0
        }
        WM_MOUSELEAVE => {
            if !ctx_ptr.is_null() {
                let ctx = &mut *ctx_ptr;
                ctx.tracking_mouse = false;
                if ctx.hover != HitTarget::None {
                    ctx.hover = HitTarget::None;
                    InvalidateRect(hwnd, ptr::null(), 0);
                }
            }
            0
        }
        WM_SETCURSOR => {
            if !ctx_ptr.is_null() && (l_param & 0xFFFF) as LRESULT == HTCLIENT {
                let ctx = &*ctx_ptr;
                if ctx.hover != HitTarget::None {
                    SetCursor(ctx.cursor_hand);
                } else {
                    SetCursor(ctx.cursor_arrow);
                }
                return 1;
            }
            DefWindowProcW(hwnd, msg, w_param, l_param)
        }
        WM_LBUTTONDOWN => 0,
        WM_LBUTTONUP => {
            if !ctx_ptr.is_null() {
                let ctx = &mut *ctx_ptr;
                let x = (l_param & 0xFFFF) as i16 as i32;
                let y = ((l_param >> 16) & 0xFFFF) as i16 as i32;
                match ctx.hit_test(x, y) {
                    HitTarget::Pause => {
                        let cur = ctx.state.paused.load(Ordering::Relaxed);
                        ctx.state.paused.store(!cur, Ordering::Relaxed);
                        InvalidateRect(hwnd, ptr::null(), 0);
                    }
                    HitTarget::Cancel => {
                        ctx.state.cancelled.store(true, Ordering::Relaxed);
                        ctx.exit_code = 2;
                        DestroyWindow(hwnd);
                    }
                    HitTarget::ToggleDetails => {
                        ctx.expanded = !ctx.expanded;
                        ctx.resize_window(hwnd);
                        InvalidateRect(hwnd, ptr::null(), 0);
                    }
                    HitTarget::None => {}
                }
            }
            0
        }
        WM_CLOSE => {
            if !ctx_ptr.is_null() {
                let ctx = &mut *ctx_ptr;
                if !ctx.state.finished.load(Ordering::Relaxed) {
                    ctx.state.cancelled.store(true, Ordering::Relaxed);
                    ctx.exit_code = 2;
                }
            }
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            KillTimer(hwnd, TIMER_ID);
            let code = if !ctx_ptr.is_null() {
                (*ctx_ptr).exit_code
            } else {
                0
            };
            PostQuitMessage(code);
            0
        }
        _ => DefWindowProcW(hwnd, msg, w_param, l_param),
    }
}

unsafe fn make_font(face: &str, px_height: i32, weight: i32) -> HFONT {
    let w_face = to_wide(face);
    CreateFontW(
        -px_height,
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
        DEFAULT_PITCH | FF_DONTCARE,
        w_face.as_ptr(),
    )
}

fn run_gui(opts: &CliOptions) -> i32 {
    let (src_name, dst_name, title) = if opts.demo {
        (
            "Dokumenty".to_string(),
            "Dysk Backup".to_string(),
            if opts.is_move {
                "Przenoszenie plików (Demo)"
            } else {
                "Kopiowanie plików (Demo)"
            },
        )
    } else {
        let s = opts.src.as_deref().map(display_name).unwrap_or_default();
        let d = opts.dst.as_deref().map(display_name).unwrap_or_default();
        let t = if opts.is_move {
            "Przenoszenie plików"
        } else {
            "Kopiowanie plików"
        };
        (s, d, t)
    };

    let state = SharedState::new(src_name, dst_name, opts.is_move, opts.demo);
    if opts.demo {
        state
            .total_bytes
            .store(DEMO_TOTAL_BYTES, Ordering::Relaxed);
        state
            .total_files
            .store(DEMO_TOTAL_FILES, Ordering::Relaxed);
        state.set_current_file(DEMO_FILES[0]);
    }

    let worker = if !opts.demo {
        let src_owned = opts.src.clone().unwrap_or_default();
        let dst_owned = opts.dst.clone().unwrap_or_default();
        let state_w = Arc::clone(&state);
        Some(thread::spawn(move || {
            match execute_transfer(&src_owned, &dst_owned, state_w.is_move, &state_w) {
                Ok(()) => {
                    state_w.succeeded.store(true, Ordering::Relaxed);
                }
                Err(e) => {
                    if !state_w.cancelled.load(Ordering::Relaxed) {
                        state_w.set_error(e.to_string());
                    }
                    state_w.succeeded.store(false, Ordering::Relaxed);
                }
            }
            state_w.finished.store(true, Ordering::Release);
        }))
    } else {
        None
    };

    let exit_code = unsafe {
        let screen_dc = GetDC(ptr::null_mut());
        let dpi = if !screen_dc.is_null() {
            let d = GetDeviceCaps(screen_dc, LOGPIXELSX);
            ReleaseDC(ptr::null_mut(), screen_dc);
            d.max(96)
        } else {
            96
        };

        let sc = |px: i32| (px * dpi + 48) / 96;

        let font_header = make_font("Segoe UI", sc(12), FW_NORMAL);
        let font_percent = make_font("Segoe UI", sc(20), FW_SEMIBOLD);
        let font_body = make_font("Segoe UI", sc(13), FW_NORMAL);
        let font_small = make_font("Segoe UI", sc(12), FW_NORMAL);

        let cursor_arrow = LoadCursorW(ptr::null_mut(), IDC_ARROW as *const u16);
        let cursor_hand = LoadCursorW(ptr::null_mut(), IDC_HAND as *const u16);

        let mut ctx = Box::new(GuiContext {
            state: Arc::clone(&state),
            dpi,
            expanded: false,
            hover: HitTarget::None,
            tracking_mouse: false,
            last_sample_time: Instant::now(),
            last_sample_bytes: 0,
            smoothed_speed: 0.0,
            done_ticks: 0,
            exit_code: 0,
            demo_tick: 0,
            demo_pause_reset_ticks: 0,
            font_header,
            font_percent,
            font_body,
            font_small,
            cursor_arrow,
            cursor_hand,
        });
        GUI_CTX = &mut *ctx;

        let hinstance = GetModuleHandleW(ptr::null());
        let class_name = to_wide("FerrisCopyDialogClass");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as UINT,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: wnd_proc,
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: ptr::null_mut(),
            hCursor: cursor_arrow,
            hbrBackground: ptr::null_mut(),
            lpszMenuName: ptr::null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: ptr::null_mut(),
        };
        RegisterClassExW(&wc);

        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let mut r = make_rect(0, 0, ctx.client_width(), ctx.client_height());
        AdjustWindowRectEx(&mut r, style, 0, 0);
        let win_w = r.right - r.left;
        let win_h = r.bottom - r.top;

        let sx = GetSystemMetrics(SM_CXSCREEN);
        let sy = GetSystemMetrics(SM_CYSCREEN);
        let pos_x = if sx > win_w {
            (sx - win_w) / 2
        } else {
            CW_USEDEFAULT
        };
        let pos_y = if sy > win_h {
            (sy - win_h) / 2
        } else {
            CW_USEDEFAULT
        };

        let w_title = to_wide(title);
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            w_title.as_ptr(),
            style | WS_VISIBLE,
            pos_x,
            pos_y,
            win_w,
            win_h,
            ptr::null_mut(),
            ptr::null_mut(),
            hinstance,
            ptr::null_mut(),
        );

        let code = if hwnd.is_null() {
            1
        } else {
            // Enable dark title bar (Windows 10 20H1+ & Windows 11)
            let dark: BOOL = 1;
            let hr = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark as *const BOOL as *const core::ffi::c_void,
                std::mem::size_of::<BOOL>() as DWORD,
            );
            if hr != 0 {
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_USE_IMMERSIVE_DARK_MODE_OLD,
                    &dark as *const BOOL as *const core::ffi::c_void,
                    std::mem::size_of::<BOOL>() as DWORD,
                );
            }

            ShowWindow(hwnd, SW_SHOW);
            UpdateWindow(hwnd);
            SetTimer(hwnd, TIMER_ID, TIMER_INTERVAL_MS, 0);

            let mut msg = std::mem::zeroed::<MSG>();
            while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            ctx.exit_code
        };

        GUI_CTX = ptr::null_mut();
        DeleteObject(font_header);
        DeleteObject(font_percent);
        DeleteObject(font_body);
        DeleteObject(font_small);
        code
    };

    if let Some(handle) = worker {
        if !state.finished.load(Ordering::Relaxed) {
            state.cancelled.store(true, Ordering::Relaxed);
        }
        let _ = handle.join();
    }

    exit_code
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let opts = match parse_args(&args) {
        Ok(o) => o,
        Err(msg) => {
            print_no_gui(&msg);
            std::process::exit(1);
        }
    };

    if opts.help {
        print_no_gui(
            "ferris-copy — szybkie okno kopiowania/przenoszenia plików\n\
             Użycie:\n\
               ferris-copy <src> <dst> [--move] [--no-gui]\n\
               ferris-copy --demo",
        );
        return;
    }

    let code = if opts.no_gui && !opts.demo {
        run_no_gui(&opts)
    } else {
        run_gui(&opts)
    };
    std::process::exit(code);
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_dir(prefix: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = env::temp_dir().join(format!("{prefix}_{}_{}", std::process::id(), nanos));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn test_format_bytes() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.0 KB");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(1024 * 1024), "1.0 MB");
        assert_eq!(format_bytes(1024 * 1024 * 1024), "1.00 GB");
    }

    #[test]
    fn test_format_speed() {
        assert_eq!(format_speed(0.0), "-- MB/s");
        assert_eq!(format_speed(f64::NAN), "-- MB/s");
        assert_eq!(format_speed(500.0), "500 B/s");
        assert_eq!(format_speed(2048.0), "2.0 KB/s");
        assert_eq!(format_speed(15.5 * 1024.0 * 1024.0), "15.5 MB/s");
    }

    #[test]
    fn test_format_eta() {
        assert_eq!(format_eta(-1.0), "Obliczanie...");
        assert_eq!(format_eta(f64::INFINITY), "Obliczanie...");
        assert_eq!(format_eta(0.4), "< 1 s");
        assert_eq!(format_eta(42.0), "42 s");
        assert_eq!(format_eta(120.0), "2 min");
        assert_eq!(format_eta(135.0), "2 min 15 s");
        assert_eq!(format_eta(3600.0), "1 godz.");
        assert_eq!(format_eta(3900.0), "1 godz. 5 min");
    }

    #[test]
    fn test_compute_eta() {
        assert_eq!(compute_eta(0, 0.0), Some(0.0));
        assert_eq!(compute_eta(1000, 0.0), None);
        assert_eq!(compute_eta(1000, 250.0), Some(4.0));
    }

    #[test]
    fn test_percent_and_header() {
        assert_eq!(percent_complete(0, 100), 0);
        assert_eq!(percent_complete(50, 100), 50);
        assert_eq!(percent_complete(100, 100), 100);
        assert_eq!(percent_complete(0, 0), 100);
        assert_eq!(
            format_header_text(false, 1, "a.txt", "b.txt"),
            "Kopiowanie 1 elementu z a.txt do b.txt"
        );
        assert_eq!(
            format_header_text(true, 12, "Src", "Dst"),
            "Przenoszenie 12 elementów z Src do Dst"
        );
    }

    #[test]
    fn test_parse_args() {
        let demo = parse_args(["--demo"]).unwrap();
        assert!(demo.demo);
        assert!(!demo.no_gui);

        let copy = parse_args(["C:\\a", "D:\\b", "--no-gui"]).unwrap();
        assert_eq!(copy.src, Some(PathBuf::from("C:\\a")));
        assert_eq!(copy.dst, Some(PathBuf::from("D:\\b")));
        assert!(copy.no_gui);
        assert!(!copy.is_move);

        let mv = parse_args(["src", "dst", "--move"]).unwrap();
        assert!(mv.is_move);

        assert!(parse_args(["only_one"]).is_err());
        assert!(parse_args(["a", "b", "--unknown"]).is_err());
    }

    #[test]
    fn test_scan_source_recursive() {
        let root = unique_temp_dir("ferris_copy_scan");
        let sub = root.join("sub").join("nested");
        fs::create_dir_all(&sub).unwrap();
        fs::create_dir_all(root.join("empty")).unwrap();
        fs::write(root.join("a.bin"), vec![1u8; 10]).unwrap();
        fs::write(sub.join("b.bin"), vec![2u8; 25]).unwrap();

        let scan = scan_source(&root).unwrap();
        assert!(!scan.is_single_file);
        assert_eq!(scan.files.len(), 2);
        assert_eq!(scan.total_bytes, 35);
        assert!(scan.dirs.len() >= 3);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_copy_and_move_directory() {
        let base = unique_temp_dir("ferris_copy_xfer");
        let src = base.join("src");
        let dst = base.join("dst");
        let moved = base.join("moved");
        fs::create_dir_all(src.join("nested")).unwrap();
        fs::write(src.join("hello.txt"), b"ferris-copy test").unwrap();
        fs::write(src.join("nested").join("data.bin"), vec![0xABu8; 128 * 1024]).unwrap();

        let state = SharedState::new("src".into(), "dst".into(), false, false);
        execute_transfer(&src, &dst, false, &state).unwrap();
        assert_eq!(fs::read(dst.join("hello.txt")).unwrap(), b"ferris-copy test");
        assert_eq!(
            fs::read(dst.join("nested").join("data.bin")).unwrap().len(),
            128 * 1024
        );
        assert_eq!(state.files_done.load(Ordering::Relaxed), 2);

        let state_mv = SharedState::new("dst".into(), "moved".into(), true, false);
        execute_transfer(&dst, &moved, true, &state_mv).unwrap();
        assert!(!dst.exists());
        assert!(moved.join("hello.txt").exists());
        assert!(moved.join("nested").join("data.bin").exists());

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn test_cancel_aborts_copy() {
        let base = unique_temp_dir("ferris_copy_cancel");
        let src = base.join("src.bin");
        let dst = base.join("dst.bin");
        fs::write(&src, vec![7u8; 2 * 1024 * 1024]).unwrap();

        let state = SharedState::new("src.bin".into(), "dst.bin".into(), false, false);
        state.cancelled.store(true, Ordering::Relaxed);
        let res = execute_transfer(&src, &dst, false, &state);
        assert!(res.is_err());
        assert!(!dst.exists());

        let _ = fs::remove_dir_all(&base);
    }
}
