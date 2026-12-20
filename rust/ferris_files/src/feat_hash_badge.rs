//! Pure CRC32 and FNV-1a 64-bit checksum formatter and compare-hash verifier
//! for the file properties dialog.
//!
//! Uses only the Rust standard library (`std`) and edition 2021.

use std::fmt;
use std::io::{self, Read};

/// IEEE 802.3 reflected CRC32 polynomial.
const CRC32_POLY: u32 = 0xEDB8_8320;

/// Standard FNV-1a 64-bit offset basis.
pub const FNV1A64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;

/// Standard FNV-1a 64-bit prime.
pub const FNV1A64_PRIME: u64 = 0x0000_0100_0000_01b3;

/// Compile-time generated 256-entry IEEE CRC32 lookup table.
const CRC32_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut crc = i as u32;
        let mut bit = 0;
        while bit < 8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ CRC32_POLY;
            } else {
                crc >>= 1;
            }
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
};

/// Streaming IEEE 802.3 CRC32 hasher.
#[derive(Clone, Debug)]
pub struct Crc32 {
    state: u32,
}

impl Default for Crc32 {
    fn default() -> Self {
        Self::new()
    }
}

impl Crc32 {
    /// Creates a new CRC32 hasher initialized to the standard seed.
    pub const fn new() -> Self {
        Self { state: 0xFFFF_FFFF }
    }

    /// Feeds bytes into the running CRC32 state.
    pub fn update(&mut self, bytes: &[u8]) {
        let mut crc = self.state;
        for &b in bytes {
            let idx = ((crc ^ (b as u32)) & 0xFF) as usize;
            crc = (crc >> 8) ^ CRC32_TABLE[idx];
        }
        self.state = crc;
    }

    /// Returns the finalized CRC32 checksum without consuming the hasher.
    pub const fn finalize(&self) -> u32 {
        !self.state
    }

    /// Resets the hasher back to its initial state.
    pub fn reset(&mut self) {
        self.state = 0xFFFF_FFFF;
    }
}

/// Computes the IEEE 802.3 CRC32 checksum of `bytes`.
pub fn crc32(bytes: &[u8]) -> u32 {
    let mut h = Crc32::new();
    h.update(bytes);
    h.finalize()
}

/// Streaming FNV-1a 64-bit hasher.
#[derive(Clone, Debug)]
pub struct Fnv1a64 {
    state: u64,
}

impl Default for Fnv1a64 {
    fn default() -> Self {
        Self::new()
    }
}

impl Fnv1a64 {
    /// Creates a new FNV-1a 64-bit hasher initialized to the offset basis.
    pub const fn new() -> Self {
        Self {
            state: FNV1A64_OFFSET_BASIS,
        }
    }

    /// Feeds bytes into the running FNV-1a 64-bit state.
    pub fn update(&mut self, bytes: &[u8]) {
        let mut h = self.state;
        for &b in bytes {
            h ^= b as u64;
            h = h.wrapping_mul(FNV1A64_PRIME);
        }
        self.state = h;
    }

    /// Returns the finalized FNV-1a 64-bit hash without consuming the hasher.
    pub const fn finalize(&self) -> u64 {
        self.state
    }

    /// Resets the hasher back to the offset basis.
    pub fn reset(&mut self) {
        self.state = FNV1A64_OFFSET_BASIS;
    }
}

/// Computes the FNV-1a 64-bit hash of `bytes`.
pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut h = Fnv1a64::new();
    h.update(bytes);
    h.finalize()
}

/// Supported checksum algorithms for the file properties hash badge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HashKind {
    Crc32,
    Fnv1a64,
}

impl HashKind {
    /// Human-readable short label for UI badges.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Crc32 => "CRC32",
            Self::Fnv1a64 => "FNV-1a 64",
        }
    }

    /// Expected length of the canonical hexadecimal digest.
    pub const fn hex_len(self) -> usize {
        match self {
            Self::Crc32 => 8,
            Self::Fnv1a64 => 16,
        }
    }

    /// Computes this algorithm's digest value widened to `u64`.
    pub fn compute(self, bytes: &[u8]) -> u64 {
        match self {
            Self::Crc32 => crc32(bytes) as u64,
            Self::Fnv1a64 => fnv1a_64(bytes),
        }
    }

    /// Formats a digest value as zero-padded lowercase hex for this algorithm.
    pub fn format_hex(self, value: u64) -> String {
        match self {
            Self::Crc32 => format_crc32_hex(value as u32),
            Self::Fnv1a64 => format_fnv1a64_hex(value),
        }
    }
}

impl fmt::Display for HashKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Combined CRC32 and FNV-1a 64-bit digest for a single file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HashDigest {
    pub crc32: u32,
    pub fnv1a64: u64,
    pub bytes_read: u64,
}

impl HashDigest {
    /// Computes both checksums over an in-memory byte slice.
    pub fn from_bytes(bytes: &[u8]) -> Self {
        Self {
            crc32: crc32(bytes),
            fnv1a64: fnv1a_64(bytes),
            bytes_read: bytes.len() as u64,
        }
    }

    /// Streams data from `reader` and computes both checksums in a single pass.
    pub fn from_reader<R: Read>(mut reader: R) -> io::Result<Self> {
        let mut crc = Crc32::new();
        let mut fnv = Fnv1a64::new();
        let mut buf = [0u8; 8192];
        let mut total = 0u64;
        loop {
            let n = reader.read(&mut buf)?;
            if n == 0 {
                break;
            }
            let chunk = &buf[..n];
            crc.update(chunk);
            fnv.update(chunk);
            total += n as u64;
        }
        Ok(Self {
            crc32: crc.finalize(),
            fnv1a64: fnv.finalize(),
            bytes_read: total,
        })
    }

    /// Zero-padded lowercase 8-character CRC32 hex string.
    pub fn crc32_hex(&self) -> String {
        format_crc32_hex(self.crc32)
    }

    /// Zero-padded uppercase 8-character CRC32 hex string.
    pub fn crc32_hex_upper(&self) -> String {
        format!("{:08X}", self.crc32)
    }

    /// Zero-padded lowercase 16-character FNV-1a 64-bit hex string.
    pub fn fnv1a64_hex(&self) -> String {
        format_fnv1a64_hex(self.fnv1a64)
    }

    /// Zero-padded uppercase 16-character FNV-1a 64-bit hex string.
    pub fn fnv1a64_hex_upper(&self) -> String {
        format!("{:016X}", self.fnv1a64)
    }

    /// Formats a compact two-checksum badge string for the properties dialog.
    pub fn format_badge(&self, uppercase: bool) -> String {
        format_hash_badge(self.crc32, self.fnv1a64, uppercase)
    }
}

/// Formats a CRC32 value as zero-padded lowercase hex (8 chars).
pub fn format_crc32_hex(value: u32) -> String {
    format!("{value:08x}")
}

/// Formats an FNV-1a 64-bit value as zero-padded lowercase hex (16 chars).
pub fn format_fnv1a64_hex(value: u64) -> String {
    format!("{value:016x}")
}

/// Groups a hex string into space-separated chunks of `group_size` characters
/// for improved readability inside properties dialogs.
pub fn format_grouped_hex(hex: &str, group_size: usize) -> String {
    if group_size == 0 || hex.is_empty() {
        return hex.to_string();
    }
    let mut out = String::with_capacity(hex.len() + hex.len() / group_size);
    for (i, ch) in hex.chars().enumerate() {
        if i > 0 && i % group_size == 0 {
            out.push(' ');
        }
        out.push(ch);
    }
    out
}

/// Formats a single-line badge label combining CRC32 and FNV-1a 64-bit digests.
pub fn format_hash_badge(crc: u32, fnv: u64, uppercase: bool) -> String {
    if uppercase {
        format!("CRC32: {crc:08X} | FNV-1a 64: {fnv:016X}")
    } else {
        format!("CRC32: {crc:08x} | FNV-1a 64: {fnv:016x}")
    }
}

/// Error returned when a user-supplied checksum string cannot be parsed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HashVerifyError {
    /// Input contained a non-hexadecimal character.
    InvalidHexChar(char),
    /// Normalized hex string did not match the expected digest length.
    WrongLength { expected: usize, found: usize },
    /// Auto-detection could not match length to CRC32 (8) or FNV-1a 64-bit (16).
    UnknownLength { found: usize },
}

impl fmt::Display for HashVerifyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidHexChar(ch) => write!(f, "invalid hexadecimal character '{ch}'"),
            Self::WrongLength { expected, found } => {
                write!(f, "expected {expected} hex chars, found {found}")
            }
            Self::UnknownLength { found } => {
                write!(f, "expected 8 (CRC32) or 16 (FNV-1a 64) hex chars, found {found}")
            }
        }
    }
}

impl std::error::Error for HashVerifyError {}

/// Outcome of comparing a user-entered hash string against a computed digest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CompareResult {
    /// Input string was empty or whitespace-only.
    Empty,
    /// Normalized input matched the computed digest.
    Match,
    /// Input was valid hex of the expected length, but differed from actual.
    Mismatch { expected: String, actual: String },
    /// Input could not be parsed as a valid hash string.
    InvalidFormat(HashVerifyError),
}

/// High-level UI badge state for the properties dialog compare-hash row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadgeStatus {
    Idle,
    Verified,
    Mismatch,
    Invalid,
}

impl BadgeStatus {
    /// Short badge text suitable for display next to the compare input.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Idle => "No hash entered",
            Self::Verified => "Match",
            Self::Mismatch => "Mismatch",
            Self::Invalid => "Invalid format",
        }
    }
}

/// Maps a [`CompareResult`] to its corresponding UI [`BadgeStatus`].
pub fn verify_badge_status(result: &CompareResult) -> BadgeStatus {
    match result {
        CompareResult::Empty => BadgeStatus::Idle,
        CompareResult::Match => BadgeStatus::Verified,
        CompareResult::Mismatch { .. } => BadgeStatus::Mismatch,
        CompareResult::InvalidFormat(_) => BadgeStatus::Invalid,
    }
}

/// Strips optional algorithm prefixes (`crc32:`, `fnv1a64:`, `fnv1a:`, `fnv:`)
/// case-insensitively and returns the detected kind (if any) and remaining text.
fn strip_algo_prefix(input: &str) -> (Option<HashKind>, &str) {
    let trimmed = input.trim();
    if let Some(colon) = trimmed.find(':') {
        let prefix = trimmed[..colon].trim().to_ascii_lowercase();
        let rest = &trimmed[colon + 1..];
        let kind = match prefix.as_str() {
            "crc32" | "crc-32" | "crc" => Some(HashKind::Crc32),
            "fnv1a64" | "fnv-1a-64" | "fnv1a" | "fnv-1a" | "fnv" => Some(HashKind::Fnv1a64),
            _ => None,
        };
        if kind.is_some() {
            return (kind, rest);
        }
    }
    (None, trimmed)
}

/// Normalizes a user-supplied hex checksum string to lowercase hex digits.
///
/// Trims surrounding whitespace, strips an optional `0x`/`0X` prefix, ignores
/// ASCII spaces, dashes (`-`), underscores (`_`), and colons (`:`), and validates
/// that every remaining character is an ASCII hex digit.
pub fn normalize_hex(input: &str) -> Result<String, HashVerifyError> {
    let s = input.trim();
    let s = s
        .strip_prefix("0x")
        .or_else(|| s.strip_prefix("0X"))
        .unwrap_or(s);

    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if matches!(ch, ' ' | '\t' | '\n' | '\r' | '-' | '_' | ':') {
            continue;
        }
        if !ch.is_ascii_hexdigit() {
            return Err(HashVerifyError::InvalidHexChar(ch));
        }
        out.push(ch.to_ascii_lowercase());
    }
    Ok(out)
}

fn verify_with_kind(expected: &str, kind: HashKind, actual_value: u64) -> CompareResult {
    let (_, body) = strip_algo_prefix(expected);
    let normalized = match normalize_hex(body) {
        Ok(h) => h,
        Err(err) => return CompareResult::InvalidFormat(err),
    };
    if normalized.is_empty() {
        return CompareResult::Empty;
    }
    let expected_len = kind.hex_len();
    if normalized.len() != expected_len {
        return CompareResult::InvalidFormat(HashVerifyError::WrongLength {
            expected: expected_len,
            found: normalized.len(),
        });
    }
    let actual_hex = kind.format_hex(actual_value);
    if normalized == actual_hex {
        CompareResult::Match
    } else {
        CompareResult::Mismatch {
            expected: normalized,
            actual: actual_hex,
        }
    }
}

/// Compares a user-entered string against a computed CRC32 checksum.
pub fn verify_crc32(expected: &str, actual: u32) -> CompareResult {
    verify_with_kind(expected, HashKind::Crc32, actual as u64)
}

/// Compares a user-entered string against a computed FNV-1a 64-bit hash.
pub fn verify_fnv1a64(expected: &str, actual: u64) -> CompareResult {
    verify_with_kind(expected, HashKind::Fnv1a64, actual)
}

/// Auto-detects the hash algorithm from an optional prefix or hex length
/// (8 hex chars -> CRC32, 16 hex chars -> FNV-1a 64-bit) and verifies against `digest`.
pub fn verify_digest(expected: &str, digest: &HashDigest) -> (Option<HashKind>, CompareResult) {
    let (prefix_kind, body) = strip_algo_prefix(expected);
    let normalized = match normalize_hex(body) {
        Ok(h) => h,
        Err(err) => return (prefix_kind, CompareResult::InvalidFormat(err)),
    };
    if normalized.is_empty() {
        return (prefix_kind, CompareResult::Empty);
    }

    let kind = match prefix_kind {
        Some(k) => k,
        None => match normalized.len() {
            8 => HashKind::Crc32,
            16 => HashKind::Fnv1a64,
            found => {
                return (
                    None,
                    CompareResult::InvalidFormat(HashVerifyError::UnknownLength { found }),
                );
            }
        },
    };

    let expected_len = kind.hex_len();
    if normalized.len() != expected_len {
        return (
            Some(kind),
            CompareResult::InvalidFormat(HashVerifyError::WrongLength {
                expected: expected_len,
                found: normalized.len(),
            }),
        );
    }

    let actual_hex = match kind {
        HashKind::Crc32 => digest.crc32_hex(),
        HashKind::Fnv1a64 => digest.fnv1a64_hex(),
    };

    if normalized == actual_hex {
        (Some(kind), CompareResult::Match)
    } else {
        (
            Some(kind),
            CompareResult::Mismatch {
                expected: normalized,
                actual: actual_hex,
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn crc32_standard_vectors() {
        assert_eq!(crc32(b""), 0x0000_0000);
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(
            crc32(b"The quick brown fox jumps over the lazy dog"),
            0x414F_A339
        );
    }

    #[test]
    fn crc32_streaming_and_reset() {
        let mut h = Crc32::new();
        h.update(b"1234");
        h.update(b"56789");
        assert_eq!(h.finalize(), 0xCBF4_3926);
        h.reset();
        assert_eq!(h.finalize(), 0x0000_0000);
        h.update(b"123456789");
        assert_eq!(h.finalize(), 0xCBF4_3926);
    }

    #[test]
    fn fnv1a64_standard_vectors() {
        assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a_64(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a_64(b"foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn fnv1a64_streaming_and_reset() {
        let mut h = Fnv1a64::new();
        h.update(b"foo");
        h.update(b"bar");
        assert_eq!(h.finalize(), 0x8594_4171_f739_67e8);
        h.reset();
        assert_eq!(h.finalize(), FNV1A64_OFFSET_BASIS);
    }

    #[test]
    fn digest_from_bytes_and_reader_match() {
        let data = b"ferris_files hash badge payload repeated".repeat(300);
        let d_mem = HashDigest::from_bytes(&data);
        let d_io = HashDigest::from_reader(Cursor::new(&data)).unwrap();
        assert_eq!(d_mem, d_io);
        assert_eq!(d_mem.bytes_read, data.len() as u64);
    }

    #[test]
    fn hex_and_badge_formatting() {
        assert_eq!(format_crc32_hex(0x00AB_CDEF), "00abcdef");
        assert_eq!(format_fnv1a64_hex(0x0001_0203_0405_0607), "0001020304050607");
        assert_eq!(format_grouped_hex("cbf43926", 4), "cbf4 3926");
        assert_eq!(format_grouped_hex("cbf43926", 0), "cbf43926");
        assert_eq!(
            format_hash_badge(0xCBF4_3926, 0x8594_4171_F739_67E8, false),
            "CRC32: cbf43926 | FNV-1a 64: 85944171f73967e8"
        );
        assert_eq!(
            format_hash_badge(0xCBF4_3926, 0x8594_4171_F739_67E8, true),
            "CRC32: CBF43926 | FNV-1a 64: 85944171F73967E8"
        );
        let d = HashDigest::from_bytes(b"123456789");
        assert_eq!(d.crc32_hex_upper(), "CBF43926");
        assert_eq!(d.format_badge(false), format_hash_badge(d.crc32, d.fnv1a64, false));
    }

    #[test]
    fn normalize_hex_handles_prefixes_and_separators() {
        assert_eq!(normalize_hex("  0xCB F4-39:26 \n").unwrap(), "cbf43926");
        assert_eq!(normalize_hex("0X8594_4171_f739_67e8").unwrap(), "85944171f73967e8");
        assert_eq!(
            normalize_hex("cbf4zz26").unwrap_err(),
            HashVerifyError::InvalidHexChar('z')
        );
    }

    #[test]
    fn verify_crc32_cases() {
        assert_eq!(verify_crc32("   ", 0xCBF4_3926), CompareResult::Empty);
        assert_eq!(verify_crc32("CBF43926", 0xCBF4_3926), CompareResult::Match);
        assert_eq!(verify_crc32("0xcbf4 3926", 0xCBF4_3926), CompareResult::Match);
        assert_eq!(verify_crc32("CRC32: cbf4-3926", 0xCBF4_3926), CompareResult::Match);
        assert_eq!(
            verify_crc32("deadbeef", 0xCBF4_3926),
            CompareResult::Mismatch {
                expected: "deadbeef".to_string(),
                actual: "cbf43926".to_string(),
            }
        );
        assert_eq!(
            verify_crc32("cbf4", 0xCBF4_3926),
            CompareResult::InvalidFormat(HashVerifyError::WrongLength {
                expected: 8,
                found: 4,
            })
        );
    }

    #[test]
    fn verify_fnv1a64_and_auto_detect() {
        let digest = HashDigest::from_bytes(b"foobar");
        assert_eq!(verify_fnv1a64("85944171F73967E8", digest.fnv1a64), CompareResult::Match);
        assert_eq!(
            verify_digest("85944171f73967e8", &digest),
            (Some(HashKind::Fnv1a64), CompareResult::Match)
        );
        assert_eq!(
            verify_digest(&digest.crc32_hex_upper(), &digest),
            (Some(HashKind::Crc32), CompareResult::Match)
        );
        assert_eq!(
            verify_digest("fnv1a64: 8594-4171-f739-67e8", &digest),
            (Some(HashKind::Fnv1a64), CompareResult::Match)
        );
        assert_eq!(
            verify_digest("abc123", &digest),
            (
                None,
                CompareResult::InvalidFormat(HashVerifyError::UnknownLength { found: 6 })
            )
        );
    }

    #[test]
    fn badge_status_mapping() {
        assert_eq!(verify_badge_status(&CompareResult::Empty), BadgeStatus::Idle);
        assert_eq!(verify_badge_status(&CompareResult::Match), BadgeStatus::Verified);
        assert_eq!(
            verify_badge_status(&CompareResult::Mismatch {
                expected: "00000000".into(),
                actual: "11111111".into(),
            }),
            BadgeStatus::Mismatch
        );
        assert_eq!(
            verify_badge_status(&CompareResult::InvalidFormat(HashVerifyError::InvalidHexChar('g'))),
            BadgeStatus::Invalid
        );
        assert_eq!(BadgeStatus::Verified.label(), "Match");
    }
}
