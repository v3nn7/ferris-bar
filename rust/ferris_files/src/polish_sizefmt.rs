//! Polish number, byte-size, and pluralization formatters (Windows 11 style).
//!
//! Zero external dependencies; edition 2021.

#![allow(dead_code)]

const BINARY_UNITS: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];
const SI_UNITS: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];

/// Polish grammatical plural category for integer counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluralForm {
    /// Used strictly for `1` (e.g. `1 element`).
    Singular,
    /// Used for numbers ending in 2..=4 except teens 12..=14 (e.g. `2 elementy`, `23 elementy`).
    Few,
    /// Used for `0`, teens 12..=14, and all other integers (e.g. `0 elementów`, `5 elementów`).
    Many,
}

/// Returns the Polish plural form for a non-negative integer count.
#[inline]
pub fn polish_plural_form(n: u64) -> PluralForm {
    if n == 1 {
        return PluralForm::Singular;
    }
    let last_two = n % 100;
    let last = n % 10;
    if (2..=4).contains(&last) && !(12..=14).contains(&last_two) {
        PluralForm::Few
    } else {
        PluralForm::Many
    }
}

/// Picks the appropriate Polish noun form for `n`.
#[inline]
pub fn pluralize_pl<'a>(n: u64, singular: &'a str, few: &'a str, many: &'a str) -> &'a str {
    match polish_plural_form(n) {
        PluralForm::Singular => singular,
        PluralForm::Few => few,
        PluralForm::Many => many,
    }
}

/// Formats an unsigned integer with ASCII space thousands separators (`1 234 567`).
pub fn format_int_pl(n: u64) -> String {
    let digits = n.to_string();
    let len = digits.len();
    if len <= 3 {
        return digits;
    }
    let mut out = String::with_capacity(len + (len - 1) / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            out.push(' ');
        }
        out.push(ch);
    }
    out
}

/// Formats a signed integer with ASCII space thousands separators (`-1 234`).
pub fn format_signed_int_pl(n: i64) -> String {
    if n < 0 {
        let mut s = String::with_capacity(24);
        s.push('-');
        s.push_str(&format_int_pl(n.unsigned_abs()));
        s
    } else {
        format_int_pl(n as u64)
    }
}

/// Formats a finite floating-point number with Polish decimal comma (`,`).
pub fn format_decimal_pl(value: f64, decimals: usize) -> String {
    let raw = format!("{:.prec$}", value, prec = decimals);
    raw.replace('.', ",")
}

/// Formats a count followed by its correctly inflected Polish noun (e.g. `1 234 elementy`).
pub fn format_count_pl(n: u64, singular: &str, few: &str, many: &str) -> String {
    format!("{} {}", format_int_pl(n), pluralize_pl(n, singular, few, many))
}

/// Formats an item count: `1 element`, `2 elementy`, `5 elementów`, `1 234 elementy`.
pub fn format_elements_pl(n: u64) -> String {
    format_count_pl(n, "element", "elementy", "elementów")
}

/// Formats a file count: `1 plik`, `2 pliki`, `5 plików`.
pub fn format_files_pl(n: u64) -> String {
    format_count_pl(n, "plik", "pliki", "plików")
}

/// Formats a folder count: `1 folder`, `2 foldery`, `5 folderów`.
pub fn format_folders_pl(n: u64) -> String {
    format_count_pl(n, "folder", "foldery", "folderów")
}

/// Formats an exact byte count with unit word: `1 bajt`, `2 bajty`, `5 bajtów`.
pub fn format_bytes_word_pl(n: u64) -> String {
    format_count_pl(n, "bajt", "bajty", "bajtów")
}

/// Formats an exact byte count with grouped integer and `B` suffix (e.g. `1 234 B`).
pub fn format_bytes_exact_pl(bytes: u64) -> String {
    format!("{} B", format_int_pl(bytes))
}

fn format_scaled_pl(bytes: u64, base: f64, units: &[&str; 6]) -> String {
    let base_u64 = base as u64;
    if bytes < base_u64 {
        return format_bytes_exact_pl(bytes);
    }

    let mut value = bytes as f64;
    let mut unit_idx = 0usize;
    while value >= base && unit_idx < units.len() - 1 {
        value /= base;
        unit_idx += 1;
    }

    let (decimals, mut rounded) = adaptive_round(value);
    if rounded >= base && unit_idx < units.len() - 1 {
        unit_idx += 1;
        value = rounded / base;
        let (next_dec, next_rounded) = adaptive_round(value);
        rounded = next_rounded;
        return format!("{} {}", format_decimal_pl(rounded, next_dec), units[unit_idx]);
    }

    let num = if decimals == 0 {
        format_int_pl(rounded as u64)
    } else {
        format_decimal_pl(rounded, decimals)
    };
    format!("{} {}", num, units[unit_idx])
}

/// Selects 2 decimals for `< 10`, 1 decimal for `< 100`, and 0 decimals for `>= 100`,
/// upgrading the threshold cleanly if rounding crosses `10.0` or `100.0`.
fn adaptive_round(value: f64) -> (usize, f64) {
    if value < 10.0 {
        let r = (value * 100.0).round() / 100.0;
        if r >= 10.0 {
            let r1 = (value * 10.0).round() / 10.0;
            (1, r1)
        } else {
            (2, r)
        }
    } else if value < 100.0 {
        let r = (value * 10.0).round() / 10.0;
        if r >= 100.0 {
            (0, value.round())
        } else {
            (1, r)
        }
    } else {
        (0, value.round())
    }
}

/// Formats a byte size using binary (1024) scaling with crisp Polish formatting:
/// `0 B`, `512 B`, `1,48 MB`, `61,2 KB`, `12,3 GB`, `512 KB`.
pub fn format_bytes_pl(bytes: u64) -> String {
    format_scaled_pl(bytes, 1024.0, &BINARY_UNITS)
}

/// Formats a byte size using decimal/SI (1000) scaling with Polish comma:
/// `999 B`, `1,23 KB`, `12,3 GB`.
pub fn format_bytes_si_pl(bytes: u64) -> String {
    format_scaled_pl(bytes, 1000.0, &SI_UNITS)
}

/// Formats a byte size with exact byte breakdown for tooltips/properties:
/// e.g. `1,48 MB (1 551 892 B)`, or just `512 B` when under 1 KB.
pub fn format_bytes_detailed_pl(bytes: u64) -> String {
    if bytes < 1024 {
        format_bytes_exact_pl(bytes)
    } else {
        format!("{} ({})", format_bytes_pl(bytes), format_bytes_exact_pl(bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_integers_with_space_grouping() {
        assert_eq!(format_int_pl(0), "0");
        assert_eq!(format_int_pl(42), "42");
        assert_eq!(format_int_pl(999), "999");
        assert_eq!(format_int_pl(1_000), "1 000");
        assert_eq!(format_int_pl(1_234), "1 234");
        assert_eq!(format_int_pl(1_234_567), "1 234 567");
        assert_eq!(format_int_pl(u64::MAX), "18 446 744 073 709 551 615");
    }

    #[test]
    fn formats_signed_integers() {
        assert_eq!(format_signed_int_pl(0), "0");
        assert_eq!(format_signed_int_pl(1_234), "1 234");
        assert_eq!(format_signed_int_pl(-1_234), "-1 234");
        assert_eq!(format_signed_int_pl(-1_000_000), "-1 000 000");
        assert_eq!(format_signed_int_pl(i64::MIN), "-9 223 372 036 854 775 808");
    }

    #[test]
    fn formats_exact_bytes() {
        assert_eq!(format_bytes_exact_pl(0), "0 B");
        assert_eq!(format_bytes_exact_pl(512), "512 B");
        assert_eq!(format_bytes_exact_pl(1_234), "1 234 B");
        assert_eq!(format_bytes_exact_pl(12_345_678), "12 345 678 B");
    }

    #[test]
    fn formats_binary_bytes_crisp_polish() {
        assert_eq!(format_bytes_pl(0), "0 B");
        assert_eq!(format_bytes_pl(1), "1 B");
        assert_eq!(format_bytes_pl(1023), "1 023 B");
        assert_eq!(format_bytes_pl(1024), "1,00 KB");
        // 61.2 KB -> 61.2 * 1024 = 62669
        assert_eq!(format_bytes_pl(62_669), "61,2 KB");
        // 1.48 MB -> 1.48 * 1024^2 = 1551892
        assert_eq!(format_bytes_pl(1_551_892), "1,48 MB");
        // 12.3 GB -> 12.3 * 1024^3 = 13207024435
        assert_eq!(format_bytes_pl(13_207_024_435), "12,3 GB");
        // >= 100 omits decimals
        assert_eq!(format_bytes_pl(512 * 1024), "512 KB");
    }

    #[test]
    fn handles_rounding_rollover_between_units() {
        // Just below 1 MB so rounding at 0 decimals produces 1024 KB -> rolls to 1,00 MB
        assert_eq!(format_bytes_pl(1024 * 1024 - 1), "1,00 MB");
        // Just below 10 KB -> transitions cleanly to 1 decimal
        assert_eq!(format_bytes_pl(10 * 1024 - 1), "10,0 KB");
        // Just below 100 KB -> transitions cleanly to 0 decimals
        assert_eq!(format_bytes_pl(100 * 1024 - 1), "100 KB");
    }

    #[test]
    fn formats_si_and_detailed_bytes() {
        assert_eq!(format_bytes_si_pl(999), "999 B");
        assert_eq!(format_bytes_si_pl(1_234), "1,23 KB");
        assert_eq!(format_bytes_si_pl(12_300_000_000), "12,3 GB");

        assert_eq!(format_bytes_detailed_pl(512), "512 B");
        assert_eq!(format_bytes_detailed_pl(1_551_892), "1,48 MB (1 551 892 B)");
    }

    #[test]
    fn polish_pluralization_rules() {
        let cases = [
            (0, PluralForm::Many, "0 elementów"),
            (1, PluralForm::Singular, "1 element"),
            (2, PluralForm::Few, "2 elementy"),
            (3, PluralForm::Few, "3 elementy"),
            (4, PluralForm::Few, "4 elementy"),
            (5, PluralForm::Many, "5 elementów"),
            (11, PluralForm::Many, "11 elementów"),
            (12, PluralForm::Many, "12 elementów"),
            (13, PluralForm::Many, "13 elementów"),
            (14, PluralForm::Many, "14 elementów"),
            (21, PluralForm::Many, "21 elementów"),
            (22, PluralForm::Few, "22 elementy"),
            (24, PluralForm::Few, "24 elementy"),
            (25, PluralForm::Many, "25 elementów"),
            (102, PluralForm::Few, "102 elementy"),
            (112, PluralForm::Many, "112 elementów"),
            (114, PluralForm::Many, "114 elementów"),
            (1_234, PluralForm::Few, "1 234 elementy"),
        ];

        for (n, expected_form, expected_text) in cases {
            assert_eq!(polish_plural_form(n), expected_form, "form mismatch for {n}");
            assert_eq!(format_elements_pl(n), expected_text, "text mismatch for {n}");
        }
    }

    #[test]
    fn helper_noun_formatters() {
        assert_eq!(format_files_pl(1), "1 plik");
        assert_eq!(format_files_pl(3), "3 pliki");
        assert_eq!(format_files_pl(12), "12 plików");

        assert_eq!(format_folders_pl(1), "1 folder");
        assert_eq!(format_folders_pl(4), "4 foldery");
        assert_eq!(format_folders_pl(5), "5 folderów");

        assert_eq!(format_bytes_word_pl(1), "1 bajt");
        assert_eq!(format_bytes_word_pl(2), "2 bajty");
        assert_eq!(format_bytes_word_pl(10), "10 bajtów");
    }

    #[test]
    fn formats_large_tb_and_pb_sizes() {
        let tb = 1024u64.pow(4);
        let pb = 1024u64.pow(5);
        assert_eq!(format_bytes_pl(2 * tb + tb / 2), "2,50 TB");
        assert_eq!(format_bytes_pl(3 * pb), "3,00 PB");
        assert_eq!(format_bytes_pl(u64::MAX), "16 384 PB");
    }
}
