#![cfg_attr(not(test), windows_subsystem = "windows")]
#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::collections::HashSet;
use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::Duration;

// ============================================================================
// Pure Domain Logic (Zero Win32 dependency — unit tested)
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogKind {
    Folder,
    File,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildControl {
    pub hwnd: isize,
    pub class_name: String,
    pub text: String,
    pub control_id: i32,
    pub is_push_button: bool,
    pub in_combobox_ex: bool,
    pub in_search_or_address: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogMatch {
    pub kind: DialogKind,
    pub ok_button_hwnd: isize,
    pub edit_hwnd: Option<isize>,
}

/// Strips Win32 mnemonic accelerator prefix (`&Open` -> `Open`, `A && B` -> `A & B`).
pub fn strip_accelerator(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '&' {
            if let Some(&next) = chars.peek() {
                if next == '&' {
                    out.push('&');
                    chars.next();
                    continue;
                }
                // Drop single accelerator marker
                continue;
            }
        }
        out.push(ch);
    }
    out.trim().to_string()
}

/// Extracts basename from a Windows path and checks if it belongs to FerrisShell.
pub fn is_ferris_process(exe_path: &str) -> bool {
    let base = exe_path
        .rsplit(|c| c == '\\' || c == '/')
        .next()
        .unwrap_or(exe_path)
        .to_ascii_lowercase();
    base.starts_with("ferris-") || base == "ferrisbar.exe"
}

fn is_folder_keyword(s: &str) -> bool {
    let lower = s.to_lowercase();
    lower.contains("folder") || lower.contains("katalog")
}

fn is_save_keyword(s: &str) -> bool {
    let lower = s.to_lowercase();
    lower == "zapisz"
        || lower == "save"
        || lower.starts_with("zapisz ")
        || lower.starts_with("save ")
        || lower.contains("zapisz jako")
        || lower.contains("save as")
        || lower.contains("save file")
        || lower.contains("speichern")
        || lower.contains("enregistrer")
}

fn is_warning_or_confirm_title(s: &str) -> bool {
    let lower = s.to_lowercase();
    lower.contains("ostrzeżenie")
        || lower.contains("warning")
        || lower.contains("błąd")
        || lower.contains("error")
        || lower.contains("czy na pewno")
        || lower.contains("are you sure")
        || lower.contains("potwierdź")
        || lower.contains("confirm")
        || lower.contains("uwaga")
        || lower.contains("delete")
        || lower.contains("usuń")
}

fn is_cancel_button_text(s: &str) -> bool {
    let clean = strip_accelerator(s).to_lowercase();
    clean == "cancel" || clean == "anuluj"
}

fn is_folder_ok_button_text(s: &str) -> bool {
    let clean = strip_accelerator(s).to_lowercase();
    matches!(
        clean.as_str(),
        "wybierz folder"
            | "select folder"
            | "wybierz katalog"
            | "choose folder"
            | "select directory"
            | "choose directory"
            | "browse for folder"
    )
}

fn is_open_ok_button_text(s: &str) -> bool {
    let clean = strip_accelerator(s).to_lowercase();
    matches!(clean.as_str(), "otwórz" | "otworz" | "open" | "ok")
}

/// Checks if a class name is one of the Windows shell/dialog file-picker containers.
fn is_shell_view_class(class_name: &str) -> bool {
    class_name.eq_ignore_ascii_case("DUIViewWndClassName")
}

fn is_combobox_ex_class(class_name: &str) -> bool {
    class_name.eq_ignore_ascii_case("ComboBoxEx32")
}

fn is_edit_class(class_name: &str) -> bool {
    class_name.eq_ignore_ascii_case("Edit")
}

fn is_button_class(class_name: &str) -> bool {
    class_name.eq_ignore_ascii_case("Button")
}

fn is_search_or_address_class(class_name: &str) -> bool {
    class_name.eq_ignore_ascii_case("SearchEditBoxWrapperClass")
        || class_name.eq_ignore_ascii_case("UniversalSearchBand")
        || class_name.eq_ignore_ascii_case("Address Band Root")
        || class_name.eq_ignore_ascii_case("Breadcrumb Parent")
        || class_name.eq_ignore_ascii_case("TravelBand")
}

/// Picks the best `Edit` control for injecting the selected path.
/// Prefers an `Edit` inside `ComboBoxEx32`, then classic filename IDs (`0x047C`/`0x0480`),
/// then any `Edit` outside search/address bars.
pub fn select_filename_edit(controls: &[ChildControl]) -> Option<isize> {
    if let Some(c) = controls
        .iter()
        .find(|c| is_edit_class(&c.class_name) && c.in_combobox_ex && !c.in_search_or_address)
    {
        return Some(c.hwnd);
    }

    // Legacy common dialog file-name control IDs: cmb13 (1148 / 0x047C) and edt1 (1152 / 0x0480)
    if let Some(c) = controls.iter().find(|c| {
        is_edit_class(&c.class_name)
            && !c.in_search_or_address
            && (c.control_id == 0x047C || c.control_id == 0x0480)
    }) {
        return Some(c.hwnd);
    }

    controls
        .iter()
        .find(|c| is_edit_class(&c.class_name) && !c.in_search_or_address)
        .map(|c| c.hwnd)
}

/// Verifies that a `#32770` dialog is genuinely a Windows File/Folder Open dialog
/// (never a MessageBox, Save dialog, Warning, or Confirmation dialog).
pub fn classify_dialog(title: &str, controls: &[ChildControl]) -> Option<DialogMatch> {
    let title_trimmed = title.trim();
    if is_save_keyword(title_trimmed) || is_warning_or_confirm_title(title_trimmed) {
        return None;
    }

    let has_dui_view = controls.iter().any(|c| is_shell_view_class(&c.class_name));
    let has_combobox_ex = controls.iter().any(|c| is_combobox_ex_class(&c.class_name));
    let edit_hwnd = select_filename_edit(controls);
    let has_edit = edit_hwnd.is_some();

    // Must have a genuine file/folder dialog shell view or ComboBoxEx32 + Edit.
    if !(has_dui_view || (has_combobox_ex && has_edit)) {
        return None;
    }

    let mut has_cancel = false;
    let mut folder_ok: Option<isize> = None;
    let mut open_ok: Option<isize> = None;
    let mut has_save_button = false;

    for c in controls {
        if !is_button_class(&c.class_name) || !c.is_push_button {
            continue;
        }
        let clean = strip_accelerator(&c.text);
        if is_save_keyword(&clean) {
            has_save_button = true;
        } else if is_cancel_button_text(&clean) {
            has_cancel = true;
        } else if is_folder_ok_button_text(&clean) {
            folder_ok.get_or_insert(c.hwnd);
        } else if is_open_ok_button_text(&clean) {
            open_ok.get_or_insert(c.hwnd);
        }
    }

    if has_save_button || !has_cancel {
        return None;
    }

    let (kind, ok_button_hwnd) = if let Some(hwnd) = folder_ok {
        (DialogKind::Folder, hwnd)
    } else if let Some(hwnd) = open_ok {
        let kind = if is_folder_keyword(title_trimmed) {
            DialogKind::Folder
        } else {
            DialogKind::File
        };
        (kind, hwnd)
    } else {
        return None;
    };

    Some(DialogMatch {
        kind,
        ok_button_hwnd,
        edit_hwnd,
    })
}

/// Builds CLI arguments matching `ferris-picker.exe` (`--mode folder|file [--title <t>]`).
pub fn picker_args(kind: DialogKind, title: &str) -> Vec<String> {
    let mut args = vec![
        "--mode".to_string(),
        match kind {
            DialogKind::Folder => "folder".to_string(),
            DialogKind::File => "file".to_string(),
        },
    ];
    let trimmed = title.trim();
    if !trimmed.is_empty() {
        args.push("--title".to_string());
        args.push(trimmed.to_string());
    }
    args
}

/// Resolves `ferris-picker.exe` sibling to the running hook executable.
pub fn resolve_picker_path(hook_exe: &Path) -> PathBuf {
    if let Some(dir) = hook_exe.parent() {
        let candidate = dir.join("ferris-picker.exe");
        if candidate.is_file() {
            return candidate;
        }
    }
    PathBuf::from("ferris-picker.exe")
}

/// Resolves `ferris-files.exe` sibling to the running hook executable.
pub fn resolve_files_path(hook_exe: &Path) -> PathBuf {
    if let Some(dir) = hook_exe.parent() {
        let candidate = dir.join("ferris-files.exe");
        if candidate.is_file() {
            return candidate;
        }
    }
    PathBuf::from(r"C:\Users\v3nn7\.config\ferris-bar\ferris-files.exe")
}

/// Extracts the folder path from an Explorer `ToolbarWindow32` address bar text
/// (e.g. `"Adres: C:\Users\a\Downloads"` or `"Address: C:\Users\a\Downloads"`).
pub fn extract_explorer_path_from_address_text(text: &str) -> Option<String> {
    let trimmed = text.trim();
    for prefix in ["Address: ", "Adres: ", "Adresse: ", "Dirección: "] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            let candidate = rest.trim();
            if !candidate.is_empty() {
                return Some(candidate.to_string());
            }
        }
    }
    None
}

/// Maps a File Explorer window title (e.g. `"Pobrane - Eksplorator plików"`) to a
/// filesystem path relative to `user_profile`, or returns the stripped title if it
/// is already an existing directory.
pub fn map_explorer_title_to_path(title: &str, user_profile: &str) -> Option<PathBuf> {
    let mut base = title.trim();
    for suffix in [
        " - File Explorer",
        " - Eksplorator plików",
        " - Explorador de archivos",
        " - Explorateur de fichiers",
        " - Datei-Explorer",
    ] {
        if let Some(stripped) = base.strip_suffix(suffix) {
            base = stripped.trim();
            break;
        }
    }

    if base.is_empty() {
        return None;
    }

    let profile = Path::new(user_profile);
    let mapped = match base.to_lowercase().as_str() {
        "pobrane" | "downloads" => Some(profile.join("Downloads")),
        "pulpit" | "desktop" => Some(profile.join("Desktop")),
        "dokumenty" | "documents" => Some(profile.join("Documents")),
        "obrazy" | "pictures" => Some(profile.join("Pictures")),
        "muzyka" | "music" => Some(profile.join("Music")),
        "wideo" | "videos" => Some(profile.join("Videos")),
        _ => None,
    };

    if mapped.is_some() {
        return mapped;
    }

    let direct = PathBuf::from(base);
    if direct.is_dir() {
        return Some(direct);
    }

    None
}

/// Final fallback folder when neither the address bar nor the title resolved.
pub fn default_explorer_fallback(user_profile: &str) -> PathBuf {
    let profile = PathBuf::from(user_profile);
    let downloads = profile.join("Downloads");
    if downloads.is_dir() {
        downloads
    } else {
        profile
    }
}

/// Extracts the first non-empty trimmed path line from `ferris-picker.exe` stdout.
pub fn clean_picker_stdout(raw: &str) -> Option<String> {
    raw.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(ToOwned::to_owned)
}

// ============================================================================
// Win32 FFI (Zero external crates)
// ============================================================================

#[cfg(windows)]
mod win32 {
    use super::*;
    use std::ffi::c_void;
    use std::ptr;

    pub type HWND = *mut c_void;
    pub type HANDLE = *mut c_void;
    pub type HMODULE = *mut c_void;
    pub type HWINEVENTHOOK = *mut c_void;
    pub type BOOL = i32;
    pub type DWORD = u32;
    pub type LONG = i32;
    pub type UINT = u32;
    pub type WPARAM = usize;
    pub type LPARAM = isize;
    pub type LRESULT = isize;

    pub type WINEVENTPROC = Option<
        unsafe extern "system" fn(
            h_win_event_hook: HWINEVENTHOOK,
            event: DWORD,
            hwnd: HWND,
            id_object: LONG,
            id_child: LONG,
            id_event_thread: DWORD,
            dwms_event_time: DWORD,
        ),
    >;

    pub type WNDENUMPROC = Option<unsafe extern "system" fn(hwnd: HWND, lparam: LPARAM) -> BOOL>;

    #[repr(C)]
    pub struct POINT {
        pub x: LONG,
        pub y: LONG,
    }

    #[repr(C)]
    pub struct MSG {
        pub hwnd: HWND,
        pub message: UINT,
        pub wParam: WPARAM,
        pub lParam: LPARAM,
        pub time: DWORD,
        pub pt: POINT,
    }

    pub const EVENT_OBJECT_SHOW: DWORD = 0x8002;
    pub const OBJID_WINDOW: LONG = 0;
    pub const CHILDID_SELF: LONG = 0;
    pub const WINEVENT_OUTOFCONTEXT: DWORD = 0x0000;
    pub const WINEVENT_SKIPOWNPROCESS: DWORD = 0x0002;

    pub const SW_HIDE: i32 = 0;
    pub const SW_SHOW: i32 = 5;
    pub const SWP_NOSIZE: UINT = 0x0001;
    pub const SWP_NOZORDER: UINT = 0x0004;
    pub const SWP_NOACTIVATE: UINT = 0x0010;
    pub const SWP_HIDEWINDOW: UINT = 0x0080;
    pub const SWP_SHOWWINDOW: UINT = 0x0040;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct RECT {
        pub left: LONG,
        pub top: LONG,
        pub right: LONG,
        pub bottom: LONG,
    }

    pub const WM_SETTEXT: UINT = 0x000C;
    pub const WM_CLOSE: UINT = 0x0010;
    pub const BM_CLICK: UINT = 0x00F5;

    pub const GWL_STYLE: i32 = -16;
    pub const BS_TYPEMASK: LONG = 0x000F;
    pub const BS_PUSHBUTTON: LONG = 0x0000;
    pub const BS_DEFPUSHBUTTON: LONG = 0x0001;
    pub const BS_SPLITBUTTON: LONG = 0x000C;
    pub const BS_DEFSPLITBUTTON: LONG = 0x000D;

    pub const ERROR_ALREADY_EXISTS: DWORD = 183;
    pub const PROCESS_QUERY_LIMITED_INFORMATION: DWORD = 0x1000;
    pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    #[link(name = "kernel32")]
    extern "system" {
        pub fn CreateMutexW(
            lpMutexAttributes: *mut c_void,
            bInitialOwner: BOOL,
            lpName: *const u16,
        ) -> HANDLE;
        pub fn GetLastError() -> DWORD;
        pub fn CloseHandle(hObject: HANDLE) -> BOOL;
        pub fn OpenProcess(
            dwDesiredAccess: DWORD,
            bInheritHandle: BOOL,
            dwProcessId: DWORD,
        ) -> HANDLE;
        pub fn QueryFullProcessImageNameW(
            hProcess: HANDLE,
            dwFlags: DWORD,
            lpExeName: *mut u16,
            lpdwSize: *mut DWORD,
        ) -> BOOL;
        pub fn GetCurrentProcessId() -> DWORD;
    }

    #[link(name = "user32")]
    extern "system" {
        pub fn SetWinEventHook(
            eventMin: DWORD,
            eventMax: DWORD,
            hmodWinEventProc: HMODULE,
            pfnWinEventProc: WINEVENTPROC,
            idProcess: DWORD,
            idThread: DWORD,
            dwFlags: DWORD,
        ) -> HWINEVENTHOOK;
        pub fn UnhookWinEvent(hWinEventHook: HWINEVENTHOOK) -> BOOL;
        pub fn GetMessageW(
            lpMsg: *mut MSG,
            hWnd: HWND,
            wMsgFilterMin: UINT,
            wMsgFilterMax: UINT,
        ) -> BOOL;
        pub fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
        pub fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
        pub fn GetClassNameW(hWnd: HWND, lpClassName: *mut u16, nMaxCount: i32) -> i32;
        pub fn GetWindowTextW(hWnd: HWND, lpString: *mut u16, nMaxCount: i32) -> i32;
        pub fn GetWindowTextLengthW(hWnd: HWND) -> i32;
        pub fn GetWindowThreadProcessId(hWnd: HWND, lpdwProcessId: *mut DWORD) -> DWORD;
        pub fn GetParent(hWnd: HWND) -> HWND;
        pub fn GetDlgCtrlID(hWnd: HWND) -> i32;
        pub fn GetWindowLongW(hWnd: HWND, nIndex: i32) -> LONG;
        pub fn IsWindow(hWnd: HWND) -> BOOL;
        pub fn ShowWindow(hWnd: HWND, nCmdShow: i32) -> BOOL;
        pub fn SetWindowPos(hWnd: HWND, hWndInsertAfter: HWND, X: i32, Y: i32, cx: i32, cy: i32, uFlags: UINT) -> BOOL;
        pub fn GetWindowRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
        pub fn SetForegroundWindow(hWnd: HWND) -> BOOL;
        pub fn EnumChildWindows(hWndParent: HWND, lpEnumFunc: WNDENUMPROC, lParam: LPARAM) -> BOOL;
        pub fn SendMessageW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
        pub fn PostMessageW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> BOOL;
    }

    pub fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn get_class_name(hwnd: HWND) -> String {
        let mut buf = [0u16; 128];
        let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        if len <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..len as usize])
    }

    pub fn get_window_text(hwnd: HWND) -> String {
        let len = unsafe { GetWindowTextLengthW(hwnd) };
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len as usize) + 1];
        let copied = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        if copied <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..copied as usize])
    }

    pub fn get_process_image_path(pid: DWORD) -> Option<String> {
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if handle.is_null() {
            return None;
        }
        let mut buf = vec![0u16; 512];
        let mut size = buf.len() as DWORD;
        let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut size) };
        unsafe { CloseHandle(handle) };
        if ok == 0 || size == 0 {
            return None;
        }
        Some(String::from_utf16_lossy(&buf[..size as usize]))
    }

    pub fn is_push_button_style(hwnd: HWND) -> bool {
        let style = unsafe { GetWindowLongW(hwnd, GWL_STYLE) };
        let kind = style & BS_TYPEMASK;
        matches!(
            kind,
            BS_PUSHBUTTON | BS_DEFPUSHBUTTON | BS_SPLITBUTTON | BS_DEFSPLITBUTTON
        )
    }

    fn ancestor_flags(hwnd: HWND, root_hwnd: HWND) -> (bool, bool) {
        let mut in_combobox_ex = false;
        let mut in_search_or_address = false;
        let mut cur = unsafe { GetParent(hwnd) };
        let mut depth = 0;
        while !cur.is_null() && cur != root_hwnd && depth < 16 {
            let cls = get_class_name(cur);
            if is_combobox_ex_class(&cls) {
                in_combobox_ex = true;
            }
            if is_search_or_address_class(&cls) {
                in_search_or_address = true;
            }
            cur = unsafe { GetParent(cur) };
            depth += 1;
        }
        (in_combobox_ex, in_search_or_address)
    }

    struct EnumState {
        root: HWND,
        controls: Vec<ChildControl>,
    }

    unsafe extern "system" fn enum_child_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let state = &mut *(lparam as *mut EnumState);
        let class_name = get_class_name(hwnd);
        let is_btn = is_button_class(&class_name);
        let is_edit = is_edit_class(&class_name);
        let is_shell = is_shell_view_class(&class_name) || is_combobox_ex_class(&class_name);

        if is_btn || is_edit || is_shell {
            let text = if is_btn {
                get_window_text(hwnd)
            } else {
                String::new()
            };
            let control_id = if is_edit { GetDlgCtrlID(hwnd) } else { 0 };
            let is_push_button = if is_btn {
                is_push_button_style(hwnd)
            } else {
                false
            };
            let (in_combobox_ex, in_search_or_address) = if is_edit {
                ancestor_flags(hwnd, state.root)
            } else {
                (false, false)
            };

            state.controls.push(ChildControl {
                hwnd: hwnd as isize,
                class_name,
                text,
                control_id,
                is_push_button,
                in_combobox_ex,
                in_search_or_address,
            });
        }
        1
    }

    pub fn collect_controls(hwnd: HWND) -> Vec<ChildControl> {
        let mut state = EnumState {
            root: hwnd,
            controls: Vec::new(),
        };
        unsafe {
            EnumChildWindows(
                hwnd,
                Some(enum_child_proc),
                (&mut state as *mut EnumState) as LPARAM,
            );
        }
        state.controls
    }

    pub fn seen_set() -> &'static Mutex<HashSet<isize>> {
        static SEEN: OnceLock<Mutex<HashSet<isize>>> = OnceLock::new();
        SEEN.get_or_init(|| Mutex::new(HashSet::new()))
    }

    pub fn own_pid() -> DWORD {
        static PID: OnceLock<DWORD> = OnceLock::new();
        *PID.get_or_init(|| unsafe { GetCurrentProcessId() })
    }

    pub fn picker_exe_path() -> &'static PathBuf {
        static PATH: OnceLock<PathBuf> = OnceLock::new();
        PATH.get_or_init(|| {
            let current = env::current_exe().unwrap_or_default();
            resolve_picker_path(&current)
        })
    }

    pub fn files_exe_path() -> &'static PathBuf {
        static PATH: OnceLock<PathBuf> = OnceLock::new();
        PATH.get_or_init(|| {
            let current = env::current_exe().unwrap_or_default();
            resolve_files_path(&current)
        })
    }

    unsafe extern "system" fn enum_explorer_address_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let out = &mut *(lparam as *mut Option<String>);
        if get_class_name(hwnd).eq_ignore_ascii_case("ToolbarWindow32") {
            let text = get_window_text(hwnd);
            if let Some(path) = extract_explorer_path_from_address_text(&text) {
                *out = Some(path);
                return 0;
            }
        }
        1
    }

    pub fn collect_explorer_address(hwnd: HWND) -> Option<String> {
        let mut found: Option<String> = None;
        unsafe {
            EnumChildWindows(
                hwnd,
                Some(enum_explorer_address_proc),
                (&mut found as *mut Option<String>) as LPARAM,
            );
        }
        found
    }

    fn handle_explorer_on_worker(hwnd_val: isize) {
        let hwnd = hwnd_val as HWND;
        hide_dialog_hard(hwnd);

        let user_profile = env::var("USERPROFILE").unwrap_or_default();
        let mut resolved = collect_explorer_address(hwnd).map(PathBuf::from);

        if resolved.is_none() {
            // Brief retry in case Explorer populates ToolbarWindow32 slightly after EVENT_OBJECT_SHOW.
            for _ in 0..4 {
                thread::sleep(Duration::from_millis(40));
                if unsafe { IsWindow(hwnd) } == 0 {
                    return;
                }
                hide_dialog_hard(hwnd);
                if let Some(addr) = collect_explorer_address(hwnd) {
                    resolved = Some(PathBuf::from(addr));
                    break;
                }
            }
        }

        let target_dir = resolved
            .or_else(|| {
                let title = get_window_text(hwnd);
                map_explorer_title_to_path(&title, &user_profile)
            })
            .unwrap_or_else(|| default_explorer_fallback(&user_profile));

        if unsafe { IsWindow(hwnd) } != 0 {
            unsafe {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
        }

        let files_exe = files_exe_path();
        let mut cmd = Command::new(files_exe);
        cmd.arg(&target_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let _ = cmd.spawn();
    }

    fn restore_dialog(hwnd_val: isize, orig_pos: Option<(i32, i32)>) {
        let hwnd = hwnd_val as HWND;
        unsafe {
            if IsWindow(hwnd) != 0 {
                if let Some((x, y)) = orig_pos {
                    SetWindowPos(hwnd, ptr::null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_SHOWWINDOW);
                }
                ShowWindow(hwnd, SW_SHOW);
                SetForegroundWindow(hwnd);
            }
        }
    }

    fn hide_dialog_hard(dlg_hwnd: HWND) {
        unsafe {
            if IsWindow(dlg_hwnd) != 0 {
                SetWindowPos(
                    dlg_hwnd,
                    ptr::null_mut(),
                    -32000,
                    -32000,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_HIDEWINDOW,
                );
                ShowWindow(dlg_hwnd, SW_HIDE);
            }
        }
    }

    fn handle_dialog_on_worker(
        dlg_hwnd_val: isize,
        matched: DialogMatch,
        title: String,
    ) {
        let dlg_hwnd = dlg_hwnd_val as HWND;
        let ok_hwnd = matched.ok_button_hwnd as HWND;

        // Capture original position so Cancel restores cleanly, then hide + park off-screen.
        let orig_pos = unsafe {
            let mut rc = RECT::default();
            if GetWindowRect(dlg_hwnd, &mut rc) != 0 && rc.left > -10000 && rc.top > -10000 {
                Some((rc.left, rc.top))
            } else {
                None
            }
        };
        hide_dialog_hard(dlg_hwnd);

        let picker_exe = picker_exe_path();
        let args = picker_args(matched.kind, &title);

        let mut cmd = Command::new(picker_exe);
        cmd.args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(_) => {
                restore_dialog(dlg_hwnd_val, orig_pos);
                return;
            }
        };

        // Re-assert hide briefly in case IFileOpenDialog calls SW_SHOW after EVENT_OBJECT_SHOW.
        for delay_ms in [60u64, 140, 260] {
            thread::sleep(std::time::Duration::from_millis(delay_ms));
            if let Ok(Some(_)) = child.try_wait() {
                break;
            }
            hide_dialog_hard(dlg_hwnd);
        }

        let selected = match child.wait_with_output() {
            Ok(out) if out.status.success() => {
                let raw = String::from_utf8_lossy(&out.stdout);
                clean_picker_stdout(&raw)
            }
            _ => None,
        };

        // Ensure the original dialog still exists before interacting with it.
        if unsafe { IsWindow(dlg_hwnd) } == 0 {
            return;
        }

        let Some(path) = selected else {
            restore_dialog(dlg_hwnd_val, orig_pos);
            return;
        };

        // Re-locate edit control if not captured during initial enumeration.
        let edit_hwnd_val = matched
            .edit_hwnd
            .or_else(|| select_filename_edit(&collect_controls(dlg_hwnd)));

        let Some(edit_val) = edit_hwnd_val else {
            restore_dialog(dlg_hwnd_val, orig_pos);
            return;
        };

        let edit_hwnd = edit_val as HWND;
        if unsafe { IsWindow(edit_hwnd) == 0 || IsWindow(ok_hwnd) == 0 } {
            restore_dialog(dlg_hwnd_val, orig_pos);
            return;
        }

        let wide_path = to_wide(&path);
        unsafe {
            SendMessageW(
                edit_hwnd,
                WM_SETTEXT,
                0,
                wide_path.as_ptr() as LPARAM,
            );
            SendMessageW(ok_hwnd, BM_CLICK, 0, 0);
        }

        // Wait briefly to confirm the dialog closed; if it rejected the input, restore it.
        thread::sleep(Duration::from_millis(250));
        if unsafe { IsWindow(dlg_hwnd) } != 0 {
            restore_dialog(dlg_hwnd_val, orig_pos);
        }
    }

    pub unsafe extern "system" fn win_event_proc(
        _hook: HWINEVENTHOOK,
        event: DWORD,
        hwnd: HWND,
        id_object: LONG,
        id_child: LONG,
        _thread_id: DWORD,
        _event_time: DWORD,
    ) {
        if event != EVENT_OBJECT_SHOW
            || id_object != OBJID_WINDOW
            || id_child != CHILDID_SELF
            || hwnd.is_null()
        {
            return;
        }

        let class_name = get_class_name(hwnd);
        let is_dialog = class_name == "#32770";
        let is_explorer = class_name == "CabinetWClass";
        if !is_dialog && !is_explorer {
            return;
        }

        let mut pid: DWORD = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 || pid == own_pid() {
            return;
        }

        let hwnd_val = hwnd as isize;
        {
            let Ok(seen) = seen_set().lock() else {
                return;
            };
            if seen.contains(&hwnd_val) {
                return;
            }
        }

        if is_explorer {
            // Mark seen before hiding/spawning so we never fire twice for the same window.
            {
                let Ok(mut seen) = seen_set().lock() else {
                    return;
                };
                if seen.len() > 256 {
                    seen.retain(|&h| IsWindow(h as HWND) != 0);
                }
                if !seen.insert(hwnd_val) {
                    return;
                }
            }

            thread::spawn(move || {
                handle_explorer_on_worker(hwnd_val);
            });
            return;
        }

        // Ignore ferris-* processes (and fail safe if process image cannot be queried).
        let Some(exe_path) = get_process_image_path(pid) else {
            return;
        };
        if is_ferris_process(&exe_path) {
            return;
        }

        let title = get_window_text(hwnd);
        let controls = collect_controls(hwnd);
        let Some(matched) = classify_dialog(&title, &controls) else {
            return;
        };

        // Mark seen before hiding/spawning so restoring on cancel never loops.
        {
            let Ok(mut seen) = seen_set().lock() else {
                return;
            };
            if seen.len() > 256 {
                seen.retain(|&h| IsWindow(h as HWND) != 0);
            }
            if !seen.insert(hwnd_val) {
                return;
            }
        }

        thread::spawn(move || {
            handle_dialog_on_worker(hwnd_val, matched, title);
        });
    }

    pub fn run() {
        let mutex_name = to_wide("Local\\FerrisPickerHook_SingleInstance");
        let mutex = unsafe { CreateMutexW(ptr::null_mut(), 0, mutex_name.as_ptr()) };
        if mutex.is_null() {
            return;
        }
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe { CloseHandle(mutex) };
            return;
        }

        // Warm up executable path resolutions once.
        let _ = picker_exe_path();
        let _ = files_exe_path();

        let hook = unsafe {
            SetWinEventHook(
                EVENT_OBJECT_SHOW,
                EVENT_OBJECT_SHOW,
                ptr::null_mut(),
                Some(win_event_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        };

        if !hook.is_null() {
            let mut msg = MSG {
                hwnd: ptr::null_mut(),
                message: 0,
                wParam: 0,
                lParam: 0,
                time: 0,
                pt: POINT { x: 0, y: 0 },
            };
            unsafe {
                while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                UnhookWinEvent(hook);
            }
        }

        unsafe {
            CloseHandle(mutex);
        }
    }
}

fn main() {
    #[cfg(windows)]
    win32::run();
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_ctrl(
        hwnd: isize,
        class_name: &str,
        text: &str,
        control_id: i32,
        is_push_button: bool,
        in_combobox_ex: bool,
        in_search_or_address: bool,
    ) -> ChildControl {
        ChildControl {
            hwnd,
            class_name: class_name.to_string(),
            text: text.to_string(),
            control_id,
            is_push_button,
            in_combobox_ex,
            in_search_or_address,
        }
    }

    #[test]
    fn strip_accelerator_handles_single_and_escaped() {
        assert_eq!(strip_accelerator("&Otwórz"), "Otwórz");
        assert_eq!(strip_accelerator("&Select Folder"), "Select Folder");
        assert_eq!(strip_accelerator("A && B"), "A & B");
        assert_eq!(strip_accelerator("  Anuluj  "), "Anuluj");
    }

    #[test]
    fn is_ferris_process_ignores_ferris_binaries() {
        assert!(is_ferris_process(r"C:\Users\u\.config\ferris-bar\ferris-picker.exe"));
        assert!(is_ferris_process(r"C:\Users\u\.config\ferris-bar\ferris-picker-hook.exe"));
        assert!(is_ferris_process(r"C:\Program Files\Ferris\Ferris-Files.exe"));
        assert!(is_ferris_process(r"C:\Users\u\.config\ferris-bar\FerrisBar.exe"));
        assert!(!is_ferris_process(r"C:\Windows\System32\notepad.exe"));
        assert!(!is_ferris_process(r"C:\Program Files\VS Code\Code.exe"));
    }

    #[test]
    fn classifies_polish_folder_dialog() {
        let controls = vec![
            mk_ctrl(10, "DUIViewWndClassName", "", 0, false, false, false),
            mk_ctrl(11, "ComboBoxEx32", "", 0, false, false, false),
            mk_ctrl(12, "Edit", "", 0x047C, false, true, false),
            mk_ctrl(13, "Button", "&Wybierz folder", 1, true, false, false),
            mk_ctrl(14, "Button", "Anuluj", 2, true, false, false),
        ];
        let matched = classify_dialog("Wybierz folder", &controls).expect("should match");
        assert_eq!(matched.kind, DialogKind::Folder);
        assert_eq!(matched.ok_button_hwnd, 13);
        assert_eq!(matched.edit_hwnd, Some(12));
    }

    #[test]
    fn classifies_english_open_file_dialog_and_prefers_combobox_edit() {
        let controls = vec![
            mk_ctrl(1, "DUIViewWndClassName", "", 0, false, false, false),
            mk_ctrl(2, "Edit", "", 0, false, false, true), // search box
            mk_ctrl(3, "ComboBoxEx32", "", 0, false, false, false),
            mk_ctrl(4, "Edit", "", 0x047C, false, true, false), // filename box
            mk_ctrl(5, "Button", "&Open", 1, true, false, false),
            mk_ctrl(6, "Button", "&Cancel", 2, true, false, false),
        ];
        let matched = classify_dialog("Open", &controls).expect("should match");
        assert_eq!(matched.kind, DialogKind::File);
        assert_eq!(matched.ok_button_hwnd, 5);
        assert_eq!(matched.edit_hwnd, Some(4));
    }

    #[test]
    fn classifies_ok_button_with_folder_title_as_folder() {
        let controls = vec![
            mk_ctrl(1, "ComboBoxEx32", "", 0, false, false, false),
            mk_ctrl(2, "Edit", "", 0x047C, false, true, false),
            mk_ctrl(3, "Button", "OK", 1, true, false, false),
            mk_ctrl(4, "Button", "Cancel", 2, true, false, false),
        ];
        let matched = classify_dialog("Choose Folder", &controls).expect("should match");
        assert_eq!(matched.kind, DialogKind::Folder);
        assert_eq!(matched.ok_button_hwnd, 3);
    }

    #[test]
    fn rejects_messagebox_and_warning_dialogs() {
        let msgbox_controls = vec![
            mk_ctrl(1, "Button", "OK", 1, true, false, false),
            mk_ctrl(2, "Button", "Cancel", 2, true, false, false),
        ];
        assert!(classify_dialog("Confirm", &msgbox_controls).is_none());
        assert!(classify_dialog("Open", &msgbox_controls).is_none());

        let warn_controls = vec![
            mk_ctrl(1, "DUIViewWndClassName", "", 0, false, false, false),
            mk_ctrl(2, "Edit", "", 0, false, true, false),
            mk_ctrl(3, "Button", "OK", 1, true, false, false),
            mk_ctrl(4, "Button", "Anuluj", 2, true, false, false),
        ];
        assert!(classify_dialog("Ostrzeżenie", &warn_controls).is_none());
        assert!(classify_dialog("Warning: unsaved changes", &warn_controls).is_none());
    }

    #[test]
    fn rejects_save_dialogs() {
        let controls = vec![
            mk_ctrl(1, "DUIViewWndClassName", "", 0, false, false, false),
            mk_ctrl(2, "ComboBoxEx32", "", 0, false, false, false),
            mk_ctrl(3, "Edit", "", 0x047C, false, true, false),
            mk_ctrl(4, "Button", "&Zapisz", 1, true, false, false),
            mk_ctrl(5, "Button", "Anuluj", 2, true, false, false),
        ];
        assert!(classify_dialog("Zapisz jako", &controls).is_none());
        assert!(classify_dialog("Save As", &controls).is_none());
        assert!(classify_dialog("Open", &controls).is_none());
    }

    #[test]
    fn ignores_non_push_buttons() {
        let controls = vec![
            mk_ctrl(1, "DUIViewWndClassName", "", 0, false, false, false),
            mk_ctrl(2, "Edit", "", 0x047C, false, true, false),
            mk_ctrl(3, "Button", "Open", 1, false, false, false), // checkbox/radio
            mk_ctrl(4, "Button", "Cancel", 2, true, false, false),
        ];
        assert!(classify_dialog("Open", &controls).is_none());
    }

    #[test]
    fn picker_args_and_stdout_cleaning() {
        assert_eq!(
            picker_args(DialogKind::Folder, "Wybierz folder"),
            vec!["--mode", "folder", "--title", "Wybierz folder"]
        );
        assert_eq!(
            picker_args(DialogKind::File, "   "),
            vec!["--mode", "file"]
        );
        assert_eq!(
            clean_picker_stdout("\r\n  C:\\Users\\test\\file.txt \r\n"),
            Some("C:\\Users\\test\\file.txt".to_string())
        );
        assert_eq!(clean_picker_stdout("  \n  "), None);
    }

    #[test]
    fn extract_explorer_path_from_address_text_polish_and_english() {
        assert_eq!(
            extract_explorer_path_from_address_text(r"Adres: C:\Users\a\Downloads"),
            Some(r"C:\Users\a\Downloads".to_string())
        );
        assert_eq!(
            extract_explorer_path_from_address_text(r"Address: C:\Users\a\Downloads"),
            Some(r"C:\Users\a\Downloads".to_string())
        );
        assert_eq!(
            extract_explorer_path_from_address_text(r"  Adres:   D:\Projects\ferris  "),
            Some(r"D:\Projects\ferris".to_string())
        );
        assert_eq!(extract_explorer_path_from_address_text("Address:   "), None);
        assert_eq!(extract_explorer_path_from_address_text("Downloads"), None);
    }

    #[test]
    fn map_explorer_title_to_path_maps_known_polish_and_english_folders() {
        let profile = r"C:\Users\testuser";
        assert_eq!(
            map_explorer_title_to_path("Pobrane - Eksplorator plików", profile),
            Some(PathBuf::from(profile).join("Downloads"))
        );
        assert_eq!(
            map_explorer_title_to_path("Downloads - File Explorer", profile),
            Some(PathBuf::from(profile).join("Downloads"))
        );
        assert_eq!(
            map_explorer_title_to_path("Pulpit - Eksplorator plików", profile),
            Some(PathBuf::from(profile).join("Desktop"))
        );
        assert_eq!(
            map_explorer_title_to_path("Dokumenty - File Explorer", profile),
            Some(PathBuf::from(profile).join("Documents"))
        );
        assert_eq!(
            map_explorer_title_to_path("Obrazy - Eksplorator plików", profile),
            Some(PathBuf::from(profile).join("Pictures"))
        );
        assert_eq!(
            map_explorer_title_to_path("Muzyka - Eksplorator plików", profile),
            Some(PathBuf::from(profile).join("Music"))
        );
        assert_eq!(
            map_explorer_title_to_path("Wideo - Eksplorator plików", profile),
            Some(PathBuf::from(profile).join("Videos"))
        );
    }
}
