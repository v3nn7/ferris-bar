use std::env;
use std::ffi::c_void;
use std::fs;
use std::path::{Path, PathBuf};
use std::ptr;
use std::time::Instant;

const MAX_SCAN_DEPTH: usize = 8;

#[cfg(windows)]
#[repr(C)]
struct ShellExecuteInfoW {
    cb_size: u32,
    f_mask: u32,
    hwnd: *mut c_void,
    lp_verb: *const u16,
    lp_file: *const u16,
    lp_parameters: *const u16,
    lp_directory: *const u16,
    n_show: i32,
    h_inst_app: *mut c_void,
    lp_id_list: *mut c_void,
    lp_class: *const u16,
    hkey_class: *mut c_void,
    dw_hot_key: u32,
    h_icon_or_monitor: *mut c_void,
    h_process: *mut c_void,
}

#[cfg(windows)]
const SEE_MASK_NOASYNC: u32 = 0x0000_0100;
#[cfg(windows)]
const SW_SHOWNORMAL: i32 = 1;

#[cfg(windows)]
#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteExW(p_exec_info: *mut ShellExecuteInfoW) -> i32;
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn GetLastError() -> u32;
    fn CloseHandle(h_object: *mut c_void) -> i32;
}

#[derive(Debug, PartialEq, Eq)]
struct LaunchOptions {
    target: String,
    admin: bool,
    cwd: Option<String>,
    args: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
enum ParseOutcome {
    Run(LaunchOptions),
    Help,
}

#[derive(Debug, Clone)]
struct ShortcutEntry {
    name: String,
    path: PathBuf,
    is_start_menu: bool,
}

fn usage() -> &'static str {
    "Usage: ferris-launch <query_or_path> [--admin] [--cwd <dir>] [--args <str>]"
}

fn parse_args<I, S>(iter: I) -> Result<ParseOutcome, String>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let mut args = iter.into_iter().map(Into::into);
    let mut target: Option<String> = None;
    let mut admin = false;
    let mut cwd: Option<String> = None;
    let mut launch_args: Option<String> = None;
    let mut after_double_dash = false;

    while let Some(arg) = args.next() {
        if !after_double_dash {
            match arg.as_str() {
                "-h" | "--help" => return Ok(ParseOutcome::Help),
                "--admin" => {
                    admin = true;
                    continue;
                }
                "--cwd" => {
                    let val = args
                        .next()
                        .ok_or_else(|| "Missing value for --cwd".to_string())?;
                    cwd = Some(val);
                    continue;
                }
                "--args" => {
                    let val = args
                        .next()
                        .ok_or_else(|| "Missing value for --args".to_string())?;
                    launch_args = Some(val);
                    continue;
                }
                "--" => {
                    after_double_dash = true;
                    continue;
                }
                s if s.starts_with("--cwd=") => {
                    cwd = Some(s["--cwd=".len()..].to_string());
                    continue;
                }
                s if s.starts_with("--args=") => {
                    launch_args = Some(s["--args=".len()..].to_string());
                    continue;
                }
                s if s.starts_with('-') && target.is_none() => {
                    return Err(format!("Unknown option: {s}"));
                }
                _ => {}
            }
        }

        if target.is_none() {
            target = Some(arg);
        } else {
            return Err(format!("Unexpected extra argument: {arg}"));
        }
    }

    let target = target.filter(|s| !s.trim().is_empty()).ok_or_else(|| {
        format!("Missing <query_or_path>\n{}", usage())
    })?;

    Ok(ParseOutcome::Run(LaunchOptions {
        target,
        admin,
        cwd,
        args: launch_args,
    }))
}

/// Returns true if `s` looks like a URI/URL scheme (e.g. `https://`, `ms-settings:`, `steam://`).
/// Requires scheme length >= 2 so Windows drive letters like `C:\...` are never treated as URIs.
fn is_uri(s: &str) -> bool {
    let bytes = s.as_bytes();
    let Some(colon) = bytes.iter().position(|&b| b == b':') else {
        return false;
    };
    if colon < 2 {
        return false;
    }
    if !bytes[0].is_ascii_alphabetic() {
        return false;
    }
    bytes[1..colon]
        .iter()
        .all(|&b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
}

fn is_word_boundary(bytes: &[u8], idx: usize) -> bool {
    if idx == 0 {
        return true;
    }
    matches!(bytes[idx - 1], b' ' | b'-' | b'_' | b'(' | b'[' | b'.' | b'/')
}

/// Scores how well `query` matches `candidate`. Higher is better; `None` means no match.
fn fuzzy_score(candidate: &str, query: &str) -> Option<i32> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return None;
    }
    let c = candidate.to_ascii_lowercase();
    if c.is_empty() {
        return None;
    }

    let len_penalty = (c.len().saturating_sub(q.len())).min(120) as i32;

    if c == q {
        return Some(10_000);
    }
    if c.starts_with(&q) {
        return Some(5_000 - len_penalty);
    }
    if let Some(pos) = c.find(&q) {
        let bonus = if is_word_boundary(c.as_bytes(), pos) {
            1_000
        } else {
            0
        };
        return Some(2_000 + bonus - (pos as i32 * 4) - len_penalty);
    }

    // Subsequence match with consecutive & word-boundary bonuses.
    let cb: Vec<char> = c.chars().collect();
    let qb: Vec<char> = q.chars().collect();
    let c_bytes = c.as_bytes();
    let mut ci = 0usize;
    let mut score = 500i32;
    let mut prev_match: Option<usize> = None;

    for &qc in &qb {
        let mut found = None;
        for i in ci..cb.len() {
            if cb[i] == qc {
                found = Some(i);
                break;
            }
        }
        let idx = found?;
        if let Some(prev) = prev_match {
            if idx == prev + 1 {
                score += 40;
            } else {
                score -= ((idx - prev - 1) as i32 * 3).min(45);
            }
        } else {
            score -= (idx as i32 * 2).min(40);
        }
        if idx < c_bytes.len() && is_word_boundary(c_bytes, idx) {
            score += 25;
        }
        prev_match = Some(idx);
        ci = idx + 1;
    }

    Some(score - len_penalty)
}

fn is_shortcut_ext(path: &Path) -> bool {
    match path.extension().and_then(|e| e.to_str()) {
        Some(ext) => ext.eq_ignore_ascii_case("lnk") || ext.eq_ignore_ascii_case("url"),
        None => false,
    }
}

fn collect_shortcuts(dir: &Path, is_start_menu: bool, depth: usize, out: &mut Vec<ShortcutEntry>) {
    if depth > MAX_SCAN_DEPTH {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_dir() {
            collect_shortcuts(&path, is_start_menu, depth + 1, out);
        } else if ft.is_file() && is_shortcut_ext(&path) {
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                out.push(ShortcutEntry {
                    name: stem.to_string(),
                    path,
                    is_start_menu,
                });
            }
        }
    }
}

fn shortcut_roots() -> Vec<(PathBuf, bool)> {
    let mut roots = Vec::with_capacity(4);

    let program_data = env::var_os("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
    roots.push((
        program_data.join(r"Microsoft\Windows\Start Menu\Programs"),
        true,
    ));

    if let Some(app_data) = env::var_os("APPDATA") {
        roots.push((
            PathBuf::from(app_data).join(r"Microsoft\Windows\Start Menu\Programs"),
            true,
        ));
    }

    if let Some(profile) = env::var_os("USERPROFILE") {
        roots.push((PathBuf::from(profile).join("Desktop"), false));
    }

    let public_dir = env::var_os("PUBLIC")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Users\Public"));
    roots.push((public_dir.join("Desktop"), false));

    roots
}

fn find_best_shortcut(query: &str, roots: &[(PathBuf, bool)]) -> Option<ShortcutEntry> {
    let mut entries = Vec::with_capacity(128);
    for (dir, is_start_menu) in roots {
        collect_shortcuts(dir, *is_start_menu, 0, &mut entries);
    }

    let mut best: Option<(i32, bool, usize, ShortcutEntry)> = None;
    for entry in entries {
        if let Some(score) = fuzzy_score(&entry.name, query) {
            let name_len = entry.name.len();
            let replace = match &best {
                None => true,
                Some((best_score, best_sm, best_len, best_entry)) => {
                    (score, entry.is_start_menu, std::cmp::Reverse(name_len), std::cmp::Reverse(entry.name.as_str()))
                        > (*best_score, *best_sm, std::cmp::Reverse(*best_len), std::cmp::Reverse(best_entry.name.as_str()))
                }
            };
            if replace {
                best = Some((score, entry.is_start_menu, name_len, entry));
            }
        }
    }

    best.map(|(_, _, _, entry)| entry)
}

#[cfg(windows)]
fn to_wide(s: &str) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

#[cfg(windows)]
fn shell_execute(target: &str, admin: bool, cwd: Option<&str>, args: Option<&str>) -> Result<(), u32> {
    let verb_w = if admin { Some(to_wide("runas")) } else { None };
    let file_w = to_wide(target);
    let args_w = args.filter(|s| !s.is_empty()).map(to_wide);
    let cwd_w = cwd.filter(|s| !s.is_empty()).map(to_wide);

    let mut sei = ShellExecuteInfoW {
        cb_size: std::mem::size_of::<ShellExecuteInfoW>() as u32,
        f_mask: SEE_MASK_NOASYNC,
        hwnd: ptr::null_mut(),
        lp_verb: verb_w.as_ref().map_or(ptr::null(), |v| v.as_ptr()),
        lp_file: file_w.as_ptr(),
        lp_parameters: args_w.as_ref().map_or(ptr::null(), |v| v.as_ptr()),
        lp_directory: cwd_w.as_ref().map_or(ptr::null(), |v| v.as_ptr()),
        n_show: SW_SHOWNORMAL,
        h_inst_app: ptr::null_mut(),
        lp_id_list: ptr::null_mut(),
        lp_class: ptr::null(),
        hkey_class: ptr::null_mut(),
        dw_hot_key: 0,
        h_icon_or_monitor: ptr::null_mut(),
        h_process: ptr::null_mut(),
    };

    let ok = unsafe { ShellExecuteExW(&mut sei) };
    if !sei.h_process.is_null() {
        unsafe {
            CloseHandle(sei.h_process);
        }
    }
    if ok == 0 {
        let code = unsafe { GetLastError() };
        return Err(code);
    }
    Ok(())
}

#[cfg(not(windows))]
fn shell_execute(_target: &str, _admin: bool, _cwd: Option<&str>, _args: Option<&str>) -> Result<(), u32> {
    Err(1)
}

fn run() -> i32 {
    let start = Instant::now();
    let opts = match parse_args(env::args().skip(1)) {
        Ok(ParseOutcome::Help) => {
            println!("{}", usage());
            return 0;
        }
        Ok(ParseOutcome::Run(opts)) => opts,
        Err(err) => {
            eprintln!("error: {err}");
            return 2;
        }
    };

    let resolved_target = if Path::new(&opts.target).exists() || is_uri(&opts.target) {
        opts.target.clone()
    } else {
        let roots = shortcut_roots();
        match find_best_shortcut(&opts.target, &roots) {
            Some(entry) => entry.path.to_string_lossy().into_owned(),
            None => {
                eprintln!("error: no matching shortcut found for '{}'", opts.target);
                return 1;
            }
        }
    };

    match shell_execute(
        &resolved_target,
        opts.admin,
        opts.cwd.as_deref(),
        opts.args.as_deref(),
    ) {
        Ok(()) => {
            let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
            let suffix = if opts.admin { " [admin]" } else { "" };
            println!("Launched: {resolved_target}{suffix} ({elapsed_ms:.2} ms)");
            0
        }
        Err(code) => {
            eprintln!("error: ShellExecuteExW failed for '{resolved_target}' (Win32 error {code})");
            1
        }
    }
}

fn main() {
    std::process::exit(run());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_basic_query() {
        let parsed = parse_args(["notepad"]).unwrap();
        assert_eq!(
            parsed,
            ParseOutcome::Run(LaunchOptions {
                target: "notepad".into(),
                admin: false,
                cwd: None,
                args: None,
            })
        );
    }

    #[test]
    fn parse_all_flags_and_equals_form() {
        let parsed = parse_args([
            "--admin",
            "--cwd",
            r"C:\Temp",
            "--args=--flag value",
            "Windows Terminal",
        ])
        .unwrap();
        assert_eq!(
            parsed,
            ParseOutcome::Run(LaunchOptions {
                target: "Windows Terminal".into(),
                admin: true,
                cwd: Some(r"C:\Temp".into()),
                args: Some("--flag value".into()),
            })
        );
    }

    #[test]
    fn parse_help_and_errors() {
        assert_eq!(parse_args(["--help"]).unwrap(), ParseOutcome::Help);
        assert_eq!(parse_args(["-h"]).unwrap(), ParseOutcome::Help);
        assert!(parse_args(Vec::<String>::new()).is_err());
        assert!(parse_args(["--cwd"]).is_err());
        assert!(parse_args(["--args"]).is_err());
        assert!(parse_args(["--unknown", "app"]).is_err());
    }

    #[test]
    fn parse_double_dash_allows_leading_dash_target() {
        let parsed = parse_args(["--", "-weird"]).unwrap();
        assert_eq!(
            parsed,
            ParseOutcome::Run(LaunchOptions {
                target: "-weird".into(),
                admin: false,
                cwd: None,
                args: None,
            })
        );
    }

    #[test]
    fn uri_detection() {
        assert!(is_uri("https://example.com"));
        assert!(is_uri("http://localhost:8080/api"));
        assert!(is_uri("ms-settings:display"));
        assert!(is_uri("steam://rungameid/570"));
        assert!(is_uri("mailto:test@example.com"));
        assert!(is_uri("vscode://file/path"));

        assert!(!is_uri(r"C:\Windows\notepad.exe"));
        assert!(!is_uri("C:/Users/foo"));
        assert!(!is_uri("notepad"));
        assert!(!is_uri(":missing-scheme"));
        assert!(!is_uri("123:bad-start"));
    }

    #[test]
    fn fuzzy_ranking_order() {
        let exact = fuzzy_score("Discord", "discord").unwrap();
        let prefix = fuzzy_score("Discord Canary", "discord").unwrap();
        let word_boundary = fuzzy_score("Open Discord", "discord").unwrap();
        let inner = fuzzy_score("mydiscordapp", "discord").unwrap();
        let subseq = fuzzy_score("Dr. Iscor Ed", "discord").unwrap();

        assert!(exact > prefix);
        assert!(prefix > word_boundary);
        assert!(word_boundary > inner);
        assert!(inner > subseq);
        assert!(fuzzy_score("Notepad", "discord").is_none());
        assert!(fuzzy_score("Notepad", "   ").is_none());
    }

    #[test]
    fn shortcut_scan_finds_best_match() {
        let base = env::temp_dir().join(format!(
            "ferris_launch_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);
        let nested = base.join("Tools");
        fs::create_dir_all(&nested).unwrap();

        fs::write(base.join("Visual Studio Code.lnk"), b"").unwrap();
        fs::write(nested.join("Visual Studio 2022.lnk"), b"").unwrap();
        fs::write(nested.join("ignored.txt"), b"").unwrap();
        fs::write(base.join("Steam Game.url"), b"").unwrap();

        let roots = vec![(base.clone(), true)];
        let best = find_best_shortcut("vsc", &roots).unwrap();
        assert_eq!(best.name, "Visual Studio Code");

        let exact = find_best_shortcut("Steam Game", &roots).unwrap();
        assert_eq!(exact.name, "Steam Game");

        assert!(find_best_shortcut("ignored", &roots).is_none());

        let _ = fs::remove_dir_all(&base);
    }

    #[cfg(all(windows, target_pointer_width = "64"))]
    #[test]
    fn shell_execute_info_size_win64() {
        assert_eq!(std::mem::size_of::<ShellExecuteInfoW>(), 112);
    }

    #[cfg(windows)]
    #[test]
    fn to_wide_null_terminated() {
        let w = to_wide("hi");
        assert_eq!(w, vec![b'h' as u16, b'i' as u16, 0]);
    }
}
