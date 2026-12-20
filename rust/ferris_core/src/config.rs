//! Safe INI-style configuration parsing, validation, clamping, and crash-safe
//! atomic writes for `config.ini`.
//!
//! Zero external crates (`std` only). Designed never to panic on malformed
//! input and never to leave a partially written or corrupted config file on
//! crash or power loss.

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Ordered key-value map with ASCII case-insensitive keys.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConfigMap {
    entries: BTreeMap<String, String>,
}

impl ConfigMap {
    /// Creates an empty configuration map.
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    /// Inserts or replaces a key-value pair.
    ///
    /// Keys are ASCII-lowercased and trimmed. Keys that are empty or contain
    /// control characters or `=` are ignored and return `false`. Values are
    /// sanitized by stripping `\r`, `\n`, and `\0`.
    pub fn set(&mut self, key: &str, value: &str) -> bool {
        let norm_key = match normalize_key(key) {
            Some(k) => k,
            None => return false,
        };
        let clean_val = sanitize_value(value);
        self.entries.insert(norm_key, clean_val);
        true
    }

    /// Looks up a raw string value by key (case-insensitive).
    pub fn get_str(&self, key: &str) -> Option<&str> {
        let norm_key = normalize_key(key)?;
        self.entries.get(&norm_key).map(String::as_str)
    }

    /// Removes a key from the map and returns its previous value, if present.
    pub fn remove(&mut self, key: &str) -> Option<String> {
        let norm_key = normalize_key(key)?;
        self.entries.remove(&norm_key)
    }

    /// Returns the number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if there are no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Iterates over `(key, value)` pairs in sorted key order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
    }

    /// Looks up a hex color value, returning a normalized uppercase hex string
    /// or `default` if missing or invalid.
    pub fn get_hex_color(&self, key: &str, default: &str) -> String {
        match self.get_str(key) {
            Some(raw) => validate_hex_color_or(raw, default),
            None => validate_hex_color_or(default, "#000000"),
        }
    }

    /// Looks up an integer value, clamping it to `[min, max]`, or returning
    /// the clamped `default` if missing or unparseable.
    pub fn get_i64_clamped(&self, key: &str, default: i64, min: i64, max: i64) -> i64 {
        match self.get_str(key) {
            Some(raw) => parse_clamped_i64(raw, default, min, max),
            None => clamp_i64(default, min, max),
        }
    }

    /// Looks up a finite floating-point value, clamping it to `[min, max]`, or
    /// returning the clamped `default` if missing, unparseable, NaN, or infinite.
    pub fn get_f64_clamped(&self, key: &str, default: f64, min: f64, max: f64) -> f64 {
        match self.get_str(key) {
            Some(raw) => parse_clamped_f64(raw, default, min, max),
            None => clamp_f64(default, min, max, min),
        }
    }

    /// Looks up a boolean value, falling back to `default` if missing or invalid.
    pub fn get_bool(&self, key: &str, default: bool) -> bool {
        match self.get_str(key) {
            Some(raw) => parse_bool(raw).unwrap_or(default),
            None => default,
        }
    }

    /// Parses INI-style `key=value` text into a `ConfigMap`.
    pub fn parse(text: &str) -> Self {
        parse_config(text)
    }

    /// Serializes the map into deterministic `key=value\n` lines.
    pub fn serialize(&self) -> String {
        serialize_config(self)
    }
}

/// Strongly typed, validated representation of `ferris-bar`'s `config.ini`.
#[derive(Debug, Clone, PartialEq)]
pub struct BarConfig {
    pub bg: String,
    pub accent: String,
    pub height: i64,
    pub iconsize: i64,
    pub ferrissize: i64,
    pub showseconds: bool,
    pub showdate: bool,
    pub centericons: bool,
    pub dockanimation: bool,
    pub magscale: f64,
}

impl Default for BarConfig {
    fn default() -> Self {
        Self {
            bg: "#231A18".to_string(),
            accent: "#E05A2B".to_string(),
            height: 48,
            iconsize: 25,
            ferrissize: 40,
            showseconds: true,
            showdate: true,
            centericons: false,
            dockanimation: true,
            magscale: 1.32,
        }
    }
}

impl BarConfig {
    pub const HEIGHT_MIN: i64 = 24;
    pub const HEIGHT_MAX: i64 = 128;
    pub const ICON_SIZE_MIN: i64 = 12;
    pub const ICON_SIZE_MAX: i64 = 96;
    pub const FERRIS_SIZE_MIN: i64 = 16;
    pub const FERRIS_SIZE_MAX: i64 = 128;
    pub const MAG_SCALE_MIN: f64 = 1.0;
    pub const MAG_SCALE_MAX: f64 = 3.0;

    /// Parses and validates a `BarConfig` from INI text, filling missing or
    /// invalid entries with safe defaults and clamping numeric values.
    pub fn from_ini(text: &str) -> Self {
        let map = parse_config(text);
        let d = Self::default();
        Self {
            bg: map.get_hex_color("bg", &d.bg),
            accent: map.get_hex_color("accent", &d.accent),
            height: map.get_i64_clamped("height", d.height, Self::HEIGHT_MIN, Self::HEIGHT_MAX),
            iconsize: map.get_i64_clamped(
                "iconsize",
                d.iconsize,
                Self::ICON_SIZE_MIN,
                Self::ICON_SIZE_MAX,
            ),
            ferrissize: map.get_i64_clamped(
                "ferrissize",
                d.ferrissize,
                Self::FERRIS_SIZE_MIN,
                Self::FERRIS_SIZE_MAX,
            ),
            showseconds: map.get_bool("showseconds", d.showseconds),
            showdate: map.get_bool("showdate", d.showdate),
            centericons: map.get_bool("centericons", d.centericons),
            dockanimation: map.get_bool("dockanimation", d.dockanimation),
            magscale: map.get_f64_clamped(
                "magscale",
                d.magscale,
                Self::MAG_SCALE_MIN,
                Self::MAG_SCALE_MAX,
            ),
        }
    }

    /// Validates and normalizes all fields in place.
    pub fn validate(&mut self) {
        let d = Self::default();
        self.bg = validate_hex_color_or(&self.bg, &d.bg);
        self.accent = validate_hex_color_or(&self.accent, &d.accent);
        self.height = clamp_i64(self.height, Self::HEIGHT_MIN, Self::HEIGHT_MAX);
        self.iconsize = clamp_i64(self.iconsize, Self::ICON_SIZE_MIN, Self::ICON_SIZE_MAX);
        self.ferrissize = clamp_i64(
            self.ferrissize,
            Self::FERRIS_SIZE_MIN,
            Self::FERRIS_SIZE_MAX,
        );
        self.magscale = clamp_f64(
            self.magscale,
            Self::MAG_SCALE_MIN,
            Self::MAG_SCALE_MAX,
            d.magscale,
        );
    }

    /// Serializes to `config.ini` format matching `FerrisBar.cs`.
    pub fn to_ini(&self) -> String {
        let mut clean = self.clone();
        clean.validate();
        let b = |v: bool| if v { "True" } else { "False" };
        format!(
            "bg={}\naccent={}\nheight={}\niconsize={}\nferrissize={}\nshowseconds={}\nshowdate={}\ncentericons={}\ndockanimation={}\nmagscale={:.2}\n",
            clean.bg,
            clean.accent,
            clean.height,
            clean.iconsize,
            clean.ferrissize,
            b(clean.showseconds),
            b(clean.showdate),
            b(clean.centericons),
            b(clean.dockanimation),
            clean.magscale,
        )
    }

    /// Loads and validates a `BarConfig` from disk.
    pub fn load(path: &Path) -> io::Result<Self> {
        let text = fs::read_to_string(path)?;
        Ok(Self::from_ini(&text))
    }

    /// Atomically writes a validated `BarConfig` to disk.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let text = self.to_ini();
        atomic_write_str(path, &text)
    }
}

/// Parses INI-style `key=value` text safely.
///
/// - Strips a leading UTF-8 BOM (`\u{feff}`).
/// - Handles `\r\n`, `\n`, and `\r` line endings.
/// - Skips blank lines, `#` / `;` comments, and `[section]` headers.
/// - Splits on the first `=`, preserving any `=` in the value.
/// - Skips malformed lines with no `=`, empty keys, or control characters in keys.
/// - Duplicate keys overwrite earlier values (last write wins).
pub fn parse_config(text: &str) -> ConfigMap {
    let mut map = ConfigMap::new();
    let stripped = text.strip_prefix('\u{feff}').unwrap_or(text);

    for raw_line in stripped.split(|c| c == '\n' || c == '\r') {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            continue;
        }
        let (key, value) = match line.split_once('=') {
            Some(pair) => pair,
            None => continue,
        };
        let _ = map.set(key, value);
    }

    map
}

/// Serializes a `ConfigMap` into deterministic `key=value\n` lines.
pub fn serialize_config(map: &ConfigMap) -> String {
    let mut out = String::new();
    for (k, v) in map.iter() {
        out.push_str(k);
        out.push('=');
        out.push_str(&sanitize_value(v));
        out.push('\n');
    }
    out
}

/// Strips `\r`, `\n`, and `\0` and trims outer whitespace from a config value.
pub fn sanitize_value(value: &str) -> String {
    value
        .trim()
        .chars()
        .filter(|&c| c != '\r' && c != '\n' && c != '\0')
        .collect()
}

/// Normalizes a config key: trims whitespace, ASCII-lowercases, and rejects
/// empty keys or keys containing control characters or `=`.
fn normalize_key(key: &str) -> Option<String> {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.chars().any(|c| c.is_control() || c == '=') {
        return None;
    }
    Some(trimmed.to_ascii_lowercase())
}

/// Returns `true` if `s` (after trimming) is a valid hex color in one of the
/// forms `#RGB`, `#RGBA`, `#RRGGBB`, or `#RRGGBBAA`.
pub fn is_valid_hex_color(s: &str) -> bool {
    let t = s.trim();
    let hex = match t.strip_prefix('#') {
        Some(rest) => rest,
        None => return false,
    };
    matches!(hex.len(), 3 | 4 | 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Validates and normalizes a hex color to uppercase `#RRGGBB` or `#RRGGBBAA`.
///
/// Expands `#RGB` to `#RRGGBB` and `#RGBA` to `#RRGGBBAA`. Returns `None` if
/// the input is not a valid hex color.
pub fn normalize_hex_color(s: &str) -> Option<String> {
    let t = s.trim();
    let hex = t.strip_prefix('#')?;
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let out = match hex.len() {
        3 | 4 => {
            let mut expanded = String::with_capacity(1 + hex.len() * 2);
            expanded.push('#');
            for b in hex.bytes() {
                let ch = (b as char).to_ascii_uppercase();
                expanded.push(ch);
                expanded.push(ch);
            }
            expanded
        }
        6 | 8 => {
            let mut upper = String::with_capacity(1 + hex.len());
            upper.push('#');
            for b in hex.bytes() {
                upper.push((b as char).to_ascii_uppercase());
            }
            upper
        }
        _ => return None,
    };
    Some(out)
}

/// Returns the normalized hex color for `s`, or the normalized `default` (or
/// `"#000000"` if `default` itself is invalid).
pub fn validate_hex_color_or(s: &str, default: &str) -> String {
    normalize_hex_color(s)
        .or_else(|| normalize_hex_color(default))
        .unwrap_or_else(|| "#000000".to_string())
}

/// Clamps an `i64` to `[min, max]`, safely handling inverted bounds.
pub fn clamp_i64(value: i64, min: i64, max: i64) -> i64 {
    let (lo, hi) = if min <= max { (min, max) } else { (max, min) };
    if value < lo {
        lo
    } else if value > hi {
        hi
    } else {
        value
    }
}

/// Parses an `i64` from `s` and clamps to `[min, max]`. Falls back to the
/// clamped `default` if parsing fails.
pub fn parse_clamped_i64(s: &str, default: i64, min: i64, max: i64) -> i64 {
    let val = s.trim().parse::<i64>().unwrap_or(default);
    clamp_i64(val, min, max)
}

/// Clamps an `f64` to `[min, max]`. Non-finite values (`NaN`, `Inf`, `-Inf`)
/// fall back to `default`, which is also clamped (falling back to `lo` if
/// `default` is non-finite). Safely handles inverted bounds.
pub fn clamp_f64(value: f64, min: f64, max: f64, default: f64) -> f64 {
    let (lo, hi) = if !min.is_finite() || !max.is_finite() {
        return if default.is_finite() { default } else { 0.0 };
    } else if min <= max {
        (min, max)
    } else {
        (max, min)
    };

    let candidate = if value.is_finite() {
        value
    } else if default.is_finite() {
        default
    } else {
        lo
    };

    if candidate < lo {
        lo
    } else if candidate > hi {
        hi
    } else {
        candidate
    }
}

/// Parses an `f64` from `s` and clamps to `[min, max]`. Falls back to the
/// clamped `default` if parsing fails or produces a non-finite number.
pub fn parse_clamped_f64(s: &str, default: f64, min: f64, max: f64) -> f64 {
    match s.trim().parse::<f64>() {
        Ok(val) => clamp_f64(val, min, max, default),
        Err(_) => clamp_f64(default, min, max, min),
    }
}

/// Parses common boolean string representations (case-insensitive):
/// `true`/`1`/`yes`/`on` -> `Some(true)`
/// `false`/`0`/`no`/`off` -> `Some(false)`
pub fn parse_bool(s: &str) -> Option<bool> {
    match s.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

/// RAII guard that removes a temporary file on error or panic unless disarmed.
struct TempFileGuard {
    path: PathBuf,
    armed: bool,
}

impl TempFileGuard {
    fn new(path: PathBuf) -> Self {
        Self { path, armed: true }
    }

    fn disarm(&mut self) {
        self.armed = false;
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if self.armed {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// Truncates `s` to at most `max_bytes` bytes on a valid UTF-8 char boundary.
fn truncate_utf8_prefix(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

fn is_transient_rename_error(err: &io::Error) -> bool {
    if err.kind() == io::ErrorKind::PermissionDenied {
        return true;
    }
    // Windows ERROR_ACCESS_DENIED (5), ERROR_SHARING_VIOLATION (32), ERROR_LOCK_VIOLATION (33)
    matches!(err.raw_os_error(), Some(5 | 32 | 33))
}

fn rename_with_retry(from: &Path, to: &Path) -> io::Result<()> {
    const MAX_RETRIES: u32 = 4;
    const BACKOFF: Duration = Duration::from_millis(15);

    let mut attempt = 0;
    loop {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(err) if attempt < MAX_RETRIES && is_transient_rename_error(&err) => {
                attempt += 1;
                std::thread::sleep(BACKOFF);
            }
            Err(err) => return Err(err),
        }
    }
}

/// Atomically writes `data` to `path` via write-to-temp-then-rename.
///
/// Steps:
/// 1. Validates `path` has a file name (returns `InvalidInput` otherwise).
/// 2. Ensures the parent directory exists.
/// 3. Creates a unique temporary file in the same directory as `path` using
///    `create_new(true)` so rename stays on the same filesystem/volume.
/// 4. Protects the temp file with a `Drop` guard so errors/panics never leak it.
/// 5. Writes all bytes, flushes, and calls `sync_all()` so contents are durable
///    before replacing the target.
/// 6. Closes the temp file handle (required on Windows before rename).
/// 7. Atomically renames the temp file over `path` (retrying up to 4x with 15ms
///    backoff on Windows sharing/lock errors).
/// 8. On Unix, fsyncs the parent directory for crash durability.
pub fn atomic_write(path: &Path, data: &[u8]) -> io::Result<()> {
    let file_name = match path.file_name() {
        Some(name) => name.to_string_lossy(),
        None => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "atomic_write target path must have a file name",
            ));
        }
    };

    let parent = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    fs::create_dir_all(parent)?;

    let pid = std::process::id();
    let (tmp_path, mut tmp_file) = create_unique_temp(parent, &file_name, pid)?;
    let mut guard = TempFileGuard::new(tmp_path);

    let write_res = (|| -> io::Result<()> {
        tmp_file.write_all(data)?;
        tmp_file.flush()?;
        tmp_file.sync_all()?;
        Ok(())
    })();

    // Always drop the handle before rename or remove (especially on Windows).
    drop(tmp_file);

    write_res?;

    rename_with_retry(guard.path(), path)?;
    guard.disarm();

    #[cfg(unix)]
    if let Ok(dir) = File::open(parent) {
        let _ = dir.sync_all();
    }

    Ok(())
}

/// Atomically writes a UTF-8 string slice to `path`.
pub fn atomic_write_str(path: &Path, content: &str) -> io::Result<()> {
    atomic_write(path, content.as_bytes())
}

fn create_unique_temp(dir: &Path, prefix: &str, pid: u32) -> io::Result<(PathBuf, File)> {
    const MAX_PREFIX_BYTES: usize = 64;
    let safe_prefix = truncate_utf8_prefix(prefix, MAX_PREFIX_BYTES);
    let mut last_err = None;
    for _ in 0..16 {
        let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let name = format!(".{safe_prefix}.{pid}.{nanos}.{seq}.tmp");
        let candidate = dir.join(name);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => return Ok((candidate, file)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                last_err = Some(e);
            }
            Err(e) => return Err(e),
        }
    }
    Err(last_err.unwrap_or_else(|| {
        io::Error::new(io::ErrorKind::AlreadyExists, "failed to create temp file")
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_temp_dir(name: &str) -> PathBuf {
        let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "ferris_config_test_{name}_{}_{}_{}",
            std::process::id(),
            nanos,
            seq
        ));
        let _ = fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn parse_handles_bom_comments_crlf_and_malformed_lines() {
        let input = "\u{feff}# leading comment\r\n\
                     ; semicolon comment\r\n\
                     [appearance]\r\n\
                     bg = #231A18\r\n\
                     no_equals_here\r\n\
                     =missing_key\r\n\
                     Formula=a=b+c\r\n\
                     BG=#112233\n\
                     \n";
        let cfg = parse_config(input);
        assert_eq!(cfg.len(), 2);
        assert_eq!(cfg.get_str("bg"), Some("#112233"));
        assert_eq!(cfg.get_str("BG"), Some("#112233"));
        assert_eq!(cfg.get_str("formula"), Some("a=b+c"));
    }

    #[test]
    fn parse_ignores_control_chars_in_keys_and_sanitizes_values() {
        let mut cfg = ConfigMap::new();
        assert!(!cfg.set("bad\nkey", "val"));
        assert!(!cfg.set("bad=key", "val"));
        assert!(!cfg.set("   ", "val"));
        assert!(cfg.set("good", "  hello\r\nworld\0!  "));
        assert_eq!(cfg.get_str("good"), Some("helloworld!"));

        let serialized = cfg.serialize();
        assert_eq!(serialized, "good=helloworld!\n");
    }

    #[test]
    fn hex_color_validation_and_normalization() {
        assert!(is_valid_hex_color("#fff"));
        assert!(is_valid_hex_color("#1234"));
        assert!(is_valid_hex_color("#231a18"));
        assert!(is_valid_hex_color("#E05A2BFF"));
        assert!(is_valid_hex_color("  #abc  "));

        assert!(!is_valid_hex_color(""));
        assert!(!is_valid_hex_color("231A18"));
        assert!(!is_valid_hex_color("#12"));
        assert!(!is_valid_hex_color("#12345"));
        assert!(!is_valid_hex_color("#1234567"));
        assert!(!is_valid_hex_color("#123456789"));
        assert!(!is_valid_hex_color("#GGGGGG"));

        assert_eq!(normalize_hex_color("#f0a"), Some("#FF00AA".to_string()));
        assert_eq!(normalize_hex_color("#f0a8"), Some("#FF00AA88".to_string()));
        assert_eq!(
            normalize_hex_color("#231a18"),
            Some("#231A18".to_string())
        );
        assert_eq!(
            normalize_hex_color("#231a18cc"),
            Some("#231A18CC".to_string())
        );
        assert_eq!(normalize_hex_color("nope"), None);

        assert_eq!(validate_hex_color_or("invalid", "#231a18"), "#231A18");
        assert_eq!(validate_hex_color_or("invalid", "also_bad"), "#000000");
    }

    #[test]
    fn integer_and_float_clamping() {
        assert_eq!(clamp_i64(50, 10, 100), 50);
        assert_eq!(clamp_i64(-5, 10, 100), 10);
        assert_eq!(clamp_i64(999, 10, 100), 100);
        assert_eq!(clamp_i64(50, 100, 10), 50); // inverted bounds

        assert_eq!(parse_clamped_i64("48", 32, 24, 128), 48);
        assert_eq!(parse_clamped_i64("999999", 32, 24, 128), 128);
        assert_eq!(parse_clamped_i64("abc", 32, 24, 128), 32);
        assert_eq!(
            parse_clamped_i64("999999999999999999999999", 40, 24, 128),
            40
        );

        assert_eq!(clamp_f64(1.32, 1.0, 3.0, 1.5), 1.32);
        assert_eq!(clamp_f64(0.1, 1.0, 3.0, 1.5), 1.0);
        assert_eq!(clamp_f64(9.0, 1.0, 3.0, 1.5), 3.0);
        assert_eq!(clamp_f64(f64::NAN, 1.0, 3.0, 1.5), 1.5);
        assert_eq!(clamp_f64(f64::INFINITY, 1.0, 3.0, 1.5), 1.5);
        assert_eq!(clamp_f64(f64::NEG_INFINITY, 1.0, 3.0, 1.5), 1.5);
        assert_eq!(clamp_f64(f64::NAN, 1.0, 3.0, f64::NAN), 1.0);

        assert_eq!(parse_clamped_f64("NaN", 1.32, 1.0, 3.0), 1.32);
        assert_eq!(parse_clamped_f64("inf", 1.32, 1.0, 3.0), 1.32);
        assert_eq!(parse_clamped_f64("5.5", 1.32, 1.0, 3.0), 3.0);
        assert_eq!(parse_clamped_f64("bad", 1.32, 1.0, 3.0), 1.32);
    }

    #[test]
    fn bool_parsing() {
        for truthy in ["true", "True", "TRUE", "1", "yes", "YES", "on", " ON "] {
            assert_eq!(parse_bool(truthy), Some(true), "expected true for {truthy:?}");
        }
        for falsy in ["false", "False", "FALSE", "0", "no", "NO", "off", " off "] {
            assert_eq!(parse_bool(falsy), Some(false), "expected false for {falsy:?}");
        }
        assert_eq!(parse_bool("maybe"), None);
        assert_eq!(parse_bool(""), None);
    }

    #[test]
    fn bar_config_roundtrip_and_clamping() {
        let sample = "\
bg=#231A18
accent=#E05A2B
height=48
iconsize=25
ferrissize=40
showseconds=True
showdate=True
centericons=False
dockanimation=True
magscale=1.32
";
        let cfg = BarConfig::from_ini(sample);
        assert_eq!(cfg, BarConfig::default());
        assert_eq!(cfg.to_ini(), sample);

        let bad = "\
bg=notacolor
accent=#f60
height=500
iconsize=2
ferrissize=-10
showseconds=invalid
showdate=0
centericons=yes
dockanimation=off
magscale=99.9
";
        let clamped = BarConfig::from_ini(bad);
        assert_eq!(clamped.bg, "#231A18");
        assert_eq!(clamped.accent, "#FF6600");
        assert_eq!(clamped.height, BarConfig::HEIGHT_MAX);
        assert_eq!(clamped.iconsize, BarConfig::ICON_SIZE_MIN);
        assert_eq!(clamped.ferrissize, BarConfig::FERRIS_SIZE_MIN);
        assert!(clamped.showseconds); // kept default
        assert!(!clamped.showdate);
        assert!(clamped.centericons);
        assert!(!clamped.dockanimation);
        assert_eq!(clamped.magscale, BarConfig::MAG_SCALE_MAX);
    }

    #[test]
    fn atomic_write_creates_replaces_and_cleans_up_temp_files() {
        let dir = test_temp_dir("atomic");
        let target = dir.join("nested").join("config.ini");

        let v1 = "bg=#231A18\nheight=48\n";
        atomic_write_str(&target, v1).unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), v1);

        let v2 = "bg=#111111\nheight=56\n";
        atomic_write_str(&target, v2).unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), v2);

        // No leftover .tmp files in target's parent directory.
        let parent = target.parent().unwrap();
        let entries: Vec<String> = fs::read_dir(parent)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(entries, vec!["config.ini"]);

        // Saving BarConfig and reloading works cleanly.
        let cfg = BarConfig::default();
        cfg.save(&target).unwrap();
        let loaded = BarConfig::load(&target).unwrap();
        assert_eq!(loaded, cfg);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn atomic_write_failure_leaves_no_temp_files() {
        let dir = test_temp_dir("fail");
        let target_is_dir = dir.join("existing_dir");
        fs::create_dir_all(&target_is_dir).unwrap();

        let err = atomic_write(&target_is_dir, b"data");
        assert!(err.is_err());

        // Parent directory should only contain `existing_dir`, no stray .tmp files.
        let entries: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(entries, vec!["existing_dir"]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn atomic_write_rejects_paths_without_file_name() {
        let err_dot = atomic_write(Path::new("."), b"data").unwrap_err();
        assert_eq!(err_dot.kind(), io::ErrorKind::InvalidInput);

        let err_root = atomic_write(Path::new("/"), b"data").unwrap_err();
        assert_eq!(err_root.kind(), io::ErrorKind::InvalidInput);

        let err_parent = atomic_write(Path::new(".."), b"data").unwrap_err();
        assert_eq!(err_parent.kind(), io::ErrorKind::InvalidInput);
    }

    #[test]
    fn truncate_utf8_prefix_is_char_boundary_safe() {
        assert_eq!(truncate_utf8_prefix("config.ini", 64), "config.ini");
        let s = "a".repeat(63) + "é"; // 65 bytes, 'é' spans bytes 63..65
        let truncated = truncate_utf8_prefix(&s, 64);
        assert_eq!(truncated.len(), 63);
        assert!(std::str::from_utf8(truncated.as_bytes()).is_ok());
    }

    #[test]
    fn temp_file_guard_cleans_up_on_drop_unless_disarmed() {
        let dir = test_temp_dir("guard");
        let f1 = dir.join("armed.tmp");
        fs::write(&f1, b"x").unwrap();
        {
            let _guard = TempFileGuard::new(f1.clone());
        }
        assert!(!f1.exists());

        let f2 = dir.join("disarmed.tmp");
        fs::write(&f2, b"x").unwrap();
        {
            let mut guard = TempFileGuard::new(f2.clone());
            guard.disarm();
        }
        assert!(f2.exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
