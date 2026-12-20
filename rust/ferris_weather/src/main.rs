#![cfg_attr(not(test), windows_subsystem = "windows")]
#![allow(non_snake_case, non_camel_case_types, dead_code, clippy::upper_case_acronyms)]

use std::ffi::{c_void, OsStr};
use std::fs;
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

// ---------------------------------------------------------------------------
// Palette & Constants (Dark Fluent 2)
// ---------------------------------------------------------------------------

const BG_COLOR: Rgb = Rgb::new(0x19, 0x19, 0x19);
const CARD_BG: Rgb = Rgb::new(0x25, 0x25, 0x25);
const CARD_HOVER_BG: Rgb = Rgb::new(0x2E, 0x2E, 0x2E);
const BORDER_COLOR: Rgb = Rgb::new(0x33, 0x33, 0x33);
const ACCENT_COLOR: Rgb = Rgb::new(0xE0, 0x5A, 0x2B);
const ACCENT_HOVER: Rgb = Rgb::new(0xEA, 0x6B, 0x3E);
const ACCENT_SOFT: Rgb = Rgb::new(0x38, 0x24, 0x1E);
const BAR_TRACK: Rgb = Rgb::new(0x33, 0x33, 0x33);

const TEXT_PRIMARY: Rgb = Rgb::new(0xF3, 0xF3, 0xF3);
const TEXT_SECONDARY: Rgb = Rgb::new(0xB0, 0xB0, 0xB0);
const TEXT_MUTED: Rgb = Rgb::new(0x7A, 0x7A, 0x7A);

const ICON_SUN: Rgb = Rgb::new(0xF4, 0xB9, 0x42);
const ICON_CLOUD: Rgb = Rgb::new(0xC2, 0xC8, 0xD1);
const ICON_RAIN: Rgb = Rgb::new(0x64, 0xB5, 0xF6);
const ICON_SNOW: Rgb = Rgb::new(0xD8, 0xEE, 0xFF);
const ICON_STORM: Rgb = Rgb::new(0xE0, 0x7A, 0x5F);

// Segoe Fluent Icons glyphs (fallback: Segoe MDL2 Assets)
const GLYPH_LOCATION: &str = "\u{E707}";
const GLYPH_CLOSE: &str = "\u{E8BB}";
const GLYPH_REFRESH: &str = "\u{E72C}";
const GLYPH_TEMP: &str = "\u{E9CA}";
const GLYPH_DROP: &str = "\u{E9C4}";
const GLYPH_WIND: &str = "\u{E707}";
const GLYPH_SUN: &str = "\u{E706}";
const GLYPH_CLOUD: &str = "\u{E753}";
const GLYPH_RAIN: &str = "\u{E9C4}";
const GLYPH_SNOW: &str = "\u{E753}";
const GLYPH_STORM: &str = "\u{E9C4}";
const GLYPH_FOG: &str = "\u{E753}";

// Logical dimensions (scaled by DPI / 96)
const WIN_W: i32 = 340;
const WIN_H: i32 = 418;
const PAD_X: i32 = 18;
const PAD_Y: i32 = 16;
const CARD_RADIUS: i32 = 10;
const BTN_RADIUS: i32 = 7;

const DEFAULT_CITY: &str = "Warsaw, Poland";
const SECONDARY_CACHE_PATH: &str = r"C:\Users\v3nn7\.config\ferris-bar\weather_cache.json";

const DEFAULT_CLASS_NAME: &str = "FerrisWeatherPopupClass";
const DEFAULT_TITLE: &str = "Ferris Weather";

// ---------------------------------------------------------------------------
// Color & Geometry Helpers
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rgb {
    r: u8,
    g: u8,
    b: u8,
}

impl Rgb {
    const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    const fn to_colorref(self) -> u32 {
        (self.r as u32) | ((self.g as u32) << 8) | ((self.b as u32) << 16)
    }

    fn mix(self, other: Rgb, t: f32) -> Rgb {
        let clamped = t.clamp(0.0, 1.0);
        let inv = 1.0 - clamped;
        Rgb {
            r: (self.r as f32 * inv + other.r as f32 * clamped).round() as u8,
            g: (self.g as f32 * inv + other.g as f32 * clamped).round() as u8,
            b: (self.b as f32 * inv + other.b as f32 * clamped).round() as u8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BoxRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl BoxRect {
    const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    const fn width(self) -> i32 {
        self.right - self.left
    }

    const fn height(self) -> i32 {
        self.bottom - self.top
    }

    const fn contains(self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }

    fn to_win32(self) -> RECT {
        RECT {
            left: self.left,
            top: self.top,
            right: self.right,
            bottom: self.bottom,
        }
    }
}

fn scale_px(logical: i32, dpi: u32) -> i32 {
    let d = dpi.max(72) as i64;
    ((logical as i64 * d + 48) / 96) as i32
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

// ---------------------------------------------------------------------------
// Minimal Zero-Dep JSON Parser
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    fn get(&self, key: &str) -> Option<&Json> {
        if let Json::Object(entries) = self {
            for (k, v) in entries {
                if k == key {
                    return Some(v);
                }
            }
        }
        None
    }

    fn as_str(&self) -> Option<&str> {
        match self {
            Json::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    fn as_string_lossy(&self) -> Option<String> {
        match self {
            Json::String(s) => {
                let t = s.trim();
                if t.is_empty() {
                    None
                } else {
                    Some(t.to_string())
                }
            }
            Json::Number(n) => {
                if (n - n.round()).abs() < 1e-9 {
                    Some(format!("{}", *n as i64))
                } else {
                    Some(format!("{n:.1}"))
                }
            }
            _ => None,
        }
    }

    fn as_i32_lossy(&self) -> Option<i32> {
        match self {
            Json::Number(n) => Some(n.round() as i32),
            Json::String(s) => s.trim().parse::<f64>().ok().map(|n| n.round() as i32),
            _ => None,
        }
    }

    fn as_array(&self) -> Option<&[Json]> {
        match self {
            Json::Array(arr) => Some(arr.as_slice()),
            _ => None,
        }
    }
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        let stripped = input.strip_prefix('\u{FEFF}').unwrap_or(input);
        Self {
            bytes: stripped.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b' ' | b'\t' | b'\r' | b'\n' => self.pos += 1,
                _ => break,
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse(&mut self) -> Option<Json> {
        self.skip_ws();
        let val = self.parse_value()?;
        self.skip_ws();
        if self.pos != self.bytes.len() {
            return None;
        }
        Some(val)
    }

    fn parse_value(&mut self) -> Option<Json> {
        self.skip_ws();
        match self.peek()? {
            b'"' => self.parse_string().map(Json::String),
            b'{' => self.parse_object(),
            b'[' => self.parse_array(),
            b't' => self.expect_lit(b"true").map(|_| Json::Bool(true)),
            b'f' => self.expect_lit(b"false").map(|_| Json::Bool(false)),
            b'n' => self.expect_lit(b"null").map(|_| Json::Null),
            b'-' | b'0'..=b'9' => self.parse_number(),
            _ => None,
        }
    }

    fn expect_lit(&mut self, lit: &[u8]) -> Option<()> {
        if self.bytes[self.pos..].starts_with(lit) {
            self.pos += lit.len();
            Some(())
        } else {
            None
        }
    }

    fn parse_hex4(&mut self) -> Option<u16> {
        if self.pos + 4 > self.bytes.len() {
            return None;
        }
        let s = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4]).ok()?;
        let val = u16::from_str_radix(s, 16).ok()?;
        self.pos += 4;
        Some(val)
    }

    fn parse_string(&mut self) -> Option<String> {
        if self.peek()? != b'"' {
            return None;
        }
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            self.pos += 1;
            if b == b'"' {
                return Some(out);
            }
            if b == b'\\' {
                let esc = *self.bytes.get(self.pos)?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000C}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&code) {
                            if self.bytes.get(self.pos) == Some(&b'\\')
                                && self.bytes.get(self.pos + 1) == Some(&b'u')
                            {
                                self.pos += 2;
                                let low = self.parse_hex4()?;
                                if (0xDC00..=0xDFFF).contains(&low) {
                                    let combined = 0x10000
                                        + (((code as u32 - 0xD800) << 10)
                                            | (low as u32 - 0xDC00));
                                    if let Some(ch) = char::from_u32(combined) {
                                        out.push(ch);
                                    }
                                } else {
                                    out.push(char::REPLACEMENT_CHARACTER);
                                }
                            } else {
                                out.push(char::REPLACEMENT_CHARACTER);
                            }
                        } else if let Some(ch) = char::from_u32(code as u32) {
                            out.push(ch);
                        } else {
                            out.push(char::REPLACEMENT_CHARACTER);
                        }
                    }
                    _ => return None,
                }
            } else if b < 0x80 {
                out.push(b as char);
            } else {
                // Decode multi-byte UTF-8 sequence directly from bytes
                let start = self.pos - 1;
                let width = if b & 0xE0 == 0xC0 {
                    2
                } else if b & 0xF0 == 0xE0 {
                    3
                } else if b & 0xF8 == 0xF0 {
                    4
                } else {
                    return None;
                };
                if start + width > self.bytes.len() {
                    return None;
                }
                let s = std::str::from_utf8(&self.bytes[start..start + width]).ok()?;
                out.push_str(s);
                self.pos = start + width;
            }
        }
        None
    }

    fn parse_number(&mut self) -> Option<Json> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let mut has_digits = false;
        while let Some(b'0'..=b'9') = self.peek() {
            has_digits = true;
            self.pos += 1;
        }
        if !has_digits {
            return None;
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            let mut frac_digits = false;
            while let Some(b'0'..=b'9') = self.peek() {
                frac_digits = true;
                self.pos += 1;
            }
            if !frac_digits {
                return None;
            }
        }
        if matches!(self.peek(), Some(b'e') | Some(b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                self.pos += 1;
            }
            let mut exp_digits = false;
            while let Some(b'0'..=b'9') = self.peek() {
                exp_digits = true;
                self.pos += 1;
            }
            if !exp_digits {
                return None;
            }
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos]).ok()?;
        s.parse::<f64>().ok().map(Json::Number)
    }

    fn parse_array(&mut self) -> Option<Json> {
        if self.peek()? != b'[' {
            return None;
        }
        self.pos += 1;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Some(Json::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.peek()? {
                b',' => {
                    self.pos += 1;
                    self.skip_ws();
                }
                b']' => {
                    self.pos += 1;
                    return Some(Json::Array(items));
                }
                _ => return None,
            }
        }
    }

    fn parse_object(&mut self) -> Option<Json> {
        if self.peek()? != b'{' {
            return None;
        }
        self.pos += 1;
        let mut entries = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Some(Json::Object(entries));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek()? != b':' {
                return None;
            }
            self.pos += 1;
            let val = self.parse_value()?;
            entries.push((key, val));
            self.skip_ws();
            match self.peek()? {
                b',' => {
                    self.pos += 1;
                    self.skip_ws();
                }
                b'}' => {
                    self.pos += 1;
                    return Some(Json::Object(entries));
                }
                _ => return None,
            }
        }
    }
}

fn parse_json(input: &str) -> Option<Json> {
    JsonParser::new(input).parse()
}

// ---------------------------------------------------------------------------
// Weather Data Model & Parsing
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
struct ForecastDay {
    day_label: String,
    weather_code: String,
    condition: String,
    min_c: Option<i32>,
    max_c: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct WeatherData {
    location: String,
    temp_c: Option<i32>,
    feels_like_c: Option<i32>,
    humidity: Option<i32>,
    wind_kmph: Option<i32>,
    wind_dir: String,
    weather_code: String,
    condition: String,
    source_label: String,
    is_fallback: bool,
    days: Vec<ForecastDay>,
}

impl WeatherData {
    fn fallback(reason: &str) -> Self {
        Self {
            location: DEFAULT_CITY.to_string(),
            temp_c: None,
            feels_like_c: None,
            humidity: None,
            wind_kmph: None,
            wind_dir: String::new(),
            weather_code: String::new(),
            condition: "Brak danych pogodowych".to_string(),
            source_label: reason.to_string(),
            is_fallback: true,
            days: vec![
                ForecastDay {
                    day_label: "Dzisiaj".to_string(),
                    weather_code: String::new(),
                    condition: "—".to_string(),
                    min_c: None,
                    max_c: None,
                },
                ForecastDay {
                    day_label: "Jutro".to_string(),
                    weather_code: String::new(),
                    condition: "—".to_string(),
                    min_c: None,
                    max_c: None,
                },
                ForecastDay {
                    day_label: "Pojutrze".to_string(),
                    weather_code: String::new(),
                    condition: "—".to_string(),
                    min_c: None,
                    max_c: None,
                },
            ],
        }
    }
}

fn weather_glyph_and_color(code: &str) -> (&'static str, Rgb) {
    match code.trim() {
        "113" | "116" => (GLYPH_SUN, ICON_SUN),
        "119" | "122" => (GLYPH_CLOUD, ICON_CLOUD),
        "143" | "248" | "260" => (GLYPH_FOG, ICON_CLOUD),
        "200" | "386" | "389" | "392" | "395" => (GLYPH_STORM, ICON_STORM),
        "179" | "182" | "185" | "227" | "230" | "281" | "284" | "311" | "314" | "317"
        | "320" | "323" | "326" | "329" | "332" | "335" | "338" | "350" | "362" | "365"
        | "368" | "371" | "374" | "377" => (GLYPH_SNOW, ICON_SNOW),
        "176" | "263" | "266" | "293" | "296" | "299" | "302" | "305" | "308" | "353"
        | "356" | "359" => (GLYPH_RAIN, ICON_RAIN),
        _ => (GLYPH_CLOUD, ICON_CLOUD),
    }
}

fn translate_condition_pl(raw: &str, code: &str) -> String {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.is_empty() {
        return match code.trim() {
            "113" => "Słonecznie",
            "116" => "Częściowo pochmurno",
            "119" => "Pochmurno",
            "122" => "Całkowite zachmurzenie",
            "143" | "248" | "260" => "Mgła",
            "200" | "386" | "389" => "Burza",
            "176" | "263" | "266" | "293" | "296" | "299" | "302" | "353" | "356" => "Deszcz",
            "305" | "308" | "359" => "Ulewa",
            "227" | "230" | "323" | "326" | "329" | "332" | "335" | "338" => "Śnieg",
            _ => "Brak danych",
        }
        .to_string();
    }
    match lower.as_str() {
        "sunny" | "clear" => "Bezchmurnie".to_string(),
        "partly cloudy" => "Częściowo pochmurno".to_string(),
        "cloudy" => "Pochmurno".to_string(),
        "overcast" => "Całkowite zachmurzenie".to_string(),
        "mist" => "Zamglenie".to_string(),
        "fog" | "freezing fog" => "Mgła".to_string(),
        "patchy rain possible" | "patchy rain nearby" => "Możliwe przelotne opady".to_string(),
        "light drizzle" | "patchy light drizzle" => "Mżawka".to_string(),
        "light rain" | "patchy light rain" | "light rain shower" => "Lekki deszcz".to_string(),
        "moderate rain" | "rain" => "Deszcz".to_string(),
        "heavy rain" | "torrential rain shower" => "Silny deszcz".to_string(),
        "light snow" | "patchy light snow" | "light snow showers" => "Lekki śnieg".to_string(),
        "moderate snow" | "heavy snow" | "snow" => "Śnieg".to_string(),
        "thundery outbreaks possible" | "thunderstorm" => "Burza".to_string(),
        _ => trimmed.to_string(),
    }
}

fn day_label_from_date(date_str: &str, idx: usize) -> String {
    if idx == 0 {
        return "Dzisiaj".to_string();
    }
    if idx == 1 {
        return "Jutro".to_string();
    }
    let parts: Vec<&str> = date_str.trim().split('-').collect();
    if parts.len() == 3 {
        if let (Ok(y), Ok(m), Ok(d)) = (
            parts[0].parse::<i32>(),
            parts[1].parse::<u32>(),
            parts[2].parse::<u32>(),
        ) {
            if let Some(wd) = day_of_week_sakamoto(y, m, d) {
                return match wd {
                    0 => "Niedz.",
                    1 => "Pon.",
                    2 => "Wt.",
                    3 => "Śr.",
                    4 => "Czw.",
                    5 => "Pt.",
                    _ => "Sob.",
                }
                .to_string();
            }
        }
    }
    "Pojutrze".to_string()
}

/// Tomohiko Sakamoto's algorithm: returns 0 = Sunday .. 6 = Saturday.
fn day_of_week_sakamoto(y: i32, m: u32, d: u32) -> Option<u32> {
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let yy = if m < 3 { y - 1 } else { y };
    let w = (yy + yy / 4 - yy / 100 + yy / 400 + T[(m - 1) as usize] + d as i32).rem_euclid(7);
    Some(w as u32)
}

fn extract_wttr_desc(obj: &Json) -> String {
    obj.get("weatherDesc")
        .and_then(Json::as_array)
        .and_then(|arr| arr.first())
        .and_then(|item| item.get("value"))
        .and_then(Json::as_str)
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

fn parse_wttr_json(root: &Json, source_label: &str) -> Option<WeatherData> {
    let cur = root.get("current_condition")?.as_array()?.first()?;

    let temp_c = cur.get("temp_C").and_then(Json::as_i32_lossy);
    let feels_like_c = cur.get("FeelsLikeC").and_then(Json::as_i32_lossy);
    let humidity = cur.get("humidity").and_then(Json::as_i32_lossy);
    let wind_kmph = cur.get("windspeedKmph").and_then(Json::as_i32_lossy);
    let wind_dir = cur
        .get("winddir16Point")
        .and_then(Json::as_string_lossy)
        .unwrap_or_default();
    let weather_code = cur
        .get("weatherCode")
        .and_then(Json::as_string_lossy)
        .unwrap_or_default();
    let raw_desc = extract_wttr_desc(cur);
    let condition = translate_condition_pl(&raw_desc, &weather_code);

    let location = root
        .get("nearest_area")
        .and_then(Json::as_array)
        .and_then(|arr| arr.first())
        .map(|area| {
            let city = area
                .get("areaName")
                .and_then(Json::as_array)
                .and_then(|a| a.first())
                .and_then(|o| o.get("value"))
                .and_then(Json::as_string_lossy);
            let country = area
                .get("country")
                .and_then(Json::as_array)
                .and_then(|a| a.first())
                .and_then(|o| o.get("value"))
                .and_then(Json::as_string_lossy);
            match (city, country) {
                (Some(c), Some(co)) => {
                    if c.eq_ignore_ascii_case("powisle") && co.eq_ignore_ascii_case("poland") {
                        DEFAULT_CITY.to_string()
                    } else {
                        format!("{c}, {co}")
                    }
                }
                (Some(c), None) => c,
                _ => DEFAULT_CITY.to_string(),
            }
        })
        .unwrap_or_else(|| DEFAULT_CITY.to_string());

    let mut days = Vec::new();
    if let Some(arr) = root.get("weather").and_then(Json::as_array) {
        for (idx, day) in arr.iter().take(3).enumerate() {
            let date = day.get("date").and_then(Json::as_str).unwrap_or("");
            let min_c = day.get("mintempC").and_then(Json::as_i32_lossy);
            let max_c = day.get("maxtempC").and_then(Json::as_i32_lossy);
            let hourly = day.get("hourly").and_then(Json::as_array);
            let rep = hourly
                .and_then(|h| {
                    h.iter()
                        .find(|x| x.get("time").and_then(Json::as_str) == Some("1200"))
                        .or_else(|| h.get(h.len() / 2))
                });
            let d_code = rep
                .and_then(|h| h.get("weatherCode"))
                .and_then(Json::as_string_lossy)
                .unwrap_or_else(|| weather_code.clone());
            let d_raw = rep.map(extract_wttr_desc).unwrap_or_default();
            days.push(ForecastDay {
                day_label: day_label_from_date(date, idx),
                condition: translate_condition_pl(&d_raw, &d_code),
                weather_code: d_code,
                min_c,
                max_c,
            });
        }
    }

    if days.is_empty() {
        days = WeatherData::fallback("").days;
    }

    Some(WeatherData {
        location,
        temp_c,
        feels_like_c,
        humidity,
        wind_kmph,
        wind_dir,
        weather_code,
        condition,
        source_label: source_label.to_string(),
        is_fallback: false,
        days,
    })
}

fn parse_flat_json(root: &Json, source_label: &str) -> Option<WeatherData> {
    let temp_c = root
        .get("temp_c")
        .or_else(|| root.get("tempC"))
        .or_else(|| root.get("temp"))
        .and_then(Json::as_i32_lossy);
    let condition_raw = root
        .get("condition")
        .or_else(|| root.get("status"))
        .or_else(|| root.get("description"))
        .and_then(Json::as_string_lossy);

    if temp_c.is_none() && condition_raw.is_none() {
        return None;
    }

    let location = root
        .get("location")
        .or_else(|| root.get("city"))
        .and_then(Json::as_string_lossy)
        .unwrap_or_else(|| DEFAULT_CITY.to_string());
    let feels_like_c = root
        .get("feels_like_c")
        .or_else(|| root.get("feelsLikeC"))
        .or_else(|| root.get("feels_like"))
        .and_then(Json::as_i32_lossy);
    let humidity = root.get("humidity").and_then(Json::as_i32_lossy);
    let wind_kmph = root
        .get("wind_kmph")
        .or_else(|| root.get("windKmph"))
        .or_else(|| root.get("wind"))
        .and_then(Json::as_i32_lossy);
    let wind_dir = root
        .get("wind_dir")
        .or_else(|| root.get("windDir"))
        .and_then(Json::as_string_lossy)
        .unwrap_or_default();
    let weather_code = root
        .get("weather_code")
        .or_else(|| root.get("weatherCode"))
        .or_else(|| root.get("code"))
        .and_then(Json::as_string_lossy)
        .unwrap_or_default();
    let condition = translate_condition_pl(condition_raw.as_deref().unwrap_or(""), &weather_code);

    let mut days = Vec::new();
    let forecast_arr = root
        .get("forecast")
        .or_else(|| root.get("days"))
        .and_then(Json::as_array);
    if let Some(arr) = forecast_arr {
        for (idx, item) in arr.iter().take(3).enumerate() {
            let label = item
                .get("day")
                .or_else(|| item.get("label"))
                .and_then(Json::as_string_lossy)
                .or_else(|| {
                    item.get("date")
                        .and_then(Json::as_str)
                        .map(|d| day_label_from_date(d, idx))
                })
                .unwrap_or_else(|| day_label_from_date("", idx));
            let d_code = item
                .get("weather_code")
                .or_else(|| item.get("code"))
                .and_then(Json::as_string_lossy)
                .unwrap_or_else(|| weather_code.clone());
            let d_cond_raw = item
                .get("condition")
                .or_else(|| item.get("status"))
                .and_then(Json::as_string_lossy)
                .unwrap_or_default();
            let min_c = item
                .get("min_c")
                .or_else(|| item.get("min"))
                .and_then(Json::as_i32_lossy);
            let max_c = item
                .get("max_c")
                .or_else(|| item.get("max"))
                .and_then(Json::as_i32_lossy);
            days.push(ForecastDay {
                day_label: label,
                condition: translate_condition_pl(&d_cond_raw, &d_code),
                weather_code: d_code,
                min_c,
                max_c,
            });
        }
    }
    if days.is_empty() {
        days = WeatherData::fallback("").days;
    }

    Some(WeatherData {
        location,
        temp_c,
        feels_like_c,
        humidity,
        wind_kmph,
        wind_dir,
        weather_code,
        condition,
        source_label: source_label.to_string(),
        is_fallback: false,
        days,
    })
}

fn parse_weather_json(text: &str, source_label: &str) -> Option<WeatherData> {
    let root = parse_json(text)?;
    parse_wttr_json(&root, source_label).or_else(|| parse_flat_json(&root, source_label))
}

fn temp_cache_path() -> Option<PathBuf> {
    std::env::var_os("TEMP")
        .or_else(|| std::env::var_os("TMP"))
        .map(|d| PathBuf::from(d).join("ferris-weather.json"))
}

fn load_weather_from_path(path: &Path, source_label: &str) -> Option<WeatherData> {
    let content = fs::read_to_string(path).ok()?;
    parse_weather_json(&content, source_label)
}

fn load_weather() -> WeatherData {
    if let Some(temp_path) = temp_cache_path() {
        if temp_path.exists() {
            if let Some(data) = load_weather_from_path(&temp_path, "Cache lokalny (TEMP)") {
                return data;
            }
        }
    }

    let secondary = Path::new(SECONDARY_CACHE_PATH);
    if secondary.exists() {
        if let Some(data) = load_weather_from_path(secondary, "Cache ferris-bar") {
            return data;
        }
    }

    WeatherData::fallback("Brak pliku cache")
}

/// Computes normalized (start_frac, end_frac) in 0.0..=1.0 for a forecast bar.
fn forecast_bar_range(min_c: i32, max_c: i32, global_min: i32, global_max: i32) -> (f32, f32) {
    let span = (global_max - global_min).max(1) as f32;
    let lo = min_c.min(max_c);
    let hi = min_c.max(max_c);
    let start = ((lo - global_min) as f32 / span).clamp(0.0, 0.92);
    let mut end = ((hi - global_min) as f32 / span).clamp(0.08, 1.0);
    if end - start < 0.14 {
        end = (start + 0.14).min(1.0);
    }
    (start, end)
}

// ---------------------------------------------------------------------------
// CLI Args
// ---------------------------------------------------------------------------

struct LaunchConfig {
    anchor_x: Option<i32>,
    anchor_y: Option<i32>,
    no_auto_close: bool,
}

fn parse_args<I, S>(args: I) -> LaunchConfig
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut cfg = LaunchConfig {
        anchor_x: None,
        anchor_y: None,
        no_auto_close: false,
    };
    let mut iter = args.into_iter().map(|s| s.as_ref().to_string());
    while let Some(arg) = iter.next() {
        if arg == "--no-auto-close" {
            cfg.no_auto_close = true;
        } else if let Some(val) = arg.strip_prefix("--x=") {
            cfg.anchor_x = val.parse::<i32>().ok();
        } else if arg == "--x" {
            cfg.anchor_x = iter.next().and_then(|v| v.parse::<i32>().ok());
        } else if let Some(val) = arg.strip_prefix("--y=") {
            cfg.anchor_y = val.parse::<i32>().ok();
        } else if arg == "--y" {
            cfg.anchor_y = iter.next().and_then(|v| v.parse::<i32>().ok());
        }
    }
    cfg
}

// ---------------------------------------------------------------------------
// Win32 FFI Declarations
// ---------------------------------------------------------------------------

type BOOL = i32;
type BYTE = u8;
type DWORD = u32;
type UINT = u32;
type INT = i32;
type LONG = i32;
type WPARAM = usize;
type LPARAM = isize;
type LRESULT = isize;
type ATOM = u16;
type COLORREF = u32;
type HANDLE = *mut c_void;
type HWND = HANDLE;
type HINSTANCE = HANDLE;
type HMODULE = HANDLE;
type HMENU = HANDLE;
type HDC = HANDLE;
type HBITMAP = HANDLE;
type HGDIOBJ = HANDLE;
type HBRUSH = HANDLE;
type HPEN = HANDLE;
type HFONT = HANDLE;
type HICON = HANDLE;
type HCURSOR = HANDLE;
type LPCWSTR = *const u16;
type WNDPROC = Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct RECT {
    left: LONG,
    top: LONG,
    right: LONG,
    bottom: LONG,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct POINT {
    x: LONG,
    y: LONG,
}

#[repr(C)]
struct WNDCLASSEXW {
    cbSize: UINT,
    style: UINT,
    lpfnWndProc: WNDPROC,
    cbClsExtra: INT,
    cbWndExtra: INT,
    hInstance: HINSTANCE,
    hIcon: HICON,
    hCursor: HCURSOR,
    hbrBackground: HBRUSH,
    lpszMenuName: LPCWSTR,
    lpszClassName: LPCWSTR,
    hIconSm: HICON,
}

#[repr(C)]
struct MSG {
    hwnd: HWND,
    message: UINT,
    wParam: WPARAM,
    lParam: LPARAM,
    time: DWORD,
    pt: POINT,
    lPrivate: DWORD,
}

#[repr(C)]
struct PAINTSTRUCT {
    hdc: HDC,
    fErase: BOOL,
    rcPaint: RECT,
    fRestore: BOOL,
    fIncUpdate: BOOL,
    rgbReserved: [BYTE; 32],
}

#[repr(C)]
struct TRACKMOUSEEVENT {
    cbSize: DWORD,
    dwFlags: DWORD,
    hwndTrack: HWND,
    dwHoverTime: DWORD,
}

#[repr(C)]
struct BITMAP {
    bmType: LONG,
    bmWidth: LONG,
    bmHeight: LONG,
    bmWidthBytes: LONG,
    bmPlanes: u16,
    bmBitsPixel: u16,
    bmBits: *mut c_void,
}

const CS_HREDRAW: UINT = 0x0002;
const CS_VREDRAW: UINT = 0x0001;
const CS_DROPSHADOW: UINT = 0x0002_0000;

const WS_POPUP: DWORD = 0x8000_0000;
const WS_EX_TOPMOST: DWORD = 0x0000_0008;
const WS_EX_TOOLWINDOW: DWORD = 0x0000_0080;

const SW_SHOW: INT = 5;

const WM_DESTROY: UINT = 0x0002;
const WM_SIZE: UINT = 0x0005;
const WM_ACTIVATE: UINT = 0x0006;
const WM_PAINT: UINT = 0x000F;
const WM_CLOSE: UINT = 0x0010;
const WM_ERASEBKGND: UINT = 0x0014;
const WM_SETCURSOR: UINT = 0x0020;
const WM_KEYDOWN: UINT = 0x0100;
const WM_MOUSEMOVE: UINT = 0x0200;
const WM_LBUTTONDOWN: UINT = 0x0201;
const WM_LBUTTONUP: UINT = 0x0202;
const WM_MOUSELEAVE: UINT = 0x02A3;
const WM_NCCREATE: UINT = 0x0081;
const WM_NCDESTROY: UINT = 0x0082;

const WA_INACTIVE: u16 = 0;
const VK_ESCAPE: usize = 0x1B;
const VK_F5: usize = 0x74;
const VK_R: usize = 0x52;

const GWLP_USERDATA: INT = -21;
const IDC_ARROW: LPCWSTR = 32512 as LPCWSTR;
const IDC_HAND: LPCWSTR = 32649 as LPCWSTR;
const SPI_GETWORKAREA: UINT = 0x0030;
const TME_LEAVE: DWORD = 0x0000_0002;

const SRCCOPY: DWORD = 0x00CC_0020;
const TRANSPARENT: INT = 1;
const PS_SOLID: INT = 0;
const NULL_BRUSH: INT = 5;
const NULL_PEN: INT = 8;
const CLEARTYPE_QUALITY: DWORD = 5;
const FW_NORMAL: INT = 400;
const FW_MEDIUM: INT = 500;
const FW_SEMIBOLD: INT = 600;
const FW_BOLD: INT = 700;
const DEFAULT_CHARSET: DWORD = 1;
const OUT_TT_PRECIS: DWORD = 4;
const CLIP_DEFAULT_PRECIS: DWORD = 0;
const DEFAULT_PITCH: DWORD = 0;
const FF_DONTCARE: DWORD = 0;

const DT_LEFT: UINT = 0x0000;
const DT_CENTER: UINT = 0x0001;
const DT_RIGHT: UINT = 0x0002;
const DT_VCENTER: UINT = 0x0004;
const DT_SINGLELINE: UINT = 0x0020;
const DT_NOPREFIX: UINT = 0x0800;
const DT_END_ELLIPSIS: UINT = 0x8000;

const DWMWA_USE_IMMERSIVE_DARK_MODE: DWORD = 20;
const DWMWA_WINDOW_CORNER_PREFERENCE: DWORD = 33;
const DWMWA_BORDER_COLOR: DWORD = 34;
const DWMWCP_ROUND: DWORD = 2;

const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: isize = -4;

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(lpModuleName: LPCWSTR) -> HMODULE;
}

#[repr(C)]
struct MONITORINFO {
    cbSize: DWORD,
    rcMonitor: RECT,
    rcWork: RECT,
    dwFlags: DWORD,
}

#[repr(C)]
struct LOGFONTW {
    lfHeight: LONG,
    lfWidth: LONG,
    lfEscapement: LONG,
    lfOrientation: LONG,
    lfWeight: LONG,
    lfItalic: BYTE,
    lfUnderline: BYTE,
    lfStrikeOut: BYTE,
    lfCharSet: BYTE,
    lfOutPrecision: BYTE,
    lfClipPrecision: BYTE,
    lfQuality: BYTE,
    lfPitchAndFamily: BYTE,
    lfFaceName: [u16; 32],
}

const MONITOR_DEFAULTTOPRIMARY: DWORD = 1;
const SWP_NOZORDER: UINT = 0x0004;
const SWP_NOACTIVATE: UINT = 0x0010;

#[link(name = "user32")]
extern "system" {
    fn MonitorFromPoint(pt: POINT, dwFlags: DWORD) -> HANDLE;
    fn GetMonitorInfoW(hMonitor: HANDLE, lpmi: *mut MONITORINFO) -> BOOL;
    fn SetWindowPos(
        hWnd: HWND,
        hWndInsertAfter: HWND,
        X: INT,
        Y: INT,
        cx: INT,
        cy: INT,
        uFlags: UINT,
    ) -> BOOL;
    fn GetDC(hWnd: HWND) -> HDC;
    fn ReleaseDC(hWnd: HWND, hDC: HDC) -> INT;
    fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> ATOM;
    fn CreateWindowExW(
        dwExStyle: DWORD,
        lpClassName: LPCWSTR,
        lpWindowName: LPCWSTR,
        dwStyle: DWORD,
        X: INT,
        Y: INT,
        nWidth: INT,
        nHeight: INT,
        hWndParent: HWND,
        hMenu: HMENU,
        hInstance: HINSTANCE,
        lpParam: *mut c_void,
    ) -> HWND;
    fn DefWindowProcW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    fn DestroyWindow(hWnd: HWND) -> BOOL;
    fn ShowWindow(hWnd: HWND, nCmdShow: INT) -> BOOL;
    fn UpdateWindow(hWnd: HWND) -> BOOL;
    fn SetForegroundWindow(hWnd: HWND) -> BOOL;
    fn GetMessageW(lpMsg: *mut MSG, hWnd: HWND, wMsgFilterMin: UINT, wMsgFilterMax: UINT) -> BOOL;
    fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    fn PostQuitMessage(nExitCode: INT);
    fn BeginPaint(hWnd: HWND, lpPaint: *mut PAINTSTRUCT) -> HDC;
    fn EndPaint(hWnd: HWND, lpPaint: *const PAINTSTRUCT) -> BOOL;
    fn InvalidateRect(hWnd: HWND, lpRect: *const RECT, bErase: BOOL) -> BOOL;
    fn GetClientRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    fn GetWindowLongPtrW(hWnd: HWND, nIndex: INT) -> isize;
    fn SetWindowLongPtrW(hWnd: HWND, nIndex: INT, dwNewLong: isize) -> isize;
    fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: LPCWSTR) -> HCURSOR;
    fn SetCursor(hCursor: HCURSOR) -> HCURSOR;
    fn TrackMouseEvent(lpEventTrack: *mut TRACKMOUSEEVENT) -> BOOL;
    fn SetCapture(hWnd: HWND) -> HWND;
    fn ReleaseCapture() -> BOOL;
    fn SystemParametersInfoW(
        uiAction: UINT,
        uiParam: UINT,
        pvParam: *mut c_void,
        fWinIni: UINT,
    ) -> BOOL;
    fn DrawTextW(
        hdc: HDC,
        lpchText: LPCWSTR,
        cchText: INT,
        lprc: *mut RECT,
        format: UINT,
    ) -> INT;
    fn SetProcessDpiAwarenessContext(value: isize) -> BOOL;
    fn GetDpiForWindow(hwnd: HWND) -> UINT;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(hdc: HDC) -> HDC;
    fn DeleteDC(hdc: HDC) -> BOOL;
    fn CreateCompatibleBitmap(hdc: HDC, cx: INT, cy: INT) -> HBITMAP;
    fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
    fn DeleteObject(ho: HGDIOBJ) -> BOOL;
    fn GetObjectW(h: HGDIOBJ, c: INT, pv: *mut c_void) -> INT;
    fn BitBlt(
        hdc: HDC,
        x: INT,
        y: INT,
        cx: INT,
        cy: INT,
        hdcSrc: HDC,
        x1: INT,
        y1: INT,
        rop: DWORD,
    ) -> BOOL;
    fn CreateSolidBrush(color: COLORREF) -> HBRUSH;
    fn CreatePen(iStyle: INT, cWidth: INT, color: COLORREF) -> HPEN;
    fn GetStockObject(i: INT) -> HGDIOBJ;
    fn SetBkMode(hdc: HDC, mode: INT) -> INT;
    fn SetTextColor(hdc: HDC, color: COLORREF) -> COLORREF;
    fn RoundRect(
        hdc: HDC,
        left: INT,
        top: INT,
        right: INT,
        bottom: INT,
        width: INT,
        height: INT,
    ) -> BOOL;
    fn FillRect(hdc: HDC, lprc: *const RECT, hbr: HBRUSH) -> INT;
    fn EnumFontFamiliesExW(
        hdc: HDC,
        lpLogfont: *const LOGFONTW,
        lpProc: Option<unsafe extern "system" fn(*const c_void, *const c_void, DWORD, LPARAM) -> INT>,
        lParam: LPARAM,
        dwFlags: DWORD,
    ) -> INT;
    fn CreateFontW(
        cHeight: INT,
        cWidth: INT,
        cEscapement: INT,
        cOrientation: INT,
        cWeight: INT,
        bItalic: DWORD,
        bUnderline: DWORD,
        bStrikeOut: DWORD,
        iCharSet: DWORD,
        iOutPrecision: DWORD,
        iClipPrecision: DWORD,
        iQuality: DWORD,
        iPitchAndFamily: DWORD,
        pszFaceName: LPCWSTR,
    ) -> HFONT;
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: HWND,
        dwAttribute: DWORD,
        pvAttribute: *const c_void,
        cbAttribute: DWORD,
    ) -> i32;
}

// ---------------------------------------------------------------------------
// Fonts & Cached Backbuffer State
// ---------------------------------------------------------------------------

struct Fonts {
    location: HFONT,
    hero_temp: HFONT,
    condition: HFONT,
    chip_label: HFONT,
    chip_value: HFONT,
    section: HFONT,
    forecast: HFONT,
    footer: HFONT,
    button: HFONT,
    icon_hero: HFONT,
    icon_sm: HFONT,
    icon_xs: HFONT,
}

unsafe extern "system" fn font_enum_cb(
    _lf: *const c_void,
    _tm: *const c_void,
    _font_type: DWORD,
    lparam: LPARAM,
) -> INT {
    let found = lparam as *mut bool;
    if !found.is_null() {
        *found = true;
    }
    0
}

unsafe fn font_exists(name: &str) -> bool {
    let mut lf: LOGFONTW = zeroed();
    lf.lfCharSet = DEFAULT_CHARSET as BYTE;
    let wide = to_wide(name);
    for (i, ch) in wide.iter().take(31).enumerate() {
        lf.lfFaceName[i] = *ch;
    }
    let hdc = GetDC(null_mut());
    if hdc.is_null() {
        return false;
    }
    let mut found = false;
    EnumFontFamiliesExW(
        hdc,
        &lf,
        Some(font_enum_cb),
        &mut found as *mut bool as LPARAM,
        0,
    );
    ReleaseDC(null_mut(), hdc);
    found
}

impl Fonts {
    unsafe fn create(dpi: u32) -> Self {
        let ui = to_wide("Segoe UI");
        let icon_face = if font_exists("Segoe Fluent Icons") {
            "Segoe Fluent Icons"
        } else {
            "Segoe MDL2 Assets"
        };
        let icons = to_wide(icon_face);
        let mk = |face: &[u16], pt: i32, weight: INT| -> HFONT {
            let h = -scale_px(pt, dpi);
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
                OUT_TT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                DEFAULT_PITCH | FF_DONTCARE,
                face.as_ptr(),
            )
        };
        Self {
            location: mk(&ui, 14, FW_SEMIBOLD),
            hero_temp: mk(&ui, 44, FW_BOLD),
            condition: mk(&ui, 14, FW_MEDIUM),
            chip_label: mk(&ui, 11, FW_NORMAL),
            chip_value: mk(&ui, 14, FW_SEMIBOLD),
            section: mk(&ui, 11, FW_SEMIBOLD),
            forecast: mk(&ui, 12, FW_MEDIUM),
            footer: mk(&ui, 11, FW_NORMAL),
            button: mk(&ui, 12, FW_SEMIBOLD),
            icon_hero: mk(&icons, 40, FW_NORMAL),
            icon_sm: mk(&icons, 14, FW_NORMAL),
            icon_xs: mk(&icons, 11, FW_NORMAL),
        }
    }

    unsafe fn drop_all(&mut self) {
        for f in [
            self.location,
            self.hero_temp,
            self.condition,
            self.chip_label,
            self.chip_value,
            self.section,
            self.forecast,
            self.footer,
            self.button,
            self.icon_hero,
            self.icon_sm,
            self.icon_xs,
        ] {
            if !f.is_null() {
                DeleteObject(f);
            }
        }
    }
}

struct AppState {
    data: WeatherData,
    dpi: u32,
    no_auto_close: bool,
    mem_dc: HDC,
    mem_bmp: HBITMAP,
    mem_w: i32,
    mem_h: i32,
    fonts: Fonts,
    close_rect: BoxRect,
    refresh_rect: BoxRect,
    hover_close: bool,
    hover_refresh: bool,
    pressed_refresh: bool,
    tracking_mouse: bool,
}

impl AppState {
    unsafe fn new(dpi: u32, no_auto_close: bool) -> Self {
        Self {
            data: load_weather(),
            dpi,
            no_auto_close,
            mem_dc: null_mut(),
            mem_bmp: null_mut(),
            mem_w: 0,
            mem_h: 0,
            fonts: Fonts::create(dpi),
            close_rect: BoxRect::new(0, 0, 0, 0),
            refresh_rect: BoxRect::new(0, 0, 0, 0),
            hover_close: false,
            hover_refresh: false,
            pressed_refresh: false,
            tracking_mouse: false,
        }
    }

    unsafe fn ensure_backbuffer(&mut self, hdc: HDC, w: i32, h: i32) {
        if w <= 0 || h <= 0 {
            return;
        }
        if !self.mem_dc.is_null() && !self.mem_bmp.is_null() && self.mem_w == w && self.mem_h == h {
            return;
        }
        self.release_backbuffer();
        let dc = CreateCompatibleDC(hdc);
        if dc.is_null() {
            return;
        }
        let bmp = CreateCompatibleBitmap(hdc, w, h);
        if bmp.is_null() {
            DeleteDC(dc);
            return;
        }
        SelectObject(dc, bmp);
        let mut info: BITMAP = zeroed();
        GetObjectW(bmp, size_of::<BITMAP>() as INT, &mut info as *mut _ as *mut c_void);
        self.mem_dc = dc;
        self.mem_bmp = bmp;
        self.mem_w = w;
        self.mem_h = h;
    }

    unsafe fn release_backbuffer(&mut self) {
        if !self.mem_bmp.is_null() {
            DeleteObject(self.mem_bmp);
            self.mem_bmp = null_mut();
        }
        if !self.mem_dc.is_null() {
            DeleteDC(self.mem_dc);
            self.mem_dc = null_mut();
        }
        self.mem_w = 0;
        self.mem_h = 0;
    }

    unsafe fn cleanup(&mut self) {
        self.release_backbuffer();
        self.fonts.drop_all();
    }
}

// ---------------------------------------------------------------------------
// GDI Drawing Helpers
// ---------------------------------------------------------------------------

unsafe fn fill_round_rect(
    hdc: HDC,
    r: BoxRect,
    radius: i32,
    fill: Rgb,
    border: Option<Rgb>,
) {
    let brush = CreateSolidBrush(fill.to_colorref());
    let pen = match border {
        Some(c) => CreatePen(PS_SOLID, 1, c.to_colorref()),
        None => GetStockObject(NULL_PEN) as HPEN,
    };
    let old_brush = SelectObject(hdc, brush);
    let old_pen = SelectObject(hdc, pen);
    let d = radius * 2;
    RoundRect(hdc, r.left, r.top, r.right, r.bottom, d, d);
    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    DeleteObject(brush);
    if border.is_some() {
        DeleteObject(pen);
    }
}

unsafe fn draw_text(
    hdc: HDC,
    text: &str,
    font: HFONT,
    color: Rgb,
    rect: BoxRect,
    flags: UINT,
) {
    let old_font = SelectObject(hdc, font);
    SetTextColor(hdc, color.to_colorref());
    let wide = to_wide(text);
    let mut rc = rect.to_win32();
    let len = (wide.len() as INT - 1).max(0);
    DrawTextW(hdc, wide.as_ptr(), len, &mut rc, flags | DT_NOPREFIX);
    SelectObject(hdc, old_font);
}

unsafe fn paint_ui(state: &mut AppState, hdc: HDC, w: i32, h: i32) {
    let dpi = state.dpi;
    let s = |v: i32| scale_px(v, dpi);
    let pad_x = s(PAD_X);
    let pad_y = s(PAD_Y);
    let rad = s(CARD_RADIUS);

    SetBkMode(hdc, TRANSPARENT);

    // Outer background
    let bg_brush = CreateSolidBrush(BG_COLOR.to_colorref());
    let full = RECT {
        left: 0,
        top: 0,
        right: w,
        bottom: h,
    };
    FillRect(hdc, &full, bg_brush);
    DeleteObject(bg_brush);

    // Top accent bar hairline
    let accent_brush = CreateSolidBrush(ACCENT_COLOR.to_colorref());
    let accent_bar = RECT {
        left: pad_x,
        top: 0,
        right: w - pad_x,
        bottom: s(2).max(2),
    };
    FillRect(hdc, &accent_bar, accent_brush);
    DeleteObject(accent_brush);

    let mut y = pad_y;

    // 1. Header: Location + Close button
    let close_sz = s(28);
    let close_rect = BoxRect::new(w - pad_x - close_sz, y, w - pad_x, y + close_sz);
    state.close_rect = close_rect;
    if state.hover_close {
        fill_round_rect(hdc, close_rect, s(BTN_RADIUS), CARD_HOVER_BG, Some(BORDER_COLOR));
    }
    draw_text(
        hdc,
        GLYPH_CLOSE,
        state.fonts.icon_xs,
        if state.hover_close {
            TEXT_PRIMARY
        } else {
            TEXT_SECONDARY
        },
        close_rect,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    let pin_rect = BoxRect::new(pad_x, y, pad_x + s(18), y + close_sz);
    draw_text(
        hdc,
        GLYPH_LOCATION,
        state.fonts.icon_sm,
        ACCENT_COLOR,
        pin_rect,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );

    let loc_rect = BoxRect::new(
        pad_x + s(22),
        y,
        close_rect.left - s(8),
        y + close_sz,
    );
    draw_text(
        hdc,
        &state.data.location,
        state.fonts.location,
        TEXT_PRIMARY,
        loc_rect,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );

    y += close_sz + s(10);

    // 2. Hero Card
    let hero_h = s(102);
    let hero_rect = BoxRect::new(pad_x, y, w - pad_x, y + hero_h);
    fill_round_rect(hdc, hero_rect, rad, CARD_BG, Some(BORDER_COLOR));

    let (glyph, glyph_color) = if state.data.is_fallback {
        (GLYPH_CLOUD, TEXT_MUTED)
    } else {
        weather_glyph_and_color(&state.data.weather_code)
    };
    let icon_rect = BoxRect::new(
        hero_rect.left + s(16),
        hero_rect.top + s(12),
        hero_rect.left + s(84),
        hero_rect.bottom - s(12),
    );
    draw_text(
        hdc,
        glyph,
        state.fonts.icon_hero,
        glyph_color,
        icon_rect,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    let temp_str = match state.data.temp_c {
        Some(t) => format!("{t}°C"),
        None => "--°".to_string(),
    };
    let temp_rect = BoxRect::new(
        icon_rect.right + s(10),
        hero_rect.top + s(10),
        hero_rect.right - s(14),
        hero_rect.top + s(62),
    );
    draw_text(
        hdc,
        &temp_str,
        state.fonts.hero_temp,
        TEXT_PRIMARY,
        temp_rect,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );

    let cond_rect = BoxRect::new(
        icon_rect.right + s(12),
        hero_rect.top + s(60),
        hero_rect.right - s(14),
        hero_rect.top + s(88),
    );
    draw_text(
        hdc,
        &state.data.condition,
        state.fonts.condition,
        if state.data.is_fallback {
            TEXT_MUTED
        } else {
            TEXT_SECONDARY
        },
        cond_rect,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );

    y += hero_h + s(12);

    // 3. Metric Chips (Feels-like / Humidity / Wind)
    let gap = s(8);
    let chip_w = (w - pad_x * 2 - gap * 2) / 3;
    let chip_h = s(62);
    let feels_val = match state.data.feels_like_c {
        Some(v) => format!("{v}°C"),
        None => "--".to_string(),
    };
    let hum_val = match state.data.humidity {
        Some(v) => format!("{v}%"),
        None => "--".to_string(),
    };
    let wind_val = match state.data.wind_kmph {
        Some(v) => format!("{v} km/h"),
        None => "--".to_string(),
    };

    let chips = [
        (GLYPH_TEMP, "Odczuwalna", feels_val.as_str(), ACCENT_COLOR),
        (GLYPH_DROP, "Wilgotność", hum_val.as_str(), ICON_RAIN),
        (GLYPH_WIND, "Wiatr", wind_val.as_str(), TEXT_SECONDARY),
    ];

    for (i, (icon_glyph, label, val, icon_color)) in chips.iter().enumerate() {
        let cx = pad_x + (chip_w + gap) * i as i32;
        let cw = if i == 2 { w - pad_x - cx } else { chip_w };
        let cr = BoxRect::new(cx, y, cx + cw, y + chip_h);
        fill_round_rect(hdc, cr, s(8), CARD_BG, Some(BORDER_COLOR));

        let g_rect = BoxRect::new(
            cr.left + s(7),
            cr.top + s(8),
            cr.left + s(21),
            cr.top + s(26),
        );
        draw_text(
            hdc,
            icon_glyph,
            state.fonts.icon_xs,
            *icon_color,
            g_rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        let lbl_rect = BoxRect::new(
            cr.left + s(22),
            cr.top + s(8),
            cr.right - s(6),
            cr.top + s(26),
        );
        draw_text(
            hdc,
            label,
            state.fonts.chip_label,
            TEXT_MUTED,
            lbl_rect,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        let val_rect = BoxRect::new(
            cr.left + s(10),
            cr.top + s(28),
            cr.right - s(8),
            cr.bottom - s(8),
        );
        draw_text(
            hdc,
            val,
            state.fonts.chip_value,
            TEXT_PRIMARY,
            val_rect,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
    }

    y += chip_h + s(12);

    // 4. 3-day Forecast Card
    let forecast_h = s(126);
    let f_rect = BoxRect::new(pad_x, y, w - pad_x, y + forecast_h);
    fill_round_rect(hdc, f_rect, rad, CARD_BG, Some(BORDER_COLOR));

    let sec_rect = BoxRect::new(
        f_rect.left + s(14),
        f_rect.top + s(10),
        f_rect.right - s(14),
        f_rect.top + s(28),
    );
    draw_text(
        hdc,
        "PROGNOZA 3-DNIOWA",
        state.fonts.section,
        TEXT_MUTED,
        sec_rect,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );

    // Global min/max across available days
    let mut g_min = i32::MAX;
    let mut g_max = i32::MIN;
    for d in &state.data.days {
        if let Some(lo) = d.min_c {
            g_min = g_min.min(lo);
        }
        if let Some(hi) = d.max_c {
            g_max = g_max.max(hi);
        }
    }
    let has_range = g_min <= g_max;

    let row_h = s(28);
    let mut ry = f_rect.top + s(32);
    for d in state.data.days.iter().take(3) {
        let day_rect = BoxRect::new(f_rect.left + s(14), ry, f_rect.left + s(78), ry + row_h);
        draw_text(
            hdc,
            &d.day_label,
            state.fonts.forecast,
            TEXT_PRIMARY,
            day_rect,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        let (dg, dc) = if d.min_c.is_none() && d.max_c.is_none() {
            (GLYPH_CLOUD, TEXT_MUTED)
        } else {
            weather_glyph_and_color(&d.weather_code)
        };
        let dg_rect = BoxRect::new(day_rect.right, ry, day_rect.right + s(24), ry + row_h);
        draw_text(
            hdc,
            dg,
            state.fonts.icon_xs,
            dc,
            dg_rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        let lo_str = match d.min_c {
            Some(v) => format!("{v}°"),
            None => "--°".to_string(),
        };
        let lo_rect = BoxRect::new(dg_rect.right + s(6), ry, dg_rect.right + s(38), ry + row_h);
        draw_text(
            hdc,
            &lo_str,
            state.fonts.forecast,
            TEXT_SECONDARY,
            lo_rect,
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
        );

        let hi_str = match d.max_c {
            Some(v) => format!("{v}°"),
            None => "--°".to_string(),
        };
        let hi_rect = BoxRect::new(f_rect.right - s(46), ry, f_rect.right - s(14), ry + row_h);
        draw_text(
            hdc,
            &hi_str,
            state.fonts.forecast,
            TEXT_PRIMARY,
            hi_rect,
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
        );

        let bar_left = lo_rect.right + s(10);
        let bar_right = hi_rect.left - s(10);
        let bar_h = s(6);
        let bar_top = ry + (row_h - bar_h) / 2;
        let track = BoxRect::new(bar_left, bar_top, bar_right, bar_top + bar_h);
        fill_round_rect(hdc, track, bar_h / 2, BAR_TRACK, None);

        if has_range {
            if let (Some(lo), Some(hi)) = (d.min_c, d.max_c) {
                let (sf, ef) = forecast_bar_range(lo, hi, g_min, g_max);
                let tw = track.width() as f32;
                let fl = track.left + (sf * tw).round() as i32;
                let fr = (track.left + (ef * tw).round() as i32).max(fl + bar_h);
                let fill_rect = BoxRect::new(fl, track.top, fr.min(track.right), track.bottom);
                let t = ((hi - g_min) as f32 / (g_max - g_min).max(1) as f32).clamp(0.0, 1.0);
                let fill_color = ICON_RAIN.mix(ACCENT_COLOR, t.max(0.45));
                fill_round_rect(hdc, fill_rect, bar_h / 2, fill_color, None);
            }
        }

        ry += row_h + s(2);
    }

    y += forecast_h + s(12);

    // 5. Footer: Source label + Odśwież button
    let btn_w = s(106);
    let btn_h = s(32);
    let btn_rect = BoxRect::new(w - pad_x - btn_w, y, w - pad_x, y + btn_h);
    state.refresh_rect = btn_rect;

    let (btn_bg, btn_border) = if state.pressed_refresh {
        (ACCENT_COLOR, ACCENT_COLOR)
    } else if state.hover_refresh {
        (ACCENT_HOVER, ACCENT_HOVER)
    } else {
        (ACCENT_SOFT, ACCENT_COLOR)
    };
    fill_round_rect(hdc, btn_rect, s(BTN_RADIUS), btn_bg, Some(btn_border));

    let btn_icon_rect = BoxRect::new(
        btn_rect.left + s(12),
        btn_rect.top,
        btn_rect.left + s(30),
        btn_rect.bottom,
    );
    draw_text(
        hdc,
        GLYPH_REFRESH,
        state.fonts.icon_xs,
        TEXT_PRIMARY,
        btn_icon_rect,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    let btn_lbl_rect = BoxRect::new(
        btn_rect.left + s(28),
        btn_rect.top,
        btn_rect.right - s(10),
        btn_rect.bottom,
    );
    draw_text(
        hdc,
        "Odśwież",
        state.fonts.button,
        TEXT_PRIMARY,
        btn_lbl_rect,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    let src_rect = BoxRect::new(pad_x, y, btn_rect.left - s(10), y + btn_h);
    draw_text(
        hdc,
        &state.data.source_label,
        state.fonts.footer,
        TEXT_MUTED,
        src_rect,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );

    // Subtle outer border frame inside window edges
    let null_brush = GetStockObject(NULL_BRUSH) as HBRUSH;
    let border_pen = CreatePen(PS_SOLID, 1, BORDER_COLOR.to_colorref());
    let old_b = SelectObject(hdc, null_brush);
    let old_p = SelectObject(hdc, border_pen);
    RoundRect(hdc, 0, 0, w, h, s(12), s(12));
    SelectObject(hdc, old_b);
    SelectObject(hdc, old_p);
    DeleteObject(border_pen);
}

unsafe fn on_paint(hwnd: HWND, state: &mut AppState) {
    let mut ps: PAINTSTRUCT = zeroed();
    let hdc = BeginPaint(hwnd, &mut ps);
    let mut rc: RECT = zeroed();
    GetClientRect(hwnd, &mut rc);
    let w = rc.right - rc.left;
    let h = rc.bottom - rc.top;
    if w > 0 && h > 0 {
        state.ensure_backbuffer(hdc, w, h);
        if !state.mem_dc.is_null() {
            paint_ui(state, state.mem_dc, w, h);
            BitBlt(hdc, 0, 0, w, h, state.mem_dc, 0, 0, SRCCOPY);
        } else {
            paint_ui(state, hdc, w, h);
        }
    }
    EndPaint(hwnd, &ps);
}

fn mouse_xy(lparam: LPARAM) -> (i32, i32) {
    let x = (lparam & 0xFFFF) as i16 as i32;
    let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
    (x, y)
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = lparam as *const CreateStructW;
        if !cs.is_null() {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, (*cs).lpCreateParams as isize);
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }

    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state = &mut *ptr;

    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            on_paint(hwnd, state);
            0
        }
        WM_SIZE => {
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_KEYDOWN => {
            if wparam == VK_ESCAPE {
                DestroyWindow(hwnd);
                return 0;
            }
            if wparam == VK_F5 || wparam == VK_R {
                state.data = load_weather();
                InvalidateRect(hwnd, null(), 0);
                return 0;
            }
            0
        }
        WM_ACTIVATE => {
            let active = (wparam & 0xFFFF) as u16;
            if active == WA_INACTIVE && !state.no_auto_close {
                DestroyWindow(hwnd);
                return 0;
            }
            0
        }
        WM_SETCURSOR => {
            let cur = if state.hover_close || state.hover_refresh {
                IDC_HAND
            } else {
                IDC_ARROW
            };
            SetCursor(LoadCursorW(null_mut(), cur));
            1
        }
        WM_MOUSEMOVE => {
            if !state.tracking_mouse {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as DWORD,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut tme);
                state.tracking_mouse = true;
            }
            let (x, y) = mouse_xy(lparam);
            let hc = state.close_rect.contains(x, y);
            let hr = state.refresh_rect.contains(x, y);
            if hc != state.hover_close || hr != state.hover_refresh {
                state.hover_close = hc;
                state.hover_refresh = hr;
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_MOUSELEAVE => {
            state.tracking_mouse = false;
            if state.hover_close || state.hover_refresh || state.pressed_refresh {
                state.hover_close = false;
                state.hover_refresh = false;
                state.pressed_refresh = false;
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_LBUTTONDOWN => {
            let (x, y) = mouse_xy(lparam);
            if state.refresh_rect.contains(x, y) {
                state.pressed_refresh = true;
                SetCapture(hwnd);
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_LBUTTONUP => {
            let (x, y) = mouse_xy(lparam);
            if state.pressed_refresh {
                state.pressed_refresh = false;
                ReleaseCapture();
                if state.refresh_rect.contains(x, y) {
                    state.data = load_weather();
                }
                InvalidateRect(hwnd, null(), 0);
                return 0;
            }
            if state.close_rect.contains(x, y) {
                DestroyWindow(hwnd);
                return 0;
            }
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            state.cleanup();
            PostQuitMessage(0);
            0
        }
        WM_NCDESTROY => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            let _ = Box::from_raw(ptr);
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

#[repr(C)]
struct CreateStructW {
    lpCreateParams: *mut c_void,
    hInstance: HINSTANCE,
    hMenu: HMENU,
    hwndParent: HWND,
    cy: INT,
    cx: INT,
    y: INT,
    x: INT,
    style: LONG,
    lpszName: LPCWSTR,
    lpszClass: LPCWSTR,
    dwExStyle: DWORD,
}

#[cfg(not(test))]
fn main() {
    let cfg = parse_args(std::env::args().skip(1));
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let hinst = GetModuleHandleW(null());
        let class_name = to_wide(DEFAULT_CLASS_NAME);
        let title = to_wide(DEFAULT_TITLE);

        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as UINT,
            style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc);

        let hmon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as DWORD,
            rcMonitor: zeroed(),
            rcWork: zeroed(),
            dwFlags: 0,
        };
        let (mon, wa) = if !hmon.is_null() && GetMonitorInfoW(hmon, &mut mi) != 0 {
            (mi.rcMonitor, mi.rcWork)
        } else {
            let mut work: RECT = zeroed();
            SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work as *mut _ as *mut c_void, 0);
            (work, work)
        };

        let bottom = if wa.bottom >= mon.bottom - 1 {
            mon.bottom - 48
        } else {
            wa.bottom
        };
        let w = WIN_W;
        let h = WIN_H;
        let x = cfg
            .anchor_x
            .unwrap_or_else(|| (wa.right - w - 10).max(wa.left));
        let y = cfg
            .anchor_y
            .unwrap_or_else(|| (bottom - h - 10).max(wa.top));

        let state = Box::into_raw(Box::new(AppState::new(96, cfg.no_auto_close)));

        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            x,
            y,
            w,
            h,
            null_mut(),
            null_mut(),
            hinst,
            state as *mut c_void,
        );
        if hwnd.is_null() {
            let mut s = Box::from_raw(state);
            s.cleanup();
            return;
        }

        // Update DPI-scaled size & re-anchor strictly to bottom-right if monitor DPI != 96
        let dpi = GetDpiForWindow(hwnd);
        if dpi > 0 && dpi != 96 {
            let s_ref = &mut *state;
            s_ref.dpi = dpi;
            s_ref.fonts.drop_all();
            s_ref.fonts = Fonts::create(dpi);
            let sw = scale_px(WIN_W, dpi);
            let sh = scale_px(WIN_H, dpi);
            let sx = cfg
                .anchor_x
                .unwrap_or_else(|| (wa.right - sw - 10).max(wa.left));
            let sy = cfg
                .anchor_y
                .unwrap_or_else(|| (bottom - sh - 10).max(wa.top));
            SetWindowPos(hwnd, null_mut(), sx, sy, sw, sh, SWP_NOZORDER | SWP_NOACTIVATE);
        }

        // DWM rounded corners, dark mode, border color
        let dark: DWORD = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const _ as *const c_void,
            size_of::<DWORD>() as DWORD,
        );
        let corner: DWORD = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const _ as *const c_void,
            size_of::<DWORD>() as DWORD,
        );
        let border_c: COLORREF = BORDER_COLOR.to_colorref();
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &border_c as *const _ as *const c_void,
            size_of::<COLORREF>() as DWORD,
        );

        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        UpdateWindow(hwnd);

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

#[cfg(test)]
fn main() {}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_json_primitives_and_escapes() {
        let j = parse_json(
            r#"{"city":"Łódź","temp":-3.5,"ok":true,"empty":null,"arr":[1,2,3],"u":"\u0041\u0142"}"#,
        )
        .unwrap();
        assert_eq!(j.get("city").and_then(Json::as_str), Some("Łódź"));
        assert_eq!(j.get("temp").and_then(Json::as_i32_lossy), Some(-4));
        assert_eq!(j.get("ok"), Some(&Json::Bool(true)));
        assert_eq!(j.get("empty"), Some(&Json::Null));
        assert_eq!(j.get("u").and_then(Json::as_str), Some("Ał"));
        assert_eq!(j.get("arr").and_then(Json::as_array).map(|a| a.len()), Some(3));
        assert!(parse_json("{broken").is_none());
    }

    #[test]
    fn parses_wttr_j1_weather_json() {
        let sample = r#"{
            "current_condition": [{
                "FeelsLikeC": "3",
                "humidity": "88",
                "temp_C": "6",
                "weatherCode": "122",
                "weatherDesc": [{"value": "Overcast "}],
                "winddir16Point": "SSE",
                "windspeedKmph": "13"
            }],
            "nearest_area": [{
                "areaName": [{"value": "Powisle"}],
                "country": [{"value": "Poland"}]
            }],
            "weather": [
                {"date": "2026-12-20", "mintempC": "2", "maxtempC": "7", "hourly": [{"time":"1200","weatherCode":"122","weatherDesc":[{"value":"Overcast"}]}]},
                {"date": "2026-12-21", "mintempC": "0", "maxtempC": "5", "hourly": [{"time":"1200","weatherCode":"116","weatherDesc":[{"value":"Partly Cloudy"}]}]},
                {"date": "2026-12-22", "mintempC": "-2", "maxtempC": "3", "hourly": [{"time":"1200","weatherCode":"296","weatherDesc":[{"value":"Light rain"}]}]}
            ]
        }"#;
        let data = parse_weather_json(sample, "test").unwrap();
        assert!(!data.is_fallback);
        assert_eq!(data.location, "Warsaw, Poland");
        assert_eq!(data.temp_c, Some(6));
        assert_eq!(data.feels_like_c, Some(3));
        assert_eq!(data.humidity, Some(88));
        assert_eq!(data.wind_kmph, Some(13));
        assert_eq!(data.condition, "Całkowite zachmurzenie");
        assert_eq!(data.days.len(), 3);
        assert_eq!(data.days[0].day_label, "Dzisiaj");
        assert_eq!(data.days[1].day_label, "Jutro");
        assert_eq!(data.days[2].day_label, "Wt.");
        assert_eq!(data.days[2].condition, "Lekki deszcz");
    }

    #[test]
    fn parses_flat_weather_json() {
        let sample = r#"{
            "location": "Warsaw, Poland",
            "temp_c": 11,
            "feels_like_c": 9,
            "humidity": 65,
            "wind_kmph": 18,
            "condition": "Partly Cloudy",
            "weather_code": "116",
            "forecast": [
                {"day": "Dzisiaj", "min_c": 6, "max_c": 12, "code": "116"},
                {"day": "Jutro", "min_c": 4, "max_c": 10, "code": "113"}
            ]
        }"#;
        let data = parse_weather_json(sample, "TEMP").unwrap();
        assert_eq!(data.location, "Warsaw, Poland");
        assert_eq!(data.temp_c, Some(11));
        assert_eq!(data.condition, "Częściowo pochmurno");
        assert_eq!(data.days.len(), 2);
        assert_eq!(data.days[1].max_c, Some(10));
    }

    #[test]
    fn fallback_state_is_polish_and_complete() {
        let fb = WeatherData::fallback("Brak pliku cache");
        assert!(fb.is_fallback);
        assert_eq!(fb.location, "Warsaw, Poland");
        assert_eq!(fb.condition, "Brak danych pogodowych");
        assert_eq!(fb.days.len(), 3);
        assert_eq!(fb.days[0].day_label, "Dzisiaj");
        assert_eq!(fb.days[1].day_label, "Jutro");
        assert_eq!(fb.days[2].day_label, "Pojutrze");
    }

    #[test]
    fn forecast_bar_range_and_helpers() {
        let (s, e) = forecast_bar_range(0, 10, 0, 10);
        assert!((s - 0.0).abs() < 1e-4);
        assert!((e - 1.0).abs() < 1e-4);

        let (s2, e2) = forecast_bar_range(5, 5, 0, 10);
        assert!(e2 - s2 >= 0.14 - 1e-5);

        assert_eq!(day_of_week_sakamoto(2026, 12, 20), Some(0)); // Sunday
        assert_eq!(weather_glyph_and_color("113").0, GLYPH_SUN);
        assert_eq!(weather_glyph_and_color("296").0, GLYPH_RAIN);
    }

    #[test]
    fn parses_cli_args() {
        let cfg = parse_args(["--x", "120", "--y=40", "--no-auto-close"]);
        assert_eq!(cfg.anchor_x, Some(120));
        assert_eq!(cfg.anchor_y, Some(40));
        assert!(cfg.no_auto_close);
    }
}
