//! Tab session save/restore with INI/KV serialization for `ferris_files`.
//!
//! Zero external crates; compatible with Rust edition 2021.
//! Stores window bounds, active tab, per-tab snapshots, sort/view/hidden flags,
//! and panel layout state in a human-readable, forward-compatible INI format.

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;
use std::fs;
use std::io;
use std::path::Path;

/// Current on-disk session format version.
pub const SESSION_VERSION: u32 = 1;

/// Default logical window width in pixels.
pub const DEFAULT_WINDOW_WIDTH: i32 = 1200;
/// Default logical window height in pixels.
pub const DEFAULT_WINDOW_HEIGHT: i32 = 760;
/// Minimum allowed window width when sanitizing restored bounds.
pub const MIN_WINDOW_WIDTH: i32 = 400;
/// Minimum allowed window height when sanitizing restored bounds.
pub const MIN_WINDOW_HEIGHT: i32 = 300;

/// Maximum number of tabs restored from a session file.
pub const MAX_TABS: usize = 64;

/// Default split-pane ratio.
pub const DEFAULT_SPLIT_RATIO: f32 = 0.5;
/// Minimum split-pane ratio.
pub const MIN_SPLIT_RATIO: f32 = 0.15;
/// Maximum split-pane ratio.
pub const MAX_SPLIT_RATIO: f32 = 0.85;

/// Window position, size, and maximize state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowBounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub maximized: bool,
}

impl Default for WindowBounds {
    fn default() -> Self {
        Self {
            x: 100,
            y: 80,
            width: DEFAULT_WINDOW_WIDTH,
            height: DEFAULT_WINDOW_HEIGHT,
            maximized: false,
        }
    }
}

impl WindowBounds {
    /// Returns bounds with width and height clamped to minimum usable dimensions.
    pub fn clamped(self) -> Self {
        Self {
            width: self.width.max(MIN_WINDOW_WIDTH),
            height: self.height.max(MIN_WINDOW_HEIGHT),
            ..self
        }
    }
}

/// Persisted sort column identifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SessionSortColumn {
    #[default]
    Name,
    Date,
    Type,
    Size,
}

impl SessionSortColumn {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Date => "date",
            Self::Type => "type",
            Self::Size => "size",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "name" | "nazwa" => Some(Self::Name),
            "date" | "data" | "mtime" => Some(Self::Date),
            "type" | "typ" => Some(Self::Type),
            "size" | "rozmiar" => Some(Self::Size),
            _ => None,
        }
    }
}

/// Persisted view mode identifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SessionViewMode {
    #[default]
    Details,
    Icons,
    Compact,
    Tiles,
}

impl SessionViewMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Details => "details",
            Self::Icons => "icons",
            Self::Compact => "compact",
            Self::Tiles => "tiles",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "details" | "list" => Some(Self::Details),
            "icons" | "grid" => Some(Self::Icons),
            "compact" => Some(Self::Compact),
            "tiles" => Some(Self::Tiles),
            _ => None,
        }
    }
}

/// Persisted hidden/system/dotfile visibility mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum HiddenMode {
    ShowAll,
    HideSystem,
    #[default]
    HideHiddenAndDot,
}

impl HiddenMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ShowAll => "show_all",
            Self::HideSystem => "hide_system",
            Self::HideHiddenAndDot => "hide_hidden_and_dot",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "show_all" | "all" => Some(Self::ShowAll),
            "hide_system" | "system" => Some(Self::HideSystem),
            "hide_hidden_and_dot" | "hidden" | "default" => Some(Self::HideHiddenAndDot),
            _ => None,
        }
    }
}

/// Snapshot of a single open browser tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabSnapshot {
    pub path: String,
    pub title: Option<String>,
    pub pinned: bool,
    pub scroll_y: i32,
    pub sort_column: SessionSortColumn,
    pub sort_asc: bool,
    pub view_mode: SessionViewMode,
    pub show_hidden: bool,
    pub hidden_mode: HiddenMode,
    pub filter_query: Option<String>,
}

impl Default for TabSnapshot {
    fn default() -> Self {
        Self {
            path: String::new(),
            title: None,
            pinned: false,
            scroll_y: 0,
            sort_column: SessionSortColumn::Name,
            sort_asc: true,
            view_mode: SessionViewMode::Details,
            show_hidden: false,
            hidden_mode: HiddenMode::HideHiddenAndDot,
            filter_query: None,
        }
    }
}

impl TabSnapshot {
    /// Creates a new tab snapshot pointing to `path` with default view/sort flags.
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            ..Self::default()
        }
    }

    /// Builder-style helper to set the optional cached tab title.
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        let t = title.into();
        self.title = if t.is_empty() { None } else { Some(t) };
        self
    }

    /// Builder-style helper to mark a tab as pinned.
    pub fn with_pinned(mut self, pinned: bool) -> Self {
        self.pinned = pinned;
        self
    }

    /// Builder-style helper to configure sort column and direction.
    pub fn with_sort(mut self, column: SessionSortColumn, asc: bool) -> Self {
        self.sort_column = column;
        self.sort_asc = asc;
        self
    }

    /// Builder-style helper to set the view mode.
    pub fn with_view(mut self, view: SessionViewMode) -> Self {
        self.view_mode = view;
        self
    }

    /// Builder-style helper to set hidden-file visibility.
    pub fn with_hidden(mut self, show_hidden: bool, mode: HiddenMode) -> Self {
        self.show_hidden = show_hidden;
        self.hidden_mode = mode;
        self
    }
}

/// Complete persisted application session state.
#[derive(Clone, Debug, PartialEq)]
pub struct SessionState {
    pub version: u32,
    pub window: WindowBounds,
    pub active_tab: usize,
    pub tabs: Vec<TabSnapshot>,
    pub show_hidden: bool,
    pub hidden_mode: HiddenMode,
    pub default_view: SessionViewMode,
    pub default_sort_column: SessionSortColumn,
    pub default_sort_asc: bool,
    pub sidebar_visible: bool,
    pub preview_visible: bool,
    pub split_pane: bool,
    pub split_ratio: f32,
}

impl Default for SessionState {
    fn default() -> Self {
        Self {
            version: SESSION_VERSION,
            window: WindowBounds::default(),
            active_tab: 0,
            tabs: Vec::new(),
            show_hidden: false,
            hidden_mode: HiddenMode::HideHiddenAndDot,
            default_view: SessionViewMode::Details,
            default_sort_column: SessionSortColumn::Name,
            default_sort_asc: true,
            sidebar_visible: true,
            preview_visible: false,
            split_pane: false,
            split_ratio: DEFAULT_SPLIT_RATIO,
        }
    }
}

impl SessionState {
    /// Creates an empty session with default bounds and flags.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a tab snapshot and returns its index.
    pub fn add_tab(&mut self, tab: TabSnapshot) -> usize {
        let idx = self.tabs.len();
        self.tabs.push(tab);
        idx
    }

    /// Returns the currently active tab snapshot, if any.
    pub fn active(&self) -> Option<&TabSnapshot> {
        self.tabs.get(self.active_tab)
    }

    /// Clamps numeric fields and indices into valid ranges.
    pub fn sanitize(&mut self) {
        self.window = self.window.clamped();
        if self.tabs.len() > MAX_TABS {
            self.tabs.truncate(MAX_TABS);
        }
        if self.tabs.is_empty() {
            self.active_tab = 0;
        } else if self.active_tab >= self.tabs.len() {
            self.active_tab = self.tabs.len() - 1;
        }
        for tab in &mut self.tabs {
            if tab.scroll_y < 0 {
                tab.scroll_y = 0;
            }
        }
        if !self.split_ratio.is_finite() {
            self.split_ratio = DEFAULT_SPLIT_RATIO;
        } else {
            self.split_ratio = self.split_ratio.clamp(MIN_SPLIT_RATIO, MAX_SPLIT_RATIO);
        }
    }
}

/// Error returned when parsing a malformed INI/KV session string.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionParseError {
    pub line: usize,
    pub message: String,
}

impl SessionParseError {
    fn new(line: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for SessionParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "session parse error at line {}: {}", self.line, self.message)
    }
}

impl Error for SessionParseError {}

/// Escapes control characters and backslashes for single-line INI values.
fn escape_value(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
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

/// Unescapes sequences produced by [`escape_value`].
fn unescape_value(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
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

fn parse_bool(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

fn fmt_bool(value: bool) -> &'static str {
    if value {
        "true"
    } else {
        "false"
    }
}

/// Serializes a [`SessionState`] into a deterministic INI/KV string.
pub fn serialize_session(state: &SessionState) -> String {
    let mut s = String::new();
    let ratio = if state.split_ratio.is_finite() {
        state.split_ratio.clamp(MIN_SPLIT_RATIO, MAX_SPLIT_RATIO)
    } else {
        DEFAULT_SPLIT_RATIO
    };

    s.push_str("[session]\n");
    s.push_str(&format!("version={}\n", state.version));
    s.push_str(&format!("active_tab={}\n", state.active_tab));
    s.push_str(&format!("show_hidden={}\n", fmt_bool(state.show_hidden)));
    s.push_str(&format!("hidden_mode={}\n", state.hidden_mode.as_str()));
    s.push_str(&format!("default_view={}\n", state.default_view.as_str()));
    s.push_str(&format!(
        "default_sort_column={}\n",
        state.default_sort_column.as_str()
    ));
    s.push_str(&format!(
        "default_sort_asc={}\n",
        fmt_bool(state.default_sort_asc)
    ));
    s.push_str(&format!(
        "sidebar_visible={}\n",
        fmt_bool(state.sidebar_visible)
    ));
    s.push_str(&format!(
        "preview_visible={}\n",
        fmt_bool(state.preview_visible)
    ));
    s.push_str(&format!("split_pane={}\n", fmt_bool(state.split_pane)));
    s.push_str(&format!("split_ratio={ratio:.3}\n"));

    let win = state.window.clamped();
    s.push_str("\n[window]\n");
    s.push_str(&format!("x={}\n", win.x));
    s.push_str(&format!("y={}\n", win.y));
    s.push_str(&format!("width={}\n", win.width));
    s.push_str(&format!("height={}\n", win.height));
    s.push_str(&format!("maximized={}\n", fmt_bool(win.maximized)));

    for (idx, tab) in state.tabs.iter().take(MAX_TABS).enumerate() {
        s.push_str(&format!("\n[tab.{idx}]\n"));
        s.push_str(&format!("path={}\n", escape_value(&tab.path)));
        if let Some(title) = &tab.title {
            s.push_str(&format!("title={}\n", escape_value(title)));
        }
        s.push_str(&format!("pinned={}\n", fmt_bool(tab.pinned)));
        s.push_str(&format!("scroll_y={}\n", tab.scroll_y.max(0)));
        s.push_str(&format!("sort_column={}\n", tab.sort_column.as_str()));
        s.push_str(&format!("sort_asc={}\n", fmt_bool(tab.sort_asc)));
        s.push_str(&format!("view_mode={}\n", tab.view_mode.as_str()));
        s.push_str(&format!("show_hidden={}\n", fmt_bool(tab.show_hidden)));
        s.push_str(&format!("hidden_mode={}\n", tab.hidden_mode.as_str()));
        if let Some(query) = &tab.filter_query {
            s.push_str(&format!("filter_query={}\n", escape_value(query)));
        }
    }

    s
}

enum Section {
    Session,
    Window,
    Tab(usize),
    Unknown,
}

/// Parses an INI/KV session string into a sanitized [`SessionState`].
///
/// Unknown sections and keys are ignored for forward compatibility.
/// Out-of-order `[tab.<n>]` sections are sorted by numeric index `<n>`.
/// Tabs with an empty or missing `path` are discarded.
pub fn parse_session(input: &str) -> Result<SessionState, SessionParseError> {
    let content = input.strip_prefix('\u{feff}').unwrap_or(input);
    let mut state = SessionState::default();
    let mut tabs: BTreeMap<usize, TabSnapshot> = BTreeMap::new();
    let mut current = Section::Session;

    for (idx, raw_line) in content.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }

        if let Some(after_open) = line.strip_prefix('[') {
            let Some(name) = after_open.strip_suffix(']') else {
                return Err(SessionParseError::new(line_no, "unterminated section header"));
            };
            let name = name.trim();
            current = if name.eq_ignore_ascii_case("session") {
                Section::Session
            } else if name.eq_ignore_ascii_case("window") {
                Section::Window
            } else if let Some(rest) = name.strip_prefix("tab.") {
                let tab_idx = rest
                    .parse::<usize>()
                    .map_err(|_| SessionParseError::new(line_no, format!("invalid tab index '{rest}'")))?;
                Section::Tab(tab_idx)
            } else {
                Section::Unknown
            };
            continue;
        }

        let Some((raw_key, raw_val)) = line.split_once('=') else {
            return Err(SessionParseError::new(line_no, "expected key=value pair"));
        };
        let key = raw_key.trim().to_ascii_lowercase();
        let val = raw_val.trim();
        if key.is_empty() {
            return Err(SessionParseError::new(line_no, "empty key"));
        }

        match current {
            Section::Session => apply_session_kv(&mut state, &key, val, line_no)?,
            Section::Window => apply_window_kv(&mut state.window, &key, val, line_no)?,
            Section::Tab(tab_idx) => {
                let entry = tabs.entry(tab_idx).or_insert_with(|| TabSnapshot {
                    sort_column: state.default_sort_column,
                    sort_asc: state.default_sort_asc,
                    view_mode: state.default_view,
                    show_hidden: state.show_hidden,
                    hidden_mode: state.hidden_mode,
                    ..TabSnapshot::default()
                });
                apply_tab_kv(entry, &key, val, line_no)?;
            }
            Section::Unknown => {}
        }
    }

    state.tabs = tabs
        .into_values()
        .filter(|t| !t.path.is_empty())
        .take(MAX_TABS)
        .collect();
    state.sanitize();
    Ok(state)
}

fn apply_session_kv(
    state: &mut SessionState,
    key: &str,
    val: &str,
    line_no: usize,
) -> Result<(), SessionParseError> {
    match key {
        "version" => {
            state.version = val
                .parse::<u32>()
                .map_err(|_| SessionParseError::new(line_no, format!("invalid version '{val}'")))?;
        }
        "active_tab" => {
            state.active_tab = val.parse::<usize>().map_err(|_| {
                SessionParseError::new(line_no, format!("invalid active_tab '{val}'"))
            })?;
        }
        "show_hidden" => {
            state.show_hidden = parse_bool(val).ok_or_else(|| {
                SessionParseError::new(line_no, format!("invalid bool '{val}' for show_hidden"))
            })?;
        }
        "hidden_mode" => {
            if let Some(mode) = HiddenMode::parse(val) {
                state.hidden_mode = mode;
            }
        }
        "default_view" => {
            if let Some(view) = SessionViewMode::parse(val) {
                state.default_view = view;
            }
        }
        "default_sort_column" => {
            if let Some(col) = SessionSortColumn::parse(val) {
                state.default_sort_column = col;
            }
        }
        "default_sort_asc" => {
            state.default_sort_asc = parse_bool(val).ok_or_else(|| {
                SessionParseError::new(
                    line_no,
                    format!("invalid bool '{val}' for default_sort_asc"),
                )
            })?;
        }
        "sidebar_visible" => {
            state.sidebar_visible = parse_bool(val).ok_or_else(|| {
                SessionParseError::new(line_no, format!("invalid bool '{val}' for sidebar_visible"))
            })?;
        }
        "preview_visible" => {
            state.preview_visible = parse_bool(val).ok_or_else(|| {
                SessionParseError::new(line_no, format!("invalid bool '{val}' for preview_visible"))
            })?;
        }
        "split_pane" => {
            state.split_pane = parse_bool(val).ok_or_else(|| {
                SessionParseError::new(line_no, format!("invalid bool '{val}' for split_pane"))
            })?;
        }
        "split_ratio" => {
            state.split_ratio = val.parse::<f32>().map_err(|_| {
                SessionParseError::new(line_no, format!("invalid split_ratio '{val}'"))
            })?;
        }
        _ => {}
    }
    Ok(())
}

fn apply_window_kv(
    win: &mut WindowBounds,
    key: &str,
    val: &str,
    line_no: usize,
) -> Result<(), SessionParseError> {
    match key {
        "x" => {
            win.x = val
                .parse::<i32>()
                .map_err(|_| SessionParseError::new(line_no, format!("invalid window x '{val}'")))?;
        }
        "y" => {
            win.y = val
                .parse::<i32>()
                .map_err(|_| SessionParseError::new(line_no, format!("invalid window y '{val}'")))?;
        }
        "width" => {
            win.width = val.parse::<i32>().map_err(|_| {
                SessionParseError::new(line_no, format!("invalid window width '{val}'"))
            })?;
        }
        "height" => {
            win.height = val.parse::<i32>().map_err(|_| {
                SessionParseError::new(line_no, format!("invalid window height '{val}'"))
            })?;
        }
        "maximized" => {
            win.maximized = parse_bool(val).ok_or_else(|| {
                SessionParseError::new(line_no, format!("invalid bool '{val}' for maximized"))
            })?;
        }
        _ => {}
    }
    Ok(())
}

fn apply_tab_kv(
    tab: &mut TabSnapshot,
    key: &str,
    val: &str,
    line_no: usize,
) -> Result<(), SessionParseError> {
    match key {
        "path" => tab.path = unescape_value(val),
        "title" => {
            let unescaped = unescape_value(val);
            tab.title = if unescaped.is_empty() {
                None
            } else {
                Some(unescaped)
            };
        }
        "pinned" => {
            tab.pinned = parse_bool(val).ok_or_else(|| {
                SessionParseError::new(line_no, format!("invalid bool '{val}' for pinned"))
            })?;
        }
        "scroll_y" => {
            tab.scroll_y = val.parse::<i32>().map_err(|_| {
                SessionParseError::new(line_no, format!("invalid scroll_y '{val}'"))
            })?;
        }
        "sort_column" => {
            if let Some(col) = SessionSortColumn::parse(val) {
                tab.sort_column = col;
            }
        }
        "sort_asc" => {
            tab.sort_asc = parse_bool(val).ok_or_else(|| {
                SessionParseError::new(line_no, format!("invalid bool '{val}' for sort_asc"))
            })?;
        }
        "view_mode" => {
            if let Some(view) = SessionViewMode::parse(val) {
                tab.view_mode = view;
            }
        }
        "show_hidden" => {
            tab.show_hidden = parse_bool(val).ok_or_else(|| {
                SessionParseError::new(line_no, format!("invalid bool '{val}' for show_hidden"))
            })?;
        }
        "hidden_mode" => {
            if let Some(mode) = HiddenMode::parse(val) {
                tab.hidden_mode = mode;
            }
        }
        "filter_query" => {
            let unescaped = unescape_value(val);
            tab.filter_query = if unescaped.is_empty() {
                None
            } else {
                Some(unescaped)
            };
        }
        _ => {}
    }
    Ok(())
}

/// Parses a session string, falling back to [`SessionState::default()`] on error.
pub fn parse_session_lossy(input: &str) -> SessionState {
    parse_session(input).unwrap_or_default()
}

/// Writes `state` to `path` atomically using a sibling temporary file.
pub fn save_session(path: &Path, state: &SessionState) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let content = serialize_session(state);
    let tmp_name = format!(
        "{}.tmp",
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("session")
    );
    let tmp_path = path.with_file_name(tmp_name);
    fs::write(&tmp_path, content.as_bytes())?;
    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }
    Ok(())
}

/// Reads and parses a [`SessionState`] from `path`.
pub fn load_session(path: &Path) -> io::Result<SessionState> {
    let text = fs::read_to_string(path)?;
    parse_session(&text).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn sample_state() -> SessionState {
        let mut s = SessionState {
            version: SESSION_VERSION,
            window: WindowBounds {
                x: -10,
                y: 42,
                width: 1440,
                height: 900,
                maximized: true,
            },
            active_tab: 1,
            tabs: Vec::new(),
            show_hidden: true,
            hidden_mode: HiddenMode::ShowAll,
            default_view: SessionViewMode::Tiles,
            default_sort_column: SessionSortColumn::Size,
            default_sort_asc: false,
            sidebar_visible: true,
            preview_visible: true,
            split_pane: true,
            split_ratio: 0.625,
        };
        s.add_tab(
            TabSnapshot::new(r"C:\Users\demo\Documents")
                .with_title("Dokumenty")
                .with_pinned(true)
                .with_sort(SessionSortColumn::Date, false)
                .with_view(SessionViewMode::Icons)
                .with_hidden(true, HiddenMode::HideSystem),
        );
        let mut t2 = TabSnapshot::new(r"C:\Projects\ferris=bar\src")
            .with_sort(SessionSortColumn::Type, true)
            .with_view(SessionViewMode::Compact);
        t2.scroll_y = 240;
        t2.filter_query = Some("*.rs\nmain".to_string());
        s.add_tab(t2);
        s
    }

    #[test]
    fn round_trip_preserves_all_fields() {
        let original = sample_state();
        let ini = serialize_session(&original);
        let parsed = parse_session(&ini).expect("valid serialized INI");
        assert_eq!(parsed, original);
    }

    #[test]
    fn escaping_handles_windows_paths_and_control_chars() {
        let mut s = SessionState::new();
        let mut tab = TabSnapshot::new(r"D:\folder\sub\");
        tab.title = Some("A\tB\nC\rD\\E".to_string());
        s.add_tab(tab);
        let ini = serialize_session(&s);
        let parsed = parse_session(&ini).expect("escaped round-trip");
        assert_eq!(parsed.tabs[0].path, r"D:\folder\sub\");
        assert_eq!(parsed.tabs[0].title.as_deref(), Some("A\tB\nC\rD\\E"));
    }

    #[test]
    fn parses_comments_bom_crlf_and_unknown_entries() {
        let raw = "\u{feff}# header comment\r\n\
            ; semicolon comment\r\n\
            [session]\r\n\
            version=1\r\n\
            future_flag=whatever\r\n\
            active_tab=99\r\n\
            split_ratio=0.01\r\n\
            \r\n\
            [unknown_section]\r\n\
            ignored=true\r\n\
            \r\n\
            [window]\r\n\
            width=100\r\n\
            height=50\r\n\
            \r\n\
            [tab.2]\r\n\
            path=C:\\\\Two\r\n\
            scroll_y=-5\r\n\
            \r\n\
            [tab.0]\r\n\
            path=C:\\\\Zero\r\n\
            \r\n\
            [tab.1]\r\n\
            path=\r\n";
        let state = parse_session(raw).expect("parse with tolerance");
        assert_eq!(state.window.width, MIN_WINDOW_WIDTH);
        assert_eq!(state.window.height, MIN_WINDOW_HEIGHT);
        assert_eq!(state.split_ratio, MIN_SPLIT_RATIO);
        assert_eq!(state.tabs.len(), 2);
        assert_eq!(state.tabs[0].path, r"C:\Zero");
        assert_eq!(state.tabs[1].path, r"C:\Two");
        assert_eq!(state.tabs[1].scroll_y, 0);
        assert_eq!(state.active_tab, 1);
    }

    #[test]
    fn rejects_malformed_lines_with_line_numbers() {
        let err = parse_session("[session]\nnot_a_kv_line\n").unwrap_err();
        assert_eq!(err.line, 2);

        let err2 = parse_session("[window\nwidth=800\n").unwrap_err();
        assert_eq!(err2.line, 1);

        let err3 = parse_session("[tab.abc]\npath=x\n").unwrap_err();
        assert_eq!(err3.line, 1);

        let err4 = parse_session("[window]\nwidth=nope\n").unwrap_err();
        assert_eq!(err4.line, 2);
    }

    #[test]
    fn polish_and_alias_enum_values_parse() {
        let raw = "[session]\n\
            default_sort_column=Rozmiar\n\
            default_view=grid\n\
            hidden_mode=system\n\
            [tab.0]\n\
            path=C:\\\\Data\n\
            sort_column=Data\n\
            view_mode=list\n";
        let state = parse_session(raw).expect("aliases parse");
        assert_eq!(state.default_sort_column, SessionSortColumn::Size);
        assert_eq!(state.default_view, SessionViewMode::Icons);
        assert_eq!(state.hidden_mode, HiddenMode::HideSystem);
        assert_eq!(state.tabs[0].sort_column, SessionSortColumn::Date);
        assert_eq!(state.tabs[0].view_mode, SessionViewMode::Details);
    }

    #[test]
    fn lossy_parse_falls_back_to_default() {
        let state = parse_session_lossy("garbage without equals");
        assert_eq!(state, SessionState::default());
    }

    #[test]
    fn sanitize_clamps_nan_ratio_and_empty_active_tab() {
        let mut s = SessionState::new();
        s.active_tab = 5;
        s.split_ratio = f32::NAN;
        s.sanitize();
        assert_eq!(s.active_tab, 0);
        assert_eq!(s.split_ratio, DEFAULT_SPLIT_RATIO);
        assert!(s.active().is_none());
    }

    #[test]
    fn save_and_load_file_round_trip() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("ferris_session_test_{unique}"));
        let file = dir.join("session.ini");
        let original = sample_state();

        save_session(&file, &original).expect("save session");
        let loaded = load_session(&file).expect("load session");
        assert_eq!(loaded, original);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tab_inheritance_uses_session_defaults() {
        let raw = "[session]\n\
            show_hidden=true\n\
            hidden_mode=show_all\n\
            default_view=compact\n\
            default_sort_column=date\n\
            default_sort_asc=false\n\
            [tab.0]\n\
            path=C:\\\\Logs\n";
        let state = parse_session(raw).expect("parse inheritance");
        let tab = state.active().expect("active tab");
        assert!(tab.show_hidden);
        assert_eq!(tab.hidden_mode, HiddenMode::ShowAll);
        assert_eq!(tab.view_mode, SessionViewMode::Compact);
        assert_eq!(tab.sort_column, SessionSortColumn::Date);
        assert!(!tab.sort_asc);
    }
}
