//! Theme engine ported from `FerrisThemeEngine.cs` (`std` only, edition 2021).
//!
//! Provides:
//! - 8-bit ARGB color math (`Rgba`, `shift`, `with_alpha`, `blend`, luminance, contrast text)
//! - Hex parsing & formatting (`#RGB`, `#RRGGBB`, `#AARRGGBB`, with or without `#`)
//! - Five built-in presets: `FluentDark`, `FerrisRust`, `Midnight`, `Graphite`, `Light`
//! - Dynamic custom palette derivation (`ThemePalette::from_custom`)
//! - Lossless INI serialization & parsing

use std::error::Error;
use std::fmt;

/// 8-bit per channel sRGB color with alpha.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    /// Creates an `Rgba` color from explicit channels.
    #[inline]
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// Creates an opaque `Rgba` color (`a = 255`).
    #[inline]
    pub const fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// Creates an `Rgba` color using WPF/C# `Color.FromArgb(a, r, g, b)` parameter order.
    #[inline]
    pub const fn from_argb(a: u8, r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a }
    }

    /// Returns this color with alpha forced to `255`.
    #[inline]
    pub const fn opaque(self) -> Self {
        Self { a: 255, ..self }
    }

    /// Returns a copy with `alpha` replaced.
    #[inline]
    pub const fn with_alpha(self, alpha: u8) -> Self {
        with_alpha(self, alpha)
    }

    /// Shifts RGB channels by `delta`, clamping to `0..=255` and preserving alpha.
    #[inline]
    pub fn shift(self, delta: i32) -> Self {
        shift(self, delta)
    }

    /// Linearly blends `self` toward `other` by `t` (clamped to `0.0..=1.0`).
    #[inline]
    pub fn blend(self, other: Self, t: f64) -> Self {
        blend(self, other, t)
    }

    /// Computes perceived luminance using the `FerrisThemeEngine.cs` Rec. 601 formula.
    #[inline]
    pub fn luminance(self) -> f64 {
        relative_luminance(self)
    }

    /// Parses `#RGB`, `RGB`, `#RRGGBB`, `RRGGBB`, `#AARRGGBB`, or `AARRGGBB`.
    #[inline]
    pub fn from_hex(hex: &str) -> Option<Self> {
        parse_hex(hex)
    }

    /// Parses a hex color string, returning `fallback` on invalid input.
    #[inline]
    pub fn from_hex_or(hex: &str, fallback: Self) -> Self {
        parse_hex_or(hex, fallback)
    }

    /// Formats as uppercase `#RRGGBB` (matching `FerrisThemeEngine.ToHex`).
    #[inline]
    pub fn to_hex(self) -> String {
        to_hex(self)
    }

    /// Formats as uppercase `#AARRGGBB`.
    #[inline]
    pub fn to_hex_argb(self) -> String {
        to_hex_argb(self)
    }

    /// Formats as `#RRGGBB` when opaque, otherwise `#AARRGGBB`.
    #[inline]
    pub fn to_hex_compact(self) -> String {
        if self.a == 255 {
            to_hex(self)
        } else {
            to_hex_argb(self)
        }
    }

    /// Packs RGB channels as `0x00RRGGBB`.
    #[inline]
    pub const fn to_u32_rgb(self) -> u32 {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | (self.b as u32)
    }

    /// Packs all channels as `0xAARRGGBB`.
    #[inline]
    pub const fn to_u32_argb(self) -> u32 {
        ((self.a as u32) << 24)
            | ((self.r as u32) << 16)
            | ((self.g as u32) << 8)
            | (self.b as u32)
    }

    /// Unpacks `0x00RRGGBB` as an opaque `Rgba`.
    #[inline]
    pub const fn from_u32_rgb(packed: u32) -> Self {
        Self::from_rgb(
            ((packed >> 16) & 0xFF) as u8,
            ((packed >> 8) & 0xFF) as u8,
            (packed & 0xFF) as u8,
        )
    }

    /// Unpacks `0xAARRGGBB` into an `Rgba`.
    #[inline]
    pub const fn from_u32_argb(packed: u32) -> Self {
        Self::from_argb(
            ((packed >> 24) & 0xFF) as u8,
            ((packed >> 16) & 0xFF) as u8,
            ((packed >> 8) & 0xFF) as u8,
            (packed & 0xFF) as u8,
        )
    }
}

impl fmt::Display for Rgba {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex_compact())
    }
}

/// Pure black (`#000000`).
pub const BLACK: Rgba = Rgba::from_rgb(0, 0, 0);
/// Pure white (`#FFFFFF`).
pub const WHITE: Rgba = Rgba::from_rgb(255, 255, 255);

// ============================================================================
// Color math & hex parsing/formatting (FerrisThemeEngine.cs)
// ============================================================================

/// Clamps an `i32` channel value into `0..=255`.
#[inline]
pub fn clamp_byte(v: i32) -> u8 {
    if v < 0 {
        0
    } else if v > 255 {
        255
    } else {
        v as u8
    }
}

#[inline]
fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[inline]
fn hex_byte(hi: u8, lo: u8) -> Option<u8> {
    Some((hex_nibble(hi)? << 4) | hex_nibble(lo)?)
}

/// Parses `#RGB`, `RGB`, `#RRGGBB`, `RRGGBB`, `#AARRGGBB`, or `AARRGGBB`.
/// Leading/trailing ASCII whitespace is trimmed. Returns `None` on invalid input.
pub fn parse_hex(hex: &str) -> Option<Rgba> {
    let trimmed = hex.trim();
    if trimmed.is_empty() {
        return None;
    }
    let s = trimmed.strip_prefix('#').unwrap_or(trimmed);
    if !s.is_ascii() {
        return None;
    }
    let bytes = s.as_bytes();
    match bytes.len() {
        3 => {
            let r = hex_nibble(bytes[0])?;
            let g = hex_nibble(bytes[1])?;
            let b = hex_nibble(bytes[2])?;
            Some(Rgba::from_rgb((r << 4) | r, (g << 4) | g, (b << 4) | b))
        }
        6 => {
            let r = hex_byte(bytes[0], bytes[1])?;
            let g = hex_byte(bytes[2], bytes[3])?;
            let b = hex_byte(bytes[4], bytes[5])?;
            Some(Rgba::from_rgb(r, g, b))
        }
        8 => {
            let a = hex_byte(bytes[0], bytes[1])?;
            let r = hex_byte(bytes[2], bytes[3])?;
            let g = hex_byte(bytes[4], bytes[5])?;
            let b = hex_byte(bytes[6], bytes[7])?;
            Some(Rgba::from_argb(a, r, g, b))
        }
        _ => None,
    }
}

/// Parses a hex color string, returning `fallback` on failure (matches `FerrisThemeEngine.ParseHex`).
#[inline]
pub fn parse_hex_or(hex: &str, fallback: Rgba) -> Rgba {
    parse_hex(hex).unwrap_or(fallback)
}

/// Formats `color` as uppercase `#RRGGBB` (matches `FerrisThemeEngine.ToHex`).
pub fn to_hex(color: Rgba) -> String {
    format!("#{:02X}{:02X}{:02X}", color.r, color.g, color.b)
}

/// Formats `color` as uppercase `#AARRGGBB`.
pub fn to_hex_argb(color: Rgba) -> String {
    format!(
        "#{:02X}{:02X}{:02X}{:02X}",
        color.a, color.r, color.g, color.b
    )
}

/// Shifts each RGB channel by `delta`, clamping to `0..=255` and preserving alpha.
#[inline]
pub fn shift(c: Rgba, delta: i32) -> Rgba {
    Rgba::from_argb(
        c.a,
        clamp_byte(c.r as i32 + delta),
        clamp_byte(c.g as i32 + delta),
        clamp_byte(c.b as i32 + delta),
    )
}

/// Returns `c` with alpha replaced by `alpha`.
#[inline]
pub const fn with_alpha(c: Rgba, alpha: u8) -> Rgba {
    Rgba::from_argb(alpha, c.r, c.g, c.b)
}

/// Linearly blends `a` toward `b` by `t` (`0.0` = `a`, `1.0` = `b`).
/// `NaN` maps to `0.0`; values outside `0.0..=1.0` are clamped.
pub fn blend(a: Rgba, b: Rgba, t: f64) -> Rgba {
    let f = if t.is_nan() || t <= 0.0 {
        0.0
    } else if t >= 1.0 {
        1.0
    } else {
        t
    };
    let alpha = clamp_byte((a.a as f64 + (b.a as f64 - a.a as f64) * f).round() as i32);
    let r = clamp_byte((a.r as f64 + (b.r as f64 - a.r as f64) * f).round() as i32);
    let g = clamp_byte((a.g as f64 + (b.g as f64 - a.g as f64) * f).round() as i32);
    let bl = clamp_byte((a.b as f64 + (b.b as f64 - a.b as f64) * f).round() as i32);
    Rgba::from_argb(alpha, r, g, bl)
}

/// Perceived luminance matching `FerrisThemeEngine.cs`:
/// `(0.299 * R + 0.587 * G + 0.114 * B) / 255.0`.
#[inline]
pub fn relative_luminance(c: Rgba) -> f64 {
    (0.299 * c.r as f64 + 0.587 * c.g as f64 + 0.114 * c.b as f64) / 255.0
}

/// Selects readable foreground text for `background` (matches `FerrisThemeEngine.GetContrastText`).
#[inline]
pub fn get_contrast_text(background: Rgba) -> Rgba {
    if relative_luminance(background) > 0.62 {
        Rgba::from_rgb(18, 20, 26)
    } else {
        Rgba::from_rgb(250, 252, 255)
    }
}

// ============================================================================
// ThemePalette & presets
// ============================================================================

/// Complete theme palette matching `ThemePalette` in `FerrisThemeEngine.cs`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemePalette {
    pub name: String,
    pub background: Rgba,
    pub card: Rgba,
    pub surface_elevated: Rgba,
    pub border: Rgba,
    pub text: Rgba,
    pub muted: Rgba,
    pub accent: Rgba,
    pub accent_hover: Rgba,
    pub hover: Rgba,
    pub danger: Rgba,
    pub background_hex: String,
    pub accent_hex: String,
}

impl ThemePalette {
    /// Constructs a new `ThemePalette` and computes `background_hex` / `accent_hex`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        name: impl Into<String>,
        background: Rgba,
        card: Rgba,
        surface_elevated: Rgba,
        border: Rgba,
        text: Rgba,
        muted: Rgba,
        accent: Rgba,
        accent_hover: Rgba,
        hover: Rgba,
        danger: Rgba,
    ) -> Self {
        let raw_name = name.into();
        let name = if raw_name.is_empty() {
            "Custom".to_string()
        } else {
            raw_name
        };
        let background_hex = to_hex(background);
        let accent_hex = to_hex(accent);
        Self {
            name,
            background,
            card,
            surface_elevated,
            border,
            text,
            muted,
            accent,
            accent_hover,
            hover,
            danger,
            background_hex,
            accent_hex,
        }
    }

    /// Builds a palette from hex strings matching `FerrisThemeEngine.BuildPreset`.
    #[allow(clippy::too_many_arguments)]
    pub fn build_preset(
        name: &str,
        bg_hex: &str,
        accent_hex: &str,
        card_hex: &str,
        elevated_hex: &str,
        hover_hex: &str,
        text_hex: &str,
        muted_hex: &str,
        danger_hex: &str,
    ) -> Self {
        let bg = parse_hex_or(bg_hex, Rgba::from_rgb(18, 34, 34));
        let accent = parse_hex_or(accent_hex, Rgba::from_rgb(224, 90, 43));
        let card = parse_hex_or(card_hex, shift(bg, 10));
        let elevated = parse_hex_or(elevated_hex, shift(bg, 18));
        let hover = parse_hex_or(hover_hex, shift(bg, 26));
        let border = if relative_luminance(bg) < 0.6 {
            Rgba::from_argb(30, 255, 255, 255)
        } else {
            Rgba::from_argb(36, 0, 0, 0)
        };
        let text = parse_hex_or(text_hex, Rgba::from_rgb(235, 240, 245));
        let muted = parse_hex_or(muted_hex, Rgba::from_rgb(152, 162, 176));
        let accent_hover = if relative_luminance(bg) < 0.6 {
            shift(accent, 18)
        } else {
            shift(accent, -18)
        };
        let danger = parse_hex_or(danger_hex, Rgba::from_rgb(229, 72, 77));

        Self::new(
            name,
            bg,
            card,
            elevated,
            border,
            text,
            muted,
            accent,
            accent_hover,
            hover,
            danger,
        )
    }

    /// Derives a full palette from background and accent colors (exact port of
    /// `FerrisThemeEngine.SetCustom(Color bg, Color accent)`).
    /// If `(bg, accent)` matches a built-in preset, that preset is returned.
    pub fn from_custom(bg: Rgba, accent: Rgba) -> Self {
        let bg_opaque = bg.opaque();
        let ac_opaque = accent.opaque();

        for id in PresetId::ALL {
            let p = id.palette();
            if p.background.opaque() == bg_opaque && p.accent.opaque() == ac_opaque {
                return p;
            }
        }

        let is_dark = relative_luminance(bg_opaque) < 0.6;
        let card = if is_dark {
            shift(bg_opaque, 10)
        } else {
            shift(bg_opaque, -10)
        };
        let elevated = if is_dark {
            shift(bg_opaque, 18)
        } else {
            shift(bg_opaque, -18)
        };
        let hover = if is_dark {
            shift(bg_opaque, 28)
        } else {
            shift(bg_opaque, -26)
        };
        let border = if is_dark {
            Rgba::from_argb(30, 255, 255, 255)
        } else {
            Rgba::from_argb(36, 0, 0, 0)
        };
        let text = if is_dark {
            Rgba::from_rgb(235, 240, 245)
        } else {
            Rgba::from_rgb(24, 28, 36)
        };
        let muted = if is_dark {
            blend(text, bg_opaque, 0.40)
        } else {
            blend(text, bg_opaque, 0.45)
        };
        let accent_hover = if is_dark {
            shift(ac_opaque, 20)
        } else {
            shift(ac_opaque, -18)
        };
        let danger = Rgba::from_rgb(229, 72, 77);

        Self::new(
            "Custom",
            bg_opaque,
            card,
            elevated,
            border,
            text,
            muted,
            ac_opaque,
            accent_hover,
            hover,
            danger,
        )
    }

    /// Derives a palette from hex strings, falling back to `fallback`'s background/accent.
    pub fn from_custom_hex(bg_hex: &str, accent_hex: &str, fallback: &ThemePalette) -> Self {
        let bg = parse_hex_or(bg_hex, fallback.background);
        let accent = parse_hex_or(accent_hex, fallback.accent);
        Self::from_custom(bg, accent)
    }

    /// Returns `true` if the palette background is dark (`luminance < 0.6`).
    #[inline]
    pub fn is_dark(&self) -> bool {
        relative_luminance(self.background) < 0.6
    }

    /// Serializes this palette to INI text.
    pub fn to_ini(&self) -> String {
        serialize_ini(self)
    }

    /// Parses a `ThemePalette` from INI text.
    pub fn from_ini(input: &str) -> Result<Self, IniParseError> {
        parse_ini(input)
    }
}

impl fmt::Display for ThemePalette {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)
    }
}

/// Identifiers for the five built-in theme presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PresetId {
    #[default]
    FluentDark,
    FerrisRust,
    Midnight,
    Graphite,
    Light,
}

impl PresetId {
    /// All five built-in presets in canonical order.
    pub const ALL: [PresetId; 5] = [
        PresetId::FluentDark,
        PresetId::FerrisRust,
        PresetId::Midnight,
        PresetId::Graphite,
        PresetId::Light,
    ];

    /// Human-readable display name.
    pub const fn name(self) -> &'static str {
        match self {
            PresetId::FluentDark => "FluentDark",
            PresetId::FerrisRust => "FerrisRust",
            PresetId::Midnight => "Midnight",
            PresetId::Graphite => "Graphite",
            PresetId::Light => "Light",
        }
    }

    /// Canonical lowercase key for INI files.
    pub const fn key(self) -> &'static str {
        match self {
            PresetId::FluentDark => "fluent_dark",
            PresetId::FerrisRust => "ferris_rust",
            PresetId::Midnight => "midnight",
            PresetId::Graphite => "graphite",
            PresetId::Light => "light",
        }
    }

    /// Returns `true` if this preset is a dark theme.
    pub const fn is_dark(self) -> bool {
        !matches!(self, PresetId::Light)
    }

    /// Constructs the [`ThemePalette`] for this preset.
    pub fn palette(self) -> ThemePalette {
        match self {
            PresetId::FluentDark => ThemePalette::build_preset(
                "FluentDark",
                "#1C1C1F",
                "#60CDFF",
                "#252529",
                "#2E2E34",
                "#35353C",
                "#F2F4F8",
                "#9EA4B0",
                "#FF5C5C",
            ),
            PresetId::FerrisRust => ThemePalette::build_preset(
                "FerrisRust",
                "#171312",
                "#E06C3A",
                "#1E1816",
                "#2A211E",
                "#332723",
                "#F5EFEA",
                "#B8A79D",
                "#E5484D",
            ),
            PresetId::Midnight => ThemePalette::build_preset(
                "Midnight",
                "#0E1420",
                "#5CB8FF",
                "#131B2B",
                "#1D2940",
                "#22304A",
                "#EDF2FA",
                "#94A5C4",
                "#F472B6",
            ),
            PresetId::Graphite => ThemePalette::build_preset(
                "Graphite",
                "#22252A",
                "#7CC4FA",
                "#2A2E35",
                "#363B44",
                "#3C424D",
                "#EEF0F4",
                "#9AA4B2",
                "#F28482",
            ),
            PresetId::Light => ThemePalette::build_preset(
                "Light",
                "#F3F3F3",
                "#0067C0",
                "#FFFFFF",
                "#EAEAEA",
                "#E5E5E5",
                "#1A1A1A",
                "#5E636E",
                "#C42B1C",
            ),
        }
    }

    /// Parses a preset identifier case-insensitively (accepts display names, snake_case, and short aliases).
    pub fn from_name(raw: &str) -> Option<Self> {
        let normalized: String = raw
            .trim()
            .to_ascii_lowercase()
            .chars()
            .filter(|c| *c != ' ' && *c != '-' && *c != '_')
            .collect();
        match normalized.as_str() {
            "fluentdark" | "fluent" | "win11dark" | "dark" => Some(PresetId::FluentDark),
            "ferrisrust" | "rust" | "obsidianrust" => Some(PresetId::FerrisRust),
            "midnight" | "midnightblue" | "midnightpurple" => Some(PresetId::Midnight),
            "graphite" | "win11graphite" => Some(PresetId::Graphite),
            "light" | "fluentlight" | "win11light" => Some(PresetId::Light),
            _ => None,
        }
    }
}

impl fmt::Display for PresetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Returns all five built-in theme palettes.
pub fn presets() -> Vec<ThemePalette> {
    PresetId::ALL.iter().map(|id| id.palette()).collect()
}

/// Looks up a built-in preset by name (case-insensitive).
pub fn find_preset(name: &str) -> Option<ThemePalette> {
    PresetId::from_name(name).map(PresetId::palette)
}

// ============================================================================
// Stateful ThemeEngine
// ============================================================================

/// Stateful theme manager mirroring `FerrisThemeEngine` static state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeEngine {
    current: ThemePalette,
}

impl Default for ThemeEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl ThemeEngine {
    /// Initializes the engine with `FluentDark`.
    pub fn new() -> Self {
        Self {
            current: PresetId::FluentDark.palette(),
        }
    }

    /// Initializes the engine with the given preset.
    pub fn with_preset(preset: PresetId) -> Self {
        Self {
            current: preset.palette(),
        }
    }

    /// Returns the currently active palette.
    #[inline]
    pub fn current(&self) -> &ThemePalette {
        &self.current
    }

    /// Applies a built-in preset by [`PresetId`].
    pub fn apply_preset_id(&mut self, preset: PresetId) {
        self.current = preset.palette();
    }

    /// Applies a built-in preset by name (case-insensitive). Returns `false` if not found.
    pub fn apply_preset(&mut self, name: &str) -> bool {
        if let Some(p) = find_preset(name) {
            self.current = p;
            true
        } else {
            false
        }
    }

    /// Applies a custom palette derived from `bg` and `accent`.
    pub fn set_custom(&mut self, bg: Rgba, accent: Rgba) {
        self.current = ThemePalette::from_custom(bg, accent);
    }

    /// Applies a custom palette derived from hex strings (falling back to current colors).
    pub fn set_custom_hex(&mut self, bg_hex: &str, accent_hex: &str) {
        self.current = ThemePalette::from_custom_hex(bg_hex, accent_hex, &self.current);
    }

    /// Serializes the active palette to INI text.
    pub fn to_ini(&self) -> String {
        serialize_ini(&self.current)
    }

    /// Loads the active palette from INI text.
    pub fn from_ini(input: &str) -> Result<Self, IniParseError> {
        Ok(Self {
            current: parse_ini(input)?,
        })
    }
}

// ============================================================================
// INI serialization & parsing
// ============================================================================

/// Error returned when parsing a theme INI string fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IniParseError {
    pub line: usize,
    pub message: String,
}

impl IniParseError {
    fn new(line: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for IniParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl Error for IniParseError {}

/// Serializes a [`ThemePalette`] to deterministic INI text.
pub fn serialize_ini(palette: &ThemePalette) -> String {
    let mut out = String::with_capacity(384);
    out.push_str("[theme]\n");
    out.push_str(&format!("name = {}\n", sanitize_ini_value(&palette.name)));
    if let Some(id) = PresetId::from_name(&palette.name) {
        out.push_str(&format!("preset = {}\n", id.key()));
    }
    out.push_str("\n[palette]\n");
    out.push_str(&format!("background = {}\n", palette.background.to_hex_compact()));
    out.push_str(&format!("card = {}\n", palette.card.to_hex_compact()));
    out.push_str(&format!(
        "surface_elevated = {}\n",
        palette.surface_elevated.to_hex_compact()
    ));
    out.push_str(&format!("border = {}\n", palette.border.to_hex_compact()));
    out.push_str(&format!("text = {}\n", palette.text.to_hex_compact()));
    out.push_str(&format!("muted = {}\n", palette.muted.to_hex_compact()));
    out.push_str(&format!("accent = {}\n", palette.accent.to_hex_compact()));
    out.push_str(&format!(
        "accent_hover = {}\n",
        palette.accent_hover.to_hex_compact()
    ));
    out.push_str(&format!("hover = {}\n", palette.hover.to_hex_compact()));
    out.push_str(&format!("danger = {}\n", palette.danger.to_hex_compact()));
    out
}

fn sanitize_ini_value(s: &str) -> String {
    s.chars()
        .filter(|&c| c != '\r' && c != '\n' && c != '\0')
        .collect()
}

/// Parses a [`ThemePalette`] from INI text.
///
/// Supports `[theme]` (`preset`, `name`) and `[palette]` / `[colors]` sections.
/// If a `preset` is specified, its colors serve as the base and any explicit keys
/// under `[palette]` / `[colors]` override them. Blank lines and `;` / `#`
/// comments are ignored.
pub fn parse_ini(input: &str) -> Result<ThemePalette, IniParseError> {
    let mut palette = PresetId::FluentDark.palette();
    let mut section = String::new();
    let mut explicit_name: Option<String> = None;

    for (idx, raw_line) in input.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix('[') {
            let Some(end) = rest.find(']') else {
                return Err(IniParseError::new(line_no, "unclosed section header"));
            };
            section = rest[..end].trim().to_ascii_lowercase();
            let trailing = rest[end + 1..].trim();
            if !trailing.is_empty() && !trailing.starts_with(';') && !trailing.starts_with('#') {
                return Err(IniParseError::new(
                    line_no,
                    "unexpected trailing text after section header",
                ));
            }
            continue;
        }

        let Some((raw_key, raw_val)) = line.split_once('=') else {
            return Err(IniParseError::new(line_no, "expected `key = value`"));
        };
        let key = raw_key.trim().to_ascii_lowercase();
        let val = raw_val.trim();

        match section.as_str() {
            "theme" | "" => match key.as_str() {
                "preset" => {
                    let id = PresetId::from_name(val).ok_or_else(|| {
                        IniParseError::new(line_no, format!("unknown preset `{val}`"))
                    })?;
                    palette = id.palette();
                    if explicit_name.is_none() {
                        explicit_name = Some(id.name().to_string());
                    }
                }
                "name" => {
                    if !val.is_empty() {
                        explicit_name = Some(val.to_string());
                    }
                }
                _ => {}
            },
            "palette" | "colors" => {
                let color = parse_hex(val).ok_or_else(|| {
                    IniParseError::new(line_no, format!("invalid hex color `{val}`"))
                })?;
                match key.as_str() {
                    "background" | "bg" => {
                        palette.background = color;
                        palette.background_hex = to_hex(color);
                    }
                    "card" => palette.card = color,
                    "surface_elevated" | "elevated" => palette.surface_elevated = color,
                    "border" => palette.border = color,
                    "text" => palette.text = color,
                    "muted" => palette.muted = color,
                    "accent" => {
                        palette.accent = color;
                        palette.accent_hex = to_hex(color);
                    }
                    "accent_hover" => palette.accent_hover = color,
                    "hover" => palette.hover = color,
                    "danger" => palette.danger = color,
                    _ => {}
                }
            }
            _ => {}
        }
    }

    if let Some(name) = explicit_name {
        palette.name = name;
    }

    Ok(palette)
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_hex_formats_and_invalid() {
        assert_eq!(parse_hex("#fff"), Some(WHITE));
        assert_eq!(parse_hex("000"), Some(BLACK));
        assert_eq!(parse_hex("  #a8F  "), Some(Rgba::from_rgb(0xAA, 0x88, 0xFF)));
        assert_eq!(parse_hex("#122222"), Some(Rgba::from_rgb(0x12, 0x22, 0x22)));
        assert_eq!(parse_hex("e05a2b"), Some(Rgba::from_rgb(0xE0, 0x5A, 0x2B)));
        assert_eq!(
            parse_hex("#1EFFFFFF"),
            Some(Rgba::from_argb(0x1E, 0xFF, 0xFF, 0xFF))
        );
        assert_eq!(
            parse_hex("80112233"),
            Some(Rgba::from_argb(0x80, 0x11, 0x22, 0x33))
        );

        assert_eq!(parse_hex(""), None);
        assert_eq!(parse_hex("#"), None);
        assert_eq!(parse_hex("#12"), None);
        assert_eq!(parse_hex("#1234"), None);
        assert_eq!(parse_hex("#12345"), None);
        assert_eq!(parse_hex("#1234567"), None);
        assert_eq!(parse_hex("#123456789"), None);
        assert_eq!(parse_hex("#GGGGGG"), None);
        assert_eq!(parse_hex("#12ó456"), None);

        let fb = Rgba::from_rgb(18, 34, 34);
        assert_eq!(parse_hex_or("xyz", fb), fb);
        assert_eq!(parse_hex_or("#E05A2B", fb), Rgba::from_rgb(0xE0, 0x5A, 0x2B));
    }

    #[test]
    fn hex_format_and_pack_roundtrip() {
        let c = Rgba::from_argb(0x1E, 0x12, 0xAB, 0x0F);
        assert_eq!(to_hex(c), "#12AB0F");
        assert_eq!(to_hex_argb(c), "#1E12AB0F");
        assert_eq!(c.to_hex_compact(), "#1E12AB0F");
        assert_eq!(c.opaque().to_hex_compact(), "#12AB0F");
        assert_eq!(Rgba::from_hex(&c.to_hex_argb()), Some(c));
        assert_eq!(Rgba::from_u32_argb(c.to_u32_argb()), c);
        assert_eq!(Rgba::from_u32_rgb(c.to_u32_rgb()), c.opaque());
    }

    #[test]
    fn color_math_shift_alpha_blend_luminance_contrast() {
        let c = Rgba::from_argb(120, 10, 200, 250);
        assert_eq!(shift(c, 0), c);
        assert_eq!(shift(c, 20), Rgba::from_argb(120, 30, 220, 255));
        assert_eq!(shift(c, -20), Rgba::from_argb(120, 0, 180, 230));
        assert_eq!(shift(BLACK, -100), BLACK);
        assert_eq!(shift(WHITE, 100), WHITE);
        assert_eq!(with_alpha(c, 42), Rgba::from_argb(42, 10, 200, 250));

        let a = Rgba::from_argb(0, 0, 0, 0);
        let b = Rgba::from_argb(200, 100, 50, 250);
        assert_eq!(blend(a, b, 0.0), a);
        assert_eq!(blend(a, b, 1.0), b);
        assert_eq!(blend(a, b, 0.5), Rgba::from_argb(100, 50, 25, 125));
        assert_eq!(blend(a, b, -2.0), a);
        assert_eq!(blend(a, b, 2.0), b);
        assert_eq!(blend(a, b, f64::NAN), a);

        assert!((relative_luminance(BLACK) - 0.0).abs() < 1e-12);
        assert!((relative_luminance(WHITE) - 1.0).abs() < 1e-12);
        assert_eq!(get_contrast_text(BLACK), Rgba::from_rgb(250, 252, 255));
        assert_eq!(get_contrast_text(WHITE), Rgba::from_rgb(18, 20, 26));
        assert_eq!(
            get_contrast_text(Rgba::from_rgb(158, 158, 158)),
            Rgba::from_rgb(250, 252, 255)
        );
        assert_eq!(
            get_contrast_text(Rgba::from_rgb(160, 160, 160)),
            Rgba::from_rgb(18, 20, 26)
        );
    }

    #[test]
    fn all_five_presets_resolve_and_have_valid_polarity() {
        let all = presets();
        assert_eq!(all.len(), 5);

        for id in PresetId::ALL {
            let p = id.palette();
            assert_eq!(p.name, id.name());
            assert_eq!(PresetId::from_name(id.name()), Some(id));
            assert_eq!(PresetId::from_name(id.key()), Some(id));
            assert_eq!(
                find_preset(&id.name().to_ascii_lowercase()),
                Some(p.clone())
            );
            assert_eq!(p.is_dark(), id.is_dark());
            assert_eq!(p.background_hex, to_hex(p.background));
            assert_eq!(p.accent_hex, to_hex(p.accent));
            assert_eq!(p.background.a, 255);
            assert_eq!(p.accent.a, 255);
        }

        assert!(PresetId::FluentDark.is_dark());
        assert!(PresetId::FerrisRust.is_dark());
        assert!(PresetId::Midnight.is_dark());
        assert!(PresetId::Graphite.is_dark());
        assert!(!PresetId::Light.is_dark());
    }

    #[test]
    fn custom_palette_derivation_and_preset_match() {
        let rust = PresetId::FerrisRust.palette();
        let matched = ThemePalette::from_custom(rust.background, rust.accent);
        assert_eq!(matched, rust);

        let dark_custom = ThemePalette::from_custom(
            Rgba::from_argb(128, 20, 24, 32),
            Rgba::from_rgb(255, 128, 0),
        );
        assert_eq!(dark_custom.name, "Custom");
        assert!(dark_custom.is_dark());
        assert_eq!(dark_custom.background.a, 255);
        assert_eq!(dark_custom.card, shift(dark_custom.background, 10));
        assert_eq!(
            dark_custom.surface_elevated,
            shift(dark_custom.background, 18)
        );
        assert_eq!(dark_custom.hover, shift(dark_custom.background, 28));
        assert_eq!(dark_custom.border, Rgba::from_argb(30, 255, 255, 255));

        let light_custom = ThemePalette::from_custom(
            Rgba::from_rgb(245, 246, 248),
            Rgba::from_rgb(0, 102, 204),
        );
        assert_eq!(light_custom.name, "Custom");
        assert!(!light_custom.is_dark());
        assert_eq!(light_custom.card, shift(light_custom.background, -10));
        assert_eq!(light_custom.border, Rgba::from_argb(36, 0, 0, 0));

        let fb = PresetId::Graphite.palette();
        let from_bad_hex = ThemePalette::from_custom_hex("nope", "nope", &fb);
        assert_eq!(from_bad_hex, fb);
    }

    #[test]
    fn theme_engine_state_transitions() {
        let mut engine = ThemeEngine::new();
        assert_eq!(engine.current().name, "FluentDark");

        assert!(engine.apply_preset("ferris_rust"));
        assert_eq!(engine.current().name, "FerrisRust");
        assert!(!engine.apply_preset("does_not_exist"));
        assert_eq!(engine.current().name, "FerrisRust");

        engine.set_custom_hex("#102030", "#FF6600");
        assert_eq!(engine.current().name, "Custom");
        assert_eq!(engine.current().background_hex, "#102030");
        assert_eq!(engine.current().accent_hex, "#FF6600");
    }

    #[test]
    fn ini_roundtrip_preset_and_custom() {
        for id in PresetId::ALL {
            let p = id.palette();
            let ini = serialize_ini(&p);
            let parsed = parse_ini(&ini).expect("valid preset ini");
            assert_eq!(parsed, p);
        }

        let custom = ThemePalette::from_custom(
            Rgba::from_rgb(16, 24, 32),
            Rgba::from_rgb(240, 100, 40),
        );
        let engine = ThemeEngine::from_ini(&serialize_ini(&custom)).expect("valid custom ini");
        assert_eq!(engine.current(), &custom);
    }

    #[test]
    fn ini_comments_overrides_and_errors() {
        let ini = r#"
; leading comment
# hash comment
[theme]
preset = midnight
name = Night Custom

[colors]
accent = #ff8800
border = #40AABBCC
"#;
        let p = parse_ini(ini).expect("valid ini");
        assert_eq!(p.name, "Night Custom");
        assert_eq!(p.background, PresetId::Midnight.palette().background);
        assert_eq!(p.accent, Rgba::from_rgb(0xFF, 0x88, 0x00));
        assert_eq!(p.accent_hex, "#FF8800");
        assert_eq!(p.border, Rgba::from_argb(0x40, 0xAA, 0xBB, 0xCC));

        assert!(parse_ini("[theme").is_err());
        assert!(parse_ini("[theme]\nno_equals_here").is_err());
        assert!(parse_ini("[theme]\npreset = bogus").is_err());
        assert!(parse_ini("[palette]\naccent = #ZZZZZZ").is_err());
    }
}
