#![cfg_attr(not(test), windows_subsystem = "windows")]
#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::collections::{HashMap, HashSet, VecDeque};
use std::env;
use std::ffi::c_void;
use std::fs;
use std::mem::{size_of, zeroed};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::{mpsc, Mutex, OnceLock};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

// ============================================================================
// Palette — Dark Fluent 2 + Rust Accent (COLORREF = 0x00BBGGRR)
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

const C_BG: u32 = rgb(0x19, 0x19, 0x19); // deep popup / footer base
const C_SURFACE: u32 = rgb(0x20, 0x20, 0x20); // main card / search pill / menu
const C_ELEVATED: u32 = rgb(0x27, 0x27, 0x27); // hover / elevated pill / tile
const C_SELECTED: u32 = rgb(0x2D, 0x2D, 0x2D); // active keyboard/mouse selection
const C_BORDER: u32 = 0x0030_3030; // DWM border & subtle outlines (#303030)
const C_BORDER_STRONG: u32 = rgb(0x3D, 0x3D, 0x3D);
const C_DIVIDER: u32 = rgb(0x2B, 0x2B, 0x2B);
const C_ACCENT: u32 = rgb(0xE0, 0x5A, 0x2B); // Ferris Rust accent
const C_ACCENT_SOFT: u32 = lerp_rgb(C_SURFACE, C_ACCENT, 46);
const C_ACCENT_BORDER: u32 = lerp_rgb(C_BORDER, C_ACCENT, 95);
const C_TEXT: u32 = rgb(0xF3, 0xF3, 0xF3);
const C_TEXT_DIM: u32 = rgb(0xA6, 0xA6, 0xA6);
const C_TEXT_FAINT: u32 = rgb(0x73, 0x73, 0x73);
const C_WHITE: u32 = rgb(0xFF, 0xFF, 0xFF);
const C_SCROLL_THUMB: u32 = rgb(0x42, 0x42, 0x42);

// ============================================================================
// Pure Domain Logic (Zero Win32 dependency — unit tested)
// ============================================================================

const DOTNET_EPOCH_OFFSET_SECS: i64 = 62_135_596_800; // 0001-01-01 to 1970-01-01
const TICKS_PER_SEC: i64 = 10_000_000;
const PIN_COLS: usize = 6;
const MAX_PINS: usize = 18;
const MAX_RECENT: usize = 6;
const MAX_SEARCH_RESULTS: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    App,
    Command,
    Calc,
    Shell,
    Web,
}

#[derive(Debug, Clone)]
pub enum LaunchAction {
    Path(String),
    Exe {
        primary: String,
        fallback: Option<String>,
        args: Option<String>,
    },
    ShellUri(String),
    Lock,
    CopyText(String),
    RunPs(String),
    None,
}

#[derive(Debug, Clone)]
pub struct LaunchItem {
    pub key: String,
    pub title: String,
    pub subtitle: String,
    pub tag: String,
    pub glyph: char,
    pub path: Option<String>,
    pub icon_paths: Vec<String>,
    pub kind: ItemKind,
    pub is_doc: bool,
    pub lower: String,
    pub action: LaunchAction,
}

#[derive(Debug, Clone, Copy)]
pub struct HistEntry {
    pub count: u32,
    pub last_unix: i64,
}

pub fn dotnet_ticks_to_unix(ticks: i64) -> i64 {
    (ticks / TICKS_PER_SEC) - DOTNET_EPOCH_OFFSET_SECS
}

pub fn unix_to_dotnet_ticks(unix_secs: i64) -> i64 {
    unix_secs
        .saturating_add(DOTNET_EPOCH_OFFSET_SECS)
        .saturating_mul(TICKS_PER_SEC)
}

pub fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn rel_time_pl(unix_secs: i64, now_secs: i64) -> String {
    if unix_secs <= 0 || now_secs < unix_secs {
        return "Przed chwilą".to_string();
    }
    let diff = now_secs - unix_secs;
    if diff < 60 {
        "Przed chwilą".to_string()
    } else if diff < 3600 {
        format!("{} min temu", diff / 60)
    } else if diff < 86_400 {
        format!("{} godz. temu", diff / 3600)
    } else if diff < 172_800 {
        "Wczoraj".to_string()
    } else if diff < 604_800 {
        format!("{} dni temu", diff / 86_400)
    } else {
        format!("{} tyg. temu", diff / 604_800)
    }
}

pub fn default_pins() -> Vec<String> {
    vec![
        "cmd:terminal",
        "cmd:explorer",
        "cmd:yazi",
        "cmd:settings",
        "cmd:taskmgr",
        "cmd:powershell",
        "cmd:calc",
        "cmd:control",
        "cmd:notepad",
    ]
    .into_iter()
    .map(String::from)
    .collect()
}

pub fn parse_pins(content: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for line in content.lines() {
        let trimmed = line.trim().trim_start_matches('\u{FEFF}');
        if trimmed.is_empty() {
            continue;
        }
        let low = trimmed.to_lowercase();
        if seen.insert(low) {
            out.push(trimmed.to_string());
        }
    }
    out
}

pub fn format_pins(pins: &[String]) -> String {
    let mut out = String::new();
    for p in pins {
        out.push_str(p);
        out.push_str("\r\n");
    }
    out
}

pub fn parse_history(content: &str) -> HashMap<String, HistEntry> {
    let mut map = HashMap::new();
    for raw in content.lines() {
        let line = raw.trim().trim_start_matches('\u{FEFF}');
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() < 2 {
            continue;
        }
        let Ok(count) = parts[0].trim().parse::<u32>() else {
            continue;
        };
        let key = parts[parts.len() - 1].trim();
        if key.is_empty() {
            continue;
        }
        let last_unix = if parts.len() >= 3 {
            parts[1]
                .trim()
                .parse::<i64>()
                .ok()
                .filter(|&t| t > 0)
                .map(dotnet_ticks_to_unix)
                .unwrap_or(0)
        } else {
            0
        };
        map.insert(key.to_lowercase(), HistEntry { count, last_unix });
    }
    map
}

/// Also keep canonical keys in a separate map or store key inside entry if needed.
#[derive(Debug, Clone)]
pub struct HistRecord {
    pub key: String,
    pub count: u32,
    pub last_unix: i64,
}

pub fn parse_history_records(content: &str) -> Vec<HistRecord> {
    let mut by_low: HashMap<String, HistRecord> = HashMap::new();
    for raw in content.lines() {
        let line = raw.trim().trim_start_matches('\u{FEFF}');
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() < 2 {
            continue;
        }
        let Ok(count) = parts[0].trim().parse::<u32>() else {
            continue;
        };
        let key = parts[parts.len() - 1].trim();
        if key.is_empty() {
            continue;
        }
        let last_unix = if parts.len() >= 3 {
            parts[1]
                .trim()
                .parse::<i64>()
                .ok()
                .filter(|&t| t > 0)
                .map(dotnet_ticks_to_unix)
                .unwrap_or(0)
        } else {
            0
        };
        by_low.insert(
            key.to_lowercase(),
            HistRecord {
                key: key.to_string(),
                count,
                last_unix,
            },
        );
    }
    let mut v: Vec<HistRecord> = by_low.into_values().collect();
    v.sort_by(|a, b| b.last_unix.cmp(&a.last_unix));
    v
}

pub fn format_history_records(records: &[HistRecord]) -> String {
    let mut sorted: Vec<&HistRecord> = records.iter().collect();
    sorted.sort_by(|a, b| b.last_unix.cmp(&a.last_unix));
    let mut out = String::new();
    for r in sorted.into_iter().take(300) {
        let ticks = if r.last_unix > 0 {
            unix_to_dotnet_ticks(r.last_unix)
        } else {
            0
        };
        out.push_str(&format!("{}\t{}\t{}\r\n", r.count, ticks, r.key));
    }
    out
}

pub fn is_excluded_shortcut(name: &str) -> bool {
    let low = name.to_lowercase();
    low.is_empty()
        || low == "desktop"
        || low.contains("uninstall")
        || low.contains("odinstaluj")
        || low.contains("readme")
}

pub fn is_excluded_recent(name: &str) -> bool {
    name.is_empty()
        || name.starts_with('{')
        || name.starts_with("ms-")
        || name.starts_with("http")
        || name.contains("---")
}

pub fn score_query(name_lower: &str, query_lower: &str) -> i32 {
    if name_lower.is_empty() || query_lower.is_empty() {
        return -1;
    }
    if name_lower == query_lower {
        return 1000;
    }
    if name_lower.starts_with(query_lower) {
        let nlen = name_lower.chars().count();
        let qlen = query_lower.chars().count();
        return 850 - nlen.saturating_sub(qlen).min(50) as i32;
    }
    let words: Vec<&str> = name_lower
        .split(|c: char| matches!(c, ' ' | '-' | '_' | '.' | '(' | ')'))
        .filter(|w| !w.is_empty())
        .collect();
    for w in &words {
        if w.starts_with(query_lower) {
            return 650 - name_lower.chars().count().min(50) as i32;
        }
    }
    if words.len() > 1 {
        let initials: String = words.iter().filter_map(|w| w.chars().next()).collect();
        if initials.starts_with(query_lower) {
            return 560;
        }
    }
    if let Some(byte_idx) = name_lower.find(query_lower) {
        let char_idx = name_lower[..byte_idx].chars().count();
        return 450 - char_idx.min(50) as i32;
    }
    let Some(first_q) = query_lower.chars().next() else {
        return -1;
    };
    if !words.iter().any(|w| w.chars().next() == Some(first_q)) {
        return -1;
    }
    let qchars: Vec<char> = query_lower.chars().collect();
    let mut qi = 0usize;
    let mut gaps = 0i32;
    let mut last: Option<i32> = None;
    for (i, ch) in name_lower.chars().enumerate() {
        if qi < qchars.len() && ch == qchars[qi] {
            if let Some(prev) = last {
                gaps += i as i32 - prev - 1;
            }
            last = Some(i as i32);
            qi += 1;
        }
    }
    if qi == qchars.len() {
        200 - (gaps * 4).min(150)
    } else {
        -1
    }
}

pub fn looks_like_math(q: &str) -> bool {
    let trimmed = q.trim();
    if trimmed.chars().count() < 2 {
        return false;
    }
    let mut has_digit = false;
    let mut has_op = false;
    for c in trimmed.chars() {
        if c.is_ascii_digit() {
            has_digit = true;
        } else if matches!(c, '+' | '-' | '*' | '/' | '%' | '^' | '×' | '÷') {
            has_op = true;
        } else if !(c.is_whitespace() || matches!(c, '.' | ',' | '(' | ')')) {
            return false;
        }
    }
    has_digit && has_op
}

pub fn eval_math(expr: &str) -> Option<f64> {
    let normalized = expr
        .replace(',', ".")
        .replace('×', "*")
        .replace('÷', "/")
        .replace("**", "^");
    let chars: Vec<char> = normalized.chars().collect();
    let mut p = MathParser { s: &chars, pos: 0 };
    let val = p.parse_expr()?;
    p.skip_ws();
    if p.pos == p.s.len() && val.is_finite() {
        Some(val)
    } else {
        None
    }
}

struct MathParser<'a> {
    s: &'a [char],
    pos: usize,
}

impl<'a> MathParser<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.s.len() && self.s[self.pos].is_whitespace() {
            self.pos += 1;
        }
    }

    fn eat(&mut self, c: char) -> bool {
        self.skip_ws();
        if self.pos < self.s.len() && self.s[self.pos] == c {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn parse_expr(&mut self) -> Option<f64> {
        let mut v = self.parse_term()?;
        loop {
            if self.eat('+') {
                v += self.parse_term()?;
            } else if self.eat('-') {
                v -= self.parse_term()?;
            } else {
                return Some(v);
            }
        }
    }

    fn parse_term(&mut self) -> Option<f64> {
        let mut v = self.parse_power()?;
        loop {
            if self.eat('*') {
                v *= self.parse_power()?;
            } else if self.eat('/') {
                let d = self.parse_power()?;
                if d == 0.0 {
                    return None;
                }
                v /= d;
            } else if self.eat('%') {
                let d = self.parse_power()?;
                if d == 0.0 {
                    return None;
                }
                v %= d;
            } else {
                return Some(v);
            }
        }
    }

    fn parse_power(&mut self) -> Option<f64> {
        let base = self.parse_unary()?;
        if self.eat('^') {
            let exp = self.parse_power()?;
            Some(base.powf(exp))
        } else {
            Some(base)
        }
    }

    fn parse_unary(&mut self) -> Option<f64> {
        if self.eat('-') {
            Some(-self.parse_unary()?)
        } else if self.eat('+') {
            self.parse_unary()
        } else {
            self.parse_primary()
        }
    }

    fn parse_primary(&mut self) -> Option<f64> {
        self.skip_ws();
        if self.eat('(') {
            let v = self.parse_expr()?;
            if !self.eat(')') {
                return None;
            }
            return Some(v);
        }
        if self.pos >= self.s.len() {
            return None;
        }
        let start = self.pos;
        let ch = self.s[self.pos];
        if ch.is_ascii_digit() || ch == '.' {
            while self.pos < self.s.len()
                && (self.s[self.pos].is_ascii_digit() || self.s[self.pos] == '.')
            {
                self.pos += 1;
            }
            if self.pos + 1 < self.s.len()
                && (self.s[self.pos] == 'e' || self.s[self.pos] == 'E')
                && (self.s[self.pos + 1].is_ascii_digit()
                    || self.s[self.pos + 1] == '-'
                    || self.s[self.pos + 1] == '+')
            {
                self.pos += 2;
                while self.pos < self.s.len() && self.s[self.pos].is_ascii_digit() {
                    self.pos += 1;
                }
            }
            let num: String = self.s[start..self.pos].iter().collect();
            return num.parse::<f64>().ok();
        }
        while self.pos < self.s.len() && self.s[self.pos].is_ascii_alphabetic() {
            self.pos += 1;
        }
        if self.pos == start {
            return None;
        }
        let id: String = self.s[start..self.pos]
            .iter()
            .collect::<String>()
            .to_lowercase();
        match id.as_str() {
            "pi" => return Some(std::f64::consts::PI),
            "e" => return Some(std::f64::consts::E),
            _ => {}
        }
        if !self.eat('(') {
            return None;
        }
        let a = self.parse_expr()?;
        if !self.eat(')') {
            return None;
        }
        match id.as_str() {
            "sqrt" => Some(a.sqrt()),
            "sin" => Some(a.sin()),
            "cos" => Some(a.cos()),
            "tan" => Some(a.tan()),
            "abs" => Some(a.abs()),
            "ln" => Some(a.ln()),
            "log" => Some(a.log10()),
            "exp" => Some(a.exp()),
            "round" => Some(a.round()),
            "floor" => Some(a.floor()),
            "ceil" => Some(a.ceil()),
            _ => None,
        }
    }
}

pub fn format_math(v: f64) -> String {
    if (v - v.round()).abs() < 1e-12 && v.abs() < 1e15 {
        let r = v.round() as i64;
        if r == 0 {
            return "0".to_string();
        }
        let neg = r < 0;
        let digits = r.unsigned_abs().to_string();
        let mut grouped = String::with_capacity(digits.len() + digits.len() / 3 + 1);
        if neg {
            grouped.push('-');
        }
        for (i, ch) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i) % 3 == 0 {
                grouped.push(' ');
            }
            grouped.push(ch);
        }
        grouped
    } else {
        let s = format!("{:.10}", v);
        let s = s.trim_end_matches('0').trim_end_matches('.');
        if s == "-0" {
            "0".to_string()
        } else {
            s.to_string()
        }
    }
}

pub fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else if b == b' ' {
            out.push('+');
        } else {
            out.push('%');
            out.push_str(&format!("{:02X}", b));
        }
    }
    out
}

pub fn first_letter_group(title: &str) -> String {
    match title.chars().next() {
        Some(c) if c.is_alphabetic() => c.to_uppercase().collect(),
        _ => "#".to_string(),
    }
}

pub fn resolve_ferris_dir() -> PathBuf {
    if let Some(up) = env::var_os("USERPROFILE") {
        let p = PathBuf::from(up).join(".config").join("ferris-bar");
        if p.is_dir() {
            return p;
        }
    }
    env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn find_ferris_bin(cfg_dir: &Path, name: &str) -> String {
    let c1 = cfg_dir.join(name);
    if c1.is_file() {
        return c1.to_string_lossy().into_owned();
    }
    if let Some(exe_dir) = env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
        let c2 = exe_dir.join(name);
        if c2.is_file() {
            return c2.to_string_lossy().into_owned();
        }
    }
    c1.to_string_lossy().into_owned()
}

pub fn build_terminal_icon_paths() -> Vec<String> {
    // wt.exe in WindowsApps is an app-execution alias where SHGetFileInfoW returns
    // a generic white exe icon; fall back directly to real system terminal binaries.
    vec![
        r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe".to_string(),
        r"C:\Windows\System32\cmd.exe".to_string(),
    ]
}

pub fn resolve_item_file_path(it: &LaunchItem) -> Option<String> {
    if let Some(p) = &it.path {
        if !p.is_empty() {
            return Some(p.clone());
        }
    }
    match &it.action {
        LaunchAction::Exe { primary, .. } if Path::new(primary).is_file() => {
            Some(primary.clone())
        }
        LaunchAction::ShellUri(uri) if Path::new(uri).is_file() => Some(uri.clone()),
        _ => None,
    }
}

pub fn build_commands(cfg_dir: &Path) -> Vec<LaunchItem> {
    let ferris_sh = find_ferris_bin(cfg_dir, "ferris-sh.exe");
    let ferris_files = find_ferris_bin(cfg_dir, "ferris-files.exe");
    let ferris_settings = find_ferris_bin(cfg_dir, "ferris-settings.exe");
    let ferris_taskmgr = find_ferris_bin(cfg_dir, "ferris-taskmgr.exe");

    let mk = |id: &str,
              title: &str,
              sub: &str,
              alias: &str,
              glyph: char,
              icon_paths: Vec<String>,
              action: LaunchAction| LaunchItem {
        key: format!("cmd:{id}"),
        title: title.to_string(),
        subtitle: sub.to_string(),
        tag: "Polecenie".to_string(),
        glyph,
        path: None,
        icon_paths,
        kind: ItemKind::Command,
        is_doc: false,
        lower: format!("{title} {alias}").to_lowercase(),
        action,
    };

    vec![
        mk(
            "terminal",
            "Terminal",
            "Ferris Shell",
            "wt console terminal shell ferris-sh",
            '\u{E756}',
            build_terminal_icon_paths(),
            LaunchAction::Exe {
                primary: ferris_sh,
                fallback: Some("wt.exe".to_string()),
                args: None,
            },
        ),
        mk(
            "explorer",
            "Eksplorator",
            "Ferris Files",
            "pliki eksplorator explorer files ferris-files",
            '\u{EC50}',
            vec![r"C:\Windows\explorer.exe".to_string()],
            LaunchAction::Exe {
                primary: ferris_files,
                fallback: Some("explorer.exe".to_string()),
                args: None,
            },
        ),
        mk(
            "yazi",
            "Yazi",
            "Terminalowy menedżer plików",
            "files yazi",
            '\u{E8B7}',
            vec![
                r"C:\Windows\System32\cmd.exe".to_string(),
                r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe".to_string(),
            ],
            LaunchAction::Exe {
                primary: "wt.exe".to_string(),
                fallback: Some("cmd.exe".to_string()),
                args: Some("yazi".to_string()),
            },
        ),
        mk(
            "settings",
            "Ustawienia",
            "Ustawienia FerrisShell",
            "settings ustawienia ferris-settings",
            '\u{E713}',
            vec![
                r"C:\Windows\ImmersiveControlPanel\SystemSettings.exe".to_string(),
                r"C:\Windows\System32\control.exe".to_string(),
            ],
            LaunchAction::Exe {
                primary: ferris_settings,
                fallback: Some("ms-settings:".to_string()),
                args: None,
            },
        ),
        mk(
            "taskmgr",
            "Menedżer zadań",
            "Procesy i wydajność",
            "task manager taskmgr menedzer zadan ferris-taskmgr",
            '\u{E9D9}',
            vec![r"C:\Windows\System32\taskmgr.exe".to_string()],
            LaunchAction::Exe {
                primary: ferris_taskmgr,
                fallback: Some("taskmgr.exe".to_string()),
                args: None,
            },
        ),
        mk(
            "powershell",
            "PowerShell",
            "Windows PowerShell",
            "pwsh shell powershell",
            '\u{E756}',
            vec![r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe".to_string()],
            LaunchAction::ShellUri("powershell.exe".to_string()),
        ),
        mk(
            "calc",
            "Kalkulator",
            "Windows Calculator",
            "calculator calc kalkulator",
            '\u{E8EF}',
            vec![r"C:\Windows\System32\calc.exe".to_string()],
            LaunchAction::ShellUri("calc.exe".to_string()),
        ),
        mk(
            "control",
            "Panel sterowania",
            "Klasyczny panel sterowania",
            "control panel sterowania",
            '\u{E8A7}',
            vec![r"C:\Windows\System32\control.exe".to_string()],
            LaunchAction::ShellUri("control.exe".to_string()),
        ),
        mk(
            "notepad",
            "Notatnik",
            "Edytor tekstu",
            "notepad notatnik",
            '\u{E70F}',
            vec![r"C:\Windows\System32\notepad.exe".to_string()],
            LaunchAction::ShellUri("notepad.exe".to_string()),
        ),
        mk(
            "lock",
            "Zablokuj",
            "Zablokuj komputer",
            "lock zablokuj",
            '\u{E72E}',
            Vec::new(),
            LaunchAction::Lock,
        ),
    ]
}

pub fn build_settings_items() -> Vec<LaunchItem> {
    let entries = [
        ("network", "Sieć i Internet", "wifi network ethernet siec", '\u{E774}'),
        ("bluetooth", "Bluetooth i urządzenia", "devices urzadzenia", '\u{E702}'),
        ("display", "Ekran", "display monitor resolution", '\u{E7F4}'),
        ("sound", "Dźwięk", "sound audio volume dzwiek", '\u{E767}'),
        ("personalization", "Personalizacja", "theme wallpaper motyw", '\u{E771}'),
        ("appsfeatures", "Aplikacje i funkcje", "apps uninstall", '\u{E71D}'),
        ("windowsupdate", "Windows Update", "update aktualizacje", '\u{E895}'),
        ("powersleep", "Zasilanie i bateria", "power battery sleep zasilanie", '\u{E83F}'),
    ];
    entries
        .into_iter()
        .map(|(slug, title, alias, glyph)| LaunchItem {
            key: format!("cmd:set-{slug}"),
            title: title.to_string(),
            subtitle: "Ustawienia".to_string(),
            tag: "Ustawienia".to_string(),
            glyph,
            path: None,
            icon_paths: vec![r"C:\Windows\ImmersiveControlPanel\SystemSettings.exe".to_string()],
            kind: ItemKind::Command,
            is_doc: false,
            lower: format!("{title} {alias}").to_lowercase(),
            action: LaunchAction::ShellUri(format!("ms-settings:{slug}")),
        })
        .collect()
}

pub fn build_search_results(
    query: &str,
    commands: &[LaunchItem],
    settings: &[LaunchItem],
    index: &[LaunchItem],
    hist_counts: &HashMap<String, u32>,
) -> Vec<LaunchItem> {
    let q = query.trim();
    if q.is_empty() {
        return Vec::new();
    }
    if let Some(rest) = q.strip_prefix('>') {
        let cmd = rest.trim();
        return vec![LaunchItem {
            key: "shell".to_string(),
            title: if cmd.is_empty() {
                "Wpisz polecenie…".to_string()
            } else {
                cmd.to_string()
            },
            subtitle: "Uruchom w PowerShell  ·  ↵ otwórz".to_string(),
            tag: "Powłoka".to_string(),
            glyph: '\u{E756}',
            path: None,
            icon_paths: Vec::new(),
            kind: ItemKind::Shell,
            is_doc: false,
            lower: String::new(),
            action: if cmd.is_empty() {
                LaunchAction::None
            } else {
                LaunchAction::RunPs(cmd.to_string())
            },
        }];
    }
    if let Some(rest) = q.strip_prefix('?') {
        let term = rest.trim();
        if term.is_empty() {
            return Vec::new();
        }
        return vec![make_web_item(term)];
    }

    let mut out = Vec::new();
    let explicit_math = q.strip_prefix('=');
    let math_expr = explicit_math.or_else(|| looks_like_math(q).then_some(q));
    if let Some(expr) = math_expr {
        let trimmed = expr.trim();
        let val = if trimmed.is_empty() {
            None
        } else {
            eval_math(trimmed)
        };
        let (title, subtitle, action) = match val {
            Some(v) => {
                let txt = format_math(v);
                let raw = txt.replace(' ', "");
                (
                    format!("= {txt}"),
                    format!("{trimmed}   ·   ↵ kopiuj wynik"),
                    LaunchAction::CopyText(raw),
                )
            }
            None => (
                if trimmed.is_empty() {
                    "Wpisz wyrażenie…"
                } else {
                    "…"
                }
                .to_string(),
                "sqrt sin cos tan ln log abs ^ % pi e".to_string(),
                LaunchAction::None,
            ),
        };
        out.push(LaunchItem {
            key: "calc".to_string(),
            title,
            subtitle,
            tag: "Matematyka".to_string(),
            glyph: '\u{E8EF}',
            path: None,
            icon_paths: Vec::new(),
            kind: ItemKind::Calc,
            is_doc: false,
            lower: String::new(),
            action,
        });
    }

    if explicit_math.is_none() {
        let lq = q.to_lowercase();
        let mut scored: Vec<(i32, usize, &LaunchItem)> = Vec::new();
        for item in commands.iter().chain(settings.iter()).chain(index.iter()) {
            let s = score_query(&item.lower, &lq);
            if s >= 0 {
                let h = hist_counts
                    .get(&item.key.to_lowercase())
                    .copied()
                    .unwrap_or(0);
                let bonus = (h.saturating_mul(15)).min(150) as i32
                    + if item.kind == ItemKind::Command { 5 } else { 0 }
                    - if item.is_doc { 40 } else { 0 };
                scored.push((s + bonus, item.title.len(), item));
            }
        }
        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        for (_, _, it) in scored.into_iter().take(MAX_SEARCH_RESULTS) {
            out.push(it.clone());
        }
        if math_expr.is_none() {
            out.push(make_web_item(q));
        }
    }
    out
}

fn make_web_item(term: &str) -> LaunchItem {
    LaunchItem {
        key: "web".to_string(),
        title: format!("Szukaj w sieci: \"{term}\""),
        subtitle: "Domyślna przeglądarka".to_string(),
        tag: "Internet".to_string(),
        glyph: '\u{E774}',
        path: None,
        icon_paths: Vec::new(),
        kind: ItemKind::Web,
        is_doc: false,
        lower: String::new(),
        action: LaunchAction::ShellUri(format!(
            "https://www.google.com/search?q={}",
            url_encode(term)
        )),
    }
}

// ============================================================================
// Start Menu Shortcut Scanner (Pure std::fs, runs on background thread)
// ============================================================================

fn scan_start_menu() -> Vec<LaunchItem> {
    let mut roots: Vec<(PathBuf, &str, usize)> = Vec::new();
    if let Some(appdata) = env::var_os("APPDATA") {
        roots.push((
            PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs"),
            "Menu Start",
            6,
        ));
    }
    if let Some(progdata) = env::var_os("ProgramData") {
        roots.push((
            PathBuf::from(progdata).join(r"Microsoft\Windows\Start Menu\Programs"),
            "Menu Start",
            6,
        ));
    }
    if let Some(up) = env::var_os("USERPROFILE") {
        roots.push((PathBuf::from(up).join("Desktop"), "Pulpit", 0));
    }
    if let Some(pubdir) = env::var_os("PUBLIC") {
        roots.push((PathBuf::from(pubdir).join("Desktop"), "Pulpit", 0));
    }

    let mut seen: HashSet<String> = HashSet::new();
    let mut items: Vec<LaunchItem> = Vec::new();
    for (root, label, max_depth) in &roots {
        if root.is_dir() {
            walk_dir(root, root, label, *max_depth, &mut seen, &mut items);
        }
    }
    items.sort_by(|a, b| a.lower.cmp(&b.lower));

    // Recent documents from Windows Recent folder
    if let Some(appdata) = env::var_os("APPDATA") {
        let recent_dir = PathBuf::from(appdata).join(r"Microsoft\Windows\Recent");
        if let Ok(rd) = fs::read_dir(&recent_dir) {
            let mut rec_files: Vec<(i64, PathBuf, String)> = Vec::new();
            for entry in rd.flatten() {
                let p = entry.path();
                let is_lnk = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("lnk"))
                    .unwrap_or(false);
                if !is_lnk {
                    continue;
                }
                let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                if is_excluded_recent(stem) {
                    continue;
                }
                let stem_owned = stem.to_string();
                let mtime = entry
                    .metadata()
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0);
                rec_files.push((mtime, p, stem_owned));
            }
            rec_files.sort_by(|a, b| b.0.cmp(&a.0));
            let now = now_unix_secs();
            for (mtime, p, stem) in rec_files.into_iter().take(60) {
                let full = p.to_string_lossy().into_owned();
                items.push(LaunchItem {
                    key: full.clone(),
                    title: stem.clone(),
                    subtitle: rel_time_pl(mtime, now),
                    tag: "Dokument".to_string(),
                    glyph: '\u{E8A5}',
                    path: Some(full.clone()),
                    icon_paths: vec![full.clone()],
                    kind: ItemKind::App,
                    is_doc: true,
                    lower: stem.to_lowercase(),
                    action: LaunchAction::Path(full),
                });
            }
        }
    }

    items
}

fn walk_dir(
    root: &Path,
    dir: &Path,
    label: &str,
    depth: usize,
    seen: &mut HashSet<String>,
    out: &mut Vec<LaunchItem>,
) {
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    let mut subdirs = Vec::new();
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if depth > 0 {
                subdirs.push(p);
            }
            continue;
        }
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_lowercase())
            .unwrap_or_default();
        if !matches!(ext.as_str(), "lnk" | "url" | "appref-ms" | "exe") {
            continue;
        }
        let Some(name) = p.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if is_excluded_shortcut(name) {
            continue;
        }
        let low = name.to_lowercase();
        if !seen.insert(low.clone()) {
            continue;
        }
        let rel = p
            .parent()
            .and_then(|par| par.strip_prefix(root).ok())
            .map(|r| r.to_string_lossy().replace('\\', " › "))
            .unwrap_or_default();
        let subtitle = if rel.is_empty() {
            label.to_string()
        } else {
            format!("{label} › {rel}")
        };
        let full = p.to_string_lossy().into_owned();
        out.push(LaunchItem {
            key: full.clone(),
            title: name.to_string(),
            subtitle,
            tag: "Aplikacja".to_string(),
            glyph: '\u{E71D}',
            path: Some(full.clone()),
            icon_paths: vec![full.clone()],
            kind: ItemKind::App,
            is_doc: false,
            lower: low,
            action: LaunchAction::Path(full),
        });
    }
    for d in subdirs {
        walk_dir(root, &d, label, depth - 1, seen, out);
    }
}

// ============================================================================
// Win32 FFI Bindings (Zero external crates)
// ============================================================================

type HWND = *mut c_void;
type HDC = *mut c_void;
type HBITMAP = *mut c_void;
type HBRUSH = *mut c_void;
type HPEN = *mut c_void;
type HFONT = *mut c_void;
type HICON = *mut c_void;
type HCURSOR = *mut c_void;
type HINSTANCE = *mut c_void;
type HGDIOBJ = *mut c_void;
type HMONITOR = *mut c_void;
type HANDLE = *mut c_void;
type HGLOBAL = *mut c_void;
type LRESULT = isize;
type WPARAM = usize;
type LPARAM = isize;
type BOOL = i32;
type DWORD = u32;
type UINT = u32;
type WNDPROC = Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>;

const CS_HREDRAW: u32 = 0x0002;
const CS_VREDRAW: u32 = 0x0001;
const CS_DROPSHADOW: u32 = 0x0002_0000;

const WS_POPUP: u32 = 0x8000_0000;
const WS_CLIPCHILDREN: u32 = 0x0200_0000;
const WS_CLIPSIBLINGS: u32 = 0x0400_0000;
const WS_EX_TOPMOST: u32 = 0x0000_0008;
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;

const SW_SHOW: i32 = 5;
const SW_HIDE: i32 = 0;

const WM_CREATE: u32 = 0x0001;
const WM_DESTROY: u32 = 0x0002;
const WM_SIZE: u32 = 0x0005;
const WM_ACTIVATE: u32 = 0x0006;
const WM_PAINT: u32 = 0x000F;
const WM_CLOSE: u32 = 0x0010;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_KEYDOWN: u32 = 0x0100;
const WM_CHAR: u32 = 0x0102;
const WM_TIMER: u32 = 0x0113;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_MOUSEWHEEL: u32 = 0x020A;
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_APP_INDEX: u32 = 0x8001;
const WM_APP_ICON: u32 = 0x8002;

const WA_INACTIVE: usize = 0;

const VK_BACK: usize = 0x08;
const VK_TAB: usize = 0x09;
const VK_RETURN: usize = 0x0D;
const VK_SHIFT: i32 = 0x10;
const VK_CONTROL: i32 = 0x11;
const VK_ESCAPE: usize = 0x1B;
const VK_PRIOR: usize = 0x21;
const VK_NEXT: usize = 0x22;
const VK_LEFT: usize = 0x25;
const VK_UP: usize = 0x26;
const VK_RIGHT: usize = 0x27;
const VK_DOWN: usize = 0x28;
const VK_A: usize = 0x41;
const VK_P: usize = 0x50;
const VK_V: usize = 0x56;

const TRANSPARENT: i32 = 1;
const FW_NORMAL: i32 = 400;
const FW_MEDIUM: i32 = 500;
const FW_SEMIBOLD: i32 = 600;
const DEFAULT_CHARSET: u32 = 1;
const OUT_DEFAULT_PRECIS: u32 = 0;
const CLIP_DEFAULT_PRECIS: u32 = 0;
const CLEARTYPE_QUALITY: u32 = 5;
const DEFAULT_PITCH: u32 = 0;
const PS_SOLID: i32 = 0;
const NULL_PEN: i32 = 8;
const SRCCOPY: u32 = 0x00CC_0020;

const DT_LEFT: u32 = 0x0000;
const DT_CENTER: u32 = 0x0001;
const DT_RIGHT: u32 = 0x0002;
const DT_VCENTER: u32 = 0x0004;
const DT_WORDBREAK: u32 = 0x0010;
const DT_SINGLELINE: u32 = 0x0020;
const DT_NOPREFIX: u32 = 0x0800;
const DT_END_ELLIPSIS: u32 = 0x8000;

const DI_NORMAL: u32 = 0x0003;
const SHGFI_ICON: u32 = 0x0000_0100;
const SHGFI_LARGEICON: u32 = 0x0000_0000;
const MONITOR_DEFAULTTONEAREST: u32 = 2;
const TME_LEAVE: u32 = 0x0000_0002;

const IDC_ARROW: *const u16 = 32512 as *const u16;
const IDC_HAND: *const u16 = 32649 as *const u16;
const IDC_IBEAM: *const u16 = 32513 as *const u16;

const GWLP_USERDATA: i32 = -21;
const CF_UNICODETEXT: u32 = 13;
const GMEM_MOVEABLE: u32 = 0x0002;

const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
const DWMWA_BORDER_COLOR: u32 = 34;
const DWMWCP_ROUND: u32 = 2;

const COINIT_APARTMENTTHREADED: u32 = 0x2;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_SHOWWINDOW: u32 = 0x0040;
const SW_HIDE_EXEC: i32 = 0;
const SW_SHOWNORMAL: i32 = 1;

const TIMER_CARET: usize = 1;
const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: isize = -4;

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
struct MONITORINFO {
    cbSize: u32,
    rcMonitor: RECT,
    rcWork: RECT,
    dwFlags: u32,
}

#[repr(C)]
struct WNDCLASSEXW {
    cbSize: u32,
    style: u32,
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
struct MSG {
    hwnd: HWND,
    message: u32,
    wParam: WPARAM,
    lParam: LPARAM,
    time: u32,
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
    cbSize: u32,
    dwFlags: u32,
    hwndTrack: HWND,
    dwHoverTime: u32,
}

#[repr(C)]
struct SHFILEINFOW {
    hIcon: HICON,
    iIcon: i32,
    dwAttributes: u32,
    szDisplayName: [u16; 260],
    szTypeName: [u16; 80],
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lpModuleName: *const u16) -> HINSTANCE;
    fn GetTickCount64() -> u64;
    fn GlobalAlloc(uFlags: u32, dwBytes: usize) -> HGLOBAL;
    fn GlobalLock(hMem: HGLOBAL) -> *mut c_void;
    fn GlobalUnlock(hMem: HGLOBAL) -> BOOL;
    fn GlobalFree(hMem: HGLOBAL) -> HGLOBAL;
    fn GlobalSize(hMem: HGLOBAL) -> usize;
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> u16;
    fn CreateWindowExW(
        dwExStyle: u32,
        lpClassName: *const u16,
        lpWindowName: *const u16,
        dwStyle: u32,
        X: i32,
        Y: i32,
        nWidth: i32,
        nHeight: i32,
        hWndParent: HWND,
        hMenu: *mut c_void,
        hInstance: HINSTANCE,
        lpParam: *mut c_void,
    ) -> HWND;
    fn DefWindowProcW(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT;
    fn DestroyWindow(hwnd: HWND) -> BOOL;
    fn ShowWindow(hwnd: HWND, nCmdShow: i32) -> BOOL;
    fn UpdateWindow(hwnd: HWND) -> BOOL;
    fn SetForegroundWindow(hwnd: HWND) -> BOOL;
    fn SetFocus(hwnd: HWND) -> HWND;
    fn FindWindowW(lpClassName: *const u16, lpWindowName: *const u16) -> HWND;
    fn PostMessageW(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> BOOL;
    fn PostQuitMessage(nExitCode: i32);
    fn GetMessageW(lpMsg: *mut MSG, hwnd: HWND, min: u32, max: u32) -> BOOL;
    fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    fn BeginPaint(hwnd: HWND, lpPaint: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hwnd: HWND, lpPaint: *const PAINTSTRUCT) -> BOOL;
    fn InvalidateRect(hwnd: HWND, lpRect: *const RECT, bErase: BOOL) -> BOOL;
    fn GetClientRect(hwnd: HWND, lpRect: *mut RECT) -> BOOL;
    fn GetCursorPos(lpPoint: *mut POINT) -> BOOL;
    fn MonitorFromPoint(pt: POINT, dwFlags: u32) -> HMONITOR;
    fn GetMonitorInfoW(hMonitor: HMONITOR, lpmi: *mut MONITORINFO) -> BOOL;
    fn GetDpiForWindow(hwnd: HWND) -> u32;
    fn SetProcessDpiAwarenessContext(value: isize) -> BOOL;
    fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: *const u16) -> HCURSOR;
    fn SetCursor(hCursor: HCURSOR) -> HCURSOR;
    fn TrackMouseEvent(lpEventTrack: *mut TRACKMOUSEEVENT) -> BOOL;
    fn SetTimer(hwnd: HWND, nIDEvent: usize, uElapse: u32, lpTimerFunc: *const c_void) -> usize;
    fn KillTimer(hwnd: HWND, uIDEvent: usize) -> BOOL;
    fn GetKeyState(nVirtKey: i32) -> i16;
    fn GetWindowLongPtrW(hwnd: HWND, nIndex: i32) -> isize;
    fn SetWindowLongPtrW(hwnd: HWND, nIndex: i32, dwNewLong: isize) -> isize;
    fn SetWindowPos(hwnd: HWND, after: HWND, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> BOOL;
    fn DrawTextW(hdc: HDC, text: *const u16, count: i32, rect: *mut RECT, format: u32) -> i32;
    fn FillRect(hdc: HDC, lprc: *const RECT, hbr: HBRUSH) -> i32;
    fn DrawIconEx(
        hdc: HDC,
        xLeft: i32,
        yTop: i32,
        hIcon: HICON,
        cxWidth: i32,
        cyWidth: i32,
        istepIfAniCur: u32,
        hbrFlickerFreeDraw: HBRUSH,
        diFlags: u32,
    ) -> BOOL;
    fn DestroyIcon(hIcon: HICON) -> BOOL;
    fn PrivateExtractIconsW(
        szFileName: *const u16,
        nIconIndex: i32,
        cxIcon: i32,
        cyIcon: i32,
        phicon: *mut HICON,
        piconid: *mut u32,
        nIcons: u32,
        flags: u32,
    ) -> u32;
    fn OpenClipboard(hwndNewOwner: HWND) -> BOOL;
    fn CloseClipboard() -> BOOL;
    fn EmptyClipboard() -> BOOL;
    fn SetClipboardData(uFormat: u32, hMem: HANDLE) -> HANDLE;
    fn GetClipboardData(uFormat: u32) -> HANDLE;
    fn LockWorkStation() -> BOOL;
    fn ClientToScreen(hwnd: HWND, lpPoint: *mut POINT) -> BOOL;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn DeleteDC(hdc: HDC) -> BOOL;
    fn CreateCompatibleBitmap(hdc: HDC, cx: i32, cy: i32) -> HBITMAP;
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
        rop: u32,
    ) -> BOOL;
    fn CreateSolidBrush(color: u32) -> HBRUSH;
    fn CreatePen(iStyle: i32, cWidth: i32, color: u32) -> HPEN;
    fn GetStockObject(i: i32) -> HGDIOBJ;
    fn RoundRect(hdc: HDC, left: i32, top: i32, right: i32, bottom: i32, width: i32, height: i32) -> BOOL;
    fn Ellipse(hdc: HDC, left: i32, top: i32, right: i32, bottom: i32) -> BOOL;
    fn CreateFontW(
        cHeight: i32,
        cWidth: i32,
        cEscapement: i32,
        cOrientation: i32,
        cWeight: i32,
        bItalic: u32,
        bUnderline: u32,
        bStrikeOut: u32,
        iCharSet: u32,
        iOutPrecision: u32,
        iClipPrecision: u32,
        iQuality: u32,
        iPitchAndFamily: u32,
        pszFaceName: *const u16,
    ) -> HFONT;
    fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    fn SetTextColor(hdc: HDC, color: u32) -> u32;
    fn GetTextExtentPoint32W(hdc: HDC, lpString: *const u16, c: i32, lpSize: *mut SIZE) -> BOOL;
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct SIZE {
    cx: i32,
    cy: i32,
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: HWND,
        dwAttribute: u32,
        pvAttribute: *const c_void,
        cbAttribute: u32,
    ) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    fn SHGetFileInfoW(
        pszPath: *const u16,
        dwFileAttributes: u32,
        psfi: *mut SHFILEINFOW,
        cbFileInfo: u32,
        uFlags: u32,
    ) -> usize;
    fn ShellExecuteW(
        hwnd: HWND,
        lpOperation: *const u16,
        lpFile: *const u16,
        lpParameters: *const u16,
        lpDirectory: *const u16,
        nShowCmd: i32,
    ) -> isize;
}

#[link(name = "powrprof")]
extern "system" {
    fn SetSuspendState(bHibernate: u8, bForce: u8, bWakeupEventsDisabled: u8) -> u8;
}

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(pvReserved: *mut c_void, dwCoInit: u32) -> i32;
    fn CoUninitialize();
}

#[link(name = "advapi32")]
extern "system" {
    fn GetUserNameW(lpBuffer: *mut u16, pcbBuffer: *mut u32) -> BOOL;
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn get_username() -> String {
    let mut buf = [0u16; 256];
    let mut len = buf.len() as u32;
    unsafe {
        if GetUserNameW(buf.as_mut_ptr(), &mut len) != 0 && len > 1 {
            return String::from_utf16_lossy(&buf[..(len as usize - 1)]);
        }
    }
    env::var("USERNAME").unwrap_or_else(|_| "User".to_string())
}

fn key_down(vk: i32) -> bool {
    unsafe { (GetKeyState(vk) as u16 & 0x8000) != 0 }
}

fn apply_dwm_fluent(hwnd: HWND, border_color: u32) {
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
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &border_color as *const _ as *const c_void,
            size_of::<u32>() as u32,
        );
    }
}

fn set_clipboard_text(hwnd: HWND, text: &str) {
    let wide = to_wide(text);
    let bytes = wide.len() * size_of::<u16>();
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return;
        }
        EmptyClipboard();
        let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if !hmem.is_null() {
            let ptr = GlobalLock(hmem) as *mut u16;
            if !ptr.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
                GlobalUnlock(hmem);
                if SetClipboardData(CF_UNICODETEXT, hmem).is_null() {
                    GlobalFree(hmem);
                }
            } else {
                GlobalFree(hmem);
            }
        }
        CloseClipboard();
    }
}

fn get_clipboard_text(hwnd: HWND) -> Option<String> {
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return None;
        }
        let hmem = GetClipboardData(CF_UNICODETEXT);
        if hmem.is_null() {
            CloseClipboard();
            return None;
        }
        let max_u16 = GlobalSize(hmem) / 2;
        let ptr = GlobalLock(hmem) as *const u16;
        let out = if !ptr.is_null() && max_u16 > 0 {
            let slice = std::slice::from_raw_parts(ptr, max_u16);
            let nul = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
            GlobalUnlock(hmem);
            Some(String::from_utf16_lossy(&slice[..nul]))
        } else {
            None
        };
        CloseClipboard();
        out
    }
}

fn shell_execute(file: &str, args: Option<&str>, admin: bool, hidden: bool) -> bool {
    let verb_w = admin.then(|| to_wide("runas"));
    let file_w = to_wide(file);
    let args_w = args.filter(|s| !s.is_empty()).map(to_wide);
    let dir_w = env::var("USERPROFILE").ok().map(|p| to_wide(&p));
    let show = if hidden { SW_HIDE_EXEC } else { SW_SHOWNORMAL };
    let res = unsafe {
        ShellExecuteW(
            null_mut(),
            verb_w.as_ref().map_or(null(), |v| v.as_ptr()),
            file_w.as_ptr(),
            args_w.as_ref().map_or(null(), |v| v.as_ptr()),
            dir_w.as_ref().map_or(null(), |v| v.as_ptr()),
            show,
        )
    };
    res > 32
}

fn extract_icon_for_paths(paths: &[String], size_px: i32) -> Option<isize> {
    for p in paths {
        if p.is_empty() || !Path::new(p).exists() {
            continue;
        }
        let wide = to_wide(p);
        let ext = Path::new(p)
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_lowercase())
            .unwrap_or_default();

        // Try crisp exact-size extraction first for .exe binaries
        if ext == "exe" {
            let mut hicon: HICON = null_mut();
            let mut id: u32 = 0;
            let n = unsafe {
                PrivateExtractIconsW(
                    wide.as_ptr(),
                    0,
                    size_px,
                    size_px,
                    &mut hicon,
                    &mut id,
                    1,
                    0,
                )
            };
            if n > 0 && !hicon.is_null() {
                return Some(hicon as isize);
            }
        }

        // Fallback / shortcut extraction via SHGetFileInfoW
        let mut sfi: SHFILEINFOW = unsafe { zeroed() };
        let res = unsafe {
            SHGetFileInfoW(
                wide.as_ptr(),
                0,
                &mut sfi,
                size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | SHGFI_LARGEICON,
            )
        };
        if res != 0 && !sfi.hIcon.is_null() {
            return Some(sfi.hIcon as isize);
        }
    }
    None
}

// ============================================================================
// GDI Drawing Helpers
// ============================================================================

struct Fonts {
    ui_title: HFONT,
    ui_sec: HFONT,
    ui_body: HFONT,
    ui_small: HFONT,
    ui_tiny: HFONT,
    ui_search: HFONT,
    icon_md: HFONT,
    icon_sm: HFONT,
    icon_lg: HFONT,
}

impl Fonts {
    fn create(dpi: u32) -> Self {
        let sc = |pt: i32| -((pt * dpi as i32 + 48) / 96);
        let mk = |face: &str, h: i32, weight: i32| -> HFONT {
            let fw = to_wide(face);
            unsafe {
                CreateFontW(
                    h,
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
                    fw.as_ptr(),
                )
            }
        };
        let icon_face = "Segoe Fluent Icons";
        Self {
            ui_title: mk("Segoe UI", sc(14), FW_SEMIBOLD),
            ui_sec: mk("Segoe UI", sc(13), FW_SEMIBOLD),
            ui_body: mk("Segoe UI", sc(12), FW_NORMAL),
            ui_small: mk("Segoe UI", sc(11), FW_NORMAL),
            ui_tiny: mk("Segoe UI", sc(10), FW_MEDIUM),
            ui_search: mk("Segoe UI", sc(13), FW_NORMAL),
            icon_md: mk(icon_face, sc(15), FW_NORMAL),
            icon_sm: mk(icon_face, sc(13), FW_NORMAL),
            icon_lg: mk(icon_face, sc(18), FW_NORMAL),
        }
    }

    fn destroy(&mut self) {
        unsafe {
            for f in [
                self.ui_title,
                self.ui_sec,
                self.ui_body,
                self.ui_small,
                self.ui_tiny,
                self.ui_search,
                self.icon_md,
                self.icon_sm,
                self.icon_lg,
            ] {
                if !f.is_null() {
                    DeleteObject(f);
                }
            }
        }
    }
}

fn fill_rect_color(hdc: HDC, r: RECT, color: u32) {
    unsafe {
        let br = CreateSolidBrush(color);
        FillRect(hdc, &r, br);
        DeleteObject(br);
    }
}

fn fill_round_rect(hdc: HDC, r: RECT, radius: i32, fill: u32, border: Option<u32>) {
    unsafe {
        let br = CreateSolidBrush(fill);
        let old_br = SelectObject(hdc, br);
        let (pen, old_pen) = match border {
            Some(c) => {
                let p = CreatePen(PS_SOLID, 1, c);
                (Some(p), SelectObject(hdc, p))
            }
            None => (None, SelectObject(hdc, GetStockObject(NULL_PEN))),
        };
        RoundRect(hdc, r.left, r.top, r.right, r.bottom, radius * 2, radius * 2);
        SelectObject(hdc, old_br);
        SelectObject(hdc, old_pen);
        DeleteObject(br);
        if let Some(p) = pen {
            DeleteObject(p);
        }
    }
}

fn fill_ellipse(hdc: HDC, r: RECT, fill: u32, border: Option<u32>) {
    unsafe {
        let br = CreateSolidBrush(fill);
        let old_br = SelectObject(hdc, br);
        let (pen, old_pen) = match border {
            Some(c) => {
                let p = CreatePen(PS_SOLID, 1, c);
                (Some(p), SelectObject(hdc, p))
            }
            None => (None, SelectObject(hdc, GetStockObject(NULL_PEN))),
        };
        Ellipse(hdc, r.left, r.top, r.right, r.bottom);
        SelectObject(hdc, old_br);
        SelectObject(hdc, old_pen);
        DeleteObject(br);
        if let Some(p) = pen {
            DeleteObject(p);
        }
    }
}

fn draw_text(hdc: HDC, font: HFONT, text: &str, mut r: RECT, color: u32, flags: u32) {
    if text.is_empty() {
        return;
    }
    let wide = to_wide(text);
    unsafe {
        let old_f = SelectObject(hdc, font);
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

fn measure_text_width(hdc: HDC, font: HFONT, text: &str) -> i32 {
    if text.is_empty() {
        return 0;
    }
    let wide = to_wide(text);
    let mut sz = SIZE::default();
    unsafe {
        let old_f = SelectObject(hdc, font);
        GetTextExtentPoint32W(hdc, wide.as_ptr(), (wide.len() - 1) as i32, &mut sz);
        SelectObject(hdc, old_f);
    }
    sz.cx
}

fn pt_in_rect(pt: POINT, r: RECT) -> bool {
    pt.x >= r.left && pt.x < r.right && pt.y >= r.top && pt.y < r.bottom
}

// ============================================================================
// Popup Menu Window (Power Menu & Right-Click Item Menu)
// ============================================================================

#[derive(Clone)]
enum MenuAction {
    Lock,
    Logout,
    Sleep,
    Restart,
    Shutdown,
    LaunchItem(LaunchItem, bool, bool), // item, open_location, admin
    TogglePin(LaunchItem),
}

#[derive(Clone)]
enum MenuEntry {
    Item {
        glyph: char,
        label: &'static str,
        danger: bool,
        action: MenuAction,
    },
    Separator,
}

struct MenuState {
    owner: HWND,
    entries: Vec<MenuEntry>,
    rects: Vec<RECT>,
    hover: Option<usize>,
    dpi: u32,
    fonts: Fonts,
    tracking: bool,
    closing: bool,
    width: i32,
    height: i32,
}

static MENU_CLASS_REG: OnceLock<()> = OnceLock::new();
static ACTIVE_MENU: Mutex<Option<isize>> = Mutex::new(None);
static MAIN_HWND: Mutex<Option<isize>> = Mutex::new(None);

fn menu_class_name() -> Vec<u16> {
    to_wide("FerrisLauncherMenuWnd")
}

fn is_menu_open() -> bool {
    ACTIVE_MENU.lock().ok().and_then(|g| *g).is_some()
}

fn close_active_menu() {
    let h = ACTIVE_MENU.lock().ok().and_then(|mut g| g.take());
    if let Some(raw) = h {
        unsafe {
            DestroyWindow(raw as HWND);
        }
    }
}

fn show_popup_menu(
    owner: HWND,
    dpi: u32,
    anchor_x: i32,
    anchor_y: i32,
    align_above: bool,
    align_right: bool,
    entries: Vec<MenuEntry>,
) {
    close_active_menu();
    let sc = |v: i32| (v * dpi as i32 + 48) / 96;
    let pad = sc(6);
    let row_h = sc(34);
    let sep_h = sc(9);
    let w = sc(216);

    let mut y = pad;
    let mut rects = Vec::with_capacity(entries.len());
    for e in &entries {
        match e {
            MenuEntry::Item { .. } => {
                rects.push(RECT {
                    left: pad,
                    top: y,
                    right: w - pad,
                    bottom: y + row_h,
                });
                y += row_h;
            }
            MenuEntry::Separator => {
                rects.push(RECT {
                    left: pad + sc(8),
                    top: y + sep_h / 2,
                    right: w - pad - sc(8),
                    bottom: y + sep_h / 2 + 1,
                });
                y += sep_h;
            }
        }
    }
    let h = y + pad;

    let mut x = if align_right { anchor_x - w } else { anchor_x };
    let mut top = if align_above { anchor_y - h } else { anchor_y };

    // Clamp to monitor work area
    unsafe {
        let mon = MonitorFromPoint(POINT { x: anchor_x, y: anchor_y }, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            rcMonitor: RECT::default(),
            rcWork: RECT::default(),
            dwFlags: 0,
        };
        if GetMonitorInfoW(mon, &mut mi) != 0 {
            if x + w > mi.rcWork.right - sc(6) {
                x = mi.rcWork.right - w - sc(6);
            }
            if x < mi.rcWork.left + sc(6) {
                x = mi.rcWork.left + sc(6);
            }
            if top + h > mi.rcWork.bottom - sc(6) {
                top = mi.rcWork.bottom - h - sc(6);
            }
            if top < mi.rcWork.top + sc(6) {
                top = mi.rcWork.top + sc(6);
            }
        }
    }

    let hinst = unsafe { GetModuleHandleW(null()) };
    let cls = menu_class_name();
    MENU_CLASS_REG.get_or_init(|| {
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
            lpfnWndProc: Some(menu_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: null_mut(),
            hCursor: unsafe { LoadCursorW(null_mut(), IDC_ARROW) },
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: cls.as_ptr(),
            hIconSm: null_mut(),
        };
        unsafe { RegisterClassExW(&wc) };
    });

    let state = Box::new(MenuState {
        owner,
        entries,
        rects,
        hover: None,
        dpi,
        fonts: Fonts::create(dpi),
        tracking: false,
        closing: false,
        width: w,
        height: h,
    });
    let state_ptr = Box::into_raw(state);

    let title = to_wide("Ferris Menu");
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            cls.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            x,
            top,
            w,
            h,
            owner,
            null_mut(),
            hinst,
            null_mut(),
        )
    };
    if hwnd.is_null() {
        unsafe {
            let mut b = Box::from_raw(state_ptr);
            b.fonts.destroy();
        }
        return;
    }

    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
        apply_dwm_fluent(hwnd, C_BORDER_STRONG);
        if let Ok(mut g) = ACTIVE_MENU.lock() {
            *g = Some(hwnd as isize);
        }
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        SetForegroundWindow(hwnd);
        SetFocus(hwnd);
    }
}

fn execute_menu_action(owner: HWND, action: MenuAction) {
    match action {
        MenuAction::Lock => {
            unsafe {
                PostMessageW(owner, WM_CLOSE, 0, 0);
                LockWorkStation();
            }
        }
        MenuAction::Logout => {
            shell_execute("shutdown.exe", Some("/l"), false, true);
            unsafe {
                PostMessageW(owner, WM_CLOSE, 0, 0);
            }
        }
        MenuAction::Sleep => {
            unsafe {
                PostMessageW(owner, WM_CLOSE, 0, 0);
                SetSuspendState(0, 0, 0);
            }
        }
        MenuAction::Restart => {
            shell_execute("shutdown.exe", Some("/r /t 0"), false, true);
            unsafe {
                PostMessageW(owner, WM_CLOSE, 0, 0);
            }
        }
        MenuAction::Shutdown => {
            shell_execute("shutdown.exe", Some("/s /t 0"), false, true);
            unsafe {
                PostMessageW(owner, WM_CLOSE, 0, 0);
            }
        }
        MenuAction::LaunchItem(it, open_loc, admin) => unsafe {
            let ptr = GetWindowLongPtrW(owner, GWLP_USERDATA) as *mut AppState;
            if !ptr.is_null() {
                (*ptr).launch_item(&it, open_loc, admin, false);
            }
        },
        MenuAction::TogglePin(it) => unsafe {
            let ptr = GetWindowLongPtrW(owner, GWLP_USERDATA) as *mut AppState;
            if !ptr.is_null() {
                (*ptr).toggle_pin(&it);
                InvalidateRect(owner, null(), 0);
            }
        },
    }
}

unsafe extern "system" fn menu_wnd_proc(
    hwnd: HWND,
    msg: UINT,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut MenuState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    let st = &mut *ptr;
    let sc = |v: i32| (v * st.dpi as i32 + 48) / 96;

    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mem = CreateCompatibleDC(hdc);
            let bmp = CreateCompatibleBitmap(hdc, st.width, st.height);
            let old_bmp = SelectObject(mem, bmp);

            fill_rect_color(
                mem,
                RECT {
                    left: 0,
                    top: 0,
                    right: st.width,
                    bottom: st.height,
                },
                C_SURFACE,
            );

            for (i, entry) in st.entries.iter().enumerate() {
                let r = st.rects[i];
                match entry {
                    MenuEntry::Separator => {
                        fill_rect_color(mem, r, C_DIVIDER);
                    }
                    MenuEntry::Item {
                        glyph,
                        label,
                        danger,
                        ..
                    } => {
                        let hovered = st.hover == Some(i);
                        if hovered {
                            fill_round_rect(mem, r, sc(6), C_ELEVATED, None);
                        }
                        let fg = if *danger && hovered {
                            C_ACCENT
                        } else {
                            C_TEXT
                        };
                        let mut gs = [0u8; 4];
                        let gstr = glyph.encode_utf8(&mut gs);
                        let gr = RECT {
                            left: r.left + sc(10),
                            top: r.top,
                            right: r.left + sc(34),
                            bottom: r.bottom,
                        };
                        draw_text(
                            mem,
                            st.fonts.icon_sm,
                            gstr,
                            gr,
                            if hovered && *danger { C_ACCENT } else { fg },
                            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                        );
                        let lr = RECT {
                            left: r.left + sc(36),
                            top: r.top,
                            right: r.right - sc(10),
                            bottom: r.bottom,
                        };
                        draw_text(
                            mem,
                            st.fonts.ui_body,
                            label,
                            lr,
                            fg,
                            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                        );
                    }
                }
            }

            BitBlt(hdc, 0, 0, st.width, st.height, mem, 0, 0, SRCCOPY);
            SelectObject(mem, old_bmp);
            DeleteObject(bmp);
            DeleteDC(mem);
            EndPaint(hwnd, &ps);
            0
        }
        WM_MOUSEMOVE => {
            if !st.tracking {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut tme);
                st.tracking = true;
            }
            let pt = POINT {
                x: (lp as i16) as i32,
                y: ((lp >> 16) as i16) as i32,
            };
            let new_hover = st
                .entries
                .iter()
                .enumerate()
                .find(|(i, e)| matches!(e, MenuEntry::Item { .. }) && pt_in_rect(pt, st.rects[*i]))
                .map(|(i, _)| i);
            if new_hover.is_some() {
                SetCursor(LoadCursorW(null_mut(), IDC_HAND));
            } else {
                SetCursor(LoadCursorW(null_mut(), IDC_ARROW));
            }
            if new_hover != st.hover {
                st.hover = new_hover;
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_MOUSELEAVE => {
            st.tracking = false;
            if st.hover.is_some() {
                st.hover = None;
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_LBUTTONUP => {
            let pt = POINT {
                x: (lp as i16) as i32,
                y: ((lp >> 16) as i16) as i32,
            };
            let hit = st
                .entries
                .iter()
                .enumerate()
                .find(|(i, e)| matches!(e, MenuEntry::Item { .. }) && pt_in_rect(pt, st.rects[*i]))
                .map(|(i, _)| i);
            if let Some(idx) = hit {
                if let MenuEntry::Item { action, .. } = st.entries[idx].clone() {
                    let owner = st.owner;
                    st.closing = true;
                    if let Ok(mut g) = ACTIVE_MENU.lock() {
                        *g = None;
                    }
                    DestroyWindow(hwnd);
                    execute_menu_action(owner, action);
                }
            }
            0
        }
        WM_KEYDOWN => {
            let item_indices: Vec<usize> = st
                .entries
                .iter()
                .enumerate()
                .filter_map(|(i, e)| matches!(e, MenuEntry::Item { .. }).then_some(i))
                .collect();
            match wp {
                VK_ESCAPE => {
                    let owner = st.owner;
                    st.closing = true;
                    if let Ok(mut g) = ACTIVE_MENU.lock() {
                        *g = None;
                    }
                    DestroyWindow(hwnd);
                    SetForegroundWindow(owner);
                    SetFocus(owner);
                }
                VK_DOWN => {
                    if !item_indices.is_empty() {
                        let next = match st.hover.and_then(|h| item_indices.iter().position(|&x| x == h)) {
                            Some(pos) => item_indices[(pos + 1) % item_indices.len()],
                            None => item_indices[0],
                        };
                        st.hover = Some(next);
                        InvalidateRect(hwnd, null(), 0);
                    }
                }
                VK_UP => {
                    if !item_indices.is_empty() {
                        let next = match st.hover.and_then(|h| item_indices.iter().position(|&x| x == h)) {
                            Some(pos) => {
                                item_indices[(pos + item_indices.len() - 1) % item_indices.len()]
                            }
                            None => *item_indices.last().unwrap(),
                        };
                        st.hover = Some(next);
                        InvalidateRect(hwnd, null(), 0);
                    }
                }
                VK_RETURN => {
                    if let Some(idx) = st.hover {
                        if let MenuEntry::Item { action, .. } = st.entries[idx].clone() {
                            let owner = st.owner;
                            st.closing = true;
                            if let Ok(mut g) = ACTIVE_MENU.lock() {
                                *g = None;
                            }
                            DestroyWindow(hwnd);
                            execute_menu_action(owner, action);
                        }
                    }
                }
                _ => {}
            }
            0
        }
        WM_ACTIVATE => {
            if (wp & 0xFFFF) == WA_INACTIVE && !st.closing {
                let owner = st.owner;
                let next_win = lp as HWND;
                st.closing = true;
                if let Ok(mut g) = ACTIVE_MENU.lock() {
                    *g = None;
                }
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
                // If user clicked outside both menu and launcher, dismiss launcher too
                if next_win != owner {
                    PostMessageW(owner, WM_CLOSE, 0, 0);
                }
            }
            0
        }
        WM_DESTROY => {
            if let Ok(mut g) = ACTIVE_MENU.lock() {
                if *g == Some(hwnd as isize) {
                    *g = None;
                }
            }
            let mut b = Box::from_raw(ptr);
            b.fonts.destroy();
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

// ============================================================================
// Main Launcher State & Layout
// ============================================================================

#[derive(Clone)]
enum HitTarget {
    SearchBox,
    AllAppsBtn,
    UserBtn,
    PowerBtn,
    Item(usize),
}

struct HitRect {
    rect: RECT,
    target: HitTarget,
}

enum DrawNode {
    SectionHeader {
        y: i32,
        title: String,
        button: Option<(String, RECT)>,
    },
    Divider {
        y: i32,
    },
    LetterHeader {
        y: i32,
        letter: String,
    },
    Hint {
        y: i32,
        text: String,
    },
    Tile {
        rect: RECT,
        nav_idx: usize,
        item: LaunchItem,
    },
    Row {
        rect: RECT,
        nav_idx: usize,
        item: LaunchItem,
        icon_size: i32,
        show_sub: bool,
        show_tag: bool,
        is_top: bool,
    },
}

const MAX_ICON_CACHE: usize = 256;

struct IconReq {
    key: String,
    paths: Vec<String>,
    size_px: i32,
}

enum BgMsg {
    IndexReady(Vec<LaunchItem>),
    IconReady(String, Option<isize>),
}

struct AppState {
    hwnd: HWND,
    dpi: u32,
    width: i32,
    height: i32,
    fonts: Fonts,
    cfg_dir: PathBuf,
    username: String,
    opened_ms: u64,
    closing: bool,

    // Data
    commands: Vec<LaunchItem>,
    settings: Vec<LaunchItem>,
    index: Vec<LaunchItem>,
    indexing: bool,
    pins: Vec<String>,
    history: Vec<HistRecord>,
    icons: HashMap<String, Option<isize>>,
    icon_order: VecDeque<String>,
    pending_icons: HashSet<String>,

    // UI State
    query: String,
    pending_surrogate: Option<u16>,
    select_all: bool,
    caret_on: bool,
    all_apps: bool,
    scroll_y: i32,
    max_scroll: i32,
    sel: Option<usize>,
    hover_target: Option<HitTarget>,
    tracking_mouse: bool,

    // Layout caches
    search_rect: RECT,
    body_rect: RECT,
    footer_rect: RECT,
    user_rect: RECT,
    power_rect: RECT,
    nodes: Vec<DrawNode>,
    nav_items: Vec<LaunchItem>,
    hits: Vec<HitRect>,

    // Cached backbuffer
    mem_dc: HDC,
    mem_bmp: HBITMAP,
    mem_old_bmp: HGDIOBJ,
    buf_w: i32,
    buf_h: i32,

    // Async channel
    rx: mpsc::Receiver<BgMsg>,
    tx: mpsc::Sender<BgMsg>,
    icon_tx: mpsc::Sender<IconReq>,
}

impl AppState {
    fn sc(&self, v: i32) -> i32 {
        (v * self.dpi as i32 + 48) / 96
    }

    fn is_pinned(&self, key: &str) -> bool {
        self.pins.iter().any(|p| p.eq_ignore_ascii_case(key))
    }

    fn hist_counts(&self) -> HashMap<String, u32> {
        self.history
            .iter()
            .map(|r| (r.key.to_lowercase(), r.count))
            .collect()
    }

    fn lookup_map(&self) -> HashMap<String, LaunchItem> {
        let mut map = HashMap::new();
        for it in self
            .commands
            .iter()
            .chain(self.settings.iter())
            .chain(self.index.iter())
        {
            map.entry(it.key.to_lowercase())
                .or_insert_with(|| it.clone());
        }
        map
    }

    fn icon_cache_key(paths: &[String]) -> String {
        paths.join("|")
    }

    fn insert_icon(&mut self, key: String, icon: Option<isize>) {
        if let Some(old_opt) = self.icons.insert(key.clone(), icon) {
            if let Some(old_h) = old_opt {
                if Some(old_h) != icon {
                    unsafe {
                        DestroyIcon(old_h as HICON);
                    }
                }
            }
            if let Some(pos) = self.icon_order.iter().position(|k| k == &key) {
                self.icon_order.remove(pos);
            }
            self.icon_order.push_back(key);
            return;
        }
        self.icon_order.push_back(key);
        while self.icons.len() > MAX_ICON_CACHE {
            if let Some(oldest_key) = self.icon_order.pop_front() {
                if let Some(Some(old_h)) = self.icons.remove(&oldest_key) {
                    unsafe {
                        DestroyIcon(old_h as HICON);
                    }
                }
            } else {
                break;
            }
        }
    }

    fn request_icon(&mut self, paths: &[String]) -> Option<HICON> {
        if paths.is_empty() {
            return None;
        }
        let key = Self::icon_cache_key(paths);
        if let Some(cached) = self.icons.get(&key) {
            return cached.map(|h| h as HICON);
        }
        if self.pending_icons.insert(key.clone()) {
            let paths_owned = paths.to_vec();
            let size_px = self.sc(40).max(32);
            if self
                .icon_tx
                .send(IconReq {
                    key: key.clone(),
                    paths: paths_owned,
                    size_px,
                })
                .is_err()
            {
                self.pending_icons.remove(&key);
            }
        }
        None
    }

    fn preload_pinned_icons_sync(&mut self) {
        let size_px = self.sc(40).max(32);
        let pinned_keys: HashSet<String> = self.pins.iter().map(|p| p.to_lowercase()).collect();
        let to_load: Vec<(String, Vec<String>)> = self
            .commands
            .iter()
            .filter(|c| pinned_keys.contains(&c.key.to_lowercase()) && !c.icon_paths.is_empty())
            .map(|c| (Self::icon_cache_key(&c.icon_paths), c.icon_paths.clone()))
            .collect();
        for (key, paths) in to_load {
            if !self.icons.contains_key(&key) {
                let icon = extract_icon_for_paths(&paths, size_px);
                self.insert_icon(key, icon);
            }
        }
    }

    fn save_pins(&self) {
        let path = self.cfg_dir.join("launcher-pins.txt");
        let _ = fs::create_dir_all(&self.cfg_dir);
        let _ = fs::write(path, format_pins(&self.pins));
    }

    fn save_history(&self) {
        let path = self.cfg_dir.join("launcher-history.txt");
        let _ = fs::create_dir_all(&self.cfg_dir);
        let _ = fs::write(path, format_history_records(&self.history));
    }

    fn toggle_pin(&mut self, it: &LaunchItem) {
        if !matches!(it.kind, ItemKind::App | ItemKind::Command) {
            return;
        }
        if self.is_pinned(&it.key) {
            self.pins.retain(|p| !p.eq_ignore_ascii_case(&it.key));
        } else {
            self.pins.push(it.key.clone());
        }
        self.save_pins();
        let prev_sel = self.sel;
        self.rebuild_layout();
        self.sel = prev_sel.filter(|&i| i < self.nav_items.len());
    }

    fn record_history(&mut self, key: &str) {
        let now = now_unix_secs();
        if let Some(rec) = self
            .history
            .iter_mut()
            .find(|r| r.key.eq_ignore_ascii_case(key))
        {
            rec.count = rec.count.saturating_add(1);
            rec.last_unix = now;
        } else {
            self.history.push(HistRecord {
                key: key.to_string(),
                count: 1,
                last_unix: now,
            });
        }
        self.history.sort_by(|a, b| b.last_unix.cmp(&a.last_unix));
        self.save_history();
    }

    fn launch_item(&mut self, it: &LaunchItem, open_location: bool, admin: bool, shift: bool) {
        if open_location {
            if let Some(p) = resolve_item_file_path(it) {
                let arg = format!("/select,\"{p}\"");
                shell_execute("explorer.exe", Some(&arg), false, false);
                unsafe {
                    PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
                }
            }
            return;
        }

        let launched = match &it.action {
            LaunchAction::Path(p) => shell_execute(p, None, admin, false),
            LaunchAction::Exe {
                primary,
                fallback,
                args,
            } => {
                if Path::new(primary).is_file()
                    && shell_execute(primary, args.as_deref(), admin, false)
                {
                    true
                } else if let Some(fb) = fallback {
                    shell_execute(fb, args.as_deref(), admin, false)
                } else {
                    shell_execute(primary, args.as_deref(), admin, false)
                }
            }
            LaunchAction::ShellUri(uri) => shell_execute(uri, None, admin, false),
            LaunchAction::Lock => unsafe {
                LockWorkStation() != 0
            },
            LaunchAction::CopyText(txt) => {
                set_clipboard_text(self.hwnd, txt);
                true
            }
            LaunchAction::RunPs(cmd) => {
                let esc = cmd.replace('"', "\\\"");
                let ps_args = if shift {
                    format!("-NoProfile -WindowStyle Hidden -Command \"{esc}\"")
                } else {
                    format!("-NoExit -Command \"{esc}\"")
                };
                shell_execute("powershell.exe", Some(&ps_args), admin, shift)
            }
            LaunchAction::None => false,
        };

        if !launched {
            return;
        }
        if matches!(it.kind, ItemKind::App | ItemKind::Command) {
            self.record_history(&it.key);
        }
        unsafe {
            PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
        }
    }

    fn drain_bg(&mut self) -> bool {
        let mut dirty = false;
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                BgMsg::IndexReady(items) => {
                    self.index = items;
                    self.indexing = false;
                    self.rebuild_layout();
                    dirty = true;
                }
                BgMsg::IconReady(key, icon) => {
                    self.pending_icons.remove(&key);
                    self.insert_icon(key, icon);
                    dirty = true;
                }
            }
        }
        dirty
    }

    fn rebuild_layout(&mut self) {
        let pad_x = self.sc(24);
        let top_pad = self.sc(20);
        let search_h = self.sc(42);
        let footer_h = self.sc(58);

        self.search_rect = RECT {
            left: pad_x,
            top: top_pad,
            right: self.width - pad_x,
            bottom: top_pad + search_h,
        };
        let body_top = self.search_rect.bottom + self.sc(14);
        let body_bottom = self.height - footer_h;
        self.body_rect = RECT {
            left: pad_x,
            top: body_top,
            right: self.width - pad_x,
            bottom: body_bottom,
        };
        self.footer_rect = RECT {
            left: 0,
            top: self.height - footer_h,
            right: self.width,
            bottom: self.height,
        };

        let user_w = self.sc(180);
        self.user_rect = RECT {
            left: pad_x - self.sc(6),
            top: self.footer_rect.top + self.sc(9),
            right: pad_x - self.sc(6) + user_w,
            bottom: self.footer_rect.bottom - self.sc(9),
        };
        let pwr_sz = self.sc(38);
        self.power_rect = RECT {
            left: self.width - pad_x - pwr_sz,
            top: self.footer_rect.top + (footer_h - pwr_sz) / 2,
            right: self.width - pad_x,
            bottom: self.footer_rect.top + (footer_h + pwr_sz) / 2,
        };

        self.nodes.clear();
        self.nav_items.clear();
        self.hits.clear();

        let body_w = self.body_rect.right - self.body_rect.left;
        let q = self.query.trim().to_string();
        let mut y = self.sc(4);

        if !q.is_empty() {
            let counts = self.hist_counts();
            let results = build_search_results(&q, &self.commands, &self.settings, &self.index, &counts);
            if results.is_empty() {
                self.nodes.push(DrawNode::Hint {
                    y: y + self.sc(8),
                    text: "Brak wyników.".to_string(),
                });
                y += self.sc(36);
            } else {
                self.nodes.push(DrawNode::SectionHeader {
                    y,
                    title: "Najlepsze dopasowanie".to_string(),
                    button: None,
                });
                y += self.sc(30);
                let top_h = self.sc(58);
                let r = RECT {
                    left: self.body_rect.left,
                    top: y,
                    right: self.body_rect.right,
                    bottom: y + top_h,
                };
                let idx = self.nav_items.len();
                self.nav_items.push(results[0].clone());
                self.nodes.push(DrawNode::Row {
                    rect: r,
                    nav_idx: idx,
                    item: results[0].clone(),
                    icon_size: self.sc(36),
                    show_sub: true,
                    show_tag: true,
                    is_top: true,
                });
                y += top_h + self.sc(6);

                if results.len() > 1 {
                    self.nodes.push(DrawNode::Divider { y: y + self.sc(4) });
                    y += self.sc(14);
                    self.nodes.push(DrawNode::SectionHeader {
                        y,
                        title: "Wyniki".to_string(),
                        button: None,
                    });
                    y += self.sc(30);
                    let row_h = self.sc(46);
                    for it in results.iter().skip(1) {
                        let rr = RECT {
                            left: self.body_rect.left,
                            top: y,
                            right: self.body_rect.right,
                            bottom: y + row_h,
                        };
                        let idx = self.nav_items.len();
                        self.nav_items.push(it.clone());
                        self.nodes.push(DrawNode::Row {
                            rect: rr,
                            nav_idx: idx,
                            item: it.clone(),
                            icon_size: self.sc(26),
                            show_sub: true,
                            show_tag: true,
                            is_top: false,
                        });
                        y += row_h + self.sc(2);
                    }
                }
            }
            if !self.nav_items.is_empty() && self.sel.map_or(true, |s| s >= self.nav_items.len()) {
                self.sel = Some(0);
            }
        } else if self.all_apps {
            let btn_w = self.sc(78);
            let btn_h = self.sc(26);
            let btn_r = RECT {
                left: self.body_rect.right - btn_w,
                top: y,
                right: self.body_rect.right,
                bottom: y + btn_h,
            };
            self.nodes.push(DrawNode::SectionHeader {
                y,
                title: "Wszystkie aplikacje".to_string(),
                button: Some(("‹  Wstecz".to_string(), btn_r)),
            });
            y += self.sc(34);

            let mut all: Vec<LaunchItem> = self
                .commands
                .iter()
                .cloned()
                .chain(self.index.iter().filter(|i| !i.is_doc).cloned())
                .collect();
            all.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));

            if all.is_empty() {
                self.nodes.push(DrawNode::Hint {
                    y: y + self.sc(6),
                    text: if self.indexing {
                        "Indeksowanie…"
                    } else {
                        "Nie znaleziono aplikacji."
                    }
                    .to_string(),
                });
                y += self.sc(32);
            } else {
                let mut cur_letter = String::new();
                let row_h = self.sc(40);
                let scroll_pad = self.sc(10);
                for it in all {
                    let lg = first_letter_group(&it.title);
                    if lg != cur_letter {
                        self.nodes.push(DrawNode::LetterHeader {
                            y: y + self.sc(6),
                            letter: lg.clone(),
                        });
                        cur_letter = lg;
                        y += self.sc(28);
                    }
                    let rr = RECT {
                        left: self.body_rect.left,
                        top: y,
                        right: self.body_rect.right - scroll_pad,
                        bottom: y + row_h,
                    };
                    let idx = self.nav_items.len();
                    self.nav_items.push(it.clone());
                    self.nodes.push(DrawNode::Row {
                        rect: rr,
                        nav_idx: idx,
                        item: it,
                        icon_size: self.sc(24),
                        show_sub: false,
                        show_tag: false,
                        is_top: false,
                    });
                    y += row_h + self.sc(2);
                }
            }
        } else {
            // Home view: Pinned grid + Recent
            let lookup = self.lookup_map();
            let btn_w = self.sc(92);
            let btn_h = self.sc(26);
            let btn_r = RECT {
                left: self.body_rect.right - btn_w,
                top: y,
                right: self.body_rect.right,
                bottom: y + btn_h,
            };
            self.nodes.push(DrawNode::SectionHeader {
                y,
                title: "Przypięte".to_string(),
                button: Some(("Wszystko  ›".to_string(), btn_r)),
            });
            y += self.sc(36);

            let tile_gap = self.sc(6);
            let tile_w = (body_w - tile_gap * (PIN_COLS as i32 - 1)) / PIN_COLS as i32;
            let tile_h = self.sc(84);
            let mut pin_count = 0usize;
            for pkey in &self.pins {
                if pin_count >= MAX_PINS {
                    break;
                }
                let Some(it) = lookup.get(&pkey.to_lowercase()) else {
                    continue;
                };
                let col = (pin_count % PIN_COLS) as i32;
                let row = (pin_count / PIN_COLS) as i32;
                let tx = self.body_rect.left + col * (tile_w + tile_gap);
                let ty = y + row * (tile_h + tile_gap);
                let tr = RECT {
                    left: tx,
                    top: ty,
                    right: tx + tile_w,
                    bottom: ty + tile_h,
                };
                let idx = self.nav_items.len();
                self.nav_items.push(it.clone());
                self.nodes.push(DrawNode::Tile {
                    rect: tr,
                    nav_idx: idx,
                    item: it.clone(),
                });
                pin_count += 1;
            }
            if pin_count == 0 {
                self.nodes.push(DrawNode::Hint {
                    y,
                    text: "Brak przypiętych. Kliknij prawym przyciskiem aplikację, aby ją przypiąć."
                        .to_string(),
                });
                y += self.sc(36);
            } else {
                let rows = ((pin_count + PIN_COLS - 1) / PIN_COLS) as i32;
                y += rows * (tile_h + tile_gap) + self.sc(8);
            }

            self.nodes.push(DrawNode::Divider { y });
            y += self.sc(14);
            self.nodes.push(DrawNode::SectionHeader {
                y,
                title: "Ostatnie".to_string(),
                button: None,
            });
            y += self.sc(34);

            let now = now_unix_secs();
            let mut recent: Vec<LaunchItem> = Vec::new();
            for rec in &self.history {
                if recent.len() >= MAX_RECENT {
                    break;
                }
                if rec.last_unix <= 0 {
                    continue;
                }
                let it = if let Some(found) = lookup.get(&rec.key.to_lowercase()) {
                    let mut cloned = found.clone();
                    cloned.subtitle = rel_time_pl(rec.last_unix, now);
                    cloned
                } else if Path::new(&rec.key).exists() {
                    let title = Path::new(&rec.key)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Plik")
                        .to_string();
                    LaunchItem {
                        key: rec.key.clone(),
                        title,
                        subtitle: rel_time_pl(rec.last_unix, now),
                        tag: "Aplikacja".to_string(),
                        glyph: '\u{E71D}',
                        path: Some(rec.key.clone()),
                        icon_paths: vec![rec.key.clone()],
                        kind: ItemKind::App,
                        is_doc: false,
                        lower: String::new(),
                        action: LaunchAction::Path(rec.key.clone()),
                    }
                } else {
                    continue;
                };
                recent.push(it);
            }
            if recent.len() < MAX_RECENT {
                for doc in self.index.iter().filter(|i| i.is_doc) {
                    if recent.len() >= MAX_RECENT {
                        break;
                    }
                    if !recent.iter().any(|r| r.key.eq_ignore_ascii_case(&doc.key)) {
                        recent.push(doc.clone());
                    }
                }
            }

            if recent.is_empty() {
                self.nodes.push(DrawNode::Hint {
                    y,
                    text: "Tu pojawią się ostatnio uruchamiane aplikacje i pliki.".to_string(),
                });
                y += self.sc(32);
            } else {
                let col_gap = self.sc(10);
                let col_w = (body_w - col_gap) / 2;
                let row_h = self.sc(52);
                for (i, it) in recent.into_iter().enumerate() {
                    let col = (i % 2) as i32;
                    let row = (i / 2) as i32;
                    let rx = self.body_rect.left + col * (col_w + col_gap);
                    let ry = y + row * (row_h + self.sc(4));
                    let rr = RECT {
                        left: rx,
                        top: ry,
                        right: rx + col_w,
                        bottom: ry + row_h,
                    };
                    let idx = self.nav_items.len();
                    self.nav_items.push(it.clone());
                    self.nodes.push(DrawNode::Row {
                        rect: rr,
                        nav_idx: idx,
                        item: it,
                        icon_size: self.sc(28),
                        show_sub: true,
                        show_tag: false,
                        is_top: false,
                    });
                }
                y += ((MAX_RECENT + 1) / 2) as i32 * (row_h + self.sc(4));
            }
        }

        let content_h = y + self.sc(10);
        let view_h = self.body_rect.bottom - self.body_rect.top;
        self.max_scroll = (content_h - view_h).max(0);
        self.scroll_y = self.scroll_y.clamp(0, self.max_scroll);

        self.rebuild_hits();
    }

    fn rebuild_hits(&mut self) {
        self.hits.clear();
        self.hits.push(HitRect {
            rect: self.search_rect,
            target: HitTarget::SearchBox,
        });
        self.hits.push(HitRect {
            rect: self.user_rect,
            target: HitTarget::UserBtn,
        });
        self.hits.push(HitRect {
            rect: self.power_rect,
            target: HitTarget::PowerBtn,
        });

        let by = self.body_rect.top - self.scroll_y;
        let clip = self.body_rect;
        for node in &self.nodes {
            match node {
                DrawNode::SectionHeader {
                    button: Some((_, br)),
                    ..
                } => {
                    let sr = RECT {
                        left: br.left,
                        top: br.top + by,
                        right: br.right,
                        bottom: br.bottom + by,
                    };
                    if sr.bottom > clip.top && sr.top < clip.bottom {
                        self.hits.push(HitRect {
                            rect: RECT {
                                top: sr.top.max(clip.top),
                                bottom: sr.bottom.min(clip.bottom),
                                ..sr
                            },
                            target: HitTarget::AllAppsBtn,
                        });
                    }
                }
                DrawNode::Tile { rect, nav_idx, .. } | DrawNode::Row { rect, nav_idx, .. } => {
                    let sr = RECT {
                        left: rect.left,
                        top: rect.top + by,
                        right: rect.right,
                        bottom: rect.bottom + by,
                    };
                    if sr.bottom > clip.top && sr.top < clip.bottom {
                        self.hits.push(HitRect {
                            rect: RECT {
                                top: sr.top.max(clip.top),
                                bottom: sr.bottom.min(clip.bottom),
                                ..sr
                            },
                            target: HitTarget::Item(*nav_idx),
                        });
                    }
                }
                _ => {}
            }
        }
    }

    fn ensure_sel_visible(&mut self) {
        let Some(sel_idx) = self.sel else {
            return;
        };
        let mut target_r = None;
        for n in &self.nodes {
            match n {
                DrawNode::Tile { rect, nav_idx, .. } | DrawNode::Row { rect, nav_idx, .. }
                    if *nav_idx == sel_idx =>
                {
                    target_r = Some(*rect);
                    break;
                }
                _ => {}
            }
        }
        let Some(r) = target_r else {
            return;
        };
        let view_h = self.body_rect.bottom - self.body_rect.top;
        if r.top < self.scroll_y {
            self.scroll_y = r.top.max(0);
        } else if r.bottom > self.scroll_y + view_h {
            self.scroll_y = (r.bottom - view_h).clamp(0, self.max_scroll);
        }
        self.rebuild_hits();
    }

    fn hit_test(&self, pt: POINT) -> Option<HitTarget> {
        for h in self.hits.iter().rev() {
            if pt_in_rect(pt, h.rect) {
                return Some(h.target.clone());
            }
        }
        None
    }

    fn ensure_backbuffer(&mut self, hdc: HDC) -> HDC {
        if !self.mem_dc.is_null()
            && !self.mem_bmp.is_null()
            && self.buf_w == self.width
            && self.buf_h == self.height
        {
            return self.mem_dc;
        }
        self.free_backbuffer();
        unsafe {
            let mem = CreateCompatibleDC(hdc);
            if mem.is_null() {
                return null_mut();
            }
            let bmp = CreateCompatibleBitmap(hdc, self.width.max(1), self.height.max(1));
            if bmp.is_null() {
                DeleteDC(mem);
                return null_mut();
            }
            let old = SelectObject(mem, bmp);
            self.mem_dc = mem;
            self.mem_bmp = bmp;
            self.mem_old_bmp = old;
            self.buf_w = self.width;
            self.buf_h = self.height;
            mem
        }
    }

    fn free_backbuffer(&mut self) {
        unsafe {
            if !self.mem_dc.is_null() {
                if !self.mem_old_bmp.is_null() {
                    SelectObject(self.mem_dc, self.mem_old_bmp);
                    self.mem_old_bmp = null_mut();
                }
                if !self.mem_bmp.is_null() {
                    DeleteObject(self.mem_bmp);
                    self.mem_bmp = null_mut();
                }
                DeleteDC(self.mem_dc);
                self.mem_dc = null_mut();
            } else if !self.mem_bmp.is_null() {
                DeleteObject(self.mem_bmp);
                self.mem_bmp = null_mut();
            }
        }
        self.buf_w = 0;
        self.buf_h = 0;
    }

    fn paint(&mut self, hdc: HDC) {
        let mem = self.ensure_backbuffer(hdc);
        if mem.is_null() {
            return;
        }

        // Full surface background
        fill_rect_color(
            mem,
            RECT {
                left: 0,
                top: 0,
                right: self.width,
                bottom: self.height,
            },
            C_SURFACE,
        );

        // Search pill
        let sr = self.search_rect;
        fill_round_rect(
            mem,
            sr,
            self.sc(21),
            C_ELEVATED,
            Some(C_ACCENT_BORDER),
        );
        let glyph_r = RECT {
            left: sr.left + self.sc(16),
            top: sr.top,
            right: sr.left + self.sc(40),
            bottom: sr.bottom,
        };
        draw_text(
            mem,
            self.fonts.icon_sm,
            "\u{E721}",
            glyph_r,
            C_ACCENT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        let text_left = sr.left + self.sc(42);
        let text_r = RECT {
            left: text_left,
            top: sr.top,
            right: sr.right - self.sc(18),
            bottom: sr.bottom,
        };
        if self.query.is_empty() {
            draw_text(
                mem,
                self.fonts.ui_search,
                "Wyszukaj aplikacje, ustawienia i dokumenty",
                text_r,
                C_TEXT_FAINT,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            if self.caret_on {
                let cx = text_left;
                fill_rect_color(
                    mem,
                    RECT {
                        left: cx,
                        top: sr.top + self.sc(11),
                        right: cx + self.sc(2).max(1),
                        bottom: sr.bottom - self.sc(11),
                    },
                    C_ACCENT,
                );
            }
        } else {
            let tw = measure_text_width(mem, self.fonts.ui_search, &self.query);
            if self.select_all {
                let sel_r = RECT {
                    left: text_left - self.sc(2),
                    top: sr.top + self.sc(10),
                    right: (text_left + tw + self.sc(2)).min(text_r.right),
                    bottom: sr.bottom - self.sc(10),
                };
                fill_round_rect(mem, sel_r, self.sc(3), C_ACCENT_SOFT, None);
            }
            draw_text(
                mem,
                self.fonts.ui_search,
                &self.query,
                text_r,
                C_TEXT,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            if self.caret_on && !self.select_all {
                let cx = (text_left + tw + 1).min(text_r.right - 2);
                fill_rect_color(
                    mem,
                    RECT {
                        left: cx,
                        top: sr.top + self.sc(11),
                        right: cx + self.sc(2).max(1),
                        bottom: sr.bottom - self.sc(11),
                    },
                    C_ACCENT,
                );
            }
        }

        // Body clip region
        unsafe {
            let rgn = CreateRectRgn(
                self.body_rect.left,
                self.body_rect.top,
                self.body_rect.right,
                self.body_rect.bottom,
            );
            SelectClipRgn(mem, rgn);
            DeleteObject(rgn);
        }

        let by = self.body_rect.top - self.scroll_y;
        let clip_top = self.body_rect.top;
        let clip_bot = self.body_rect.bottom;

        // Gather icon requests without holding immutable borrow across self.nodes
        let mut icon_requests: Vec<(usize, Vec<String>)> = Vec::new();
        for (ni, node) in self.nodes.iter().enumerate() {
            match node {
                DrawNode::Tile { item, rect, .. } | DrawNode::Row { item, rect, .. } => {
                    if rect.bottom + by >= clip_top && rect.top + by <= clip_bot && !item.icon_paths.is_empty() {
                        icon_requests.push((ni, item.icon_paths.clone()));
                    }
                }
                _ => {}
            }
        }
        let mut resolved_icons: HashMap<usize, HICON> = HashMap::new();
        for (ni, paths) in icon_requests {
            if let Some(h) = self.request_icon(&paths) {
                resolved_icons.insert(ni, h);
            }
        }

        let btn_hovered = matches!(self.hover_target, Some(HitTarget::AllAppsBtn));

        for (ni, node) in self.nodes.iter().enumerate() {
            match node {
                DrawNode::SectionHeader { y, title, button } => {
                    let sy = *y + by;
                    if sy + self.sc(30) < clip_top || sy > clip_bot {
                        continue;
                    }
                    let tr = RECT {
                        left: self.body_rect.left + self.sc(6),
                        top: sy,
                        right: self.body_rect.right - self.sc(100),
                        bottom: sy + self.sc(26),
                    };
                    draw_text(
                        mem,
                        self.fonts.ui_sec,
                        title,
                        tr,
                        C_TEXT,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                    );
                    if let Some((bt, br)) = button {
                        let sr = RECT {
                            left: br.left,
                            top: br.top + by,
                            right: br.right,
                            bottom: br.bottom + by,
                        };
                        fill_round_rect(
                            mem,
                            sr,
                            self.sc(6),
                            if btn_hovered { C_SELECTED } else { C_ELEVATED },
                            Some(if btn_hovered { C_ACCENT_BORDER } else { C_BORDER }),
                        );
                        draw_text(
                            mem,
                            self.fonts.ui_tiny,
                            bt,
                            sr,
                            C_TEXT,
                            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                        );
                    }
                }
                DrawNode::Divider { y } => {
                    let sy = *y + by;
                    if sy >= clip_top && sy <= clip_bot {
                        fill_rect_color(
                            mem,
                            RECT {
                                left: self.body_rect.left + self.sc(6),
                                top: sy,
                                right: self.body_rect.right - self.sc(6),
                                bottom: sy + 1,
                            },
                            C_DIVIDER,
                        );
                    }
                }
                DrawNode::LetterHeader { y, letter } => {
                    let sy = *y + by;
                    if sy + self.sc(24) < clip_top || sy > clip_bot {
                        continue;
                    }
                    draw_text(
                        mem,
                        self.fonts.ui_sec,
                        letter,
                        RECT {
                            left: self.body_rect.left + self.sc(10),
                            top: sy,
                            right: self.body_rect.right,
                            bottom: sy + self.sc(22),
                        },
                        C_ACCENT,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                    );
                }
                DrawNode::Hint { y, text } => {
                    let sy = *y + by;
                    if sy + self.sc(40) < clip_top || sy > clip_bot {
                        continue;
                    }
                    draw_text(
                        mem,
                        self.fonts.ui_small,
                        text,
                        RECT {
                            left: self.body_rect.left + self.sc(8),
                            top: sy,
                            right: self.body_rect.right - self.sc(8),
                            bottom: sy + self.sc(36),
                        },
                        C_TEXT_FAINT,
                        DT_LEFT | DT_WORDBREAK,
                    );
                }
                DrawNode::Tile {
                    rect,
                    nav_idx,
                    item,
                } => {
                    let sr = RECT {
                        left: rect.left,
                        top: rect.top + by,
                        right: rect.right,
                        bottom: rect.bottom + by,
                    };
                    if sr.bottom < clip_top || sr.top > clip_bot {
                        continue;
                    }
                    let active = self.sel == Some(*nav_idx);
                    if active {
                        fill_round_rect(mem, sr, self.sc(8), C_ELEVATED, Some(C_ACCENT_BORDER));
                    }
                    let icon_sz = self.sc(32);
                    let ix = sr.left + (sr.right - sr.left - icon_sz) / 2;
                    let iy = sr.top + self.sc(12);
                    self.draw_item_icon(mem, resolved_icons.get(&ni).copied(), item.glyph, ix, iy, icon_sz);

                    let lr = RECT {
                        left: sr.left + self.sc(4),
                        top: iy + icon_sz + self.sc(6),
                        right: sr.right - self.sc(4),
                        bottom: sr.bottom - self.sc(4),
                    };
                    draw_text(
                        mem,
                        self.fonts.ui_small,
                        &item.title,
                        lr,
                        C_TEXT,
                        DT_CENTER | DT_WORDBREAK | DT_END_ELLIPSIS,
                    );
                }
                DrawNode::Row {
                    rect,
                    nav_idx,
                    item,
                    icon_size,
                    show_sub,
                    show_tag,
                    is_top,
                } => {
                    let sr = RECT {
                        left: rect.left,
                        top: rect.top + by,
                        right: rect.right,
                        bottom: rect.bottom + by,
                    };
                    if sr.bottom < clip_top || sr.top > clip_bot {
                        continue;
                    }
                    let active = self.sel == Some(*nav_idx);
                    if active {
                        fill_round_rect(
                            mem,
                            sr,
                            self.sc(8),
                            if *is_top { C_SELECTED } else { C_ELEVATED },
                            Some(C_ACCENT_BORDER),
                        );
                    } else if *is_top {
                        fill_round_rect(mem, sr, self.sc(8), C_ELEVATED, Some(C_BORDER));
                    }

                    let ix = sr.left + self.sc(10);
                    let iy = sr.top + (sr.bottom - sr.top - *icon_size) / 2;
                    self.draw_item_icon(mem, resolved_icons.get(&ni).copied(), item.glyph, ix, iy, *icon_size);

                    let mut text_right = sr.right - self.sc(12);
                    if *show_tag && !item.tag.is_empty() {
                        let pinned = self.is_pinned(&item.key);
                        let tag_str = if pinned {
                            format!("★ {}", item.tag)
                        } else {
                            item.tag.clone()
                        };
                        let tw = measure_text_width(mem, self.fonts.ui_tiny, &tag_str) + self.sc(14);
                        let th = self.sc(20);
                        let tr = RECT {
                            left: text_right - tw,
                            top: sr.top + (sr.bottom - sr.top - th) / 2,
                            right: text_right,
                            bottom: sr.top + (sr.bottom - sr.top + th) / 2,
                        };
                        fill_round_rect(mem, tr, self.sc(5), C_BG, Some(C_DIVIDER));
                        draw_text(
                            mem,
                            self.fonts.ui_tiny,
                            &tag_str,
                            tr,
                            if pinned { C_ACCENT } else { C_TEXT_FAINT },
                            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                        );
                        text_right = tr.left - self.sc(8);
                    }

                    let tx = ix + *icon_size + self.sc(12);
                    if *show_sub && !item.subtitle.is_empty() {
                        let mid = sr.top + (sr.bottom - sr.top) / 2;
                        draw_text(
                            mem,
                            if *is_top { self.fonts.ui_title } else { self.fonts.ui_body },
                            &item.title,
                            RECT {
                                left: tx,
                                top: sr.top + self.sc(4),
                                right: text_right,
                                bottom: mid + self.sc(2),
                            },
                            C_TEXT,
                            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                        );
                        draw_text(
                            mem,
                            self.fonts.ui_small,
                            &item.subtitle,
                            RECT {
                                left: tx,
                                top: mid,
                                right: text_right,
                                bottom: sr.bottom - self.sc(4),
                            },
                            C_TEXT_DIM,
                            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                        );
                    } else {
                        draw_text(
                            mem,
                            self.fonts.ui_body,
                            &item.title,
                            RECT {
                                left: tx,
                                top: sr.top,
                                right: text_right,
                                bottom: sr.bottom,
                            },
                            C_TEXT,
                            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                        );
                    }
                }
            }
        }

        // Thin scrollbar when scrollable
        if self.max_scroll > 0 {
            let vh = self.body_rect.bottom - self.body_rect.top;
            let total = vh + self.max_scroll;
            let thumb_h = ((vh as i64 * vh as i64) / total as i64).max(self.sc(28) as i64) as i32;
            let thumb_y = self.body_rect.top
                + ((self.scroll_y as i64 * (vh - thumb_h) as i64) / self.max_scroll as i64) as i32;
            let sb_w = self.sc(4).max(3);
            fill_round_rect(
                mem,
                RECT {
                    left: self.body_rect.right - sb_w,
                    top: thumb_y,
                    right: self.body_rect.right,
                    bottom: thumb_y + thumb_h,
                },
                sb_w / 2,
                C_SCROLL_THUMB,
                None,
            );
        }

        // Remove clip region
        unsafe {
            SelectClipRgn(mem, null_mut());
        }

        // Sleek footer (#191919 + 1px divider)
        fill_rect_color(mem, self.footer_rect, C_BG);
        fill_rect_color(
            mem,
            RECT {
                left: 0,
                top: self.footer_rect.top,
                right: self.width,
                bottom: self.footer_rect.top + 1,
            },
            C_DIVIDER,
        );

        let user_hover = matches!(self.hover_target, Some(HitTarget::UserBtn));
        if user_hover {
            fill_round_rect(mem, self.user_rect, self.sc(8), C_ELEVATED, None);
        }
        let av_sz = self.sc(30);
        let av_x = self.user_rect.left + self.sc(8);
        let av_y = self.user_rect.top + (self.user_rect.bottom - self.user_rect.top - av_sz) / 2;
        let av_r = RECT {
            left: av_x,
            top: av_y,
            right: av_x + av_sz,
            bottom: av_y + av_sz,
        };
        fill_ellipse(mem, av_r, C_ACCENT, Some(C_ACCENT_BORDER));
        let initial: String = self
            .username
            .chars()
            .next()
            .map(|c| c.to_uppercase().collect())
            .unwrap_or_else(|| "?".to_string());
        draw_text(
            mem,
            self.fonts.ui_sec,
            &initial,
            av_r,
            C_WHITE,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        draw_text(
            mem,
            self.fonts.ui_body,
            &self.username,
            RECT {
                left: av_r.right + self.sc(10),
                top: self.user_rect.top,
                right: self.user_rect.right - self.sc(8),
                bottom: self.user_rect.bottom,
            },
            C_TEXT,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        let pwr_hover = matches!(self.hover_target, Some(HitTarget::PowerBtn));
        if pwr_hover {
            fill_round_rect(mem, self.power_rect, self.sc(8), C_ELEVATED, Some(C_ACCENT_BORDER));
        }
        draw_text(
            mem,
            self.fonts.icon_md,
            "\u{E7E8}",
            self.power_rect,
            if pwr_hover { C_ACCENT } else { C_TEXT },
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        unsafe {
            BitBlt(hdc, 0, 0, self.width, self.height, mem, 0, 0, SRCCOPY);
        }
    }

    fn draw_item_icon(&self, hdc: HDC, hicon: Option<HICON>, glyph: char, x: i32, y: i32, size: i32) {
        if let Some(h) = hicon {
            unsafe {
                DrawIconEx(hdc, x, y, h, size, size, 0, null_mut(), DI_NORMAL);
            }
            return;
        }
        let r = RECT {
            left: x,
            top: y,
            right: x + size,
            bottom: y + size,
        };
        fill_round_rect(hdc, r, size / 4, C_ACCENT_SOFT, None);
        let mut buf = [0u8; 4];
        let gs = glyph.encode_utf8(&mut buf);
        draw_text(
            hdc,
            if size >= self.sc(32) {
                self.fonts.icon_lg
            } else {
                self.fonts.icon_md
            },
            gs,
            r,
            C_ACCENT,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
    }

    fn open_power_menu(&self) {
        let mut pt = POINT {
            x: self.power_rect.right,
            y: self.power_rect.top - self.sc(6),
        };
        unsafe {
            ClientToScreen(self.hwnd, &mut pt);
        }
        let entries = vec![
            MenuEntry::Item {
                glyph: '\u{E72E}',
                label: "Zablokuj",
                danger: false,
                action: MenuAction::Lock,
            },
            MenuEntry::Item {
                glyph: '\u{F3B1}',
                label: "Wyloguj",
                danger: false,
                action: MenuAction::Logout,
            },
            MenuEntry::Item {
                glyph: '\u{E708}',
                label: "Uśpij",
                danger: false,
                action: MenuAction::Sleep,
            },
            MenuEntry::Separator,
            MenuEntry::Item {
                glyph: '\u{E777}',
                label: "Uruchom ponownie",
                danger: true,
                action: MenuAction::Restart,
            },
            MenuEntry::Item {
                glyph: '\u{E7E8}',
                label: "Zamknij",
                danger: true,
                action: MenuAction::Shutdown,
            },
        ];
        show_popup_menu(self.hwnd, self.dpi, pt.x, pt.y, true, true, entries);
    }

    fn open_item_menu(&self, it: LaunchItem, client_pt: POINT) {
        let mut pt = client_pt;
        unsafe {
            ClientToScreen(self.hwnd, &mut pt);
        }
        let mut entries = vec![MenuEntry::Item {
            glyph: '\u{E768}',
            label: "Otwórz",
            danger: false,
            action: MenuAction::LaunchItem(it.clone(), false, false),
        }];
        if matches!(it.kind, ItemKind::App | ItemKind::Command) {
            let pinned = self.is_pinned(&it.key);
            entries.push(MenuEntry::Item {
                glyph: if pinned { '\u{E77A}' } else { '\u{E718}' },
                label: if pinned { "Odepnij" } else { "Przypnij" },
                danger: false,
                action: MenuAction::TogglePin(it.clone()),
            });
        }
        if matches!(
            it.action,
            LaunchAction::Path(_)
                | LaunchAction::Exe { .. }
                | LaunchAction::ShellUri(_)
                | LaunchAction::RunPs(_)
        ) {
            entries.push(MenuEntry::Item {
                glyph: '\u{E7EF}',
                label: "Uruchom jako administrator",
                danger: false,
                action: MenuAction::LaunchItem(it.clone(), false, true),
            });
        }
        if resolve_item_file_path(&it).is_some() {
            entries.push(MenuEntry::Item {
                glyph: '\u{E838}',
                label: "Otwórz lokalizację pliku",
                danger: false,
                action: MenuAction::LaunchItem(it, true, false),
            });
        }
        show_popup_menu(self.hwnd, self.dpi, pt.x, pt.y, false, false, entries);
    }

    fn move_sel(&mut self, delta: i32) {
        let n = self.nav_items.len();
        if n == 0 {
            return;
        }
        self.sel = Some(match self.sel {
            None => {
                if delta > 0 {
                    0
                } else {
                    n - 1
                }
            }
            Some(cur) if delta.abs() == 1 => {
                ((cur as i32 + delta + n as i32) % n as i32) as usize
            }
            Some(cur) => (cur as i32 + delta).clamp(0, n as i32 - 1) as usize,
        });
        self.ensure_sel_visible();
    }

    fn destroy_resources(&mut self) {
        self.free_backbuffer();
        self.fonts.destroy();
        self.icon_order.clear();
        for (_, h_opt) in self.icons.drain() {
            if let Some(h) = h_opt {
                unsafe {
                    DestroyIcon(h as HICON);
                }
            }
        }
    }
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateRectRgn(x1: i32, y1: i32, x2: i32, y2: i32) -> HGDIOBJ;
    fn SelectClipRgn(hdc: HDC, hrgn: HGDIOBJ) -> i32;
}

// ============================================================================
// Main Window Proc & Entry Point
// ============================================================================

unsafe extern "system" fn main_wnd_proc(
    hwnd: HWND,
    msg: UINT,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    let st = &mut *ptr;

    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            st.paint(hdc);
            EndPaint(hwnd, &ps);
            0
        }
        WM_SIZE => {
            let mut rc = RECT::default();
            GetClientRect(hwnd, &mut rc);
            if rc.right > 0 && rc.bottom > 0 {
                st.width = rc.right;
                st.height = rc.bottom;
                st.free_backbuffer();
                st.rebuild_layout();
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_TIMER => {
            if wp == TIMER_CARET {
                st.caret_on = !st.caret_on;
                InvalidateRect(hwnd, &st.search_rect, 0);
            }
            0
        }
        WM_APP_INDEX | WM_APP_ICON => {
            if st.drain_bg() {
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_MOUSEMOVE => {
            if !st.tracking_mouse {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut tme);
                st.tracking_mouse = true;
            }
            let pt = POINT {
                x: (lp as i16) as i32,
                y: ((lp >> 16) as i16) as i32,
            };
            let hit = st.hit_test(pt);
            match &hit {
                Some(HitTarget::SearchBox) => SetCursor(LoadCursorW(null_mut(), IDC_IBEAM)),
                Some(_) => SetCursor(LoadCursorW(null_mut(), IDC_HAND)),
                None => SetCursor(LoadCursorW(null_mut(), IDC_ARROW)),
            };
            let mut need_paint = false;
            if let Some(HitTarget::Item(idx)) = hit {
                if st.sel != Some(idx) {
                    st.sel = Some(idx);
                    need_paint = true;
                }
            }
            let target_changed = std::mem::discriminant(&hit)
                != std::mem::discriminant(&st.hover_target)
                || match (&hit, &st.hover_target) {
                    (Some(HitTarget::Item(a)), Some(HitTarget::Item(b))) => a != b,
                    _ => false,
                };
            if target_changed {
                st.hover_target = hit;
                need_paint = true;
            }
            if need_paint {
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_MOUSELEAVE => {
            st.tracking_mouse = false;
            if st.hover_target.is_some() {
                st.hover_target = None;
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_MOUSEWHEEL => {
            let delta = ((wp >> 16) as i16) as i32;
            if st.max_scroll > 0 {
                let step = st.sc(54);
                let new_scroll = (st.scroll_y - (delta * step) / 120).clamp(0, st.max_scroll);
                if new_scroll != st.scroll_y {
                    st.scroll_y = new_scroll;
                    st.rebuild_hits();
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            0
        }
        WM_LBUTTONDOWN => {
            let pt = POINT {
                x: (lp as i16) as i32,
                y: ((lp >> 16) as i16) as i32,
            };
            st.select_all = false;
            if let Some(HitTarget::SearchBox) = st.hit_test(pt) {
                st.caret_on = true;
                InvalidateRect(hwnd, &st.search_rect, 0);
            }
            0
        }
        WM_LBUTTONUP => {
            let pt = POINT {
                x: (lp as i16) as i32,
                y: ((lp >> 16) as i16) as i32,
            };
            match st.hit_test(pt) {
                Some(HitTarget::AllAppsBtn) => {
                    st.all_apps = !st.all_apps;
                    st.scroll_y = 0;
                    st.sel = None;
                    st.rebuild_layout();
                    InvalidateRect(hwnd, null(), 0);
                }
                Some(HitTarget::UserBtn) => {
                    let fs_path = find_ferris_bin(&st.cfg_dir, "ferris-settings.exe");
                    if Path::new(&fs_path).is_file() {
                        shell_execute(&fs_path, None, false, false);
                    } else {
                        shell_execute("ms-settings:yourinfo", None, false, false);
                    }
                    PostMessageW(hwnd, WM_CLOSE, 0, 0);
                }
                Some(HitTarget::PowerBtn) => {
                    st.open_power_menu();
                }
                Some(HitTarget::Item(idx)) => {
                    if let Some(it) = st.nav_items.get(idx).cloned() {
                        let ctrl = key_down(VK_CONTROL);
                        let shift = key_down(VK_SHIFT);
                        st.launch_item(&it, ctrl && !shift, ctrl && shift, shift);
                    }
                }
                _ => {}
            }
            0
        }
        WM_RBUTTONUP => {
            let pt = POINT {
                x: (lp as i16) as i32,
                y: ((lp >> 16) as i16) as i32,
            };
            if let Some(HitTarget::Item(idx)) = st.hit_test(pt) {
                if let Some(it) = st.nav_items.get(idx).cloned() {
                    st.sel = Some(idx);
                    InvalidateRect(hwnd, null(), 0);
                    st.open_item_menu(it, pt);
                }
            }
            0
        }
        WM_KEYDOWN => {
            let ctrl = key_down(VK_CONTROL);
            let shift = key_down(VK_SHIFT);
            match wp {
                VK_ESCAPE => {
                    if is_menu_open() {
                        close_active_menu();
                    } else if !st.query.is_empty() {
                        st.query.clear();
                        st.select_all = false;
                        st.scroll_y = 0;
                        st.sel = None;
                        st.rebuild_layout();
                        InvalidateRect(hwnd, null(), 0);
                    } else if st.all_apps {
                        st.all_apps = false;
                        st.scroll_y = 0;
                        st.sel = None;
                        st.rebuild_layout();
                        InvalidateRect(hwnd, null(), 0);
                    } else {
                        PostMessageW(hwnd, WM_CLOSE, 0, 0);
                    }
                }
                VK_DOWN => {
                    st.move_sel(1);
                    InvalidateRect(hwnd, null(), 0);
                }
                VK_UP => {
                    st.move_sel(-1);
                    InvalidateRect(hwnd, null(), 0);
                }
                VK_RIGHT if st.query.is_empty() => {
                    st.move_sel(1);
                    InvalidateRect(hwnd, null(), 0);
                }
                VK_LEFT if st.query.is_empty() => {
                    st.move_sel(-1);
                    InvalidateRect(hwnd, null(), 0);
                }
                VK_TAB => {
                    st.move_sel(if shift { -1 } else { 1 });
                    InvalidateRect(hwnd, null(), 0);
                }
                VK_NEXT => {
                    st.move_sel(6);
                    InvalidateRect(hwnd, null(), 0);
                }
                VK_PRIOR => {
                    st.move_sel(-6);
                    InvalidateRect(hwnd, null(), 0);
                }
                VK_RETURN => {
                    if let Some(idx) = st.sel {
                        if let Some(it) = st.nav_items.get(idx).cloned() {
                            st.launch_item(&it, ctrl && !shift, ctrl && shift, shift);
                        }
                    }
                }
                VK_BACK => {
                    if st.select_all {
                        st.query.clear();
                        st.select_all = false;
                    } else if ctrl {
                        let trimmed = st.query.trim_end();
                        if let Some(pos) = trimmed.rfind(' ') {
                            st.query.truncate(pos + 1);
                        } else {
                            st.query.clear();
                        }
                    } else {
                        st.query.pop();
                    }
                    st.scroll_y = 0;
                    st.caret_on = true;
                    st.rebuild_layout();
                    InvalidateRect(hwnd, null(), 0);
                }
                VK_A if ctrl => {
                    st.select_all = !st.query.is_empty();
                    InvalidateRect(hwnd, &st.search_rect, 0);
                }
                VK_V if ctrl => {
                    if let Some(txt) = get_clipboard_text(hwnd) {
                        let clean: String = txt.chars().filter(|c| !c.is_control()).collect();
                        if !clean.is_empty() {
                            if st.select_all {
                                st.query.clear();
                                st.select_all = false;
                            }
                            st.query.push_str(&clean);
                            st.scroll_y = 0;
                            st.caret_on = true;
                            st.rebuild_layout();
                            InvalidateRect(hwnd, null(), 0);
                        }
                    }
                }
                VK_P if ctrl => {
                    if let Some(idx) = st.sel {
                        if let Some(it) = st.nav_items.get(idx).cloned() {
                            st.toggle_pin(&it);
                            InvalidateRect(hwnd, null(), 0);
                        }
                    }
                }
                _ => {}
            }
            0
        }
        WM_CHAR => {
            if key_down(VK_CONTROL) {
                return 0;
            }
            let unit = wp as u16;
            if (0xD800..=0xDBFF).contains(&unit) {
                st.pending_surrogate = Some(unit);
                return 0;
            }
            let ch = if (0xDC00..=0xDFFF).contains(&unit) {
                if let Some(hi) = st.pending_surrogate.take() {
                    char::decode_utf16([hi, unit]).next().and_then(|r| r.ok())
                } else {
                    None
                }
            } else {
                st.pending_surrogate = None;
                char::from_u32(unit as u32)
            };
            if let Some(c) = ch {
                if !c.is_control() {
                    if st.select_all {
                        st.query.clear();
                        st.select_all = false;
                    }
                    st.query.push(c);
                    st.scroll_y = 0;
                    st.sel = None;
                    st.caret_on = true;
                    st.rebuild_layout();
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            0
        }
        WM_ACTIVATE => {
            if (wp & 0xFFFF) == WA_INACTIVE && !st.closing {
                let elapsed = GetTickCount64().saturating_sub(st.opened_ms);
                let next_win = lp as isize;
                let active_menu = ACTIVE_MENU.lock().ok().and_then(|g| *g);
                if elapsed >= 150 && !is_menu_open() && active_menu != Some(next_win) {
                    PostMessageW(hwnd, WM_CLOSE, 0, 0);
                }
            }
            0
        }
        WM_CLOSE => {
            if !st.closing {
                st.closing = true;
                close_active_menu();
                KillTimer(hwnd, TIMER_CARET);
                DestroyWindow(hwnd);
            }
            0
        }
        WM_DESTROY => {
            let mut b = Box::from_raw(ptr);
            b.destroy_resources();
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED);
    }

    let cls = to_wide("FerrisLauncherWnd");
    // Instant toggle: if already running, close existing instance and exit
    unsafe {
        let existing = FindWindowW(cls.as_ptr(), null());
        if !existing.is_null() {
            PostMessageW(existing, WM_CLOSE, 0, 0);
            CoUninitialize();
            return;
        }
    }

    let hinst = unsafe { GetModuleHandleW(null()) };
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(main_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinst,
        hIcon: null_mut(),
        hCursor: unsafe { LoadCursorW(null_mut(), IDC_ARROW) },
        hbrBackground: null_mut(),
        lpszMenuName: null(),
        lpszClassName: cls.as_ptr(),
        hIconSm: null_mut(),
    };
    unsafe {
        RegisterClassExW(&wc);
    }

    // Determine target monitor from cursor
    let mut cursor = POINT::default();
    let mut work = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1032,
    };
    unsafe {
        GetCursorPos(&mut cursor);
        let mon = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            rcMonitor: RECT::default(),
            rcWork: RECT::default(),
            dwFlags: 0,
        };
        if GetMonitorInfoW(mon, &mut mi) != 0 {
            work = mi.rcWork;
        }
    }

    let title = to_wide("Ferris Start");
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            cls.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            0,
            0,
            640,
            640,
            null_mut(),
            null_mut(),
            hinst,
            null_mut(),
        )
    };
    if hwnd.is_null() {
        unsafe { CoUninitialize() };
        return;
    }

    let dpi = unsafe {
        let d = GetDpiForWindow(hwnd);
        if d == 0 { 96 } else { d }
    };
    let sc = |v: i32| (v * dpi as i32 + 48) / 96;
    let w = sc(640).min(work.right - work.left - sc(24));
    let h = sc(620).min(work.bottom - work.top - sc(24));
    let x = work.left + (work.right - work.left - w) / 2;
    let y = work.bottom - h - sc(12);

    let cfg_dir = resolve_ferris_dir();
    let pins_path = cfg_dir.join("launcher-pins.txt");
    let pins = fs::read_to_string(&pins_path)
        .ok()
        .map(|s| parse_pins(&s))
        .filter(|v| !v.is_empty())
        .unwrap_or_else(default_pins);

    let hist_path = cfg_dir.join("launcher-history.txt");
    let history = fs::read_to_string(&hist_path)
        .ok()
        .map(|s| parse_history_records(&s))
        .unwrap_or_default();

    let (tx, rx) = mpsc::channel();
    let (icon_tx, icon_rx) = mpsc::channel::<IconReq>();
    let mut state = Box::new(AppState {
        hwnd,
        dpi,
        width: w,
        height: h,
        fonts: Fonts::create(dpi),
        commands: build_commands(&cfg_dir),
        settings: build_settings_items(),
        index: Vec::new(),
        indexing: true,
        pins,
        history,
        icons: HashMap::new(),
        icon_order: VecDeque::new(),
        pending_icons: HashSet::new(),
        cfg_dir,
        username: get_username(),
        opened_ms: unsafe { GetTickCount64() },
        closing: false,
        query: String::new(),
        pending_surrogate: None,
        select_all: false,
        caret_on: true,
        all_apps: false,
        scroll_y: 0,
        max_scroll: 0,
        sel: None,
        hover_target: None,
        tracking_mouse: false,
        search_rect: RECT::default(),
        body_rect: RECT::default(),
        footer_rect: RECT::default(),
        user_rect: RECT::default(),
        power_rect: RECT::default(),
        nodes: Vec::new(),
        nav_items: Vec::new(),
        hits: Vec::new(),
        mem_dc: null_mut(),
        mem_bmp: null_mut(),
        mem_old_bmp: null_mut(),
        buf_w: 0,
        buf_h: 0,
        rx,
        tx: tx.clone(),
        icon_tx,
    });

    // Extract pinned real Windows 11 icons upfront (only ~8 .exe files, <10ms) so Home paints crisp immediately
    state.preload_pinned_icons_sync();
    state.rebuild_layout();

    let state_ptr = Box::into_raw(state);
    unsafe {
        if let Ok(mut g) = MAIN_HWND.lock() {
            *g = Some(hwnd as isize);
        }
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
        apply_dwm_fluent(hwnd, C_BORDER);
        SetWindowPos(hwnd, null_mut(), x, y, w, h, SWP_NOZORDER | SWP_SHOWWINDOW);
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        SetForegroundWindow(hwnd);
        SetFocus(hwnd);
        SetTimer(hwnd, TIMER_CARET, 530, null());
    }

    // Spawn single background STA icon loader (batches WM_APP_ICON every 6 resolved icons)
    let icon_bg_tx = tx.clone();
    let icon_hwnd_raw = hwnd as isize;
    thread::spawn(move || unsafe {
        let _ = CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED);
        const BATCH_SIZE: usize = 6;
        'outer: loop {
            let first = match icon_rx.recv() {
                Ok(req) => req,
                Err(_) => break,
            };
            let mut pending_posts: usize = 0;
            let mut req_opt = Some(first);
            while let Some(req) = req_opt {
                let icon = extract_icon_for_paths(&req.paths, req.size_px);
                if icon_bg_tx.send(BgMsg::IconReady(req.key, icon)).is_err() {
                    if let Some(h) = icon {
                        DestroyIcon(h as HICON);
                    }
                    break 'outer;
                }
                pending_posts += 1;
                if pending_posts >= BATCH_SIZE {
                    PostMessageW(icon_hwnd_raw as HWND, WM_APP_ICON, 0, 0);
                    pending_posts = 0;
                }
                req_opt = icon_rx.try_recv().ok();
            }
            if pending_posts > 0 {
                PostMessageW(icon_hwnd_raw as HWND, WM_APP_ICON, 0, 0);
            }
        }
        CoUninitialize();
    });

    // Spawn background Start Menu indexer
    let hwnd_raw = hwnd as isize;
    thread::spawn(move || unsafe {
        let items = scan_start_menu();
        let _ = tx.send(BgMsg::IndexReady(items));
        PostMessageW(hwnd_raw as HWND, WM_APP_INDEX, 0, 0);
    });

    // Message loop
    let mut msg: MSG = unsafe { zeroed() };
    unsafe {
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        CoUninitialize();
    }
}

// ============================================================================
// Unit Tests (Pure domain logic)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn math_basic_and_precedence() {
        assert_eq!(eval_math("2+2*3"), Some(8.0));
        assert_eq!(eval_math("(2+2)*3"), Some(12.0));
        assert_eq!(eval_math("2^3^2"), Some(512.0));
        assert_eq!(eval_math("10 % 3"), Some(1.0));
        assert_eq!(eval_math("12 × 5 ÷ 3"), Some(20.0));
        assert_eq!(eval_math("2,5 + 1,5"), Some(4.0));
        assert_eq!(eval_math("-5 + 12"), Some(7.0));
    }

    #[test]
    fn math_functions_and_constants() {
        assert!((eval_math("sqrt(144)").unwrap() - 12.0).abs() < 1e-12);
        assert!((eval_math("sin(0)").unwrap()).abs() < 1e-12);
        assert!((eval_math("cos(0)").unwrap() - 1.0).abs() < 1e-12);
        assert!((eval_math("abs(-42.5)").unwrap() - 42.5).abs() < 1e-12);
        assert!((eval_math("log(1000)").unwrap() - 3.0).abs() < 1e-12);
        assert!((eval_math("ln(e)").unwrap() - 1.0).abs() < 1e-12);
        assert!((eval_math("pi * 2").unwrap() - std::f64::consts::TAU).abs() < 1e-12);
        assert_eq!(eval_math("round(3.6)"), Some(4.0));
        assert_eq!(eval_math("floor(3.9)"), Some(3.0));
        assert_eq!(eval_math("ceil(3.1)"), Some(4.0));
    }

    #[test]
    fn math_errors_and_formatting() {
        assert_eq!(eval_math("1/0"), None);
        assert_eq!(eval_math("10%0"), None);
        assert_eq!(eval_math("sqrt(-1)"), None);
        assert_eq!(eval_math("2 + "), None);
        assert_eq!(eval_math("foo(1)"), None);
        assert_eq!(format_math(1234567.0), "1 234 567");
        assert_eq!(format_math(-1000.0), "-1 000");
        assert_eq!(format_math(3.5), "3.5");
        assert_eq!(format_math(0.0), "0");
    }

    #[test]
    fn math_detection() {
        assert!(looks_like_math("2+2"));
        assert!(looks_like_math("(10 + 5) * 3"));
        assert!(looks_like_math("12×4"));
        assert!(!looks_like_math("notepad"));
        assert!(!looks_like_math("7zip"));
        assert!(!looks_like_math("++"));
    }

    #[test]
    fn scoring_and_ranking() {
        assert_eq!(score_query("terminal", "terminal"), 1000);
        assert!(score_query("terminal", "term") > score_query("my terminal", "term"));
        assert!(score_query("visual studio code", "vsc") >= 560);
        assert!(score_query("eksplorator", "spl") > 0);
        assert_eq!(score_query("calculator", "zzz"), -1);
    }

    #[test]
    fn dotnet_ticks_roundtrip() {
        let ticks = 639_333_235_925_737_953i64;
        let unix = dotnet_ticks_to_unix(ticks);
        assert!(unix > 1_700_000_000);
        let back = unix_to_dotnet_ticks(unix);
        assert_eq!(back / TICKS_PER_SEC, ticks / TICKS_PER_SEC);
    }

    #[test]
    fn history_and_pins_persistence() {
        let hist_txt = "9\t639333235925737953\tcmd:settings\r\n2\tcmd:explorer\r\n";
        let recs = parse_history_records(hist_txt);
        assert_eq!(recs.len(), 2);
        assert_eq!(recs[0].key, "cmd:settings");
        assert_eq!(recs[0].count, 9);
        assert!(recs[0].last_unix > 0);
        let formatted = format_history_records(&recs);
        assert!(formatted.contains("cmd:settings"));
        assert!(formatted.contains("cmd:explorer"));

        let pins = parse_pins("\u{FEFF}cmd:terminal\r\n\r\nCMD:TERMINAL\r\ncmd:settings\r\n");
        assert_eq!(pins, vec!["cmd:terminal", "cmd:settings"]);
    }

    #[test]
    fn shortcut_filters_and_routing() {
        assert!(is_excluded_shortcut("Uninstall App"));
        assert!(is_excluded_shortcut("Odinstaluj grę"));
        assert!(is_excluded_shortcut("README"));
        assert!(is_excluded_shortcut("desktop"));
        assert!(!is_excluded_shortcut("RustRover 2026.3.3"));

        assert!(is_excluded_recent("{1234-guid}"));
        assert!(is_excluded_recent("ms-settings"));
        assert!(!is_excluded_recent("report.pdf"));

        let cmds = build_commands(Path::new(r"C:\Users\test\.config\ferris-bar"));
        let find = |k: &str| cmds.iter().find(|c| c.key == k).unwrap();
        assert_eq!(find("cmd:settings").title, "Ustawienia");
        match &find("cmd:settings").action {
            LaunchAction::Exe { primary, .. } => assert!(primary.ends_with("ferris-settings.exe")),
            _ => panic!("expected Exe"),
        }
        match &find("cmd:taskmgr").action {
            LaunchAction::Exe { primary, .. } => assert!(primary.ends_with("ferris-taskmgr.exe")),
            _ => panic!("expected Exe"),
        }
        match &find("cmd:explorer").action {
            LaunchAction::Exe { primary, .. } => assert!(primary.ends_with("ferris-files.exe")),
            _ => panic!("expected Exe"),
        }
        match &find("cmd:terminal").action {
            LaunchAction::Exe { primary, .. } => assert!(primary.ends_with("ferris-sh.exe")),
            _ => panic!("expected Exe"),
        }
    }

    #[test]
    fn url_encode_and_groups() {
        assert_eq!(url_encode("rust win32 gui"), "rust+win32+gui");
        assert_eq!(url_encode("a&b=c"), "a%26b%3Dc");
        assert_eq!(first_letter_group("terminal"), "T");
        assert_eq!(first_letter_group("7-Zip"), "#");
        assert_eq!(rel_time_pl(1000, 1020), "Przed chwilą");
        assert_eq!(rel_time_pl(1000, 1300), "5 min temu");
        assert_eq!(rel_time_pl(1000, 1000 + 7200), "2 godz. temu");
        assert_eq!(rel_time_pl(1000, 1000 + 100_000), "Wczoraj");
        assert_eq!(rel_time_pl(1000, 1000 + 3 * 86_400), "3 dni temu");
    }

    #[test]
    fn search_modes() {
        let cmds = build_commands(Path::new("."));
        let sets = build_settings_items();
        let counts = HashMap::new();

        let math_res = build_search_results("= 12 * 12", &cmds, &sets, &[], &counts);
        assert_eq!(math_res.len(), 1);
        assert_eq!(math_res[0].kind, ItemKind::Calc);
        assert_eq!(math_res[0].title, "= 144");

        let auto_math = build_search_results("6*7", &cmds, &sets, &[], &counts);
        assert_eq!(auto_math[0].kind, ItemKind::Calc);
        assert_eq!(auto_math[0].title, "= 42");

        let sh_res = build_search_results("> dir", &cmds, &sets, &[], &counts);
        assert_eq!(sh_res.len(), 1);
        assert_eq!(sh_res[0].kind, ItemKind::Shell);
        assert_eq!(sh_res[0].title, "dir");

        let web_res = build_search_results("? rust lang", &cmds, &sets, &[], &counts);
        assert_eq!(web_res.len(), 1);
        assert_eq!(web_res[0].kind, ItemKind::Web);

        let app_res = build_search_results("taskmgr", &cmds, &sets, &[], &counts);
        assert_eq!(app_res[0].key, "cmd:taskmgr");
        assert!(app_res.iter().any(|r| r.kind == ItemKind::Web));
    }
}
