//! Pinned taskbar items loader, saver, alias resolver, and list manager.
//!
//! Pure `std` implementation (edition 2021, zero external crates).
//! Mirrors the pinning and alias semantics from `FerrisBar.cs`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Canonical group key for Explorer / `ferris-files`.
pub const CANON_EXPLORER: &str = "__explorer__";
/// Canonical group key for Settings / `ferris-settings`.
pub const CANON_SETTINGS: &str = "__settings__";
/// Canonical group key for Task Manager / `ferris-taskmgr`.
pub const CANON_TASKMGR: &str = "__taskmgr__";

const ICON_EXPLORER: &str = r"C:\Windows\explorer.exe";
const ICON_SETTINGS: &str = r"C:\Windows\ImmersiveControlPanel\SystemSettings.exe";
const ICON_TASKMGR: &str = r"C:\Windows\System32\taskmgr.exe";

const ALIAS_EXPLORER: &[&str] = &["ferris-files", "explorer"];
const ALIAS_SETTINGS: &[&str] = &["ferris-settings", "SystemSettings"];
const ALIAS_TASKMGR: &[&str] = &["ferris-taskmgr", "taskmgr"];

/// Represents a single pinned taskbar entry.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PinnedItem {
    /// Display name (typically the shortcut filename without `.lnk`).
    pub name: String,
    /// Path to the backing `.lnk` shortcut file, if any.
    pub lnk_path: String,
    /// Resolved executable target path.
    pub target_path: String,
    /// Optional command-line arguments.
    pub args: String,
    /// Optional explicit icon path override.
    pub icon_path: String,
}

impl PinnedItem {
    /// Constructs a `PinnedItem` with all fields specified.
    pub fn new(
        name: impl Into<String>,
        lnk_path: impl Into<String>,
        target_path: impl Into<String>,
    ) -> Self {
        let name = name.into();
        let lnk_path = lnk_path.into();
        let target_path = target_path.into();
        let icon_path = resolve_icon_path(&target_path, &name).unwrap_or_default();
        Self {
            name,
            lnk_path,
            target_path,
            args: String::new(),
            icon_path,
        }
    }

    /// Constructs a `PinnedItem` directly from an executable target path.
    pub fn from_target(name: impl Into<String>, target_path: impl Into<String>) -> Self {
        Self::new(name, String::new(), target_path)
    }

    /// Returns the canonical alias/group key for this pinned item.
    pub fn canonical_key(&self) -> String {
        if !self.target_path.is_empty() {
            let key = canonical_alias(&self.target_path);
            if !key.is_empty() {
                return key;
            }
        }
        canonical_alias(&self.name)
    }

    /// Returns the effective icon path for this item (explicit override or resolved default).
    pub fn effective_icon_path(&self) -> Option<String> {
        if !self.icon_path.is_empty() {
            return Some(self.icon_path.clone());
        }
        resolve_icon_path(&self.target_path, &self.name)
    }

    /// Returns `true` if a running window with `exe_path` belongs to this pin.
    ///
    /// Mirrors `DoesWindowMatchPin` from `FerrisBar.cs`, including bidirectional
    /// Ferris ↔ Windows alias matching and localized Polish/English names.
    pub fn matches_window_exe(&self, exe_path: &str) -> bool {
        matches_window_exe(self, exe_path)
    }
}

/// Extracts the lowercase base filename without directory or `.exe`/`.lnk` extension.
fn normalized_stem(name_or_path: &str) -> String {
    let trimmed = name_or_path.trim().trim_matches('"');
    if trimmed.is_empty() {
        return String::new();
    }
    let file_part = trimmed
        .rsplit(|c| c == '\\' || c == '/')
        .next()
        .unwrap_or(trimmed);
    let lower = file_part.to_ascii_lowercase();
    if let Some(stripped) = lower.strip_suffix(".exe") {
        stripped.to_string()
    } else if let Some(stripped) = lower.strip_suffix(".lnk") {
        stripped.to_string()
    } else {
        lower
    }
}

/// Resolves a binary name, alias, or full path into a canonical group key.
///
/// Maps:
/// - `ferris-files` / `explorer` → `"__explorer__"`
/// - `ferris-settings` / `SystemSettings` → `"__settings__"`
/// - `ferris-taskmgr` / `taskmgr` → `"__taskmgr__"`
/// - anything else → lowercase stem without `.exe` / `.lnk`
pub fn canonical_alias(name_or_path: &str) -> String {
    let stem = normalized_stem(name_or_path);
    match stem.as_str() {
        "ferris-files" | "explorer" => CANON_EXPLORER.to_string(),
        "ferris-settings" | "systemsettings" => CANON_SETTINGS.to_string(),
        "ferris-taskmgr" | "taskmgr" => CANON_TASKMGR.to_string(),
        _ => stem,
    }
}

/// Returns the bidirectional alias pair for a known Ferris ↔ Windows app, or empty slice.
pub fn aliases_for(name_or_path: &str) -> &'static [&'static str] {
    match canonical_alias(name_or_path).as_str() {
        CANON_EXPLORER => ALIAS_EXPLORER,
        CANON_SETTINGS => ALIAS_SETTINGS,
        CANON_TASKMGR => ALIAS_TASKMGR,
        _ => &[],
    }
}

/// Resolves an app name or path to its Ferris ↔ Windows counterpart.
///
/// - `ferris-files` ↔ `explorer`
/// - `ferris-settings` ↔ `SystemSettings`
/// - `ferris-taskmgr` ↔ `taskmgr`
pub fn resolve_alias_partner(name_or_path: &str) -> Option<&'static str> {
    match normalized_stem(name_or_path).as_str() {
        "ferris-files" => Some("explorer"),
        "explorer" => Some("ferris-files"),
        "ferris-settings" => Some("SystemSettings"),
        "systemsettings" => Some("ferris-settings"),
        "ferris-taskmgr" => Some("taskmgr"),
        "taskmgr" => Some("ferris-taskmgr"),
        _ => None,
    }
}

/// Checks whether two app names or paths refer to the same canonical app (including aliases).
pub fn is_same_app(a: &str, b: &str) -> bool {
    let ca = canonical_alias(a);
    let cb = canonical_alias(b);
    !ca.is_empty() && ca == cb
}

/// Resolves the preferred icon path for a pinned item or running app.
pub fn resolve_icon_path(target_path: &str, name: &str) -> Option<String> {
    let target_stem = normalized_stem(target_path);
    let name_lower = name.to_ascii_lowercase();

    if target_stem == "ferris-files"
        || target_stem == "explorer"
        || name_lower.contains("explorer")
    {
        return Some(ICON_EXPLORER.to_string());
    }
    if target_stem == "ferris-settings" || target_stem == "systemsettings" {
        return Some(ICON_SETTINGS.to_string());
    }
    if target_stem == "ferris-taskmgr" || target_stem == "taskmgr" {
        return Some(ICON_TASKMGR.to_string());
    }
    if !target_path.trim().is_empty() {
        return Some(target_path.trim().to_string());
    }
    None
}

/// Returns `true` if a running window executable path matches a `PinnedItem`.
pub fn matches_window_exe(item: &PinnedItem, exe_path: &str) -> bool {
    let exe = exe_path.trim();
    if exe.is_empty() {
        return false;
    }

    // 1. Exact target path match (case-insensitive)
    if !item.target_path.is_empty() && exe.eq_ignore_ascii_case(item.target_path.trim()) {
        return true;
    }

    // 2. Canonical alias match (handles ferris-files<->explorer, settings, taskmgr)
    let exe_canon = canonical_alias(exe);
    if !item.target_path.is_empty() && is_same_app(&item.target_path, exe) {
        return true;
    }

    // 3. Localized/friendly display-name alias matching (matches FerrisBar.cs)
    let name_lower = item.name.to_ascii_lowercase();
    if name_lower.contains("explorer") && exe_canon == CANON_EXPLORER {
        return true;
    }
    if (name_lower.contains("settings") || name_lower.contains("ustawienia"))
        && exe_canon == CANON_SETTINGS
    {
        return true;
    }
    if (name_lower.contains("task") || name_lower.contains("mened"))
        && exe_canon == CANON_TASKMGR
    {
        return true;
    }

    // 4. Fallback substring match when name is at least 3 characters long
    let exe_stem = normalized_stem(exe);
    if !exe_stem.is_empty() && item.name.len() >= 3 && exe_stem.contains(&name_lower) {
        return true;
    }

    false
}

/// Returns the default Windows Quick Launch TaskBar pinned directory, if `APPDATA` is set.
pub fn default_pinned_dir() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(
        PathBuf::from(appdata)
            .join("Microsoft")
            .join("Internet Explorer")
            .join("Quick Launch")
            .join("User Pinned")
            .join("TaskBar"),
    )
}

/// Ordered collection of pinned taskbar items with mutation and serialization helpers.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PinStore {
    items: Vec<PinnedItem>,
}

impl PinStore {
    /// Creates an empty `PinStore`.
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    /// Creates a `PinStore` pre-populated with `items`.
    pub fn with_items(items: Vec<PinnedItem>) -> Self {
        Self { items }
    }

    /// Returns a slice of all pinned items in display order.
    pub fn items(&self) -> &[PinnedItem] {
        &self.items
    }

    /// Consumes the store and returns the underlying vector.
    pub fn into_items(self) -> Vec<PinnedItem> {
        self.items
    }

    /// Returns the number of pinned items.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` if there are no pinned items.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Removes all pinned items.
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Adds a pinned item if no equivalent item (same target or canonical alias) exists.
    /// Returns `true` if inserted, `false` if skipped as a duplicate.
    pub fn add(&mut self, item: PinnedItem) -> bool {
        let new_key = item.canonical_key();
        let exists = self.items.iter().any(|existing| {
            if !item.target_path.is_empty()
                && !existing.target_path.is_empty()
                && existing
                    .target_path
                    .eq_ignore_ascii_case(&item.target_path)
            {
                return true;
            }
            if !item.lnk_path.is_empty()
                && !existing.lnk_path.is_empty()
                && existing.lnk_path.eq_ignore_ascii_case(&item.lnk_path)
            {
                return true;
            }
            !new_key.is_empty() && existing.canonical_key() == new_key
        });

        if exists {
            return false;
        }
        self.items.push(item);
        true
    }

    /// Removes and returns the item at `index`, or `None` if out of bounds.
    pub fn remove_at(&mut self, index: usize) -> Option<PinnedItem> {
        if index < self.items.len() {
            Some(self.items.remove(index))
        } else {
            None
        }
    }

    /// Removes and returns the first item matching `target_or_name`
    /// (by exact target path, case-insensitive name, or canonical alias).
    pub fn remove_by_target(&mut self, target_or_name: &str) -> Option<PinnedItem> {
        let needle = target_or_name.trim();
        if needle.is_empty() {
            return None;
        }
        let needle_key = canonical_alias(needle);
        let idx = self.items.iter().position(|item| {
            item.target_path.eq_ignore_ascii_case(needle)
                || item.name.eq_ignore_ascii_case(needle)
                || item.lnk_path.eq_ignore_ascii_case(needle)
                || (!needle_key.is_empty() && item.canonical_key() == needle_key)
        })?;
        Some(self.items.remove(idx))
    }

    /// Moves the item at index `from` to index `to`, preserving the relative order of others.
    /// Returns `true` if the move was valid and applied, `false` if either index is out of bounds.
    pub fn reorder(&mut self, from: usize, to: usize) -> bool {
        let len = self.items.len();
        if from >= len || to >= len {
            return false;
        }
        if from == to {
            return true;
        }
        let item = self.items.remove(from);
        self.items.insert(to, item);
        true
    }

    /// Moves the item at `index` one slot earlier. Returns `true` if moved.
    pub fn move_up(&mut self, index: usize) -> bool {
        if index == 0 || index >= self.items.len() {
            return false;
        }
        self.items.swap(index - 1, index);
        true
    }

    /// Moves the item at `index` one slot later. Returns `true` if moved.
    pub fn move_down(&mut self, index: usize) -> bool {
        if index + 1 >= self.items.len() {
            return false;
        }
        self.items.swap(index, index + 1);
        true
    }

    /// Finds the first pinned item matching a running window executable path.
    pub fn find_match(&self, exe_path: &str) -> Option<(usize, &PinnedItem)> {
        self.items
            .iter()
            .enumerate()
            .find(|(_, item)| matches_window_exe(item, exe_path))
    }

    /// Loads `*.lnk` entries from a directory sorted alphabetically by path.
    ///
    /// Note: resolving binary `.lnk` targets requires Windows COM/ShellLink FFI,
    /// so this pure-`std` loader populates `name` and `lnk_path` and resolves any
    /// known icon alias from the shortcut name.
    pub fn load_from_dir(dir: &Path) -> io::Result<Self> {
        if !dir.exists() {
            return Ok(Self::new());
        }
        let mut lnks: Vec<PathBuf> = Vec::new();
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let is_lnk = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("lnk"))
                .unwrap_or(false);
            if is_lnk {
                lnks.push(path);
            }
        }
        lnks.sort_by(|a, b| {
            a.to_string_lossy()
                .to_ascii_lowercase()
                .cmp(&b.to_string_lossy().to_ascii_lowercase())
        });

        let mut store = Self::new();
        for lnk in lnks {
            let name = lnk
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_string();
            let lnk_path = lnk.to_string_lossy().into_owned();
            store.items.push(PinnedItem::new(name, lnk_path, ""));
        }
        Ok(store)
    }

    /// Serializes the pinned items list to pretty-printed JSON.
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        out.push('[');
        if !self.items.is_empty() {
            out.push('\n');
        }
        for (i, item) in self.items.iter().enumerate() {
            out.push_str("  {\n");
            push_json_field(&mut out, "name", &item.name, true);
            push_json_field(&mut out, "lnk_path", &item.lnk_path, true);
            push_json_field(&mut out, "target_path", &item.target_path, true);
            push_json_field(&mut out, "args", &item.args, true);
            push_json_field(&mut out, "icon_path", &item.icon_path, false);
            out.push_str("  }");
            if i + 1 < self.items.len() {
                out.push(',');
            }
            out.push('\n');
        }
        out.push(']');
        out
    }

    /// Parses a JSON array of pinned items produced by [`Self::to_json`].
    pub fn from_json(input: &str) -> Result<Self, String> {
        let mut parser = JsonParser::new(input);
        let items = parser.parse_pin_array()?;
        parser.skip_ws();
        if !parser.is_eof() {
            return Err(format!("trailing characters at byte {}", parser.pos));
        }
        Ok(Self { items })
    }

    /// Writes the pinned items list as JSON to `path`.
    pub fn save_json(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        fs::write(path, self.to_json())
    }

    /// Reads and parses a JSON pinned items file from `path`.
    pub fn load_json(path: &Path) -> io::Result<Self> {
        let raw = fs::read_to_string(path)?;
        Self::from_json(&raw).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    }

    /// Serializes the pinned items list to INI format (`[pin.0]`, `[pin.1]`, ...).
    ///
    /// Windows backslashes are preserved literally; `\r` and `\n` are escaped.
    pub fn to_ini(&self) -> String {
        let mut out = String::new();
        for (i, item) in self.items.iter().enumerate() {
            if i > 0 {
                out.push('\n');
            }
            out.push_str(&format!("[pin.{}]\n", i));
            out.push_str(&format!("name={}\n", escape_ini_value(&item.name)));
            out.push_str(&format!("lnk_path={}\n", escape_ini_value(&item.lnk_path)));
            out.push_str(&format!(
                "target_path={}\n",
                escape_ini_value(&item.target_path)
            ));
            out.push_str(&format!("args={}\n", escape_ini_value(&item.args)));
            out.push_str(&format!(
                "icon_path={}\n",
                escape_ini_value(&item.icon_path)
            ));
        }
        out
    }

    /// Parses an INI document produced by [`Self::to_ini`].
    ///
    /// Sections named `[pin.<index>]` are ordered by `<index>` (stable if equal).
    /// Comments starting with `#` or `;` and blank lines are ignored.
    pub fn from_ini(input: &str) -> Result<Self, String> {
        let mut sections: Vec<(usize, PinnedItem)> = Vec::new();
        let mut current: Option<(usize, PinnedItem)> = None;

        for (line_no, raw_line) in input.lines().enumerate() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            if let Some(rest) = line.strip_prefix('[') {
                let header = rest
                    .strip_suffix(']')
                    .ok_or_else(|| format!("line {}: unterminated section header", line_no + 1))?
                    .trim();
                let idx_str = header.strip_prefix("pin.").ok_or_else(|| {
                    format!("line {}: unexpected section `[{}]`", line_no + 1, header)
                })?;
                let idx = idx_str.parse::<usize>().map_err(|_| {
                    format!("line {}: invalid pin index `{}`", line_no + 1, idx_str)
                })?;
                if let Some(prev) = current.take() {
                    sections.push(prev);
                }
                current = Some((idx, PinnedItem::default()));
                continue;
            }

            let (key, value) = line
                .split_once('=')
                .ok_or_else(|| format!("line {}: expected `key=value`", line_no + 1))?;
            let (_, item) = current
                .as_mut()
                .ok_or_else(|| format!("line {}: key outside section", line_no + 1))?;

            let unescaped = unescape_ini_value(value);
            match key.trim() {
                "name" => item.name = unescaped,
                "lnk_path" => item.lnk_path = unescaped,
                "target_path" => item.target_path = unescaped,
                "args" => item.args = unescaped,
                "icon_path" => item.icon_path = unescaped,
                _ => { /* ignore unknown keys for forward compatibility */ }
            }
        }

        if let Some(prev) = current.take() {
            sections.push(prev);
        }
        sections.sort_by_key(|(idx, _)| *idx);
        Ok(Self {
            items: sections.into_iter().map(|(_, item)| item).collect(),
        })
    }

    /// Writes the pinned items list as INI to `path`.
    pub fn save_ini(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        fs::write(path, self.to_ini())
    }

    /// Reads and parses an INI pinned items file from `path`.
    pub fn load_ini(path: &Path) -> io::Result<Self> {
        let raw = fs::read_to_string(path)?;
        Self::from_ini(&raw).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    }
}

fn push_json_field(out: &mut String, key: &str, value: &str, comma: bool) {
    out.push_str("    \"");
    out.push_str(key);
    out.push_str("\": ");
    push_json_string(out, value);
    if comma {
        out.push(',');
    }
    out.push('\n');
}

fn push_json_string(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn escape_ini_value(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out
}

fn unescape_ini_value(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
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

struct JsonParser<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(src: &'a str) -> Self {
        Self { src, pos: 0 }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.src.len()
    }

    fn peek(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    fn skip_ws(&mut self) {
        while let Some(ch) = self.peek() {
            if ch.is_ascii_whitespace() {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn expect_char(&mut self, expected: char) -> Result<(), String> {
        self.skip_ws();
        match self.bump() {
            Some(c) if c == expected => Ok(()),
            Some(c) => Err(format!(
                "expected `{}` at byte {}, found `{}`",
                expected, self.pos, c
            )),
            None => Err(format!("expected `{}` at EOF", expected)),
        }
    }

    fn parse_pin_array(&mut self) -> Result<Vec<PinnedItem>, String> {
        self.expect_char('[')?;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(']') {
            self.bump();
            return Ok(items);
        }
        loop {
            items.push(self.parse_pin_object()?);
            self.skip_ws();
            match self.bump() {
                Some(',') => continue,
                Some(']') => break,
                Some(c) => {
                    return Err(format!(
                        "expected `,` or `]` at byte {}, found `{}`",
                        self.pos, c
                    ))
                }
                None => return Err("unterminated JSON array".to_string()),
            }
        }
        Ok(items)
    }

    fn parse_pin_object(&mut self) -> Result<PinnedItem, String> {
        self.expect_char('{')?;
        let mut item = PinnedItem::default();
        self.skip_ws();
        if self.peek() == Some('}') {
            self.bump();
            return Ok(item);
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.expect_char(':')?;
            self.skip_ws();
            let val = self.parse_string()?;
            match key.as_str() {
                "name" => item.name = val,
                "lnk_path" => item.lnk_path = val,
                "target_path" => item.target_path = val,
                "args" => item.args = val,
                "icon_path" => item.icon_path = val,
                _ => { /* ignore unknown fields */ }
            }
            self.skip_ws();
            match self.bump() {
                Some(',') => continue,
                Some('}') => break,
                Some(c) => {
                    return Err(format!(
                        "expected `,` or `}}` at byte {}, found `{}`",
                        self.pos, c
                    ))
                }
                None => return Err("unterminated JSON object".to_string()),
            }
        }
        Ok(item)
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.expect_char('"')?;
        let mut out = String::new();
        while let Some(ch) = self.bump() {
            match ch {
                '"' => return Ok(out),
                '\\' => {
                    let esc = self
                        .bump()
                        .ok_or_else(|| "unterminated escape sequence".to_string())?;
                    match esc {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        '/' => out.push('/'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        'b' => out.push('\u{08}'),
                        'f' => out.push('\u{0C}'),
                        'u' => {
                            let code = self.parse_hex4()?;
                            if (0xD800..=0xDBFF).contains(&code) {
                                // UTF-16 surrogate pair
                                if self.bump() != Some('\\') || self.bump() != Some('u') {
                                    return Err("expected low surrogate escape".to_string());
                                }
                                let low = self.parse_hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return Err("invalid low surrogate".to_string());
                                }
                                let combined = 0x10000
                                    + (((code as u32 - 0xD800) << 10) | (low as u32 - 0xDC00));
                                let c = char::from_u32(combined)
                                    .ok_or_else(|| "invalid unicode scalar".to_string())?;
                                out.push(c);
                            } else {
                                let c = char::from_u32(code as u32)
                                    .ok_or_else(|| "invalid unicode scalar".to_string())?;
                                out.push(c);
                            }
                        }
                        other => return Err(format!("invalid escape `\\{}`", other)),
                    }
                }
                c => out.push(c),
            }
        }
        Err("unterminated JSON string".to_string())
    }

    fn parse_hex4(&mut self) -> Result<u16, String> {
        let mut val: u16 = 0;
        for _ in 0..4 {
            let ch = self
                .bump()
                .ok_or_else(|| "incomplete \\uXXXX escape".to_string())?;
            let digit = ch
                .to_digit(16)
                .ok_or_else(|| format!("invalid hex digit `{}` in \\u escape", ch))?;
            val = (val << 4) | digit as u16;
        }
        Ok(val)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_path(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("ferris_bar_pins_{}_{}", tag, nanos))
    }

    #[test]
    fn alias_resolution_bidirectional() {
        assert_eq!(canonical_alias("ferris-files"), CANON_EXPLORER);
        assert_eq!(canonical_alias("explorer.exe"), CANON_EXPLORER);
        assert_eq!(
            canonical_alias(r"C:\Users\v3nn7\.config\ferris-bar\ferris-files.exe"),
            CANON_EXPLORER
        );
        assert_eq!(canonical_alias(r"C:\Windows\explorer.exe"), CANON_EXPLORER);

        assert_eq!(canonical_alias("ferris-settings"), CANON_SETTINGS);
        assert_eq!(canonical_alias("SystemSettings.exe"), CANON_SETTINGS);
        assert_eq!(
            canonical_alias(r"C:\Windows\ImmersiveControlPanel\SystemSettings.exe"),
            CANON_SETTINGS
        );

        assert_eq!(canonical_alias("ferris-taskmgr"), CANON_TASKMGR);
        assert_eq!(canonical_alias("taskmgr.exe"), CANON_TASKMGR);
        assert_eq!(canonical_alias(r"C:\Windows\System32\Taskmgr.exe"), CANON_TASKMGR);

        assert_eq!(resolve_alias_partner("ferris-files"), Some("explorer"));
        assert_eq!(resolve_alias_partner("explorer.exe"), Some("ferris-files"));
        assert_eq!(
            resolve_alias_partner("ferris-settings"),
            Some("SystemSettings")
        );
        assert_eq!(
            resolve_alias_partner("SystemSettings"),
            Some("ferris-settings")
        );
        assert_eq!(resolve_alias_partner("ferris-taskmgr"), Some("taskmgr"));
        assert_eq!(resolve_alias_partner("taskmgr"), Some("ferris-taskmgr"));
        assert_eq!(resolve_alias_partner("notepad.exe"), None);

        assert!(is_same_app("ferris-files.exe", r"C:\Windows\explorer.exe"));
        assert!(is_same_app("ferris-settings", "SystemSettings.exe"));
        assert!(is_same_app("taskmgr.exe", "ferris-taskmgr.exe"));
        assert!(!is_same_app("ferris-files.exe", "notepad.exe"));

        assert_eq!(aliases_for("explorer"), &["ferris-files", "explorer"]);
        assert_eq!(aliases_for("unknown"), &[] as &[&str]);
    }

    #[test]
    fn icon_resolution() {
        assert_eq!(
            resolve_icon_path(r"C:\cfg\ferris-files.exe", "Files"),
            Some(ICON_EXPLORER.to_string())
        );
        assert_eq!(
            resolve_icon_path(r"C:\cfg\ferris-settings.exe", "Ustawienia"),
            Some(ICON_SETTINGS.to_string())
        );
        assert_eq!(
            resolve_icon_path(r"C:\cfg\ferris-taskmgr.exe", "Menedżer zadań"),
            Some(ICON_TASKMGR.to_string())
        );
        assert_eq!(
            resolve_icon_path("", "File Explorer"),
            Some(ICON_EXPLORER.to_string())
        );
        assert_eq!(
            resolve_icon_path(r"C:\Windows\notepad.exe", "Notepad"),
            Some(r"C:\Windows\notepad.exe".to_string())
        );
        assert_eq!(resolve_icon_path("", "Unknown"), None);
    }

    #[test]
    fn matches_window_exe_aliases_and_names() {
        let explorer_pin = PinnedItem::from_target(
            "File Explorer",
            r"C:\Users\v3nn7\.config\ferris-bar\ferris-files.exe",
        );
        assert!(explorer_pin.matches_window_exe(r"C:\Windows\explorer.exe"));
        assert!(explorer_pin
            .matches_window_exe(r"C:\Users\v3nn7\.config\ferris-bar\ferris-files.exe"));
        assert!(!explorer_pin.matches_window_exe(r"C:\Windows\notepad.exe"));

        let settings_pin = PinnedItem::from_target("Ustawienia", "");
        assert!(settings_pin
            .matches_window_exe(r"C:\Windows\ImmersiveControlPanel\SystemSettings.exe"));
        assert!(settings_pin.matches_window_exe(r"C:\cfg\ferris-settings.exe"));

        let taskmgr_pin = PinnedItem::from_target("Menedżer zadań", "");
        assert!(taskmgr_pin.matches_window_exe(r"C:\Windows\System32\taskmgr.exe"));
        assert!(taskmgr_pin.matches_window_exe(r"C:\cfg\ferris-taskmgr.exe"));

        let code_pin = PinnedItem::from_target("code", "");
        assert!(code_pin.matches_window_exe(r"C:\Program Files\VSCode\Code.exe"));

        let short_pin = PinnedItem::from_target("ab", "");
        assert!(!short_pin.matches_window_exe(r"C:\Apps\abc.exe"));
    }

    #[test]
    fn add_dedup_remove_and_reorder() {
        let mut store = PinStore::new();
        assert!(store.is_empty());

        let files = PinnedItem::from_target("Files", r"C:\cfg\ferris-files.exe");
        let explorer_dup = PinnedItem::from_target("Explorer", r"C:\Windows\explorer.exe");
        let settings = PinnedItem::from_target("Settings", r"C:\cfg\ferris-settings.exe");
        let taskmgr = PinnedItem::from_target("Task Manager", r"C:\cfg\ferris-taskmgr.exe");
        let notepad = PinnedItem::from_target("Notepad", r"C:\Windows\notepad.exe");

        assert!(store.add(files));
        // Duplicate via ferris-files <-> explorer alias must be rejected.
        assert!(!store.add(explorer_dup));
        assert!(store.add(settings));
        assert!(store.add(taskmgr));
        assert!(store.add(notepad));
        assert_eq!(store.len(), 4);

        // Reorder forward: Files(0) -> index 2
        assert!(store.reorder(0, 2));
        let names: Vec<&str> = store.items().iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, vec!["Settings", "Task Manager", "Files", "Notepad"]);

        // Reorder backward: Notepad(3) -> index 0
        assert!(store.reorder(3, 0));
        let names: Vec<&str> = store.items().iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, vec!["Notepad", "Settings", "Task Manager", "Files"]);

        // Out-of-bounds and no-op reorder
        assert!(store.reorder(1, 1));
        assert!(!store.reorder(0, 99));
        assert!(!store.reorder(99, 0));

        // move_up / move_down
        assert!(!store.move_up(0));
        assert!(store.move_up(1));
        assert_eq!(store.items()[0].name, "Settings");
        assert!(store.move_down(0));
        assert_eq!(store.items()[1].name, "Settings");
        assert!(!store.move_down(3));

        // Remove by alias partner
        let removed = store.remove_by_target("SystemSettings.exe").unwrap();
        assert_eq!(removed.name, "Settings");
        assert_eq!(store.len(), 3);

        // find_match works via alias
        let (idx, matched) = store.find_match(r"C:\Windows\System32\taskmgr.exe").unwrap();
        assert_eq!(matched.name, "Task Manager");
        assert_eq!(idx, 1);

        // remove_at
        assert!(store.remove_at(10).is_none());
        let first = store.remove_at(0).unwrap();
        assert_eq!(first.name, "Notepad");
        assert_eq!(store.len(), 2);
    }

    #[test]
    fn json_round_trip_and_errors() {
        let mut store = PinStore::new();
        store.add(PinnedItem {
            name: "Menedżer zadań \"Pro\"".to_string(),
            lnk_path: r"C:\Users\v3nn7\AppData\Roaming\TaskBar\TaskMgr.lnk".to_string(),
            target_path: r"C:\Users\v3nn7\.config\ferris-bar\ferris-taskmgr.exe".to_string(),
            args: "--mode=\"full\"\n--top".to_string(),
            icon_path: ICON_TASKMGR.to_string(),
        });
        store.add(PinnedItem::from_target("Files", r"C:\cfg\ferris-files.exe"));

        let json = store.to_json();
        let parsed = PinStore::from_json(&json).expect("valid JSON round-trip");
        assert_eq!(parsed, store);

        assert_eq!(PinStore::from_json("[]").unwrap().len(), 0);
        assert!(PinStore::from_json("{bad").is_err());
        assert!(PinStore::from_json("[] trailing").is_err());
        assert!(PinStore::from_json(r#"[{"name":"unterminated}]"#).is_err());

        // Unknown fields are ignored gracefully.
        let with_extra = r#"[{"name":"Note","extra_field":"ignored","target_path":"notepad.exe"}]"#;
        let parsed_extra = PinStore::from_json(with_extra).unwrap();
        assert_eq!(parsed_extra.len(), 1);
        assert_eq!(parsed_extra.items()[0].name, "Note");
        assert_eq!(parsed_extra.items()[0].target_path, "notepad.exe");
    }

    #[test]
    fn ini_round_trip_and_errors() {
        let mut store = PinStore::new();
        store.add(PinnedItem {
            name: "Ustawienia".to_string(),
            lnk_path: r"C:\Pins\Ustawienia.lnk".to_string(),
            target_path: r"C:\cfg\ferris-settings.exe".to_string(),
            args: "--page=system --flag=1".to_string(),
            icon_path: ICON_SETTINGS.to_string(),
        });
        store.add(PinnedItem {
            name: "Line1\nLine2".to_string(),
            lnk_path: String::new(),
            target_path: r"C:\Windows\explorer.exe".to_string(),
            args: String::new(),
            icon_path: ICON_EXPLORER.to_string(),
        });

        let ini = store.to_ini();
        assert!(ini.contains(r"target_path=C:\cfg\ferris-settings.exe"));
        let parsed = PinStore::from_ini(&ini).expect("valid INI round-trip");
        assert_eq!(parsed, store);

        // Comments, blank lines, and out-of-order indices
        let messy = "\
# header comment
; another comment

[pin.1]
name=Second
target_path=C:\\Windows\\notepad.exe

[pin.0]
name=First
target_path=C:\\Windows\\explorer.exe
unknown_key=123
";
        let ordered = PinStore::from_ini(messy).unwrap();
        assert_eq!(ordered.len(), 2);
        assert_eq!(ordered.items()[0].name, "First");
        assert_eq!(ordered.items()[1].name, "Second");

        assert!(PinStore::from_ini("orphan=value").is_err());
        assert!(PinStore::from_ini("[badsection]\nname=x").is_err());
        assert!(PinStore::from_ini("[pin.abc]\nname=x").is_err());
        assert!(PinStore::from_ini("[pin.0]\nno_equals").is_err());
    }

    #[test]
    fn file_persistence_and_dir_loading() {
        let dir = temp_path("io");
        fs::create_dir_all(&dir).unwrap();

        let json_path = dir.join("pins.json");
        let ini_path = dir.join("pins.ini");

        let mut store = PinStore::new();
        store.add(PinnedItem::from_target("Files", r"C:\cfg\ferris-files.exe"));
        store.add(PinnedItem::from_target(
            "Settings",
            r"C:\cfg\ferris-settings.exe",
        ));

        store.save_json(&json_path).unwrap();
        assert_eq!(PinStore::load_json(&json_path).unwrap(), store);

        store.save_ini(&ini_path).unwrap();
        assert_eq!(PinStore::load_ini(&ini_path).unwrap(), store);

        // Directory scan only picks up .lnk files in sorted order
        fs::write(dir.join("Zebra.lnk"), b"").unwrap();
        fs::write(dir.join("File Explorer.lnk"), b"").unwrap();
        fs::write(dir.join("notes.txt"), b"").unwrap();

        let scanned = PinStore::load_from_dir(&dir).unwrap();
        let names: Vec<&str> = scanned.items().iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, vec!["File Explorer", "Zebra"]);
        assert_eq!(
            scanned.items()[0].effective_icon_path(),
            Some(ICON_EXPLORER.to_string())
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
