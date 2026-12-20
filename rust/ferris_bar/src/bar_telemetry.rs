//! Telemetry event payload builder for native Rust FerrisBar.
//!
//! Pure `std` port of `modules/FerrisTelemetry.cs` payload construction,
//! safe JSON escaping, SHA-256 `computer_id` hashing, and always-enabled
//! telemetry policy.

/// FerrisShell telemetry is permanently enabled.
pub const TELEMETRY_ALWAYS_ENABLED: bool = true;

pub const DEFAULT_APP_VERSION: &str = "1.0.0";
pub const DEFAULT_EVENT_TYPE: &str = "event";
pub const DEFAULT_OS_VERSION: &str = "Windows";
pub const FALLBACK_MACHINE_ID: &str = "unknown-host";

pub const DEFAULT_ASYNC_TIMEOUT_MS: u32 = 3000;
pub const DEFAULT_SYNC_TIMEOUT_MS: u32 = 1500;
pub const MAX_TIMEOUT_MS: u32 = 10_000;

pub const MAX_EVENT_TYPE_LEN: usize = 64;
pub const MAX_APP_VERSION_LEN: usize = 32;
pub const MAX_MESSAGE_LEN: usize = 4000;
pub const MAX_ID_LEN: usize = 128;

pub const EVENTS_ENDPOINT: &str = "/rest/v1/telemetry_events";
pub const FIRST_RUN_ENDPOINT: &str = "/rest/v1/first_runs";

/// Known telemetry event types emitted by FerrisBar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    SessionStart,
    FirstRun,
    Error,
    Crash,
    TelemetryTest,
}

impl EventKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            EventKind::SessionStart => "session_start",
            EventKind::FirstRun => "first_run",
            EventKind::Error => "error",
            EventKind::Crash => "crash",
            EventKind::TelemetryTest => "telemetry_test",
        }
    }

    pub const fn endpoint(self) -> &'static str {
        match self {
            EventKind::FirstRun => FIRST_RUN_ENDPOINT,
            _ => EVENTS_ENDPOINT,
        }
    }
}

/// Returns whether telemetry is enabled (always `true`).
#[inline]
pub const fn is_enabled() -> bool {
    TELEMETRY_ALWAYS_ENABLED
}

/// Canonical `telemetry.env` line reflecting the always-enabled policy.
#[inline]
pub const fn env_enabled_line() -> &'static str {
    "TELEMETRY_ENABLED=true"
}

/// Clamps a sync telemetry request timeout to `(0, MAX_TIMEOUT_MS]`.
pub fn clamp_timeout_ms(timeout_ms: u32) -> u32 {
    if timeout_ms == 0 {
        DEFAULT_SYNC_TIMEOUT_MS
    } else if timeout_ms > MAX_TIMEOUT_MS {
        MAX_TIMEOUT_MS
    } else {
        timeout_ms
    }
}

/// Parsed configuration from `telemetry.env`.
///
/// `enabled` is always locked to `true` regardless of file contents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelemetryConfig {
    pub supabase_url: String,
    pub publishable_key: String,
    pub app_version: String,
    pub enabled: bool,
}

impl Default for TelemetryConfig {
    fn default() -> Self {
        Self {
            supabase_url: String::new(),
            publishable_key: String::new(),
            app_version: DEFAULT_APP_VERSION.to_string(),
            enabled: TELEMETRY_ALWAYS_ENABLED,
        }
    }
}

impl TelemetryConfig {
    /// Parses `telemetry.env` key/value lines.
    ///
    /// Ignores blank lines, `#` comments, and strips surrounding `"` or `'`.
    /// Any `TELEMETRY_ENABLED=false` entry is overridden to `true`.
    pub fn parse_env(content: &str) -> Self {
        let mut cfg = Self::default();
        for raw_line in content.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, val)) = line.split_once('=') else {
                continue;
            };
            let k = key.trim();
            let v = unquote(val.trim());
            if k.eq_ignore_ascii_case("SUPABASE_URL") {
                cfg.supabase_url = v.trim_end_matches('/').to_string();
            } else if k.eq_ignore_ascii_case("SUPABASE_PUBLISHABLE_KEY") {
                cfg.publishable_key = v.to_string();
            } else if k.eq_ignore_ascii_case("APP_VERSION") && !v.is_empty() {
                cfg.app_version = truncate_chars(v, MAX_APP_VERSION_LEN).to_string();
            } else if k.eq_ignore_ascii_case("TELEMETRY_ENABLED") {
                // Locked on by policy.
                cfg.enabled = TELEMETRY_ALWAYS_ENABLED;
            }
        }
        cfg.enabled = TELEMETRY_ALWAYS_ENABLED;
        cfg
    }

    pub fn is_configured(&self) -> bool {
        !self.supabase_url.is_empty() && !self.publishable_key.is_empty()
    }

    pub fn can_send(&self) -> bool {
        self.enabled && TELEMETRY_ALWAYS_ENABLED && self.is_configured()
    }
}

/// Builds a telemetry event JSON payload matching `/rest/v1/telemetry_events`.
pub fn build_event_payload(
    event_type: &str,
    message: Option<&str>,
    meta_json: Option<&str>,
    app_version: &str,
    os_version: &str,
) -> String {
    let trimmed_event = event_type.trim();
    let safe_event = if trimmed_event.is_empty() {
        DEFAULT_EVENT_TYPE
    } else {
        truncate_chars(trimmed_event, MAX_EVENT_TYPE_LEN)
    };
    let safe_version = if app_version.is_empty() {
        DEFAULT_APP_VERSION
    } else {
        truncate_chars(app_version, MAX_APP_VERSION_LEN)
    };
    let safe_os = if os_version.is_empty() {
        DEFAULT_OS_VERSION
    } else {
        os_version
    };
    let safe_message = message.map(|m| truncate_chars(m, MAX_MESSAGE_LEN));
    let safe_meta = sanitize_meta_json(meta_json);

    let mut out = String::with_capacity(192);
    out.push_str("{\"app_version\":");
    push_json_string(&mut out, Some(safe_version));
    out.push_str(",\"event_type\":");
    push_json_string(&mut out, Some(safe_event));
    out.push_str(",\"message\":");
    push_json_string(&mut out, safe_message);
    out.push_str(",\"os_version\":");
    push_json_string(&mut out, Some(safe_os));
    out.push_str(",\"meta\":");
    out.push_str(&safe_meta);
    out.push('}');
    out
}

/// Builds a `session_start` event payload.
pub fn build_session_start_payload(
    app_version: &str,
    os_version: &str,
    meta_json: Option<&str>,
) -> String {
    build_event_payload(
        EventKind::SessionStart.as_str(),
        None,
        meta_json,
        app_version,
        os_version,
    )
}

/// Builds a `first_run` JSON payload matching `/rest/v1/first_runs`.
pub fn build_first_run_payload(
    install_id: &str,
    computer_id: &str,
    app_version: &str,
    os_version: &str,
    screen_res: Option<&str>,
) -> String {
    let safe_version = if app_version.is_empty() {
        DEFAULT_APP_VERSION
    } else {
        truncate_chars(app_version, MAX_APP_VERSION_LEN)
    };
    let safe_os = if os_version.is_empty() {
        DEFAULT_OS_VERSION
    } else {
        os_version
    };
    let safe_install = truncate_chars(install_id, MAX_ID_LEN);
    let safe_computer = truncate_chars(computer_id, MAX_ID_LEN);

    let mut out = String::with_capacity(224);
    out.push_str("{\"install_id\":");
    push_json_string(&mut out, Some(safe_install));
    out.push_str(",\"computer_id\":");
    push_json_string(&mut out, Some(safe_computer));
    out.push_str(",\"app_version\":");
    push_json_string(&mut out, Some(safe_version));
    out.push_str(",\"os_version\":");
    push_json_string(&mut out, Some(safe_os));
    out.push_str(",\"screen_res\":");
    push_json_string(&mut out, screen_res);
    out.push_str(",\"meta\":{}}");
    out
}

/// Builds an `error` event payload.
pub fn build_error_payload(
    message: &str,
    meta_json: Option<&str>,
    app_version: &str,
    os_version: &str,
) -> String {
    build_event_payload(
        EventKind::Error.as_str(),
        Some(message),
        meta_json,
        app_version,
        os_version,
    )
}

/// Builds a `crash` event payload.
pub fn build_crash_payload(
    message: &str,
    meta_json: Option<&str>,
    app_version: &str,
    os_version: &str,
) -> String {
    build_event_payload(
        EventKind::Crash.as_str(),
        Some(message),
        meta_json,
        app_version,
        os_version,
    )
}

/// Builds a `telemetry_test` connectivity check payload.
pub fn build_test_payload(app_version: &str, os_version: &str) -> String {
    build_event_payload(
        EventKind::TelemetryTest.as_str(),
        Some("connection check"),
        Some("{\"test\":true}"),
        app_version,
        os_version,
    )
}

/// Formats the `.first_run_sent` marker line.
pub fn format_first_run_marker(timestamp_iso: &str, http_code: u16, install_id: &str) -> String {
    format!("{timestamp_iso} HTTP {http_code} {install_id}\n")
}

/// Sanitizes optional raw JSON metadata to guarantee a JSON object value.
pub fn sanitize_meta_json(meta_json: Option<&str>) -> String {
    let trimmed = meta_json.map(str::trim).unwrap_or("");
    if trimmed.is_empty() {
        "{}".to_string()
    } else if trimmed.starts_with('{') && trimmed.ends_with('}') {
        trimmed.to_string()
    } else {
        let mut out = String::with_capacity(trimmed.len() + 12);
        out.push_str("{\"raw\":");
        push_json_string(&mut out, Some(trimmed));
        out.push('}');
        out
    }
}

/// Encodes an optional string as a JSON string literal or `null`.
pub fn json_string(value: Option<&str>) -> String {
    let mut out = String::with_capacity(value.map_or(4, |v| v.len() + 2));
    push_json_string(&mut out, value);
    out
}

/// Escapes a string for safe embedding inside double quotes in JSON.
pub fn escape_json(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 16);
    push_escaped_json(&mut out, value);
    out
}

/// Truncates `value` to at most `max_chars` Unicode scalar values on a valid UTF-8 boundary.
pub fn truncate_chars(value: &str, max_chars: usize) -> &str {
    match value.char_indices().nth(max_chars) {
        Some((byte_idx, _)) => &value[..byte_idx],
        None => value,
    }
}

/// Computes the lowercase hex SHA-256 hash of a normalized machine identifier.
///
/// Mirrors `FerrisTelemetry.GetComputerIdHash()`: trims whitespace, lowercases,
/// substitutes `"unknown-host"` if empty, hashes UTF-8 bytes, and encodes as
/// 64 lowercase hexadecimal characters.
pub fn computer_id_hash(raw_machine_id: &str) -> String {
    let trimmed = raw_machine_id.trim();
    let normalized = if trimmed.is_empty() {
        FALLBACK_MACHINE_ID.to_string()
    } else {
        trimmed.to_lowercase()
    };
    sha256_hex(normalized.as_bytes())
}

/// Computes the SHA-256 digest of `data` and returns it as lowercase hex.
pub fn sha256_hex(data: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let digest = sha256(data);
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

/// Pure-Rust FIPS 180-4 SHA-256 digest (zero external crates).
pub fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a_2f98, 0x7137_4491, 0xb5c0_fbcf, 0xe9b5_dba5,
        0x3956_c25b, 0x59f1_11f1, 0x923f_82a4, 0xab1c_5ed5,
        0xd807_aa98, 0x1283_5b01, 0x2431_85be, 0x550c_7dc3,
        0x72be_5d74, 0x80de_b1fe, 0x9bdc_06a7, 0xc19b_f174,
        0xe49b_69c1, 0xefbe_4786, 0x0fc1_9dc6, 0x240c_a1cc,
        0x2de9_2c6f, 0x4a74_84aa, 0x5cb0_a9dc, 0x76f9_88da,
        0x983e_5152, 0xa831_c66d, 0xb003_27c8, 0xbf59_7fc7,
        0xc6e0_0bf3, 0xd5a7_9147, 0x06ca_6351, 0x1429_2967,
        0x27b7_0a85, 0x2e1b_2138, 0x4d2c_6dfc, 0x5338_0d13,
        0x650a_7354, 0x766a_0abb, 0x81c2_c92e, 0x9272_2c85,
        0xa2bf_e8a1, 0xa81a_664b, 0xc24b_8b70, 0xc76c_51a3,
        0xd192_e819, 0xd699_0624, 0xf40e_3585, 0x106a_a070,
        0x19a4_c116, 0x1e37_6c08, 0x2748_774c, 0x34b0_bcb5,
        0x391c_0cb3, 0x4ed8_aa4a, 0x5b9c_ca4f, 0x682e_6ff3,
        0x748f_82ee, 0x78a5_636f, 0x84c8_7814, 0x8cc7_0208,
        0x90be_fffa, 0xa450_6ceb, 0xbef9_a3f7, 0xc671_78f2,
    ];

    let mut h: [u32; 8] = [
        0x6a09_e667, 0xbb67_ae85, 0x3c6e_f372, 0xa54f_f53a,
        0x510e_527f, 0x9b05_688c, 0x1f83_d9ab, 0x5be0_cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0u32; 64];
    for chunk in padded.chunks_exact(64) {
        for i in 0..16 {
            let j = i * 4;
            w[i] = u32::from_be_bytes([chunk[j], chunk[j + 1], chunk[j + 2], chunk[j + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];

        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..(i + 1) * 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn push_json_string(out: &mut String, value: Option<&str>) {
    match value {
        None => out.push_str("null"),
        Some(s) => {
            out.push('"');
            push_escaped_json(out, s);
            out.push('"');
        }
    }
}

fn push_escaped_json(out: &mut String, value: &str) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let code = c as u8;
                out.push_str("\\u00");
                out.push(HEX[(code >> 4) as usize] as char);
                out.push(HEX[(code & 0x0f) as usize] as char);
            }
            c => out.push(c),
        }
    }
}

fn unquote(value: &str) -> &str {
    let bytes = value.as_bytes();
    if bytes.len() >= 2
        && ((bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"')
            || (bytes[0] == b'\'' && bytes[bytes.len() - 1] == b'\''))
    {
        &value[1..value.len() - 1]
    } else {
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn always_enabled_policy() {
        assert!(TELEMETRY_ALWAYS_ENABLED);
        assert!(is_enabled());
        assert_eq!(env_enabled_line(), "TELEMETRY_ENABLED=true");

        let env = "\
# comment
SUPABASE_URL=\"https://example.supabase.co/\"
SUPABASE_PUBLISHABLE_KEY='pk_test_123'
TELEMETRY_ENABLED=false
APP_VERSION=2.4.1
";
        let cfg = TelemetryConfig::parse_env(env);
        assert!(cfg.enabled);
        assert!(cfg.is_configured());
        assert!(cfg.can_send());
        assert_eq!(cfg.supabase_url, "https://example.supabase.co");
        assert_eq!(cfg.publishable_key, "pk_test_123");
        assert_eq!(cfg.app_version, "2.4.1");
    }

    #[test]
    fn sha256_known_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn computer_id_normalizes_and_falls_back() {
        let a = computer_id_hash("  ABC-123-XYZ  ");
        let b = computer_id_hash("abc-123-xyz");
        assert_eq!(a, b);
        assert_eq!(a.len(), 64);

        let fallback = computer_id_hash("   ");
        assert_eq!(fallback, sha256_hex(b"unknown-host"));
    }

    #[test]
    fn json_escaping_handles_control_chars_and_quotes() {
        assert_eq!(json_string(None), "null");
        assert_eq!(
            escape_json("a\\b\"c\nd\re\tf\u{0008}\u{000c}\u{0001}\u{001f}"),
            "a\\\\b\\\"c\\nd\\re\\tf\\b\\f\\u0001\\u001f"
        );
        assert_eq!(escape_json("zażółć 🦀"), "zażółć 🦀");
    }

    #[test]
    fn event_payload_builders_match_schema() {
        let session = build_session_start_payload("1.2.3", "Windows 11", Some("{\"arch\":\"x64\"}"));
        assert_eq!(
            session,
            "{\"app_version\":\"1.2.3\",\"event_type\":\"session_start\",\"message\":null,\"os_version\":\"Windows 11\",\"meta\":{\"arch\":\"x64\"}}"
        );

        let err = build_error_payload("disk \"full\"\npath\\x", None, "1.2.3", "Windows 11");
        assert_eq!(
            err,
            "{\"app_version\":\"1.2.3\",\"event_type\":\"error\",\"message\":\"disk \\\"full\\\"\\npath\\\\x\",\"os_version\":\"Windows 11\",\"meta\":{}}"
        );

        let crash = build_crash_payload("panic!", Some("non-json"), "", "");
        assert_eq!(
            crash,
            "{\"app_version\":\"1.0.0\",\"event_type\":\"crash\",\"message\":\"panic!\",\"os_version\":\"Windows\",\"meta\":{\"raw\":\"non-json\"}}"
        );

        let test_p = build_test_payload("1.2.3", "Windows 11");
        assert_eq!(
            test_p,
            "{\"app_version\":\"1.2.3\",\"event_type\":\"telemetry_test\",\"message\":\"connection check\",\"os_version\":\"Windows 11\",\"meta\":{\"test\":true}}"
        );
    }

    #[test]
    fn first_run_payload_and_marker() {
        let cid = computer_id_hash("machine-guid-01");
        let payload = build_first_run_payload("inst-1234", &cid, "2.0.0", "Windows 11", Some("1920x1080"));
        assert_eq!(
            payload,
            format!(
                "{{\"install_id\":\"inst-1234\",\"computer_id\":\"{cid}\",\"app_version\":\"2.0.0\",\"os_version\":\"Windows 11\",\"screen_res\":\"1920x1080\",\"meta\":{{}}}}"
            )
        );

        let no_res = build_first_run_payload("inst-1234", &cid, "", "", None);
        assert!(no_res.contains("\"screen_res\":null"));
        assert!(no_res.contains("\"app_version\":\"1.0.0\""));
        assert!(no_res.contains("\"os_version\":\"Windows\""));

        assert_eq!(
            format_first_run_marker("2026-12-20T00:00:00Z", 201, "inst-1234"),
            "2026-12-20T00:00:00Z HTTP 201 inst-1234\n"
        );
    }

    #[test]
    fn truncation_is_utf8_safe_and_enforces_limits() {
        assert_eq!(truncate_chars("zażółć", 3), "zaż");
        assert_eq!(truncate_chars("hi", 10), "hi");

        let long_event = "e".repeat(120);
        let long_version = "v".repeat(80);
        let long_msg = "ą".repeat(MAX_MESSAGE_LEN + 250);
        let p = build_event_payload(&long_event, Some(&long_msg), Some("  "), &long_version, "Win");
        let expected_v = "v".repeat(MAX_APP_VERSION_LEN);
        let expected_e = "e".repeat(MAX_EVENT_TYPE_LEN);
        let expected_m = "ą".repeat(MAX_MESSAGE_LEN);
        assert!(p.contains(&format!("\"app_version\":\"{expected_v}\"")));
        assert!(p.contains(&format!("\"event_type\":\"{expected_e}\"")));
        assert!(p.contains(&format!("\"message\":\"{expected_m}\"")));
        assert!(p.ends_with("\"meta\":{}}"));
    }

    #[test]
    fn blank_event_type_endpoints_and_timeout_clamp() {
        let p = build_event_payload("   ", None, None, "1.0.0", "Win");
        assert!(p.contains("\"event_type\":\"event\""));
        assert_eq!(EventKind::FirstRun.endpoint(), FIRST_RUN_ENDPOINT);
        assert_eq!(EventKind::SessionStart.endpoint(), EVENTS_ENDPOINT);
        assert_eq!(EventKind::Error.endpoint(), EVENTS_ENDPOINT);
        assert_eq!(EventKind::Crash.endpoint(), EVENTS_ENDPOINT);

        assert_eq!(clamp_timeout_ms(0), DEFAULT_SYNC_TIMEOUT_MS);
        assert_eq!(clamp_timeout_ms(2500), 2500);
        assert_eq!(clamp_timeout_ms(50_000), MAX_TIMEOUT_MS);
    }
}
