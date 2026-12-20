//! Pure search, ranking, math-eval, and command-table logic ported from
//! `modules/FerrisLauncher.cs` (zero external crates, `std` only, edition 2021).

use std::collections::{HashMap, HashSet};

/// Maximum number of ranked results returned for a text query.
pub const MAX_SEARCH_RESULTS: usize = 40;
/// Maximum number of pinned items shown on the launcher home grid.
pub const MAX_PINS: usize = 18;
/// Maximum number of recent items shown on the launcher home view.
pub const MAX_RECENT: usize = 6;
/// Maximum number of history entries persisted.
pub const MAX_HISTORY_ENTRIES: usize = 300;

/// Original Windows icon paths used by built-in commands & settings.
pub const ICON_WT_FALLBACK_PS: &str =
    r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe";
pub const ICON_CMD: &str = r"C:\Windows\System32\cmd.exe";
pub const ICON_EXPLORER: &str = r"C:\Windows\explorer.exe";
pub const ICON_SYSTEM_SETTINGS: &str = r"C:\Windows\ImmersiveControlPanel\SystemSettings.exe";
pub const ICON_CONTROL: &str = r"C:\Windows\System32\control.exe";
pub const ICON_TASKMGR: &str = r"C:\Windows\System32\taskmgr.exe";
pub const ICON_CALC: &str = r"C:\Windows\System32\calc.exe";

/// Default pinned launcher keys (matches `FerrisLauncher.cs`).
pub const DEFAULT_PINS: &[&str] = &[
    "cmd:terminal",
    "cmd:explorer",
    "cmd:yazi",
    "cmd:settings",
    "cmd:taskmgr",
    "cmd:powershell",
    "cmd:calc",
    "cmd:control",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    App,
    Command,
    Calc,
    Shell,
    Web,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchAction {
    pub target: String,
    pub args: Option<String>,
    pub fallback_target: Option<String>,
    pub fallback_args: Option<String>,
    pub hidden: bool,
    pub is_lock: bool,
}

impl LaunchAction {
    pub fn exec(target: impl Into<String>, args: Option<impl Into<String>>) -> Self {
        Self {
            target: target.into(),
            args: args.map(Into::into),
            fallback_target: None,
            fallback_args: None,
            hidden: false,
            is_lock: false,
        }
    }

    pub fn with_fallback(
        mut self,
        target: impl Into<String>,
        args: Option<impl Into<String>>,
    ) -> Self {
        self.fallback_target = Some(target.into());
        self.fallback_args = args.map(Into::into);
        self
    }

    pub fn hidden(mut self) -> Self {
        self.hidden = true;
        self
    }

    pub fn lock() -> Self {
        Self {
            target: String::new(),
            args: None,
            fallback_target: None,
            fallback_args: None,
            hidden: false,
            is_lock: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchItem {
    pub key: String,
    pub title: String,
    pub subtitle: String,
    pub path: Option<String>,
    pub glyph: String,
    pub tag: String,
    pub kind: ItemKind,
    pub is_doc: bool,
    pub icon_paths: Vec<String>,
    pub lower: String,
    pub action: Option<LaunchAction>,
}

impl LaunchItem {
    pub fn command(
        id: &str,
        title: &str,
        subtitle: &str,
        alias: &str,
        glyph: &str,
        icon_paths: Vec<String>,
        action: LaunchAction,
    ) -> Self {
        let lower = if alias.is_empty() {
            title.to_lowercase()
        } else {
            format!("{} {}", title, alias).to_lowercase()
        };
        Self {
            key: format!("cmd:{}", id),
            title: title.to_string(),
            subtitle: subtitle.to_string(),
            path: None,
            glyph: glyph.to_string(),
            tag: "Polecenie".to_string(),
            kind: ItemKind::Command,
            is_doc: false,
            icon_paths,
            lower,
            action: Some(action),
        }
    }

    pub fn app(title: &str, subtitle: &str, path: &str) -> Self {
        Self {
            key: path.to_string(),
            title: title.to_string(),
            subtitle: subtitle.to_string(),
            path: Some(path.to_string()),
            glyph: "\u{E8A9}".to_string(),
            tag: "Aplikacja".to_string(),
            kind: ItemKind::App,
            is_doc: false,
            icon_paths: Vec::new(),
            lower: title.to_lowercase(),
            action: Some(LaunchAction::exec(path, None::<String>)),
        }
    }

    pub fn document(title: &str, subtitle: &str, path: &str) -> Self {
        let mut item = Self::app(title, subtitle, path);
        item.is_doc = true;
        item.tag = "Dokument".to_string();
        item
    }
}

/// Usage history record matching `FerrisLauncher.cs` `HistEntry`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HistEntry {
    pub count: u32,
    pub last_ticks: i64,
}

impl Default for HistEntry {
    fn default() -> Self {
        Self {
            count: 0,
            last_ticks: 0,
        }
    }
}

/// Parsed query mode matching `BuildSearch` in `FerrisLauncher.cs`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueryMode {
    Empty,
    Shell(String),
    Web(String),
    CalcOnly(String),
    Search { query: String, math_expr: Option<String> },
}

pub fn parse_query_mode(raw: &str) -> QueryMode {
    let q = raw.trim();
    if q.is_empty() {
        return QueryMode::Empty;
    }
    if let Some(rest) = q.strip_prefix('>') {
        return QueryMode::Shell(rest.trim().to_string());
    }
    if let Some(rest) = q.strip_prefix('?') {
        return QueryMode::Web(rest.trim().to_string());
    }
    if let Some(rest) = q.strip_prefix('=') {
        return QueryMode::CalcOnly(rest.trim().to_string());
    }
    let math_expr = if looks_like_math(q) {
        Some(q.to_string())
    } else {
        None
    };
    QueryMode::Search {
        query: q.to_string(),
        math_expr,
    }
}

/// Resolves Windows Terminal / PowerShell / cmd icon candidates in priority order.
pub fn resolve_terminal_icon_paths(local_app_data: Option<&str>, path_env: Option<&str>) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    let mut push_unique = |p: String| {
        let key = p.to_lowercase();
        if seen.insert(key) {
            out.push(p);
        }
    };

    if let Some(local) = local_app_data {
        let local = local.trim();
        if !local.is_empty() {
            let sep = if local.ends_with('\\') || local.ends_with('/') {
                ""
            } else {
                "\\"
            };
            push_unique(format!("{}{}Microsoft\\WindowsApps\\wt.exe", local, sep));
        }
    }

    if let Some(path_var) = path_env {
        for dir in path_var.split(';').map(str::trim).filter(|d| !d.is_empty()) {
            let candidate = if dir.ends_with('\\') || dir.ends_with('/') {
                format!("{}wt.exe", dir)
            } else {
                format!("{}\\wt.exe", dir)
            };
            if std::path::Path::new(&candidate).exists() {
                push_unique(candidate);
            }
        }
    }

    push_unique(ICON_WT_FALLBACK_PS.to_string());
    push_unique(ICON_CMD.to_string());
    out
}

/// Joins a config directory with a FerrisShell binary name.
fn ferris_bin(cfg_dir: &str, exe: &str) -> String {
    let trimmed = cfg_dir.trim_end_matches(|c| c == '\\' || c == '/');
    if trimmed.is_empty() {
        exe.to_string()
    } else {
        format!("{}\\{}", trimmed, exe)
    }
}

/// Builds the built-in command table using FerrisShell executables with
/// original Windows icon paths and native fallbacks.
pub fn build_commands(cfg_dir: &str) -> Vec<LaunchItem> {
    let ferris_sh = ferris_bin(cfg_dir, "ferris-sh.exe");
    let ferris_files = ferris_bin(cfg_dir, "ferris-files.exe");
    let ferris_settings = ferris_bin(cfg_dir, "ferris-settings.exe");
    let ferris_taskmgr = ferris_bin(cfg_dir, "ferris-taskmgr.exe");

    let local_app = std::env::var("LOCALAPPDATA").ok();
    let path_env = std::env::var("PATH").ok();
    let term_icons = resolve_terminal_icon_paths(local_app.as_deref(), path_env.as_deref());

    vec![
        LaunchItem::command(
            "terminal",
            "Terminal",
            "Ferris Shell",
            "wt console ferris-sh terminal shell",
            "\u{E756}",
            term_icons,
            LaunchAction::exec(ferris_sh, None::<String>)
                .with_fallback("wt.exe", None::<String>),
        ),
        LaunchItem::command(
            "yazi",
            "Yazi",
            "Terminalowy menedżer plików",
            "files yazi",
            "\u{E8B7}",
            vec![ICON_CMD.to_string(), ICON_WT_FALLBACK_PS.to_string()],
            LaunchAction::exec("wt.exe", Some("yazi"))
                .with_fallback("cmd.exe", Some("/c yazi")),
        ),
        LaunchItem::command(
            "explorer",
            "Eksplorator",
            "Ferris Files",
            "pliki eksplorator eksplorator plików explorer files ferris-files",
            "\u{EC50}",
            vec![ICON_EXPLORER.to_string()],
            LaunchAction::exec(ferris_files, None::<String>)
                .with_fallback("explorer.exe", None::<String>),
        ),
        LaunchItem::command(
            "settings",
            "Ustawienia",
            "Ustawienia FerrisShell",
            "settings ustawienia ferris-settings",
            "\u{E713}",
            vec![ICON_SYSTEM_SETTINGS.to_string(), ICON_CONTROL.to_string()],
            LaunchAction::exec(ferris_settings, None::<String>)
                .with_fallback("ms-settings:", None::<String>),
        ),
        LaunchItem::command(
            "taskmgr",
            "Menedżer zadań",
            "Procesy i wydajność",
            "task manager taskmgr ferris-taskmgr procesy",
            "\u{E9D9}",
            vec![ICON_TASKMGR.to_string()],
            LaunchAction::exec(ferris_taskmgr, None::<String>)
                .with_fallback("taskmgr.exe", None::<String>),
        ),
        LaunchItem::command(
            "powershell",
            "PowerShell",
            "Windows PowerShell",
            "pwsh shell",
            "\u{E756}",
            vec![ICON_WT_FALLBACK_PS.to_string()],
            LaunchAction::exec("powershell.exe", None::<String>),
        ),
        LaunchItem::command(
            "control",
            "Panel sterowania",
            "Klasyczny panel sterowania",
            "control panel",
            "\u{E8A7}",
            vec![ICON_CONTROL.to_string()],
            LaunchAction::exec("control.exe", None::<String>),
        ),
        LaunchItem::command(
            "calc",
            "Kalkulator",
            "Windows Calculator",
            "calculator calc",
            "\u{E8EF}",
            vec![ICON_CALC.to_string()],
            LaunchAction::exec("calc.exe", None::<String>),
        ),
        LaunchItem::command(
            "lock",
            "Zablokuj",
            "Zablokuj komputer",
            "lock",
            "\u{E72E}",
            Vec::new(),
            LaunchAction::lock(),
        ),
    ]
}

/// Builds the built-in Windows settings shortcuts matching `BuildSettings()`.
pub fn build_settings() -> Vec<LaunchItem> {
    let entries: &[(&str, &str, &str, &str)] = &[
        ("network", "Sieć i Internet", "wifi network ethernet", "\u{E774}"),
        ("bluetooth", "Bluetooth i urządzenia", "devices", "\u{E702}"),
        ("display", "Ekran", "display monitor resolution", "\u{E7F4}"),
        ("sound", "Dźwięk", "sound audio volume", "\u{E767}"),
        ("personalization", "Personalizacja", "theme wallpaper", "\u{E771}"),
        ("appsfeatures", "Aplikacje i funkcje", "apps uninstall", "\u{E71D}"),
        ("windowsupdate", "Windows Update", "update", "\u{E895}"),
        ("powersleep", "Zasilanie i bateria", "power battery sleep", "\u{E83F}"),
    ];

    entries
        .iter()
        .map(|(id, title, alias, glyph)| {
            let mut item = LaunchItem::command(
                &format!("set-{}", id),
                title,
                "Ustawienia",
                alias,
                glyph,
                vec![ICON_SYSTEM_SETTINGS.to_string()],
                LaunchAction::exec(format!("ms-settings:{}", id), None::<String>),
            );
            item.tag = "Ustawienia".to_string();
            item
        })
        .collect()
}

/// Fuzzy score matching `FerrisLauncher.cs` `Score(name, q)`.
/// Expects both `name` and `q` to already be lowercased.
pub fn score(name: &str, q: &str) -> Option<i32> {
    if name.is_empty() || q.is_empty() {
        return None;
    }
    if name == q {
        return Some(1000);
    }

    let name_chars: Vec<char> = name.chars().collect();
    let q_chars: Vec<char> = q.chars().collect();

    if name.starts_with(q) {
        let diff = name_chars.len().saturating_sub(q_chars.len()).min(50) as i32;
        return Some(850 - diff);
    }

    let words: Vec<&str> = name
        .split(|c: char| matches!(c, ' ' | '-' | '_' | '.' | '('))
        .filter(|w| !w.is_empty())
        .collect();

    if words.iter().any(|w| w.starts_with(q)) {
        let penalty = name_chars.len().min(50) as i32;
        return Some(650 - penalty);
    }

    if words.len() > 1 {
        let initials: String = words.iter().filter_map(|w| w.chars().next()).collect();
        if initials.starts_with(q) {
            return Some(560);
        }
    }

    if let Some(byte_idx) = name.find(q) {
        let char_idx = name[..byte_idx].chars().count().min(50) as i32;
        return Some(450 - char_idx);
    }

    // Fuzzy subsequence must begin at a word boundary.
    let q0 = q_chars[0];
    if !words.iter().any(|w| w.chars().next() == Some(q0)) {
        return None;
    }

    let mut qi = 0usize;
    let mut gaps = 0usize;
    let mut last: Option<usize> = None;
    for (i, ch) in name_chars.iter().enumerate() {
        if qi >= q_chars.len() {
            break;
        }
        if *ch == q_chars[qi] {
            if let Some(prev) = last {
                gaps += i - prev - 1;
            }
            last = Some(i);
            qi += 1;
        }
    }

    if qi == q_chars.len() {
        let penalty = (gaps * 4).min(150) as i32;
        Some(200 - penalty)
    } else {
        None
    }
}

/// Computes the combined ranking score used to sort search matches.
pub fn rank_score(match_score: i32, item: &LaunchItem, history_count: u32) -> i32 {
    let hist_bonus = (history_count.saturating_mul(15)).min(150) as i32;
    let cmd_bonus = if item.kind == ItemKind::Command { 5 } else { 0 };
    let doc_penalty = if item.is_doc { 40 } else { 0 };
    match_score + hist_bonus + cmd_bonus - doc_penalty
}

/// Returns `true` if `q` looks like an inline arithmetic expression.
pub fn looks_like_math(q: &str) -> bool {
    let q = q.trim();
    if q.chars().count() < 2 || !q.chars().any(|c| c.is_ascii_digit()) {
        return false;
    }
    let mut has_op = false;
    for c in q.chars() {
        if matches!(c, '+' | '-' | '*' | '/' | '%' | '^' | '×' | '÷') {
            has_op = true;
        } else if !(c.is_ascii_digit() || c.is_whitespace() || matches!(c, '.' | ',' | '(' | ')')) {
            return false;
        }
    }
    has_op
}

/// Percent-encodes a query string for URL inclusion (RFC 3986 unreserved kept).
pub fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            const HEX: &[u8; 16] = b"0123456789ABCDEF";
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
    }
    out
}

/// Builds a web search item pointing to Google in the default browser.
pub fn web_item(term: &str) -> LaunchItem {
    let url = format!("https://www.google.com/search?q={}", percent_encode(term));
    LaunchItem {
        key: "web".to_string(),
        title: format!("Szukaj w sieci: \"{}\"", term),
        subtitle: "Domyślna przeglądarka".to_string(),
        path: None,
        glyph: "\u{E774}".to_string(),
        tag: "Internet".to_string(),
        kind: ItemKind::Web,
        is_doc: false,
        icon_paths: Vec::new(),
        lower: String::new(),
        action: Some(LaunchAction::exec(url, None::<String>)),
    }
}

/// Builds a calculator result item for an expression.
pub fn calc_item(expr: &str) -> LaunchItem {
    let trimmed = expr.trim();
    if trimmed.is_empty() {
        return LaunchItem {
            key: "calc".to_string(),
            title: "Wpisz wyrażenie…".to_string(),
            subtitle: "sqrt sin cos tan ln log abs ^ % pi e".to_string(),
            path: None,
            glyph: "\u{E8EF}".to_string(),
            tag: "Matematyka".to_string(),
            kind: ItemKind::Calc,
            is_doc: false,
            icon_paths: Vec::new(),
            lower: String::new(),
            action: None,
        };
    }

    match eval_math(trimmed) {
        Some(v) => {
            let formatted = format_math(v);
            LaunchItem {
                key: "calc".to_string(),
                title: format!("= {}", formatted),
                subtitle: format!("{}   ·   ↵ kopiuj wynik", trimmed),
                path: None,
                glyph: "\u{E8EF}".to_string(),
                tag: "Matematyka".to_string(),
                kind: ItemKind::Calc,
                is_doc: false,
                icon_paths: Vec::new(),
                lower: String::new(),
                // Action target carries the raw copyable numeric string.
                action: Some(LaunchAction::exec(formatted.replace(' ', ""), None::<String>)),
            }
        }
        None => LaunchItem {
            key: "calc".to_string(),
            title: "…".to_string(),
            subtitle: "sqrt sin cos tan ln log abs ^ % pi e".to_string(),
            path: None,
            glyph: "\u{E8EF}".to_string(),
            tag: "Matematyka".to_string(),
            kind: ItemKind::Calc,
            is_doc: false,
            icon_paths: Vec::new(),
            lower: String::new(),
            action: None,
        },
    }
}

/// Builds a shell execution item for `> cmd`.
pub fn shell_item(cmd: &str) -> LaunchItem {
    let trimmed = cmd.trim();
    let action = if trimmed.is_empty() {
        None
    } else {
        let esc = trimmed.replace('"', "\\\"");
        Some(LaunchAction::exec(
            "powershell.exe",
            Some(format!("-NoExit -Command \"{}\"", esc)),
        ))
    };
    LaunchItem {
        key: "shell".to_string(),
        title: if trimmed.is_empty() {
            "Wpisz polecenie…".to_string()
        } else {
            trimmed.to_string()
        },
        subtitle: "Uruchom w PowerShell  ·  Shift+↵ w tle".to_string(),
        path: None,
        glyph: "\u{E756}".to_string(),
        tag: "Powłoka".to_string(),
        kind: ItemKind::Shell,
        is_doc: false,
        icon_paths: Vec::new(),
        lower: String::new(),
        action,
    }
}

/// Runs the full `FerrisLauncher.cs` search & ranking pipeline over `items`.
pub fn search(
    raw_query: &str,
    items: &[LaunchItem],
    history: &HashMap<String, HistEntry>,
) -> Vec<LaunchItem> {
    match parse_query_mode(raw_query) {
        QueryMode::Empty => Vec::new(),
        QueryMode::Shell(cmd) => vec![shell_item(&cmd)],
        QueryMode::Web(term) => {
            if term.is_empty() {
                Vec::new()
            } else {
                vec![web_item(&term)]
            }
        }
        QueryMode::CalcOnly(expr) => vec![calc_item(&expr)],
        QueryMode::Search { query, math_expr } => {
            let mut res = Vec::new();
            let has_math = math_expr.is_some();
            if let Some(expr) = math_expr {
                res.push(calc_item(&expr));
            }

            let lq = query.to_lowercase();
            let mut scored: Vec<(i32, usize, &LaunchItem)> = items
                .iter()
                .filter_map(|item| {
                    let s = score(&item.lower, &lq)?;
                    let h = history.get(&item.key).map_or(0, |e| e.count);
                    Some((rank_score(s, item, h), item.title.chars().count(), item))
                })
                .collect();

            scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
            res.extend(
                scored
                    .into_iter()
                    .take(MAX_SEARCH_RESULTS)
                    .map(|(_, _, item)| item.clone()),
            );

            if !has_math {
                res.push(web_item(&query));
            }
            res
        }
    }
}

/// Returns the default pin keys.
pub fn default_pins() -> Vec<String> {
    DEFAULT_PINS.iter().map(|s| (*s).to_string()).collect()
}

/// Parses `launcher-pins.txt` content into deduplicated pin keys.
pub fn parse_pins(content: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for line in content.lines() {
        let s = line.trim();
        if !s.is_empty() && seen.insert(s.to_string()) {
            out.push(s.to_string());
        }
    }
    out
}

/// Formats pin keys for `launcher-pins.txt`.
pub fn format_pins(pins: &[String]) -> String {
    let mut out = pins.join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

/// Parses `launcher-history.txt` (supports v2 `count\tticks\tkey` and v1 `count\tkey`).
pub fn parse_history(content: &str) -> HashMap<String, HistEntry> {
    let mut map = HashMap::new();
    for line in content.lines() {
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
        let last_ticks = if parts.len() >= 3 {
            parts[1]
                .trim()
                .parse::<i64>()
                .ok()
                .filter(|&t| t > 0)
                .unwrap_or(0)
        } else {
            0
        };
        map.insert(key.to_string(), HistEntry { count, last_ticks });
    }
    map
}

/// Formats history entries sorted by recency (descending), capped at `max_entries`.
pub fn format_history(history: &HashMap<String, HistEntry>, max_entries: usize) -> String {
    let mut rows: Vec<(&String, &HistEntry)> = history.iter().collect();
    rows.sort_by(|a, b| {
        b.1.last_ticks
            .cmp(&a.1.last_ticks)
            .then_with(|| a.0.cmp(b.0))
    });
    let mut out = String::new();
    for (key, entry) in rows.into_iter().take(max_entries) {
        out.push_str(&format!("{}\t{}\t{}\n", entry.count, entry.last_ticks, key));
    }
    out
}

// ================================================================ math evaluator

struct MathEval {
    chars: Vec<char>,
    pos: usize,
}

/// Evaluates an arithmetic expression matching `FerrisLauncher.cs` `MathEval`.
pub fn eval_math(expr: &str) -> Option<f64> {
    let normalized = expr
        .replace(',', ".")
        .replace('×', "*")
        .replace('÷', "/")
        .replace("**", "^");
    let mut m = MathEval {
        chars: normalized.chars().collect(),
        pos: 0,
    };
    let v = m.parse_expr()?;
    m.ws();
    if m.pos == m.chars.len() && v.is_finite() {
        Some(v)
    } else {
        None
    }
}

/// Formats a finite math result with space-separated thousands for integers.
pub fn format_math(v: f64) -> String {
    if (v - v.round()).abs() < 1e-12 && v.abs() < 1e15 {
        let rounded = v.round() as i64;
        let neg = rounded < 0;
        let digits = rounded.unsigned_abs().to_string();
        let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
        if neg {
            out.push('-');
        }
        let len = digits.len();
        for (i, ch) in digits.chars().enumerate() {
            if i > 0 && (len - i) % 3 == 0 {
                out.push(' ');
            }
            out.push(ch);
        }
        out
    } else {
        // Trim trailing zeros while preserving up to 12 significant digits.
        let s = format!("{:.12}", v);
        let s = s.trim_end_matches('0').trim_end_matches('.');
        if s == "-0" {
            "0".to_string()
        } else {
            s.to_string()
        }
    }
}

impl MathEval {
    fn ws(&mut self) {
        while self.pos < self.chars.len() && self.chars[self.pos].is_whitespace() {
            self.pos += 1;
        }
    }

    fn eat(&mut self, c: char) -> bool {
        self.ws();
        if self.pos < self.chars.len() && self.chars[self.pos] == c {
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
                v /= self.parse_power()?;
            } else if self.eat('%') {
                v %= self.parse_power()?;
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
            return Some(-self.parse_unary()?);
        }
        if self.eat('+') {
            return self.parse_unary();
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Option<f64> {
        self.ws();
        if self.eat('(') {
            let v = self.parse_expr()?;
            return if self.eat(')') { Some(v) } else { None };
        }

        let start = self.pos;
        if self.pos < self.chars.len()
            && (self.chars[self.pos].is_ascii_digit() || self.chars[self.pos] == '.')
        {
            while self.pos < self.chars.len()
                && (self.chars[self.pos].is_ascii_digit() || self.chars[self.pos] == '.')
            {
                self.pos += 1;
            }
            if self.pos + 1 < self.chars.len()
                && matches!(self.chars[self.pos], 'e' | 'E')
                && (self.chars[self.pos + 1].is_ascii_digit()
                    || matches!(self.chars[self.pos + 1], '-' | '+'))
            {
                self.pos += 2;
                while self.pos < self.chars.len() && self.chars[self.pos].is_ascii_digit() {
                    self.pos += 1;
                }
            }
            let num: String = self.chars[start..self.pos].iter().collect();
            return num.parse::<f64>().ok();
        }

        while self.pos < self.chars.len() && self.chars[self.pos].is_alphabetic() {
            self.pos += 1;
        }
        let id: String = self.chars[start..self.pos]
            .iter()
            .collect::<String>()
            .to_lowercase();
        match id.as_str() {
            "pi" => return Some(std::f64::consts::PI),
            "e" => return Some(std::f64::consts::E),
            "" => return None,
            _ => {}
        }

        if !self.eat('(') {
            return None;
        }
        let arg = self.parse_expr()?;
        if !self.eat(')') {
            return None;
        }

        let res = match id.as_str() {
            "sqrt" => arg.sqrt(),
            "sin" => arg.sin(),
            "cos" => arg.cos(),
            "tan" => arg.tan(),
            "abs" => arg.abs(),
            "ln" => arg.ln(),
            "log" => arg.log10(),
            "exp" => arg.exp(),
            "round" => arg.round(),
            "floor" => arg.floor(),
            "ceil" => arg.ceil(),
            _ => return None,
        };
        Some(res)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_catalog() -> Vec<LaunchItem> {
        let mut items = build_commands(r"C:\Users\demo\.config\ferris-bar");
        items.extend(build_settings());
        items.push(LaunchItem::app("Visual Studio Code", "Menu Start", r"C:\Apps\Code.lnk"));
        items.push(LaunchItem::app("Firefox", "Menu Start", r"C:\Apps\Firefox.lnk"));
        items.push(LaunchItem::document("notes-todo", "2 min temu", r"C:\Docs\notes-todo.lnk"));
        items
    }

    #[test]
    fn builtin_commands_target_ferris_executables_and_windows_icons() {
        let cmds = build_commands(r"C:\Users\v3nn7\.config\ferris-bar");
        let find = |key: &str| cmds.iter().find(|c| c.key == key).unwrap();

        let settings = find("cmd:settings");
        assert_eq!(settings.title, "Ustawienia");
        assert_eq!(
            settings.action.as_ref().unwrap().target,
            r"C:\Users\v3nn7\.config\ferris-bar\ferris-settings.exe"
        );
        assert_eq!(settings.icon_paths[0], ICON_SYSTEM_SETTINGS);
        assert_eq!(settings.icon_paths[1], ICON_CONTROL);

        let taskmgr = find("cmd:taskmgr");
        assert_eq!(taskmgr.title, "Menedżer zadań");
        assert_eq!(
            taskmgr.action.as_ref().unwrap().target,
            r"C:\Users\v3nn7\.config\ferris-bar\ferris-taskmgr.exe"
        );
        assert_eq!(taskmgr.icon_paths, vec![ICON_TASKMGR]);

        let explorer = find("cmd:explorer");
        assert_eq!(explorer.title, "Eksplorator");
        assert_eq!(
            explorer.action.as_ref().unwrap().target,
            r"C:\Users\v3nn7\.config\ferris-bar\ferris-files.exe"
        );
        assert_eq!(explorer.icon_paths, vec![ICON_EXPLORER]);

        let terminal = find("cmd:terminal");
        assert_eq!(terminal.title, "Terminal");
        assert_eq!(
            terminal.action.as_ref().unwrap().target,
            r"C:\Users\v3nn7\.config\ferris-bar\ferris-sh.exe"
        );
        assert!(terminal.icon_paths.iter().any(|p| p == ICON_WT_FALLBACK_PS));
        assert!(terminal.icon_paths.iter().any(|p| p == ICON_CMD));
    }

    #[test]
    fn settings_entries_have_ms_settings_uris() {
        let s = build_settings();
        assert_eq!(s.len(), 8);
        assert!(s.iter().all(|it| it.tag == "Ustawienia"));
        assert!(s
            .iter()
            .all(|it| it.action.as_ref().unwrap().target.starts_with("ms-settings:")));
        assert!(s.iter().all(|it| it.icon_paths == vec![ICON_SYSTEM_SETTINGS]));
    }

    #[test]
    fn score_tiers_and_fuzzy_word_boundary() {
        assert_eq!(score("firefox", "firefox"), Some(1000));
        assert!(score("firefox browser", "fire").unwrap() >= 800);
        assert!(score("my firefox", "fire").unwrap() >= 600);
        assert_eq!(score("visual studio code", "vsc"), Some(560));
        assert!(score("mybrowser", "brow").unwrap() >= 400);
        // Fuzzy match starting at word boundary succeeds.
        assert!(score("visual studio code", "vscde").unwrap() <= 200);
        // Fuzzy match NOT starting at a word boundary is rejected.
        assert_eq!(score("firefox", "rx"), None);
        // Empty input returns None.
        assert_eq!(score("firefox", ""), None);
        assert_eq!(score("", "fire"), None);
    }

    #[test]
    fn polish_unicode_search_matches_menedzer_zadan() {
        let items = test_catalog();
        let history = HashMap::new();
        let res = search("menedżer", &items, &history);
        assert!(!res.is_empty());
        assert_eq!(res[0].key, "cmd:taskmgr");
    }

    #[test]
    fn ranking_applies_history_boost_and_doc_penalty() {
        let mut items = vec![
            LaunchItem::app("Alpha Files", "Menu Start", r"C:\Apps\Alpha.lnk"),
            LaunchItem::command(
                "explorer",
                "Beta Files",
                "Ferris Files",
                "files",
                "\u{EC50}",
                Vec::new(),
                LaunchAction::exec("ferris-files.exe", None::<String>),
            ),
        ];
        let mut history = HashMap::new();
        let res_no_hist = search("files", &items, &history);
        assert_eq!(res_no_hist[0].key, "cmd:explorer");

        // Heavy history on Alpha Files overcomes the +5 command bonus.
        history.insert(
            r"C:\Apps\Alpha.lnk".to_string(),
            HistEntry {
                count: 10,
                last_ticks: 1000,
            },
        );
        let res_with_hist = search("files", &items, &history);
        assert_eq!(res_with_hist[0].key, r"C:\Apps\Alpha.lnk");

        items.push(LaunchItem::document("notes", "now", r"C:\notes.lnk"));
        let doc = items.last().unwrap();
        let cmd = LaunchItem::command(
            "notes",
            "notes",
            "sub",
            "",
            "\u{E756}",
            Vec::new(),
            LaunchAction::lock(),
        );
        assert!(rank_score(1000, &cmd, 0) > rank_score(1000, doc, 0));
    }

    #[test]
    fn math_detection_and_evaluation() {
        assert!(looks_like_math("2+2*3"));
        assert!(looks_like_math("10 ÷ 2,5"));
        assert!(!looks_like_math("firefox"));
        assert!(!looks_like_math("123"));

        assert_eq!(eval_math("2+2*3"), Some(8.0));
        assert_eq!(eval_math("2^3^2"), Some(512.0));
        assert_eq!(eval_math("10 ÷ 2,5"), Some(4.0));
        assert_eq!(eval_math("3 × 4"), Some(12.0));
        assert_eq!(eval_math("sqrt(81)"), Some(9.0));
        assert_eq!(eval_math("2**10"), Some(1024.0));
        assert_eq!(eval_math("1/0"), None);
        assert_eq!(eval_math("unknown(1)"), None);

        assert_eq!(format_math(1234567.0), "1 234 567");
        assert_eq!(format_math(-42.0), "-42");
        assert_eq!(format_math(3.5), "3.5");
    }

    #[test]
    fn search_modes_shell_web_calc_and_fallback() {
        let items = test_catalog();
        let history = HashMap::new();

        let sh = search("> dir /b", &items, &history);
        assert_eq!(sh.len(), 1);
        assert_eq!(sh[0].kind, ItemKind::Shell);
        assert_eq!(sh[0].title, "dir /b");

        let web = search("? rust win32", &items, &history);
        assert_eq!(web.len(), 1);
        assert_eq!(web[0].kind, ItemKind::Web);
        assert!(web[0]
            .action
            .as_ref()
            .unwrap()
            .target
            .contains("rust%20win32"));

        let calc = search("= 12*12", &items, &history);
        assert_eq!(calc.len(), 1);
        assert_eq!(calc[0].kind, ItemKind::Calc);
        assert_eq!(calc[0].title, "= 144");

        let auto_calc = search("6*7", &items, &history);
        assert_eq!(auto_calc[0].kind, ItemKind::Calc);
        assert_eq!(auto_calc[0].title, "= 42");
        assert!(auto_calc.iter().all(|it| it.kind != ItemKind::Web));

        let plain = search("ustawienia", &items, &history);
        assert_eq!(plain[0].key, "cmd:settings");
        assert_eq!(plain.last().unwrap().kind, ItemKind::Web);
    }

    #[test]
    fn history_and_pins_round_trip() {
        let pins = default_pins();
        let encoded = format_pins(&pins);
        assert_eq!(parse_pins(&encoded), pins);

        let raw_hist = "5\t2000\tcmd:terminal\n2\tcmd:calc\nbadline\n";
        let parsed = parse_history(raw_hist);
        assert_eq!(parsed.get("cmd:terminal").unwrap().count, 5);
        assert_eq!(parsed.get("cmd:terminal").unwrap().last_ticks, 2000);
        assert_eq!(parsed.get("cmd:calc").unwrap().count, 2);
        assert_eq!(parsed.get("cmd:calc").unwrap().last_ticks, 0);

        let formatted = format_history(&parsed, MAX_HISTORY_ENTRIES);
        assert_eq!(parse_history(&formatted), parsed);
    }
}
