//! Zero-dependency weather parsing, WMO mapping, and TTL cache logic.
//!
//! Ported from `modules/FerrisWeather.cs` with Open-Meteo JSON extraction
//! (`temperature_2m`, `weather_code`) and Polish WMO condition descriptions.

/// Default cache freshness window: 30 minutes (mirrors `RefreshIntervalMs` in `FerrisWeather.cs`).
pub const DEFAULT_TTL_SECS: u64 = 30 * 60;

/// Maps a WMO weather interpretation code (0..=99) to a Polish condition label.
pub fn wmo_to_polish(code: u32) -> &'static str {
    match code {
        0 => "Bezchmurnie",
        1 => "Przeważnie bezchmurnie",
        2 => "Częściowe zachmurzenie",
        3 => "Pochmurno",
        45 => "Mgła",
        48 => "Mgła osadzająca szadź",
        51 => "Lekka mżawka",
        53 => "Umiarkowana mżawka",
        55 => "Gęsta mżawka",
        56 | 57 => "Marznąca mżawka",
        61 => "Lekki deszcz",
        63 => "Umiarkowany deszcz",
        65 => "Silny deszcz",
        66 | 67 => "Marznący deszcz",
        71 => "Lekki śnieg",
        73 => "Umiarkowany śnieg",
        75 => "Silny śnieg",
        77 => "Ziarna śniegu",
        80..=82 => "Przelotny deszcz",
        85 | 86 => "Przelotny śnieg",
        95 => "Burza",
        96 | 99 => "Burza z gradem",
        _ => "Nieznana pogoda",
    }
}

/// Maps a WMO weather interpretation code (0..=99) to a display glyph.
pub fn wmo_to_glyph(code: u32) -> &'static str {
    match code {
        0 | 1 => "\u{2600}",
        2 => "\u{26C5}",
        3 => "\u{2601}",
        45 | 48 => "\u{1F32B}",
        51..=57 | 61..=67 | 80..=82 => "\u{1F327}",
        71..=77 | 85 | 86 => "\u{2744}",
        95 | 96 | 99 => "\u{26C8}",
        _ => "\u{2601}",
    }
}

/// Maps a legacy wttr.in weather code to a display glyph (exact port of `GlyphForCode`).
pub fn wttr_to_glyph(code: u32) -> &'static str {
    match code {
        113 => "\u{2600}",
        116 => "\u{26C5}",
        119 | 122 => "\u{2601}",
        143 | 248 | 260 => "\u{1F32B}",
        200 | 386 | 389 | 392 | 395 => "\u{26C8}",
        179 | 182 | 185 | 227 | 230 | 281 | 284 | 317 | 320 | 323 | 326 | 329 | 332 | 335 | 338
        | 350 | 362 | 365 | 368 | 371 | 374 | 377 => "\u{2744}",
        176 | 263 | 266 | 293 | 296 | 299 | 302 | 305 | 308 | 311 | 314 | 353 | 356 | 359 => {
            "\u{1F327}"
        }
        _ => "\u{2601}",
    }
}

/// Returns the JSON object slice `{ ... }` associated with `key`, if present.
fn extract_json_object<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let bytes = json.as_bytes();
    let key_bytes = key.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'"' {
            let start = i + 1;
            let end = find_string_end(bytes, start)?;
            if &bytes[start..end] == key_bytes {
                let mut pos = skip_ws(bytes, end + 1);
                if pos < bytes.len() && bytes[pos] == b':' {
                    pos = skip_ws(bytes, pos + 1);
                    if pos < bytes.len() && bytes[pos] == b'{' {
                        let close = find_matching_brace(bytes, pos)?;
                        return Some(&json[pos..=close]);
                    }
                }
            }
            i = end + 1;
        } else {
            i += 1;
        }
    }
    None
}

/// Extracts a finite JSON numeric value for `key`.
///
/// Skips string values (such as Open-Meteo's `"current_units": {"temperature_2m": "°C"}`),
/// ignores partial key name matches, and rejects non-finite or malformed numbers.
pub fn extract_json_f64(json: &str, key: &str) -> Option<f64> {
    let bytes = json.as_bytes();
    let key_bytes = key.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'"' {
            let start = i + 1;
            let end = find_string_end(bytes, start)?;
            let is_match = &bytes[start..end] == key_bytes;
            i = end + 1;
            if is_match {
                let mut pos = skip_ws(bytes, i);
                if pos < bytes.len() && bytes[pos] == b':' {
                    pos = skip_ws(bytes, pos + 1);
                    if let Some((val, next)) = parse_json_number(json, pos) {
                        if val.is_finite() {
                            return Some(val);
                        }
                        i = next;
                    }
                }
            }
        } else {
            i += 1;
        }
    }
    None
}

/// Extracts a non-negative integer value for `key` from JSON.
pub fn extract_json_u32(json: &str, key: &str) -> Option<u32> {
    let val = extract_json_f64(json, key)?;
    if val >= 0.0 && val <= u32::MAX as f64 && val.fract() == 0.0 {
        Some(val as u32)
    } else {
        None
    }
}

fn skip_ws(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() && matches!(bytes[i], b' ' | b'\t' | b'\r' | b'\n') {
        i += 1;
    }
    i
}

fn find_string_end(bytes: &[u8], mut i: usize) -> Option<usize> {
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'"' => return Some(i),
            _ => i += 1,
        }
    }
    None
}

fn find_matching_brace(bytes: &[u8], open_idx: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut i = open_idx;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => {
                i = find_string_end(bytes, i + 1)? + 1;
                continue;
            }
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn parse_json_number(json: &str, start: usize) -> Option<(f64, usize)> {
    let bytes = json.as_bytes();
    let mut i = start;
    if i >= bytes.len() {
        return None;
    }
    if bytes[i] == b'-' {
        i += 1;
    }
    let digits_start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == digits_start {
        return None;
    }
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        let frac_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == frac_start {
            return None;
        }
    }
    if i < bytes.len() && matches!(bytes[i], b'e' | b'E') {
        i += 1;
        if i < bytes.len() && matches!(bytes[i], b'+' | b'-') {
            i += 1;
        }
        let exp_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == exp_start {
            return None;
        }
    }
    // Reject trailing alphanumeric tokens like "12abc".
    if i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
        return None;
    }
    let val = json[start..i].parse::<f64>().ok()?;
    Some((val, i))
}

/// Parsed current weather snapshot from an Open-Meteo response.
#[derive(Debug, Clone, PartialEq)]
pub struct WeatherReading {
    pub temp_c: f64,
    pub weather_code: u32,
    pub condition_pl: &'static str,
    pub glyph: &'static str,
}

impl WeatherReading {
    /// Constructs a reading with derived Polish description and glyph.
    pub fn new(temp_c: f64, weather_code: u32) -> Self {
        Self {
            temp_c,
            weather_code,
            condition_pl: wmo_to_polish(weather_code),
            glyph: wmo_to_glyph(weather_code),
        }
    }

    /// Formats a compact status bar summary such as `☁ 12°C`.
    pub fn summary(&self) -> String {
        format!("{} {:.0}\u{00B0}C", self.glyph, self.temp_c)
    }
}

/// Parses `temperature_2m` and `weather_code` from an Open-Meteo JSON payload.
///
/// Prefers the nested `"current"` object when present so `"hourly"` or
/// `"current_units"` fields do not interfere.
pub fn extract_open_meteo_current(json: &str) -> Option<WeatherReading> {
    let scope = extract_json_object(json, "current").unwrap_or(json);
    let temp_c = extract_json_f64(scope, "temperature_2m")?;
    let weather_code = extract_json_u32(scope, "weather_code")?;
    Some(WeatherReading::new(temp_c, weather_code))
}

/// In-memory TTL cache for the latest weather reading.
#[derive(Debug, Clone)]
pub struct WeatherCache {
    reading: Option<WeatherReading>,
    fetched_at_secs: Option<u64>,
    ttl_secs: u64,
}

impl WeatherCache {
    /// Creates an empty cache with a custom TTL in seconds.
    pub fn new(ttl_secs: u64) -> Self {
        Self {
            reading: None,
            fetched_at_secs: None,
            ttl_secs,
        }
    }

    /// Creates an empty cache using [`DEFAULT_TTL_SECS`] (30 minutes).
    pub fn default_ttl() -> Self {
        Self::new(DEFAULT_TTL_SECS)
    }

    /// Returns the configured TTL in seconds.
    pub fn ttl_secs(&self) -> u64 {
        self.ttl_secs
    }

    /// Returns the cached reading, if any.
    pub fn reading(&self) -> Option<&WeatherReading> {
        self.reading.as_ref()
    }

    /// Returns `true` if a reading is cached and its age is strictly less than `ttl_secs`.
    ///
    /// A clock rollback (`now_secs < fetched_at_secs`) is treated as stale.
    pub fn is_fresh(&self, now_secs: u64) -> bool {
        if self.reading.is_none() {
            return false;
        }
        match self.fetched_at_secs.and_then(|ts| now_secs.checked_sub(ts)) {
            Some(age) => age < self.ttl_secs,
            None => false,
        }
    }

    /// Returns `true` if the cache is empty or past its TTL.
    pub fn is_expired(&self, now_secs: u64) -> bool {
        !self.is_fresh(now_secs)
    }

    /// Stores a new reading stamped at `now_secs`.
    pub fn update(&mut self, reading: WeatherReading, now_secs: u64) {
        self.reading = Some(reading);
        self.fetched_at_secs = Some(now_secs);
    }

    /// Parses an Open-Meteo JSON response and updates the cache if valid.
    pub fn update_from_open_meteo(&mut self, json: &str, now_secs: u64) -> Option<&WeatherReading> {
        let reading = extract_open_meteo_current(json)?;
        self.update(reading, now_secs);
        self.reading.as_ref()
    }

    /// Formats the cached reading summary, if available.
    pub fn summary(&self) -> Option<String> {
        self.reading.as_ref().map(WeatherReading::summary)
    }

    /// Clears the cached reading and timestamp.
    pub fn clear(&mut self) {
        self.reading = None;
        self.fetched_at_secs = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wmo_polish_labels() {
        assert_eq!(wmo_to_polish(0), "Bezchmurnie");
        assert_eq!(wmo_to_polish(2), "Częściowe zachmurzenie");
        assert_eq!(wmo_to_polish(3), "Pochmurno");
        assert_eq!(wmo_to_polish(45), "Mgła");
        assert_eq!(wmo_to_polish(53), "Umiarkowana mżawka");
        assert_eq!(wmo_to_polish(61), "Lekki deszcz");
        assert_eq!(wmo_to_polish(65), "Silny deszcz");
        assert_eq!(wmo_to_polish(73), "Umiarkowany śnieg");
        assert_eq!(wmo_to_polish(80), "Przelotny deszcz");
        assert_eq!(wmo_to_polish(95), "Burza");
        assert_eq!(wmo_to_polish(99), "Burza z gradem");
        assert_eq!(wmo_to_polish(999), "Nieznana pogoda");
    }

    #[test]
    fn wmo_and_wttr_glyphs() {
        assert_eq!(wmo_to_glyph(0), "\u{2600}");
        assert_eq!(wmo_to_glyph(2), "\u{26C5}");
        assert_eq!(wmo_to_glyph(3), "\u{2601}");
        assert_eq!(wmo_to_glyph(48), "\u{1F32B}");
        assert_eq!(wmo_to_glyph(63), "\u{1F327}");
        assert_eq!(wmo_to_glyph(75), "\u{2744}");
        assert_eq!(wmo_to_glyph(95), "\u{26C8}");
        assert_eq!(wmo_to_glyph(404), "\u{2601}");

        assert_eq!(wttr_to_glyph(113), "\u{2600}");
        assert_eq!(wttr_to_glyph(116), "\u{26C5}");
        assert_eq!(wttr_to_glyph(119), "\u{2601}");
        assert_eq!(wttr_to_glyph(248), "\u{1F32B}");
        assert_eq!(wttr_to_glyph(296), "\u{1F327}");
        assert_eq!(wttr_to_glyph(332), "\u{2744}");
        assert_eq!(wttr_to_glyph(389), "\u{26C8}");
        assert_eq!(wttr_to_glyph(999), "\u{2601}");
    }

    #[test]
    fn extract_json_f64_edge_cases() {
        let sample = r#"{
            "current_units": {"temperature_2m": "°C", "weather_code": "wmo code"},
            "apparent_temperature_2m": 99.9,
            "temperature_2m": -4.5,
            "weather_code": 71,
            "sci": 1.5e2,
            "null_val": null
        }"#;
        assert_eq!(extract_json_f64(sample, "temperature_2m"), Some(-4.5));
        assert_eq!(extract_json_u32(sample, "weather_code"), Some(71));
        assert_eq!(extract_json_f64(sample, "sci"), Some(150.0));
        assert_eq!(extract_json_f64(sample, "null_val"), None);
        assert_eq!(extract_json_f64(sample, "missing"), None);
        assert_eq!(extract_json_f64(r#"{"x": 12abc}"#, "x"), None);
        assert_eq!(extract_json_f64(r#"{"x": 1.}"#, "x"), None);
        assert_eq!(extract_json_f64(r#"{"x": 1e+}"#, "x"), None);
        assert_eq!(extract_json_f64(r#"{"note": "temperature_2m: 99"}"#, "temperature_2m"), None);
    }

    #[test]
    fn extract_open_meteo_prefers_current_object() {
        let payload = r#"{
            "latitude": 52.23,
            "current_units": {
                "time": "iso8601",
                "temperature_2m": "°C",
                "weather_code": "wmo code"
            },
            "current": {
                "time": "2026-12-19T23:00",
                "temperature_2m": 11.4,
                "weather_code": 61
            },
            "hourly": {
                "temperature_2m": [1.0, 2.0]
            }
        }"#;
        let reading = extract_open_meteo_current(payload).expect("valid open-meteo payload");
        assert_eq!(reading.temp_c, 11.4);
        assert_eq!(reading.weather_code, 61);
        assert_eq!(reading.condition_pl, "Lekki deszcz");
        assert_eq!(reading.glyph, "\u{1F327}");
        assert_eq!(reading.summary(), "\u{1F327} 11\u{00B0}C");
    }

    #[test]
    fn cache_ttl_freshness_lifecycle() {
        let mut cache = WeatherCache::default_ttl();
        assert_eq!(cache.ttl_secs(), 1800);
        assert!(!cache.is_fresh(1000));
        assert!(cache.is_expired(1000));
        assert_eq!(cache.summary(), None);

        let payload = r#"{"current":{"temperature_2m":18.6,"weather_code":0}}"#;
        let updated = cache.update_from_open_meteo(payload, 1000);
        assert!(updated.is_some());
        assert!(cache.is_fresh(1000));
        assert!(cache.is_fresh(2799));
        assert!(!cache.is_fresh(2800));
        assert!(cache.is_expired(2800));
        // Clock rollback treated as stale.
        assert!(!cache.is_fresh(999));
        assert_eq!(cache.summary().as_deref(), Some("\u{2600} 19\u{00B0}C"));

        // Invalid payload leaves existing cached reading intact.
        assert!(cache.update_from_open_meteo(r#"{"bad":true}"#, 3000).is_none());
        assert_eq!(cache.reading().map(|r| r.weather_code), Some(0));

        cache.clear();
        assert!(cache.reading().is_none());
        assert!(!cache.is_fresh(1000));
    }
}
