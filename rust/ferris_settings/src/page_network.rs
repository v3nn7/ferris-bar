//! Network card helpers for FerrisShell Settings (zero external crates, std only).

/// Latency quality bucket derived from ICMP ping round-trip time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PingQuality {
    /// RTT strictly below 25 ms.
    Good,
    /// RTT between 25 ms and 79 ms inclusive.
    Fair,
    /// RTT of 80 ms or higher.
    Poor,
    /// No reply / unreachable.
    Offline,
}

impl PingQuality {
    /// Returns `true` when the host responded to ping.
    pub const fn is_online(self) -> bool {
        !matches!(self, Self::Offline)
    }

    /// Polish UI label for the quality state.
    pub const fn label_pl(self) -> &'static str {
        match self {
            Self::Good => "Dobra",
            Self::Fair => "Średnia",
            Self::Poor => "Słaba",
            Self::Offline => "Brak połączenia",
        }
    }

    /// English UI label for the quality state.
    pub const fn label_en(self) -> &'static str {
        match self {
            Self::Good => "Good",
            Self::Fair => "Fair",
            Self::Poor => "Poor",
            Self::Offline => "Offline",
        }
    }
}

/// Classifies an optional ping RTT (in milliseconds) into a [`PingQuality`].
///
/// - `None` -> [`PingQuality::Offline`]
/// - `< 25` -> [`PingQuality::Good`]
/// - `25..=79` -> [`PingQuality::Fair`]
/// - `>= 80` -> [`PingQuality::Poor`]
pub const fn classify_ping(ms: Option<u32>) -> PingQuality {
    match ms {
        None => PingQuality::Offline,
        Some(v) if v < 25 => PingQuality::Good,
        Some(v) if v < 80 => PingQuality::Fair,
        Some(_) => PingQuality::Poor,
    }
}

/// Formats a link speed given in bits per second using decimal SI units.
///
/// Whole values drop the trailing `.0` (e.g. `1_000_000_000` -> `"1 Gbps"`,
/// `100_000_000` -> `"100 Mbps"`, `2_500_000_000` -> `"2.5 Gbps"`).
pub fn format_link_speed(bps: u64) -> String {
    const KBPS: u64 = 1_000;
    const MBPS: u64 = 1_000_000;
    const GBPS: u64 = 1_000_000_000;

    if bps >= GBPS {
        format_scaled(bps, GBPS, "Gbps")
    } else if bps >= MBPS {
        format_scaled(bps, MBPS, "Mbps")
    } else if bps >= KBPS {
        format_scaled(bps, KBPS, "Kbps")
    } else {
        format!("{bps} bps")
    }
}

fn format_scaled(value: u64, unit: u64, suffix: &str) -> String {
    let whole = value / unit;
    let tenths = ((value % unit) * 10 + unit / 2) / unit;
    let (w, t) = if tenths >= 10 {
        (whole + 1, 0)
    } else {
        (whole, tenths)
    };
    if t == 0 {
        format!("{w} {suffix}")
    } else {
        format!("{w}.{t} {suffix}")
    }
}

/// Parses a round-trip time (in milliseconds) from Windows `ping.exe` output.
///
/// Supports both Polish and English output formats, including:
/// - `czas=12ms`, `czas = 12 ms`, `czas<1ms`
/// - `time=12ms`, `time = 12 ms`, `time<1ms`
/// - Fallback summary tokens: `Średni = 12ms`, `Sredni = 12ms`, `Average = 12ms`
///
/// Sub-millisecond values (`<1ms`) return `Some(0)`. Returns `None` if no valid
/// timing token is present (e.g. timeouts or unreachable hosts).
pub fn parse_ping_ms(output: &str) -> Option<u32> {
    if let Some(ms) = find_first_token_ms(output, &["czas", "time"]) {
        return Some(ms);
    }
    find_first_token_ms(output, &["średni", "sredni", "average"])
}

fn find_first_token_ms(output: &str, keys: &[&str]) -> Option<u32> {
    let lower = output.to_lowercase();
    for key in keys {
        let mut search_from = 0usize;
        while let Some(rel) = lower[search_from..].find(key) {
            let start = search_from + rel;
            let end = start + key.len();
            search_from = end;

            // Require a word boundary before the key so e.g. "uptime=12ms" won't match "time".
            if start > 0 {
                if let Some(prev) = lower[..start].chars().next_back() {
                    if prev.is_alphanumeric() || prev == '_' {
                        continue;
                    }
                }
            }

            if let Some(ms) = parse_after_key(&lower[end..]) {
                return Some(ms);
            }
        }
    }
    None
}

fn parse_after_key(rest: &str) -> Option<u32> {
    let s = rest.trim_start_matches(|c: char| c == ' ' || c == '\t');
    let (is_lt, after_op) = if let Some(r) = s.strip_prefix('=') {
        (false, r)
    } else if let Some(r) = s.strip_prefix('<') {
        (true, r)
    } else {
        return None;
    };

    let after_op = after_op.trim_start_matches(|c: char| c == ' ' || c == '\t');
    let digit_len = after_op.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digit_len == 0 {
        return None;
    }

    let val: u32 = after_op[..digit_len].parse().ok()?;
    let after_num = after_op[digit_len..].trim_start_matches(|c: char| c == ' ' || c == '\t');
    if !after_num.starts_with("ms") {
        return None;
    }

    // Reject trailing letters attached to "ms" (e.g. "msfoo").
    if let Some(next) = after_num["ms".len()..].chars().next() {
        if next.is_alphabetic() {
            return None;
        }
    }

    if is_lt && val <= 1 {
        Some(0)
    } else {
        Some(val)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_ping_thresholds() {
        assert_eq!(classify_ping(None), PingQuality::Offline);
        assert_eq!(classify_ping(Some(0)), PingQuality::Good);
        assert_eq!(classify_ping(Some(24)), PingQuality::Good);
        assert_eq!(classify_ping(Some(25)), PingQuality::Fair);
        assert_eq!(classify_ping(Some(79)), PingQuality::Fair);
        assert_eq!(classify_ping(Some(80)), PingQuality::Poor);
        assert_eq!(classify_ping(Some(500)), PingQuality::Poor);
    }

    #[test]
    fn ping_quality_helpers() {
        assert!(PingQuality::Good.is_online());
        assert!(PingQuality::Fair.is_online());
        assert!(PingQuality::Poor.is_online());
        assert!(!PingQuality::Offline.is_online());
        assert_eq!(PingQuality::Good.label_pl(), "Dobra");
        assert_eq!(PingQuality::Offline.label_en(), "Offline");
    }

    #[test]
    fn format_link_speed_units() {
        assert_eq!(format_link_speed(0), "0 bps");
        assert_eq!(format_link_speed(512), "512 bps");
        assert_eq!(format_link_speed(1_000), "1 Kbps");
        assert_eq!(format_link_speed(1_500), "1.5 Kbps");
        assert_eq!(format_link_speed(100_000_000), "100 Mbps");
        assert_eq!(format_link_speed(866_700_000), "866.7 Mbps");
        assert_eq!(format_link_speed(999_999_999), "1000 Mbps");
        assert_eq!(format_link_speed(1_000_000_000), "1 Gbps");
        assert_eq!(format_link_speed(2_500_000_000), "2.5 Gbps");
        assert_eq!(format_link_speed(10_000_000_000), "10 Gbps");
    }

    #[test]
    fn parse_ping_polish_and_english_replies() {
        let pl = "Odpowiedź z 1.1.1.1: bajtów=32 czas=12ms TTL=57";
        assert_eq!(parse_ping_ms(pl), Some(12));

        let en = "Reply from 8.8.8.8: bytes=32 time=34ms TTL=118";
        assert_eq!(parse_ping_ms(en), Some(34));

        let pl_lt = "Odpowiedź z 127.0.0.1: bajtów=32 czas<1ms TTL=128";
        assert_eq!(parse_ping_ms(pl_lt), Some(0));

        let en_lt = "Reply from 192.168.1.1: bytes=32 time<1ms TTL=64";
        assert_eq!(parse_ping_ms(en_lt), Some(0));

        let spaced = "Reply from 1.1.1.1: bytes=32 TIME = 85 ms TTL=57";
        assert_eq!(parse_ping_ms(spaced), Some(85));
    }

    #[test]
    fn parse_ping_summary_and_offline() {
        let en_summary = "Minimum = 10ms, Maximum = 20ms, Average = 15ms";
        assert_eq!(parse_ping_ms(en_summary), Some(15));

        let pl_summary = "Minimum = 10 ms, Maksimum = 20 ms, Średni = 14 ms";
        assert_eq!(parse_ping_ms(pl_summary), Some(14));

        let timeout_en = "Request timed out.";
        assert_eq!(parse_ping_ms(timeout_en), None);

        let timeout_pl = "Upłynął limit czasu żądania.";
        assert_eq!(parse_ping_ms(timeout_pl), None);

        let false_positive = "uptime=99ms timeout=5000ms";
        assert_eq!(parse_ping_ms(false_positive), None);
    }

    #[test]
    fn parse_ping_end_to_end_classify() {
        let good = "Odpowiedź z 1.1.1.1: bajtów=32 czas=18ms TTL=57";
        assert_eq!(classify_ping(parse_ping_ms(good)), PingQuality::Good);

        let fair = "Reply from 8.8.8.8: bytes=32 time=45ms TTL=118";
        assert_eq!(classify_ping(parse_ping_ms(fair)), PingQuality::Fair);

        let poor = "Reply from 8.8.8.8: bytes=32 time=120ms TTL=118";
        assert_eq!(classify_ping(parse_ping_ms(poor)), PingQuality::Poor);

        let offline = "Destination host unreachable.";
        assert_eq!(classify_ping(parse_ping_ms(offline)), PingQuality::Offline);
    }
}
