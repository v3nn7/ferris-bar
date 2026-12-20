//! Theme presets with Win32 `COLORREF` tokens and INI persistence (pure `std`, edition 2021).
//!
//! Provides five curated Explorer themes:
//! - [`ThemePresetId::Win11Dark`] (`"Win11 Dark"`)
//! - [`ThemePresetId::FerrisRust`] (`"Ferris Rust"`)
//! - [`ThemePresetId::MidnightBlue`] (`"Midnight Blue"`)
//! - [`ThemePresetId::Graphite`] (`"Graphite"`)
//! - [`ThemePresetId::Win11Light`] (`"Win11 Light"`)
//!
//! All colors use Win32 `COLORREF` layout (`0x00BBGGRR`).

use std::error::Error;
use std::fmt;
use std::fs;
use std::io;
use std::path::Path;

// ============================================================================
// COLORREF helpers (Win32 COLORREF = 0x00BBGGRR)
// ============================================================================

/// Packs 8-bit RGB channels into a Win32 `COLORREF` (`0x00BBGGRR`).
#[inline]
pub const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

/// Converts a `0xRRGGBB` literal into a Win32 `COLORREF` (`0x00BBGGRR`).
#[inline]
pub const fn hex(rrggbb: u32) -> u32 {
    let r = ((rrggbb >> 16) & 0xFF) as u8;
    let g = ((rrggbb >> 8) & 0xFF) as u8;
    let b = (rrggbb & 0xFF) as u8;
    rgb(r, g, b)
}

/// Extracts `(r, g, b)` channels from a Win32 `COLORREF` (`0x00BBGGRR`).
#[inline]
pub const fn split_rgb(color: u32) -> (u8, u8, u8) {
    (
        (color & 0xFF) as u8,
        ((color >> 8) & 0xFF) as u8,
        ((color >> 16) & 0xFF) as u8,
    )
}

/// Formats a Win32 `COLORREF` as an uppercase `#RRGGBB` string.
pub fn to_hex_string(color: u32) -> String {
    let (r, g, b) = split_rgb(color);
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Parses `#RRGGBB`, `0xRRGGBB`, or `RRGGBB` (case-insensitive) into a Win32 `COLORREF`.
pub fn parse_hex_color(input: &str) -> Option<u32> {
    let trimmed = input.trim();
    let digits = if let Some(s) = trimmed.strip_prefix('#') {
        s
    } else if let Some(s) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        s
    } else {
        trimmed
    };
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let val = u32::from_str_radix(digits, 16).ok()?;
    Some(hex(val))
}

/// Computes relative sRGB luminance in `[0.0, 1.0]` per WCAG 2.1.
pub fn relative_luminance(color: u32) -> f32 {
    fn channel(c: u8) -> f32 {
        let s = c as f32 / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }
    let (r, g, b) = split_rgb(color);
    0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

/// Computes the WCAG contrast ratio (`>= 1.0`) between two `COLORREF` values.
pub fn contrast_ratio(a: u32, b: u32) -> f32 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

// ============================================================================
// Theme tokens
// ============================================================================

/// Complete set of Win32 `COLORREF` design tokens for a theme preset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemeTokens {
    pub bg_list: u32,
    pub bg_chrome: u32,
    pub bg_tab_active: u32,
    pub bg_tab_hover: u32,
    pub bg_sidebar: u32,
    pub bg_input: u32,
    pub bg_cmd_hover: u32,
    pub bg_row_hover: u32,
    pub bg_row_selected: u32,
    pub border_row_selected: u32,
    pub border_subtle: u32,
    pub border_input: u32,
    pub text_primary: u32,
    pub text_secondary: u32,
    pub text_muted: u32,
    pub text_on_accent: u32,
    pub accent: u32,
    pub accent_hover: u32,
    pub accent_ferris: u32,
    pub scrollbar_track: u32,
    pub scrollbar_thumb: u32,
    pub scrollbar_thumb_hover: u32,
    pub status_ok: u32,
    pub status_warn: u32,
    pub status_err: u32,
}

impl ThemeTokens {
    /// Returns all token `(key, COLORREF)` pairs in stable serialization order.
    pub const fn as_pairs(&self) -> [(&'static str, u32); 25] {
        [
            ("bg_list", self.bg_list),
            ("bg_chrome", self.bg_chrome),
            ("bg_tab_active", self.bg_tab_active),
            ("bg_tab_hover", self.bg_tab_hover),
            ("bg_sidebar", self.bg_sidebar),
            ("bg_input", self.bg_input),
            ("bg_cmd_hover", self.bg_cmd_hover),
            ("bg_row_hover", self.bg_row_hover),
            ("bg_row_selected", self.bg_row_selected),
            ("border_row_selected", self.border_row_selected),
            ("border_subtle", self.border_subtle),
            ("border_input", self.border_input),
            ("text_primary", self.text_primary),
            ("text_secondary", self.text_secondary),
            ("text_muted", self.text_muted),
            ("text_on_accent", self.text_on_accent),
            ("accent", self.accent),
            ("accent_hover", self.accent_hover),
            ("accent_ferris", self.accent_ferris),
            ("scrollbar_track", self.scrollbar_track),
            ("scrollbar_thumb", self.scrollbar_thumb),
            ("scrollbar_thumb_hover", self.scrollbar_thumb_hover),
            ("status_ok", self.status_ok),
            ("status_warn", self.status_warn),
            ("status_err", self.status_err),
        ]
    }

    /// Looks up a token by its INI key.
    pub fn get(&self, key: &str) -> Option<u32> {
        let val = match key {
            "bg_list" => self.bg_list,
            "bg_chrome" => self.bg_chrome,
            "bg_tab_active" => self.bg_tab_active,
            "bg_tab_hover" => self.bg_tab_hover,
            "bg_sidebar" => self.bg_sidebar,
            "bg_input" => self.bg_input,
            "bg_cmd_hover" => self.bg_cmd_hover,
            "bg_row_hover" => self.bg_row_hover,
            "bg_row_selected" => self.bg_row_selected,
            "border_row_selected" => self.border_row_selected,
            "border_subtle" => self.border_subtle,
            "border_input" => self.border_input,
            "text_primary" => self.text_primary,
            "text_secondary" => self.text_secondary,
            "text_muted" => self.text_muted,
            "text_on_accent" => self.text_on_accent,
            "accent" => self.accent,
            "accent_hover" => self.accent_hover,
            "accent_ferris" => self.accent_ferris,
            "scrollbar_track" => self.scrollbar_track,
            "scrollbar_thumb" => self.scrollbar_thumb,
            "scrollbar_thumb_hover" => self.scrollbar_thumb_hover,
            "status_ok" => self.status_ok,
            "status_warn" => self.status_warn,
            "status_err" => self.status_err,
            _ => return None,
        };
        Some(val)
    }

    /// Sets a token by its INI key. Returns `false` if `key` is unknown.
    pub fn set(&mut self, key: &str, color: u32) -> bool {
        let target = match key {
            "bg_list" => &mut self.bg_list,
            "bg_chrome" => &mut self.bg_chrome,
            "bg_tab_active" => &mut self.bg_tab_active,
            "bg_tab_hover" => &mut self.bg_tab_hover,
            "bg_sidebar" => &mut self.bg_sidebar,
            "bg_input" => &mut self.bg_input,
            "bg_cmd_hover" => &mut self.bg_cmd_hover,
            "bg_row_hover" => &mut self.bg_row_hover,
            "bg_row_selected" => &mut self.bg_row_selected,
            "border_row_selected" => &mut self.border_row_selected,
            "border_subtle" => &mut self.border_subtle,
            "border_input" => &mut self.border_input,
            "text_primary" => &mut self.text_primary,
            "text_secondary" => &mut self.text_secondary,
            "text_muted" => &mut self.text_muted,
            "text_on_accent" => &mut self.text_on_accent,
            "accent" => &mut self.accent,
            "accent_hover" => &mut self.accent_hover,
            "accent_ferris" => &mut self.accent_ferris,
            "scrollbar_track" => &mut self.scrollbar_track,
            "scrollbar_thumb" => &mut self.scrollbar_thumb,
            "scrollbar_thumb_hover" => &mut self.scrollbar_thumb_hover,
            "status_ok" => &mut self.status_ok,
            "status_warn" => &mut self.status_warn,
            "status_err" => &mut self.status_err,
            _ => return false,
        };
        *target = color & 0x00FF_FFFF;
        true
    }
}

// ============================================================================
// Preset definitions
// ============================================================================

/// Windows 11 Fluent 2 neutral dark palette (matches `theme::DARK`).
pub const WIN11_DARK: ThemeTokens = ThemeTokens {
    bg_list: hex(0x191919),
    bg_chrome: hex(0x202020),
    bg_tab_active: hex(0x2B2B2B),
    bg_tab_hover: hex(0x272727),
    bg_sidebar: hex(0x1C1C1C),
    bg_input: hex(0x2C2C2C),
    bg_cmd_hover: hex(0x2E2E2E),
    bg_row_hover: hex(0x242424),
    bg_row_selected: hex(0x2E3338),
    border_row_selected: hex(0x464E56),
    border_subtle: hex(0x2F2F2F),
    border_input: hex(0x3A3A3A),
    text_primary: hex(0xF3F3F3),
    text_secondary: hex(0xB0B0B0),
    text_muted: hex(0x8A8A8A),
    text_on_accent: hex(0x101010),
    accent: hex(0x60CDFF),
    accent_hover: hex(0x82D8FF),
    accent_ferris: hex(0xE05A2B),
    scrollbar_track: hex(0x191919),
    scrollbar_thumb: hex(0x454545),
    scrollbar_thumb_hover: hex(0x5C5C5C),
    status_ok: hex(0x6CCB5F),
    status_warn: hex(0xFCE100),
    status_err: hex(0xFF99A4),
};

/// Warm dark obsidian theme accented with Ferris rust/terracotta.
pub const FERRIS_RUST: ThemeTokens = ThemeTokens {
    bg_list: hex(0x171312),
    bg_chrome: hex(0x1E1816),
    bg_tab_active: hex(0x2A211E),
    bg_tab_hover: hex(0x251D1A),
    bg_sidebar: hex(0x1A1513),
    bg_input: hex(0x2B221F),
    bg_cmd_hover: hex(0x332723),
    bg_row_hover: hex(0x241B18),
    bg_row_selected: hex(0x3B261E),
    border_row_selected: hex(0x7A422B),
    border_subtle: hex(0x332824),
    border_input: hex(0x473630),
    text_primary: hex(0xF5EFEA),
    text_secondary: hex(0xC6B7AE),
    text_muted: hex(0x9A8B82),
    text_on_accent: hex(0x16100E),
    accent: hex(0xE06C3A),
    accent_hover: hex(0xF08354),
    accent_ferris: hex(0xF25C2A),
    scrollbar_track: hex(0x171312),
    scrollbar_thumb: hex(0x4E3A33),
    scrollbar_thumb_hover: hex(0x6E5146),
    status_ok: hex(0x78C86E),
    status_warn: hex(0xF5C249),
    status_err: hex(0xFF7B6B),
};

/// Deep navy/slate dark theme with crisp ice-blue accents.
pub const MIDNIGHT_BLUE: ThemeTokens = ThemeTokens {
    bg_list: hex(0x0E1420),
    bg_chrome: hex(0x131B2B),
    bg_tab_active: hex(0x1D2940),
    bg_tab_hover: hex(0x182338),
    bg_sidebar: hex(0x101726),
    bg_input: hex(0x1C283E),
    bg_cmd_hover: hex(0x22304A),
    bg_row_hover: hex(0x172133),
    bg_row_selected: hex(0x1E3354),
    border_row_selected: hex(0x3B66A3),
    border_subtle: hex(0x22304A),
    border_input: hex(0x304569),
    text_primary: hex(0xEDF2FA),
    text_secondary: hex(0xA7B6CF),
    text_muted: hex(0x7D90B0),
    text_on_accent: hex(0x0B1320),
    accent: hex(0x5CB8FF),
    accent_hover: hex(0x82CAFF),
    accent_ferris: hex(0xE05A2B),
    scrollbar_track: hex(0x0E1420),
    scrollbar_thumb: hex(0x2E4263),
    scrollbar_thumb_hover: hex(0x435E8A),
    status_ok: hex(0x5CD6A9),
    status_warn: hex(0xF7C95C),
    status_err: hex(0xFF808B),
};

/// Cool neutral gunmetal graphite theme with restrained sky-silver accents.
pub const GRAPHITE: ThemeTokens = ThemeTokens {
    bg_list: hex(0x22252A),
    bg_chrome: hex(0x2A2E35),
    bg_tab_active: hex(0x363B44),
    bg_tab_hover: hex(0x31363E),
    bg_sidebar: hex(0x25282E),
    bg_input: hex(0x343942),
    bg_cmd_hover: hex(0x3C424D),
    bg_row_hover: hex(0x2C3037),
    bg_row_selected: hex(0x39434F),
    border_row_selected: hex(0x5A6B7E),
    border_subtle: hex(0x3B4049),
    border_input: hex(0x4B525E),
    text_primary: hex(0xEEF0F4),
    text_secondary: hex(0xB4BCC8),
    text_muted: hex(0x8E97A6),
    text_on_accent: hex(0x16191D),
    accent: hex(0x7CC4FA),
    accent_hover: hex(0x9ED4FC),
    accent_ferris: hex(0xE05A2B),
    scrollbar_track: hex(0x22252A),
    scrollbar_thumb: hex(0x4F5663),
    scrollbar_thumb_hover: hex(0x677080),
    status_ok: hex(0x70C982),
    status_warn: hex(0xEFC85B),
    status_err: hex(0xF28482),
};

/// Clean Windows 11 Fluent 2 light palette.
pub const WIN11_LIGHT: ThemeTokens = ThemeTokens {
    bg_list: hex(0xFFFFFF),
    bg_chrome: hex(0xF3F3F3),
    bg_tab_active: hex(0xFFFFFF),
    bg_tab_hover: hex(0xEAEAEA),
    bg_sidebar: hex(0xF7F7F7),
    bg_input: hex(0xFFFFFF),
    bg_cmd_hover: hex(0xE5E5E5),
    bg_row_hover: hex(0xF2F2F2),
    bg_row_selected: hex(0xE5F1FB),
    border_row_selected: hex(0x99C7EB),
    border_subtle: hex(0xE2E2E2),
    border_input: hex(0xCCCCCC),
    text_primary: hex(0x1A1A1A),
    text_secondary: hex(0x525252),
    text_muted: hex(0x6E6E6E),
    text_on_accent: hex(0xFFFFFF),
    accent: hex(0x0067C0),
    accent_hover: hex(0x00539C),
    accent_ferris: hex(0xC9471C),
    scrollbar_track: hex(0xF5F5F5),
    scrollbar_thumb: hex(0xB8B8B8),
    scrollbar_thumb_hover: hex(0x949494),
    status_ok: hex(0x0F7B0F),
    status_warn: hex(0x9D5D00),
    status_err: hex(0xC42B1C),
};

/// Identifiers for the five built-in theme presets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ThemePresetId {
    #[default]
    Win11Dark,
    FerrisRust,
    MidnightBlue,
    Graphite,
    Win11Light,
}

impl ThemePresetId {
    /// All built-in presets in canonical selector order.
    pub const ALL: [ThemePresetId; 5] = [
        ThemePresetId::Win11Dark,
        ThemePresetId::FerrisRust,
        ThemePresetId::MidnightBlue,
        ThemePresetId::Graphite,
        ThemePresetId::Win11Light,
    ];

    /// Human-readable display name.
    pub const fn name(self) -> &'static str {
        match self {
            ThemePresetId::Win11Dark => "Win11 Dark",
            ThemePresetId::FerrisRust => "Ferris Rust",
            ThemePresetId::MidnightBlue => "Midnight Blue",
            ThemePresetId::Graphite => "Graphite",
            ThemePresetId::Win11Light => "Win11 Light",
        }
    }

    /// Stable ASCII key used in INI files.
    pub const fn key(self) -> &'static str {
        match self {
            ThemePresetId::Win11Dark => "win11_dark",
            ThemePresetId::FerrisRust => "ferris_rust",
            ThemePresetId::MidnightBlue => "midnight_blue",
            ThemePresetId::Graphite => "graphite",
            ThemePresetId::Win11Light => "win11_light",
        }
    }

    /// Returns `true` if this preset is a dark theme.
    pub const fn is_dark(self) -> bool {
        !matches!(self, ThemePresetId::Win11Light)
    }

    /// Returns the static token palette for this preset.
    pub const fn palette(self) -> &'static ThemeTokens {
        match self {
            ThemePresetId::Win11Dark => &WIN11_DARK,
            ThemePresetId::FerrisRust => &FERRIS_RUST,
            ThemePresetId::MidnightBlue => &MIDNIGHT_BLUE,
            ThemePresetId::Graphite => &GRAPHITE,
            ThemePresetId::Win11Light => &WIN11_LIGHT,
        }
    }

    /// Parses a preset from its INI key or display name (case-insensitive, `-`/` ` normalized to `_`).
    pub fn from_key(raw: &str) -> Option<Self> {
        let normalized: String = raw
            .trim()
            .to_ascii_lowercase()
            .chars()
            .map(|c| match c {
                '-' | ' ' => '_',
                other => other,
            })
            .collect();
        match normalized.as_str() {
            "win11_dark" | "win11dark" | "dark" => Some(ThemePresetId::Win11Dark),
            "ferris_rust" | "ferrisrust" | "rust" => Some(ThemePresetId::FerrisRust),
            "midnight_blue" | "midnightblue" | "midnight" => Some(ThemePresetId::MidnightBlue),
            "graphite" => Some(ThemePresetId::Graphite),
            "win11_light" | "win11light" | "light" => Some(ThemePresetId::Win11Light),
            _ => None,
        }
    }

    /// Cycles to the next preset.
    pub const fn next(self) -> Self {
        match self {
            ThemePresetId::Win11Dark => ThemePresetId::FerrisRust,
            ThemePresetId::FerrisRust => ThemePresetId::MidnightBlue,
            ThemePresetId::MidnightBlue => ThemePresetId::Graphite,
            ThemePresetId::Graphite => ThemePresetId::Win11Light,
            ThemePresetId::Win11Light => ThemePresetId::Win11Dark,
        }
    }

    /// Cycles to the previous preset.
    pub const fn prev(self) -> Self {
        match self {
            ThemePresetId::Win11Dark => ThemePresetId::Win11Light,
            ThemePresetId::FerrisRust => ThemePresetId::Win11Dark,
            ThemePresetId::MidnightBlue => ThemePresetId::FerrisRust,
            ThemePresetId::Graphite => ThemePresetId::MidnightBlue,
            ThemePresetId::Win11Light => ThemePresetId::Graphite,
        }
    }
}

impl fmt::Display for ThemePresetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

// ============================================================================
// INI persistence & error types
// ============================================================================

/// Error returned when parsing theme INI text fails.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeIniError {
    pub line: usize,
    pub message: String,
}

impl ThemeIniError {
    fn new(line: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for ThemeIniError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl Error for ThemeIniError {}

/// Error returned when loading a theme configuration file from disk.
#[derive(Debug)]
pub enum ThemeConfigError {
    Io(io::Error),
    Parse(ThemeIniError),
}

impl fmt::Display for ThemeConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ThemeConfigError::Io(e) => write!(f, "theme I/O error: {e}"),
            ThemeConfigError::Parse(e) => write!(f, "theme INI parse error: {e}"),
        }
    }
}

impl Error for ThemeConfigError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            ThemeConfigError::Io(e) => Some(e),
            ThemeConfigError::Parse(e) => Some(e),
        }
    }
}

impl From<io::Error> for ThemeConfigError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

impl From<ThemeIniError> for ThemeConfigError {
    fn from(err: ThemeIniError) -> Self {
        Self::Parse(err)
    }
}

/// Persisted theme configuration: active preset plus optional per-token `COLORREF` overrides.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ThemeConfig {
    pub active: ThemePresetId,
    overrides: Vec<(String, u32)>,
}

impl ThemeConfig {
    /// Creates a new configuration using `active` with no token overrides.
    pub fn new(active: ThemePresetId) -> Self {
        Self {
            active,
            overrides: Vec::new(),
        }
    }

    /// Returns configured `(token_key, COLORREF)` overrides.
    pub fn overrides(&self) -> &[(String, u32)] {
        &self.overrides
    }

    /// Sets or replaces a token override. Returns `false` if `key` is not a valid token name.
    pub fn set_override(&mut self, key: &str, color: u32) -> bool {
        if self.active.palette().get(key).is_none() {
            return false;
        }
        let clean = color & 0x00FF_FFFF;
        if let Some((_, existing)) = self.overrides.iter_mut().find(|(k, _)| k == key) {
            *existing = clean;
        } else {
            self.overrides.push((key.to_string(), clean));
        }
        true
    }

    /// Removes all token overrides.
    pub fn clear_overrides(&mut self) {
        self.overrides.clear();
    }

    /// Computes the effective [`ThemeTokens`] by applying overrides over the active preset.
    pub fn effective_tokens(&self) -> ThemeTokens {
        let mut tokens = *self.active.palette();
        for (key, color) in &self.overrides {
            let _ = tokens.set(key, *color);
        }
        tokens
    }

    /// Serializes the configuration into INI text.
    pub fn to_ini(&self) -> String {
        let mut out = String::new();
        out.push_str("[theme]\n");
        out.push_str(&format!("preset = {}\n", self.active.key()));
        if !self.overrides.is_empty() {
            out.push_str("\n[colors]\n");
            for (key, color) in &self.overrides {
                out.push_str(&format!("{key} = {}\n", to_hex_string(*color)));
            }
        }
        out
    }

    /// Serializes the configuration including all resolved tokens under `[resolved]`.
    pub fn to_full_ini(&self) -> String {
        let mut out = self.to_ini();
        out.push_str("\n[resolved]\n");
        for (key, color) in self.effective_tokens().as_pairs() {
            out.push_str(&format!("{key} = {}\n", to_hex_string(color)));
        }
        out
    }

    /// Parses a [`ThemeConfig`] from INI text.
    ///
    /// Supports `[theme]` (`preset = ...`) and `[colors]` (`<token> = #RRGGBB`) sections.
    /// Blank lines and comments starting with `;` or `#` are ignored.
    /// Unrecognized sections (such as `[resolved]`) are safely ignored.
    pub fn parse_ini(input: &str) -> Result<Self, ThemeIniError> {
        let mut cfg = ThemeConfig::default();
        let mut section = String::new();

        for (idx, raw_line) in input.lines().enumerate() {
            let line_no = idx + 1;
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
                continue;
            }
            if let Some(rest) = line.strip_prefix('[') {
                let Some(end) = rest.find(']') else {
                    return Err(ThemeIniError::new(line_no, "unclosed section header"));
                };
                section = rest[..end].trim().to_ascii_lowercase();
                let trailing = rest[end + 1..].trim();
                if !trailing.is_empty()
                    && !trailing.starts_with(';')
                    && !trailing.starts_with('#')
                {
                    return Err(ThemeIniError::new(
                        line_no,
                        "unexpected trailing text after section header",
                    ));
                }
                continue;
            }

            let Some((raw_key, raw_val)) = line.split_once('=') else {
                return Err(ThemeIniError::new(line_no, "expected `key = value`"));
            };
            let key = raw_key.trim().to_ascii_lowercase();
            let val = raw_val.trim();

            match section.as_str() {
                "theme" | "" => {
                    if key == "preset" {
                        cfg.active = ThemePresetId::from_key(val).ok_or_else(|| {
                            ThemeIniError::new(line_no, format!("unknown theme preset `{val}`"))
                        })?;
                    }
                }
                "colors" => {
                    let color = parse_hex_color(val).ok_or_else(|| {
                        ThemeIniError::new(line_no, format!("invalid hex color `{val}`"))
                    })?;
                    if !cfg.set_override(&key, color) {
                        return Err(ThemeIniError::new(
                            line_no,
                            format!("unknown color token `{key}`"),
                        ));
                    }
                }
                _ => {
                    // Ignore unknown/informational sections such as [resolved].
                }
            }
        }

        Ok(cfg)
    }

    /// Saves the configuration as INI text to `path`, creating parent directories if needed.
    pub fn save_to_file(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        fs::write(path, self.to_ini())
    }

    /// Loads a [`ThemeConfig`] from an INI file on disk.
    pub fn load_from_file(path: &Path) -> Result<Self, ThemeConfigError> {
        let content = fs::read_to_string(path)?;
        Ok(Self::parse_ini(&content)?)
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn colorref_helpers_round_trip() {
        assert_eq!(rgb(0x12, 0x34, 0x56), 0x0056_3412);
        assert_eq!(hex(0x60CDFF), rgb(0x60, 0xCD, 0xFF));
        assert_eq!(split_rgb(hex(0xE05A2B)), (0xE0, 0x5A, 0x2B));
        assert_eq!(to_hex_string(hex(0x0067C0)), "#0067C0");
        assert_eq!(parse_hex_color("#0067c0"), Some(hex(0x0067C0)));
        assert_eq!(parse_hex_color("0xE05A2B"), Some(hex(0xE05A2B)));
        assert_eq!(parse_hex_color("60cdff"), Some(hex(0x60CDFF)));
        assert_eq!(parse_hex_color("#12345"), None);
        assert_eq!(parse_hex_color("#GGGGGG"), None);
    }

    #[test]
    fn all_five_presets_have_valid_contrast_and_polarity() {
        assert_eq!(ThemePresetId::ALL.len(), 5);
        for preset in ThemePresetId::ALL {
            let t = preset.palette();
            // Every COLORREF fits in 24 bits (0x00BBGGRR).
            for (name, c) in t.as_pairs() {
                assert_eq!(c & 0xFF00_0000, 0, "{preset} token {name} has upper byte set");
            }
            // Primary text contrast >= 7.0 (AAA-friendly) on list background.
            let primary_cr = contrast_ratio(t.text_primary, t.bg_list);
            assert!(
                primary_cr >= 7.0,
                "{preset} text_primary contrast too low: {primary_cr:.2}"
            );
            // Secondary text contrast >= 4.5 (WCAG AA).
            let secondary_cr = contrast_ratio(t.text_secondary, t.bg_list);
            assert!(
                secondary_cr >= 4.5,
                "{preset} text_secondary contrast too low: {secondary_cr:.2}"
            );
            // Polarity check.
            let bg_lum = relative_luminance(t.bg_list);
            if preset.is_dark() {
                assert!(bg_lum < 0.1, "{preset} should have dark bg, got {bg_lum}");
            } else {
                assert!(bg_lum > 0.8, "{preset} should have light bg, got {bg_lum}");
            }
            // Key/display parsing round-trip.
            assert_eq!(ThemePresetId::from_key(preset.key()), Some(preset));
            assert_eq!(ThemePresetId::from_key(preset.name()), Some(preset));
        }
    }

    #[test]
    fn cycle_next_and_prev_wrap() {
        let mut p = ThemePresetId::Win11Dark;
        for _ in 0..5 {
            p = p.next();
        }
        assert_eq!(p, ThemePresetId::Win11Dark);
        assert_eq!(ThemePresetId::Win11Dark.prev(), ThemePresetId::Win11Light);
    }

    #[test]
    fn win11_dark_matches_base_palette() {
        assert_eq!(WIN11_DARK.bg_list, hex(0x191919));
        assert_eq!(WIN11_DARK.bg_chrome, hex(0x202020));
        assert_eq!(WIN11_DARK.accent, hex(0x60CDFF));
        assert_eq!(WIN11_DARK.accent_ferris, hex(0xE05A2B));
        assert_eq!(WIN11_DARK.text_primary, hex(0xF3F3F3));
    }

    #[test]
    fn ini_round_trip_with_overrides() {
        let mut cfg = ThemeConfig::new(ThemePresetId::MidnightBlue);
        assert!(cfg.set_override("accent", hex(0xFF9900)));
        assert!(cfg.set_override("bg_list", hex(0x0B101B)));
        assert!(!cfg.set_override("nonexistent_token", hex(0x000000)));

        let ini = cfg.to_ini();
        let parsed = ThemeConfig::parse_ini(&ini).expect("valid ini");
        assert_eq!(parsed, cfg);

        let eff = parsed.effective_tokens();
        assert_eq!(eff.accent, hex(0xFF9900));
        assert_eq!(eff.bg_list, hex(0x0B101B));
        assert_eq!(eff.bg_chrome, MIDNIGHT_BLUE.bg_chrome);
    }

    #[test]
    fn full_ini_parses_cleanly_ignoring_resolved_section() {
        let cfg = ThemeConfig::new(ThemePresetId::FerrisRust);
        let full = cfg.to_full_ini();
        let parsed = ThemeConfig::parse_ini(&full).expect("valid full ini");
        assert_eq!(parsed.active, ThemePresetId::FerrisRust);
        assert!(parsed.overrides().is_empty());
    }

    #[test]
    fn ini_handles_comments_crlf_and_errors() {
        let text = "; comment\r\n[theme]\r\npreset = Win11 Light\r\n# override\r\n[colors]\r\naccent = #112233\r\n";
        let cfg = ThemeConfig::parse_ini(text).expect("valid");
        assert_eq!(cfg.active, ThemePresetId::Win11Light);
        assert_eq!(cfg.effective_tokens().accent, hex(0x112233));

        assert!(ThemeConfig::parse_ini("[theme\npreset = graphite").is_err());
        assert!(ThemeConfig::parse_ini("[theme]\npreset = vaporwave").is_err());
        assert!(ThemeConfig::parse_ini("[colors]\naccent = not_a_color").is_err());
        assert!(ThemeConfig::parse_ini("[colors]\nbogus = #112233").is_err());
    }

    #[test]
    fn save_and_load_file_round_trip() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let path = std::env::temp_dir().join(format!("ferris_theme_presets_{nanos}.ini"));

        let mut cfg = ThemeConfig::new(ThemePresetId::Graphite);
        assert!(cfg.set_override("accent_ferris", hex(0xE86A33)));
        cfg.save_to_file(&path).expect("save");

        let loaded = ThemeConfig::load_from_file(&path).expect("load");
        let _ = fs::remove_file(&path);
        assert_eq!(loaded, cfg);
    }
}
