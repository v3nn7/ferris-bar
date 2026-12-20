//! Walidacja i sanityzacja nazw plików dla systemu Windows.
//!
//! Sprawdza znaki niedozwolone (`<>:"/\|?*`), znaki sterujące (0x00–0x1F),
//! końcowe kropki i spacje, nazwy zarezerwowane (`CON`, `PRN`, `AUX`, `NUL`,
//! `COM1`–`COM9`, `LPT1`–`LPT9`), nazwy `.` / `..`, pusty ciąg oraz długość
//! komponentu ścieżki (maks. 255 jednostek UTF-16).

use std::fmt;

/// Maksymalna długość pojedynczej nazwy pliku/katalogu na NTFS (w jednostkach UTF-16).
pub const MAX_FILENAME_UTF16_LEN: usize = 255;

/// Znaki zabronione w nazwach plików w systemie Windows.
pub const FORBIDDEN_CHARS: &[char] = &['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

/// Zarezerwowane nazwy urządzeń w systemie Windows.
const RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Błąd walidacji nazwy pliku z polskim komunikatem opisowym.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationError {
    /// Nazwa jest pusta.
    Empty,
    /// Nazwa to wyłącznie `.` lub `..`.
    DotOnly,
    /// Nazwa przekracza limit długości w jednostkach UTF-16.
    TooLong { len: usize, max: usize },
    /// Nazwa zawiera znaki zabronione przez Windows (bez duplikatów).
    ForbiddenChars(Vec<char>),
    /// Nazwa zawiera znaki sterujące (0x00–0x1F).
    ControlChars,
    /// Nazwa kończy się kropką.
    TrailingDot,
    /// Nazwa kończy się spacją.
    TrailingSpace,
    /// Nazwa (lub jej część przed pierwszą kropką) jest nazwą zarezerwowaną urządzenia.
    ReservedName(String),
}

impl ValidationError {
    /// Zwraca czytelny komunikat błędu po polsku.
    pub fn message_pl(&self) -> String {
        match self {
            ValidationError::Empty => "Nazwa pliku nie może być pusta.".to_string(),
            ValidationError::DotOnly => {
                "Nazwa pliku nie może składać się wyłącznie z kropek (\".\" ani \"..\")."
                    .to_string()
            }
            ValidationError::TooLong { len, max } => {
                format!("Nazwa pliku jest za długa ({len} znaków UTF-16, maks. {max}).")
            }
            ValidationError::ForbiddenChars(chars) => {
                let list: String = chars.iter().copied().collect();
                format!("Nazwa pliku zawiera niedozwolone znaki: {list}")
            }
            ValidationError::ControlChars => {
                "Nazwa pliku zawiera niedozwolone znaki sterujące.".to_string()
            }
            ValidationError::TrailingDot => "Nazwa pliku nie może kończyć się kropką.".to_string(),
            ValidationError::TrailingSpace => {
                "Nazwa pliku nie może kończyć się spacją.".to_string()
            }
            ValidationError::ReservedName(name) => {
                format!("Nazwa \"{name}\" jest zarezerwowana przez system Windows.")
            }
        }
    }
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_pl())
    }
}

impl std::error::Error for ValidationError {}

/// Sprawdza, czy znak należy do zbioru znaków zabronionych w Windows.
pub fn is_forbidden_char(c: char) -> bool {
    FORBIDDEN_CHARS.contains(&c)
}

/// Sprawdza, czy znak jest znakiem sterującym niedozwolonym w nazwach plików Windows (0x00–0x1F).
pub fn is_control_char(c: char) -> bool {
    (c as u32) <= 0x1F
}

/// Zwraca nazwę zarezerwowaną (wielkimi literami), jeśli nazwa pliku na nią wskazuje.
///
/// Windows traktuje nazwy z rozszerzeniami (np. `CON.txt`, `nul.tar.gz`) oraz
/// ze spacjami przed kropką (np. `COM1 .log`) jako zarezerwowane.
pub fn reserved_base(name: &str) -> Option<&'static str> {
    let stem = name.split('.').next().unwrap_or("").trim_end_matches(' ');
    if stem.is_empty() {
        return None;
    }
    RESERVED_NAMES
        .iter()
        .copied()
        .find(|reserved| stem.eq_ignore_ascii_case(reserved))
}

/// Sprawdza, czy nazwa jest zarezerwowana przez system Windows.
pub fn is_reserved_name(name: &str) -> bool {
    reserved_base(name).is_some()
}

/// Zbiera wszystkie błędy walidacji dla podanej nazwy pliku.
pub fn validate_filename_all(name: &str) -> Vec<ValidationError> {
    let mut errors = Vec::new();

    if name.is_empty() {
        errors.push(ValidationError::Empty);
        return errors;
    }

    if name == "." || name == ".." {
        errors.push(ValidationError::DotOnly);
        return errors;
    }

    let utf16_len = name.encode_utf16().count();
    if utf16_len > MAX_FILENAME_UTF16_LEN {
        errors.push(ValidationError::TooLong {
            len: utf16_len,
            max: MAX_FILENAME_UTF16_LEN,
        });
    }

    let mut forbidden = Vec::new();
    let mut has_control = false;
    for c in name.chars() {
        if is_forbidden_char(c) && !forbidden.contains(&c) {
            forbidden.push(c);
        }
        if is_control_char(c) {
            has_control = true;
        }
    }
    if !forbidden.is_empty() {
        errors.push(ValidationError::ForbiddenChars(forbidden));
    }
    if has_control {
        errors.push(ValidationError::ControlChars);
    }

    if name.ends_with('.') {
        errors.push(ValidationError::TrailingDot);
    }
    if name.ends_with(' ') {
        errors.push(ValidationError::TrailingSpace);
    }

    if let Some(base) = reserved_base(name) {
        errors.push(ValidationError::ReservedName(base.to_string()));
    }

    errors
}

/// Waliduje nazwę pliku dla systemu Windows, zwracając pierwszy napotkany błąd.
pub fn validate_filename(name: &str) -> Result<(), ValidationError> {
    match validate_filename_all(name).into_iter().next() {
        Some(err) => Err(err),
        None => Ok(()),
    }
}

/// Zwraca `true`, jeśli nazwa pliku jest poprawna w systemie Windows.
pub fn is_valid_filename(name: &str) -> bool {
    validate_filename(name).is_ok()
}

/// Automatycznie poprawia nazwę pliku, używając domyślnego znaku zastępczego `'_'`
/// i nazwy awaryjnej `"nowy_plik"`.
pub fn sanitize_filename(name: &str) -> String {
    sanitize_filename_with(name, '_', "nowy_plik")
}

/// Automatycznie poprawia nazwę pliku tak, aby była poprawna w systemie Windows.
///
/// - Zastępuje znaki zabronione i sterujące znakiem `replacement`.
/// - Usuwa końcowe kropki i spacje.
/// - Dla nazw zarezerwowanych dopisuje `_` do części bazowej (z zachowaniem rozszerzenia).
/// - Skraca nazwy dłuższe niż 255 jednostek UTF-16 (z zachowaniem rozszerzenia, jeśli się mieści).
/// - Zwraca `fallback`, jeśli po czyszczeniu nazwa jest pusta lub to `.`/`..`.
pub fn sanitize_filename_with(name: &str, replacement: char, fallback: &str) -> String {
    let safe_rep = if is_forbidden_char(replacement) || is_control_char(replacement) {
        '_'
    } else {
        replacement
    };

    let mut out: String = name
        .chars()
        .map(|c| {
            if is_forbidden_char(c) || is_control_char(c) {
                safe_rep
            } else {
                c
            }
        })
        .collect();

    trim_trailing_dots_and_spaces(&mut out);

    if out.is_empty() || out == "." || out == ".." {
        return fallback.to_string();
    }

    if reserved_base(&out).is_some() {
        if let Some(dot_idx) = out.find('.') {
            let (stem, rest) = out.split_at(dot_idx);
            let stem_trimmed = stem.trim_end_matches(' ');
            out = format!("{stem_trimmed}_{rest}");
        } else {
            out.push('_');
        }
    }

    if out.encode_utf16().count() > MAX_FILENAME_UTF16_LEN {
        out = truncate_preserving_ext(&out, MAX_FILENAME_UTF16_LEN);
        trim_trailing_dots_and_spaces(&mut out);
    }

    if out.is_empty() || out == "." || out == ".." {
        return fallback.to_string();
    }

    if reserved_base(&out).is_some() {
        let max_stem = MAX_FILENAME_UTF16_LEN.saturating_sub(1);
        out = truncate_utf16(&out, max_stem);
        out.push('_');
    }

    out
}

fn trim_trailing_dots_and_spaces(s: &mut String) {
    while s.ends_with('.') || s.ends_with(' ') {
        s.pop();
    }
}

fn truncate_utf16(s: &str, max_units: usize) -> String {
    let mut units = 0usize;
    let mut end = 0usize;
    for (idx, c) in s.char_indices() {
        let c_units = c.len_utf16();
        if units + c_units > max_units {
            break;
        }
        units += c_units;
        end = idx + c.len_utf8();
    }
    s[..end].to_string()
}

fn truncate_preserving_ext(s: &str, max_units: usize) -> String {
    if let Some(dot_idx) = s.rfind('.') {
        let ext = &s[dot_idx..];
        let ext_units = ext.encode_utf16().count();
        if dot_idx > 0 && ext_units < max_units {
            let stem_budget = max_units - ext_units;
            let mut stem = truncate_utf16(&s[..dot_idx], stem_budget);
            trim_trailing_dots_and_spaces(&mut stem);
            if !stem.is_empty() {
                return format!("{stem}{ext}");
            }
        }
    }
    truncate_utf16(s, max_units)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_filenames() {
        for name in [
            "dokument.txt",
            "raport 2026-12-19.pdf",
            "zażółć gęślą jaźń.md",
            ".gitignore",
            "CON_backup.txt",
            "COM10.txt",
            "LPT0.log",
            "plik..v2.tar.gz",
            " a.txt",
        ] {
            assert_eq!(validate_filename(name), Ok(()), "powinna być poprawna: {name}");
            assert!(is_valid_filename(name));
        }
    }

    #[test]
    fn rejects_empty_and_dot_only() {
        assert_eq!(validate_filename(""), Err(ValidationError::Empty));
        assert_eq!(validate_filename("."), Err(ValidationError::DotOnly));
        assert_eq!(validate_filename(".."), Err(ValidationError::DotOnly));
        assert!(ValidationError::Empty.message_pl().contains("pusta"));
        assert!(ValidationError::DotOnly.message_pl().contains("kropek"));
    }

    #[test]
    fn rejects_all_forbidden_chars() {
        for &c in FORBIDDEN_CHARS {
            let name = format!("a{c}b.txt");
            let err = validate_filename(&name).unwrap_err();
            assert_eq!(err, ValidationError::ForbiddenChars(vec![c]));
            assert!(err.message_pl().contains(c));
        }

        let multi = validate_filename("a<b>a:b");
        assert_eq!(
            multi,
            Err(ValidationError::ForbiddenChars(vec!['<', '>', ':']))
        );
    }

    #[test]
    fn rejects_control_chars() {
        for code in 0u8..=0x1F {
            let name = format!("abc{}def", code as char);
            let err = validate_filename(&name).unwrap_err();
            assert_eq!(err, ValidationError::ControlChars);
            assert!(err.message_pl().contains("sterujące"));
        }
    }

    #[test]
    fn rejects_trailing_dots_and_spaces() {
        assert_eq!(
            validate_filename("plik."),
            Err(ValidationError::TrailingDot)
        );
        assert_eq!(
            validate_filename("plik "),
            Err(ValidationError::TrailingSpace)
        );
        let both = validate_filename_all("plik. ");
        assert_eq!(both, vec![ValidationError::TrailingSpace]);
        assert!(ValidationError::TrailingDot.message_pl().contains("kropką"));
        assert!(ValidationError::TrailingSpace.message_pl().contains("spacją"));
    }

    #[test]
    fn rejects_reserved_names_case_insensitive_and_with_ext() {
        for name in [
            "CON", "prn", "Aux", "nul", "COM1", "com9", "LPT1", "lpt9", "CON.txt", "nul.tar.gz",
            "COM1 .log",
        ] {
            let err = validate_filename(name).unwrap_err();
            assert!(
                matches!(err, ValidationError::ReservedName(_)),
                "oczekiwano ReservedName dla {name}, otrzymano {err:?}"
            );
            assert!(err.message_pl().contains("zarezerwowana"));
        }
    }

    #[test]
    fn rejects_too_long_utf16() {
        let ok = "a".repeat(MAX_FILENAME_UTF16_LEN);
        assert!(is_valid_filename(&ok));

        let too_long = "a".repeat(MAX_FILENAME_UTF16_LEN + 1);
        let err = validate_filename(&too_long).unwrap_err();
        assert_eq!(
            err,
            ValidationError::TooLong {
                len: 256,
                max: 255
            }
        );
        assert!(err.message_pl().contains("za długa"));

        // Emoji liczy się jako 2 jednostki UTF-16.
        let emoji_too_long = "😀".repeat(128);
        assert!(matches!(
            validate_filename(&emoji_too_long),
            Err(ValidationError::TooLong { len: 256, max: 255 })
        ));
    }

    #[test]
    fn validate_filename_all_collects_multiple_errors() {
        let errs = validate_filename_all("CON:a\n ");
        assert!(errs.contains(&ValidationError::ForbiddenChars(vec![':'])));
        assert!(errs.contains(&ValidationError::ControlChars));
        assert!(errs.contains(&ValidationError::TrailingSpace));
    }

    #[test]
    fn sanitizes_common_invalid_names() {
        assert_eq!(sanitize_filename("a<b>c:d\"e/f\\g|h?i*j"), "a_b_c_d_e_f_g_h_i_j");
        assert_eq!(sanitize_filename("plik\n\r\t.txt"), "plik___.txt");
        assert_eq!(sanitize_filename("raport. . "), "raport");
        assert_eq!(sanitize_filename(""), "nowy_plik");
        assert_eq!(sanitize_filename("."), "nowy_plik");
        assert_eq!(sanitize_filename(".."), "nowy_plik");
        assert_eq!(sanitize_filename("...  "), "nowy_plik");
        assert_eq!(sanitize_filename("CON"), "CON_");
        assert_eq!(sanitize_filename("con.txt"), "con_.txt");
        assert_eq!(sanitize_filename("LPT9 .log"), "LPT9_.log");

        for input in [
            "a<b>c",
            "plik\0.txt",
            "CON.txt",
            "   ..  ",
            "",
            "LPT1",
        ] {
            let clean = sanitize_filename(input);
            assert!(
                is_valid_filename(&clean),
                "sanityzowany wynik powinien być poprawny: {input:?} -> {clean:?}"
            );
        }
    }

    #[test]
    fn sanitizes_overlong_filename_preserving_extension() {
        let long = format!("{}.txt", "x".repeat(300));
        let clean = sanitize_filename(&long);
        assert!(clean.ends_with(".txt"));
        assert_eq!(clean.encode_utf16().count(), MAX_FILENAME_UTF16_LEN);
        assert!(is_valid_filename(&clean));
    }
}
