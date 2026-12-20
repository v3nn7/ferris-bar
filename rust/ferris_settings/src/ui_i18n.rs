//! Language selector model and `config.ini` persistence helpers for `ferris-settings.exe`.
//!
//! Zero external crates (`std` only, Rust edition 2021).

/// Default UI language code used when `config.ini` has no valid `lang` entry.
pub const DEFAULT_LANG: &str = "pl";

/// A selectable UI language option.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LangOption {
    /// Canonical lowercase ISO 639-1 code (`"pl"`, `"en"`, `"de"`, `"es"`, `"fr"`, `"uk"`).
    pub code: &'static str,
    /// Native display name shown in the language selector.
    pub native_name: &'static str,
    /// English display name for fallback or tooltips.
    pub english_name: &'static str,
    /// Short uppercase badge label rendered inside the selector pill.
    pub badge: &'static str,
}

/// All supported UI languages in cycle order.
pub const ALL_LANGS: [LangOption; 6] = [
    LangOption {
        code: "pl",
        native_name: "Polski",
        english_name: "Polish",
        badge: "PL",
    },
    LangOption {
        code: "en",
        native_name: "English",
        english_name: "English",
        badge: "EN",
    },
    LangOption {
        code: "de",
        native_name: "Deutsch",
        english_name: "German",
        badge: "DE",
    },
    LangOption {
        code: "es",
        native_name: "Español",
        english_name: "Spanish",
        badge: "ES",
    },
    LangOption {
        code: "fr",
        native_name: "Français",
        english_name: "French",
        badge: "FR",
    },
    LangOption {
        code: "uk",
        native_name: "Українська",
        english_name: "Ukrainian",
        badge: "UK",
    },
];

/// Looks up a supported [`LangOption`] by code (case-insensitive, trims whitespace
/// and surrounding quotes, and strips region subtags like `en-US` or `pl_PL`).
pub fn find_lang(code: &str) -> Option<&'static LangOption> {
    let cleaned = code.trim().trim_matches(|c| c == '"' || c == '\'').trim();
    if cleaned.is_empty() {
        return None;
    }
    let primary = cleaned
        .split(['-', '_'])
        .next()
        .unwrap_or(cleaned)
        .to_ascii_lowercase();
    ALL_LANGS.iter().find(|opt| opt.code == primary)
}

/// Returns the canonical lowercase language code if supported, or [`DEFAULT_LANG`].
pub fn normalize_lang(code: &str) -> &'static str {
    find_lang(code).map(|opt| opt.code).unwrap_or(DEFAULT_LANG)
}

/// Returns the matching [`LangOption`], falling back to Polish (`"pl"`).
pub fn lang_or_default(code: &str) -> &'static LangOption {
    find_lang(code).unwrap_or(&ALL_LANGS[0])
}

/// Returns the uppercase 2-letter badge code for a language (e.g. `"PL"`, `"EN"`).
///
/// Unknown or empty values fall back to `"PL"`.
pub fn badge_code(code: &str) -> &'static str {
    lang_or_default(code).badge
}

/// Returns the next language code in [`ALL_LANGS`] order, wrapping back to `"pl"`.
///
/// Unknown or empty values are treated as [`DEFAULT_LANG`] (`"pl"`), returning `"en"`.
pub fn next_lang(current: &str) -> &'static str {
    let normalized = normalize_lang(current);
    let idx = ALL_LANGS
        .iter()
        .position(|opt| opt.code == normalized)
        .unwrap_or(0);
    ALL_LANGS[(idx + 1) % ALL_LANGS.len()].code
}

/// Returns `true` if a trimmed INI key refers to the UI language setting.
fn is_lang_key(key: &str) -> bool {
    key.eq_ignore_ascii_case("lang") || key.eq_ignore_ascii_case("language")
}

/// Reads the UI language code from `config.ini` text.
///
/// Supports `lang=` and `language=` (case-insensitive), ignores blank lines,
/// `#`/`;` comments, and `[section]` headers, strips a UTF-8 BOM if present,
/// and falls back to [`DEFAULT_LANG`] (`"pl"`) when missing or unrecognized.
pub fn read_lang_ini(content: &str) -> &'static str {
    let text = content.strip_prefix('\u{feff}').unwrap_or(content);
    let mut found: Option<&'static str> = None;

    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty()
            || line.starts_with('#')
            || line.starts_with(';')
            || (line.starts_with('[') && line.ends_with(']'))
        {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            if is_lang_key(k.trim()) {
                found = Some(normalize_lang(v));
            }
        }
    }

    found.unwrap_or(DEFAULT_LANG)
}

/// Writes or updates `lang=<code>` in a `config.ini` string while preserving
/// existing line ordering, comments, unknown keys, and `\r\n` line endings.
///
/// If multiple `lang=` / `language=` entries exist, the first is updated to
/// `lang=<canonical>` and duplicate entries are removed. If none exist,
/// `lang=<canonical>` is appended.
pub fn write_lang_ini_str(content: &str, lang: &str) -> String {
    let canonical = normalize_lang(lang);
    let (bom, text) = match content.strip_prefix('\u{feff}') {
        Some(rest) => ("\u{feff}", rest),
        None => ("", content),
    };

    let mut lines: Vec<String> = Vec::new();
    let mut replaced = false;

    for raw in text.lines() {
        let trimmed = raw.trim();
        let is_comment_or_section = trimmed.is_empty()
            || trimmed.starts_with('#')
            || trimmed.starts_with(';')
            || (trimmed.starts_with('[') && trimmed.ends_with(']'));

        if !is_comment_or_section {
            if let Some((k, _)) = trimmed.split_once('=') {
                if is_lang_key(k.trim()) {
                    if !replaced {
                        lines.push(format!("lang={canonical}"));
                        replaced = true;
                    }
                    continue;
                }
            }
        }

        lines.push(raw.to_string());
    }

    if !replaced {
        lines.push(format!("lang={canonical}"));
    }

    let mut out = String::with_capacity(content.len() + 16);
    out.push_str(bom);
    for line in lines {
        out.push_str(&line);
        out.push_str("\r\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn all_langs_contains_expected_six_unique_entries() {
        let codes: Vec<&str> = ALL_LANGS.iter().map(|l| l.code).collect();
        assert_eq!(codes, vec!["pl", "en", "de", "es", "fr", "uk"]);

        let unique_codes: HashSet<&str> = codes.iter().copied().collect();
        assert_eq!(unique_codes.len(), ALL_LANGS.len());

        let unique_badges: HashSet<&str> = ALL_LANGS.iter().map(|l| l.badge).collect();
        assert_eq!(unique_badges.len(), ALL_LANGS.len());

        for opt in ALL_LANGS {
            assert!(!opt.native_name.is_empty());
            assert!(!opt.english_name.is_empty());
            assert_eq!(opt.badge.len(), 2);
            assert!(opt.badge.chars().all(|c| c.is_ascii_uppercase()));
        }
    }

    #[test]
    fn badge_code_handles_all_variants_and_fallbacks() {
        assert_eq!(badge_code("pl"), "PL");
        assert_eq!(badge_code("en"), "EN");
        assert_eq!(badge_code("de"), "DE");
        assert_eq!(badge_code("es"), "ES");
        assert_eq!(badge_code("fr"), "FR");
        assert_eq!(badge_code("uk"), "UK");

        assert_eq!(badge_code("  EN-US "), "EN");
        assert_eq!(badge_code("\"de_DE\""), "DE");
        assert_eq!(badge_code("uk-UA"), "UK");
        assert_eq!(badge_code(""), "PL");
        assert_eq!(badge_code("ja"), "PL");
    }

    #[test]
    fn next_lang_cycles_through_all_and_wraps() {
        let mut cur = "pl";
        let expected = ["en", "de", "es", "fr", "uk", "pl"];
        for want in expected {
            cur = next_lang(cur);
            assert_eq!(cur, want);
        }

        // Case-insensitive and unknown inputs.
        assert_eq!(next_lang("FR"), "uk");
        assert_eq!(next_lang("unknown"), "en");
        assert_eq!(next_lang(""), "en");
    }

    #[test]
    fn read_lang_ini_parses_common_and_edge_cases() {
        assert_eq!(read_lang_ini(""), "pl");
        assert_eq!(read_lang_ini("bg=#231A18\r\naccent=#E05A2B\r\n"), "pl");
        assert_eq!(read_lang_ini("lang=en\r\n"), "en");
        assert_eq!(read_lang_ini("  LANG = de-DE \n"), "de");
        assert_eq!(read_lang_ini("language=\"fr\"\r\n"), "fr");
        assert_eq!(read_lang_ini("\u{feff}[ui]\r\n# lang=en\r\n; lang=de\r\nlang=uk\r\n"), "uk");
        assert_eq!(read_lang_ini("lang=es\r\nlang=xx\r\n"), "pl");
        assert_eq!(read_lang_ini("lang=pl\r\nlanguage=en\r\n"), "en");
    }

    #[test]
    fn write_lang_ini_str_preserves_order_comments_and_crlf() {
        let empty = write_lang_ini_str("", "en");
        assert_eq!(empty, "lang=en\r\n");

        let sample = "# FerrisBar config\r\nbg=#231A18\r\naccent=#E05A2B\r\nheight=48\r\n";
        let appended = write_lang_ini_str(sample, "DE-AT");
        assert_eq!(
            appended,
            "# FerrisBar config\r\nbg=#231A18\r\naccent=#E05A2B\r\nheight=48\r\nlang=de\r\n"
        );
        assert_eq!(read_lang_ini(&appended), "de");

        let updated = write_lang_ini_str(
            "bg=#231A18\nlang=pl\nheight=48\n",
            "es",
        );
        assert_eq!(updated, "bg=#231A18\r\nlang=es\r\nheight=48\r\n");
        assert_eq!(read_lang_ini(&updated), "es");
    }

    #[test]
    fn write_lang_ini_str_deduplicates_aliases_and_normalizes_invalid() {
        let content = "bg=#231A18\r\nlanguage=fr\r\nheight=48\r\nlang=en\r\n";
        let out = write_lang_ini_str(content, "uk");
        assert_eq!(out, "bg=#231A18\r\nlang=uk\r\nheight=48\r\n");
        assert_eq!(read_lang_ini(&out), "uk");

        let fallback = write_lang_ini_str("lang=en\r\n", "invalid");
        assert_eq!(fallback, "lang=pl\r\n");
        assert_eq!(read_lang_ini(&fallback), "pl");
    }

    #[test]
    fn write_and_read_round_trip_every_supported_language() {
        let base = "bg=#231A18\r\naccent=#E05A2B\r\nshowseconds=True\r\n";
        for opt in ALL_LANGS {
            let written = write_lang_ini_str(base, opt.code);
            assert_eq!(read_lang_ini(&written), opt.code);
        }
    }
}
