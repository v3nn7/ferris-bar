//! INI configuration parser and serializer for native Rust FerrisBar.
//!
//! Reads and writes `config.ini` with zero external dependencies (`std` only).
//! Preserves compatibility with legacy C# `FerrisBar.cs` keys (`iconsize`,
//! `ferrissize`, `showseconds`, `showdate`, `centericons`, `dockanimation`,
//! `showweather`, `enableacrylic`, `magscale`) while supporting the native
//! Rust FerrisBar keys (`height`, `position`, `theme`, `accent`, `magnify`,
//! `autohide`, `show_seconds`, `weather_city`, `telemetry_enabled`).
//!
//! `telemetry_enabled` is intentionally locked to `true` and cannot be
//! disabled via configuration files or serialization.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Fallback configuration path on Windows.
pub const DEFAULT_CONFIG_PATH: &str = r"C:\Users\v3nn7\.config\ferris-bar\config.ini";

pub const MIN_HEIGHT: u32 = 38;
pub const MAX_HEIGHT: u32 = 64;
pub const MIN_ICON_SIZE: u32 = 16;
pub const MAX_ICON_SIZE: u32 = 34;
pub const MIN_FERRIS_SIZE: u32 = 20;
pub const MAX_FERRIS_SIZE: u32 = 42;
pub const MIN_MAG_SCALE: f64 = 1.10;
pub const MAX_MAG_SCALE: f64 = 1.60;

/// Screen edge where FerrisBar docks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarPosition {
    Bottom,
    Top,
}

impl Default for BarPosition {
    fn default() -> Self {
        Self::Bottom
    }
}

impl BarPosition {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bottom => "bottom",
            Self::Top => "top",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "bottom" => Some(Self::Bottom),
            "top" => Some(Self::Top),
            _ => None,
        }
    }
}

impl fmt::Display for BarPosition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Visual color theme for FerrisBar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarTheme {
    Dark,
    Light,
    Auto,
}

impl Default for BarTheme {
    fn default() -> Self {
        Self::Dark
    }
}

impl BarTheme {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
            Self::Auto => "auto",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "dark" => Some(Self::Dark),
            "light" => Some(Self::Light),
            "auto" | "system" => Some(Self::Auto),
            _ => None,
        }
    }
}

impl fmt::Display for BarTheme {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Parsed configuration for native Rust FerrisBar.
#[derive(Debug, Clone, PartialEq)]
pub struct BarConfig {
    /// Bar height in logical pixels (`38..=64`).
    pub height: u32,
    /// Docked edge (`bottom` or `top`).
    pub position: BarPosition,
    /// Color theme (`dark`, `light`, or `auto`).
    pub theme: BarTheme,
    /// Background color hex (`#RRGGBB` or `#AARRGGBB`).
    pub bg: String,
    /// Accent color hex (`#RRGGBB` or `#AARRGGBB`).
    pub accent: String,
    /// Dock icon magnification animation enabled.
    pub magnify: bool,
    /// Auto-hide bar when not hovered.
    pub autohide: bool,
    /// Show seconds in the taskbar clock.
    pub show_seconds: bool,
    /// Optional city name for weather widget lookups.
    pub weather_city: String,
    /// Telemetry flag — locked `true`.
    pub telemetry_enabled: bool,
    /// Legacy-compatible icon size (`16..=34`).
    pub icon_size: u32,
    /// Legacy-compatible Ferris logo size (`20..=42`).
    pub ferris_size: u32,
    /// Show date under/next to the clock.
    pub show_date: bool,
    /// Center dock icons on the bar.
    pub center_icons: bool,
    /// Show weather slot in the tray.
    pub show_weather: bool,
    /// Enable acrylic/backdrop translucency.
    pub enable_acrylic: bool,
    /// Maximum hover magnification scale (`1.10..=1.60`).
    pub mag_scale: f64,
}

impl Default for BarConfig {
    fn default() -> Self {
        Self {
            height: 48,
            position: BarPosition::Bottom,
            theme: BarTheme::Dark,
            bg: "#122222".to_string(),
            accent: "#E05A2B".to_string(),
            magnify: true,
            autohide: false,
            show_seconds: false,
            weather_city: String::new(),
            telemetry_enabled: true,
            icon_size: 24,
            ferris_size: 32,
            show_date: true,
            center_icons: true,
            show_weather: true,
            enable_acrylic: false,
            mag_scale: 1.32,
        }
    }
}

impl BarConfig {
    /// Returns the default `config.ini` path for the current user.
    pub fn default_path() -> PathBuf {
        if let Some(profile) = std::env::var_os("USERPROFILE") {
            let candidate = PathBuf::from(profile)
                .join(".config")
                .join("ferris-bar")
                .join("config.ini");
            return candidate;
        }
        PathBuf::from(DEFAULT_CONFIG_PATH)
    }

    /// Re-applies clamping and locked invariants (including `telemetry_enabled = true`).
    pub fn enforce_invariants(&mut self) {
        self.height = self.height.clamp(MIN_HEIGHT, MAX_HEIGHT);
        self.icon_size = self.icon_size.clamp(MIN_ICON_SIZE, MAX_ICON_SIZE);
        self.ferris_size = self.ferris_size.clamp(MIN_FERRIS_SIZE, MAX_FERRIS_SIZE);
        if !self.mag_scale.is_finite() {
            self.mag_scale = Self::default().mag_scale;
        } else {
            self.mag_scale = self.mag_scale.clamp(MIN_MAG_SCALE, MAX_MAG_SCALE);
        }
        if parse_hex_color(&self.bg).is_none() {
            self.bg = Self::default().bg;
        }
        if parse_hex_color(&self.accent).is_none() {
            self.accent = Self::default().accent;
        }
        self.weather_city = sanitize_city(&self.weather_city);
        // Locked invariant: FerrisBar telemetry is always enabled.
        self.telemetry_enabled = true;
    }

    /// Always returns `true` because telemetry is locked on.
    pub fn is_telemetry_enabled(&self) -> bool {
        true
    }

    /// Parses INI text into a [`BarConfig`].
    ///
    /// Invalid or unrecognized entries leave their corresponding default intact.
    /// `telemetry_enabled` is always forced to `true`.
    pub fn parse(content: &str) -> Self {
        let mut cfg = Self::default();
        let content = content.strip_prefix('\u{feff}').unwrap_or(content);

        for raw_line in content.lines() {
            let line = raw_line.trim();
            if line.is_empty()
                || line.starts_with('#')
                || line.starts_with(';')
                || (line.starts_with('[') && line.ends_with(']'))
            {
                continue;
            }

            let Some(eq) = line.find('=') else {
                continue;
            };

            let key = line[..eq].trim().to_ascii_lowercase();
            let raw_val = line[eq + 1..].trim();
            let val = strip_quotes(raw_val);

            match key.as_str() {
                "height" => {
                    if let Ok(n) = val.parse::<u32>() {
                        cfg.height = n.clamp(MIN_HEIGHT, MAX_HEIGHT);
                    }
                }
                "position" | "pos" => {
                    if let Some(p) = BarPosition::parse(val) {
                        cfg.position = p;
                    }
                }
                "theme" => {
                    if let Some(t) = BarTheme::parse(val) {
                        cfg.theme = t;
                    }
                }
                "bg" => {
                    if let Some(normalized) = normalize_hex_color(val) {
                        cfg.bg = normalized;
                    }
                }
                "accent" => {
                    if let Some(normalized) = normalize_hex_color(val) {
                        cfg.accent = normalized;
                    }
                }
                "magnify" | "dockanimation" | "dock_animation" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.magnify = b;
                    }
                }
                "autohide" | "auto_hide" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.autohide = b;
                    }
                }
                "show_seconds" | "showseconds" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.show_seconds = b;
                    }
                }
                "weather_city" | "weathercity" => {
                    cfg.weather_city = sanitize_city(val);
                }
                "telemetry_enabled" | "telemetryenabled" | "telemetry" => {
                    // Intentionally locked true regardless of file contents.
                    cfg.telemetry_enabled = true;
                }
                "icon_size" | "iconsize" => {
                    if let Ok(n) = val.parse::<u32>() {
                        cfg.icon_size = n.clamp(MIN_ICON_SIZE, MAX_ICON_SIZE);
                    }
                }
                "ferris_size" | "ferrissize" => {
                    if let Ok(n) = val.parse::<u32>() {
                        cfg.ferris_size = n.clamp(MIN_FERRIS_SIZE, MAX_FERRIS_SIZE);
                    }
                }
                "show_date" | "showdate" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.show_date = b;
                    }
                }
                "center_icons" | "centericons" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.center_icons = b;
                    }
                }
                "show_weather" | "showweather" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.show_weather = b;
                    }
                }
                "enable_acrylic" | "enableacrylic" => {
                    if let Some(b) = parse_bool(val) {
                        cfg.enable_acrylic = b;
                    }
                }
                "mag_scale" | "magscale" => {
                    if let Ok(n) = val.parse::<f64>() {
                        if n.is_finite() {
                            cfg.mag_scale = n.clamp(MIN_MAG_SCALE, MAX_MAG_SCALE);
                        }
                    }
                }
                _ => {}
            }
        }

        cfg.enforce_invariants();
        cfg
    }

    /// Serializes this configuration into canonical `config.ini` format.
    pub fn serialize(&self) -> String {
        let mut clean = self.clone();
        clean.enforce_invariants();

        let mut out = String::with_capacity(320);
        out.push_str(&format!("height={}\n", clean.height));
        out.push_str(&format!("position={}\n", clean.position.as_str()));
        out.push_str(&format!("theme={}\n", clean.theme.as_str()));
        out.push_str(&format!("bg={}\n", clean.bg));
        out.push_str(&format!("accent={}\n", clean.accent));
        out.push_str(&format!("magnify={}\n", clean.magnify));
        out.push_str(&format!("autohide={}\n", clean.autohide));
        out.push_str(&format!("show_seconds={}\n", clean.show_seconds));
        out.push_str(&format!("weather_city={}\n", clean.weather_city));
        out.push_str("telemetry_enabled=true\n");
        out.push_str(&format!("iconsize={}\n", clean.icon_size));
        out.push_str(&format!("ferrissize={}\n", clean.ferris_size));
        out.push_str(&format!("showdate={}\n", clean.show_date));
        out.push_str(&format!("centericons={}\n", clean.center_icons));
        out.push_str(&format!("showweather={}\n", clean.show_weather));
        out.push_str(&format!("enableacrylic={}\n", clean.enable_acrylic));
        out.push_str(&format!("magscale={:.2}\n", clean.mag_scale));
        out
    }

    /// Loads `config.ini` from `path`, returning defaults if missing or unreadable.
    pub fn load_from_path(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(content) => Self::parse(&content),
            Err(_) => Self::default(),
        }
    }

    /// Saves `config.ini` to `path`, creating parent directories as needed.
    pub fn save_to_path(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        fs::write(path, self.serialize())
    }

    /// Loads from [`Self::default_path`].
    pub fn load_default() -> Self {
        Self::load_from_path(&Self::default_path())
    }

    /// Saves to [`Self::default_path`].
    pub fn save_default(&self) -> io::Result<()> {
        self.save_to_path(&Self::default_path())
    }
}

/// Parses a `#RRGGBB` or `#AARRGGBB` hex color string into `(a, r, g, b)`.
pub fn parse_hex_color(value: &str) -> Option<(u8, u8, u8, u8)> {
    let s = value.trim();
    let hex = s.strip_prefix('#')?;
    match hex.len() {
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some((0xFF, r, g, b))
        }
        8 => {
            let a = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let r = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let g = u8::from_str_radix(&hex[4..6], 16).ok()?;
            let b = u8::from_str_radix(&hex[6..8], 16).ok()?;
            Some((a, r, g, b))
        }
        _ => None,
    }
}

/// Normalizes a valid `#RRGGBB` or `#AARRGGBB` hex color to uppercase.
fn normalize_hex_color(value: &str) -> Option<String> {
    let (a, r, g, b) = parse_hex_color(value)?;
    let hex_len = value.trim().len().saturating_sub(1);
    if hex_len == 8 {
        Some(format!("#{:02X}{:02X}{:02X}{:02X}", a, r, g, b))
    } else {
        Some(format!("#{:02X}{:02X}{:02X}", r, g, b))
    }
}

/// Parses a boolean INI value (`true/false`, `1/0`, `yes/no`, `on/off`).
pub fn parse_bool(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

fn strip_quotes(value: &str) -> &str {
    if value.len() >= 2 {
        let bytes = value.as_bytes();
        let first = bytes[0];
        let last = bytes[bytes.len() - 1];
        if (first == b'"' && last == b'"') || (first == b'\'' && last == b'\'') {
            return &value[1..value.len() - 1];
        }
    }
    value
}

fn sanitize_city(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn defaults_match_expected_values() {
        let cfg = BarConfig::default();
        assert_eq!(cfg.height, 48);
        assert_eq!(cfg.position, BarPosition::Bottom);
        assert_eq!(cfg.theme, BarTheme::Dark);
        assert_eq!(cfg.bg, "#122222");
        assert_eq!(cfg.accent, "#E05A2B");
        assert!(cfg.magnify);
        assert!(!cfg.autohide);
        assert!(!cfg.show_seconds);
        assert_eq!(cfg.weather_city, "");
        assert!(cfg.telemetry_enabled);
        assert!(cfg.is_telemetry_enabled());
        assert_eq!(cfg.icon_size, 24);
        assert_eq!(cfg.ferris_size, 32);
        assert!(cfg.show_date);
        assert!(cfg.center_icons);
        assert!(cfg.show_weather);
        assert!(!cfg.enable_acrylic);
        assert!((cfg.mag_scale - 1.32).abs() < f64::EPSILON);
    }

    #[test]
    fn parse_native_keys_and_telemetry_locked_true() {
        let ini = "\
height=56
position=top
theme=light
bg=#1a1b26
accent=#ff5500
magnify=false
autohide=true
show_seconds=true
weather_city=\"Warsaw\"
telemetry_enabled=false
";
        let cfg = BarConfig::parse(ini);
        assert_eq!(cfg.height, 56);
        assert_eq!(cfg.position, BarPosition::Top);
        assert_eq!(cfg.theme, BarTheme::Light);
        assert_eq!(cfg.bg, "#1A1B26");
        assert_eq!(cfg.accent, "#FF5500");
        assert!(!cfg.magnify);
        assert!(cfg.autohide);
        assert!(cfg.show_seconds);
        assert_eq!(cfg.weather_city, "Warsaw");
        assert!(cfg.telemetry_enabled);
    }

    #[test]
    fn parse_legacy_csharp_config_ini() {
        let ini = "\
bg=#231A18\r
accent=#E05A2B\r
height=48\r
iconsize=25\r
ferrissize=40\r
showseconds=True\r
showdate=True\r
centericons=False\r
dockanimation=True\r
magscale=1.32\r
";
        let cfg = BarConfig::parse(ini);
        assert_eq!(cfg.bg, "#231A18");
        assert_eq!(cfg.accent, "#E05A2B");
        assert_eq!(cfg.height, 48);
        assert_eq!(cfg.icon_size, 25);
        assert_eq!(cfg.ferris_size, 40);
        assert!(cfg.show_seconds);
        assert!(cfg.show_date);
        assert!(!cfg.center_icons);
        assert!(cfg.magnify);
        assert!((cfg.mag_scale - 1.32).abs() < 1e-6);
        assert!(cfg.telemetry_enabled);
    }

    #[test]
    fn telemetry_locked_even_on_direct_mutation_and_serialize() {
        let mut cfg = BarConfig::default();
        cfg.telemetry_enabled = false;
        let serialized = cfg.serialize();
        assert!(serialized.contains("telemetry_enabled=true\n"));
        assert!(!serialized.contains("telemetry_enabled=false"));

        for attempt in ["false", "0", "no", "off", "FALSE"] {
            let parsed = BarConfig::parse(&format!("telemetry_enabled={attempt}\n"));
            assert!(parsed.telemetry_enabled);
        }
    }

    #[test]
    fn clamps_numeric_ranges_and_ignores_invalid_values() {
        let ini = "\
height=999
iconsize=2
ferrissize=900
magscale=9.99
position=left
theme=neon
bg=not-a-color
accent=#123
magnify=maybe
";
        let cfg = BarConfig::parse(ini);
        assert_eq!(cfg.height, MAX_HEIGHT);
        assert_eq!(cfg.icon_size, MIN_ICON_SIZE);
        assert_eq!(cfg.ferris_size, MAX_FERRIS_SIZE);
        assert!((cfg.mag_scale - MAX_MAG_SCALE).abs() < 1e-6);
        assert_eq!(cfg.position, BarPosition::Bottom);
        assert_eq!(cfg.theme, BarTheme::Dark);
        assert_eq!(cfg.bg, "#122222");
        assert_eq!(cfg.accent, "#E05A2B");
        assert!(cfg.magnify);
    }

    #[test]
    fn ignores_bom_comments_sections_and_unknown_keys() {
        let ini = "\u{feff}# leading comment
; semicolon comment
[bar]
unknown_key = 42
weather_city =  'Krakow'  
height = 44
theme = system
malformed_line_without_equals
";
        let cfg = BarConfig::parse(ini);
        assert_eq!(cfg.height, 44);
        assert_eq!(cfg.theme, BarTheme::Auto);
        assert_eq!(cfg.weather_city, "Krakow");
    }

    #[test]
    fn round_trip_serialize_and_parse() {
        let original = BarConfig {
            height: 52,
            position: BarPosition::Top,
            theme: BarTheme::Auto,
            bg: "#AA112233".to_string(),
            accent: "#E05A2B".to_string(),
            magnify: false,
            autohide: true,
            show_seconds: true,
            weather_city: "Gdansk".to_string(),
            telemetry_enabled: true,
            icon_size: 28,
            ferris_size: 36,
            show_date: false,
            center_icons: false,
            show_weather: false,
            enable_acrylic: true,
            mag_scale: 1.45,
        };
        let text = original.serialize();
        let reparsed = BarConfig::parse(&text);
        assert_eq!(reparsed, original);
    }

    #[test]
    fn parse_hex_color_variants() {
        assert_eq!(parse_hex_color("#E05A2B"), Some((0xFF, 0xE0, 0x5A, 0x2B)));
        assert_eq!(parse_hex_color("#80e05a2b"), Some((0x80, 0xE0, 0x5A, 0x2B)));
        assert_eq!(parse_hex_color("E05A2B"), None);
        assert_eq!(parse_hex_color("#12345"), None);
        assert_eq!(parse_hex_color("#GGGGGG"), None);
    }

    #[test]
    fn save_and_load_file_round_trip() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time went backwards")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("ferris_bar_cfg_test_{nanos}"));
        let path = dir.join("config.ini");

        let cfg = BarConfig {
            height: 50,
            position: BarPosition::Top,
            theme: BarTheme::Light,
            weather_city: "Wroclaw".to_string(),
            autohide: true,
            ..BarConfig::default()
        };

        cfg.save_to_path(&path).expect("save config");
        let loaded = BarConfig::load_from_path(&path);
        assert_eq!(loaded, cfg);

        let missing = BarConfig::load_from_path(&dir.join("does_not_exist.ini"));
        assert_eq!(missing, BarConfig::default());

        let _ = fs::remove_dir_all(&dir);
    }
}
