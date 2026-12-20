//! Windows-style natural alphanumeric sorting for `ferris_files`.
//!
//! Zero external crates; compatible with Rust edition 2021.

use std::cmp::Ordering;

/// Columns supported by the file-list comparator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortColumn {
    Name,
    Date,
    Type,
    Size,
}

impl SortColumn {
    /// Returns the next column in display cycle order.
    pub fn next(self) -> Self {
        match self {
            SortColumn::Name => SortColumn::Date,
            SortColumn::Date => SortColumn::Size,
            SortColumn::Size => SortColumn::Type,
            SortColumn::Type => SortColumn::Name,
        }
    }
}

/// Borrowed sort key for a file-system entry.
#[derive(Clone, Copy, Debug)]
pub struct SortKey<'a> {
    pub is_dir: bool,
    pub name: &'a str,
    pub mtime_ft: u64,
    pub type_label: &'a str,
    pub size: u64,
}

/// Compares two strings using Windows-style natural alphanumeric ordering.
///
/// Rules:
/// - ASCII and Unicode letters are compared case-insensitively.
/// - Contiguous runs of ASCII digits (`'0'..='9'`) are compared by numeric value
///   without overflowing integer types (e.g. `"file2" < "file10"`).
/// - If two numeric runs have the same value (e.g. `"01"` vs `"1"`), comparison
///   continues and the first differing leading-zero count is used only as a
///   final tie-breaker (more leading zeros sorts earlier, matching Windows
///   `StrCmpLogicalW`).
/// - Strings that are case-insensitively and numerically identical return
///   `Ordering::Equal`.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let mut i = 0usize;
    let mut j = 0usize;
    let mut deferred_lz = Ordering::Equal;

    while i < ab.len() && j < bb.len() {
        let a_is_digit = ab[i].is_ascii_digit();
        let b_is_digit = bb[j].is_ascii_digit();

        if a_is_digit && b_is_digit {
            let (a_end, b_end) = (scan_digits(ab, i), scan_digits(bb, j));
            let a_run = &ab[i..a_end];
            let b_run = &bb[j..b_end];

            let a_sig = strip_leading_zeros(a_run);
            let b_sig = strip_leading_zeros(b_run);

            match a_sig.len().cmp(&b_sig.len()) {
                Ordering::Equal => match a_sig.cmp(b_sig) {
                    Ordering::Equal => {
                        if deferred_lz == Ordering::Equal {
                            // More leading zeros sorts earlier (matches StrCmpLogicalW).
                            deferred_lz = b_run.len().cmp(&a_run.len());
                        }
                    }
                    ord => return ord,
                },
                ord => return ord,
            }

            i = a_end;
            j = b_end;
            continue;
        }

        // Fast path for non-digit ASCII bytes.
        if ab[i].is_ascii() && bb[j].is_ascii() {
            let ca = ab[i].to_ascii_lowercase();
            let cb = bb[j].to_ascii_lowercase();
            match ca.cmp(&cb) {
                Ordering::Equal => {
                    i += 1;
                    j += 1;
                    continue;
                }
                ord => return ord,
            }
        }

        // Unicode path: decode one char from each side and compare lowercase iterators.
        let ca = next_char(a, i);
        let cb = next_char(b, j);
        match cmp_char_case_insensitive(ca, cb) {
            Ordering::Equal => {
                i += ca.len_utf8();
                j += cb.len_utf8();
            }
            ord => return ord,
        }
    }

    match (i == ab.len(), j == bb.len()) {
        (true, true) => deferred_lz,
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        (false, false) => unreachable!(),
    }
}

/// Compares two entries with folders always sorted before files.
///
/// For `Date`, `Size`, and `Type`, ties are broken by ascending natural name
/// order so entries remain cleanly ordered in both directions.
pub fn compare_entries(col: SortColumn, asc: bool, a: SortKey<'_>, b: SortKey<'_>) -> Ordering {
    match (a.is_dir, b.is_dir) {
        (true, false) => return Ordering::Less,
        (false, true) => return Ordering::Greater,
        _ => {}
    }

    let primary = match col {
        SortColumn::Name => natural_cmp(a.name, b.name),
        SortColumn::Date => a.mtime_ft.cmp(&b.mtime_ft),
        SortColumn::Type => natural_cmp(a.type_label, b.type_label),
        SortColumn::Size => a.size.cmp(&b.size),
    };

    let directed = if asc { primary } else { primary.reverse() };
    if directed != Ordering::Equal || col == SortColumn::Name {
        directed
    } else {
        natural_cmp(a.name, b.name)
    }
}

/// Sorts a slice in place using [`compare_entries`].
pub fn sort_by_key<T, F>(items: &mut [T], col: SortColumn, asc: bool, key: F)
where
    F: Fn(&T) -> SortKey<'_>,
{
    items.sort_by(|a, b| compare_entries(col, asc, key(a), key(b)));
}

#[inline]
fn scan_digits(bytes: &[u8], mut idx: usize) -> usize {
    while idx < bytes.len() && bytes[idx].is_ascii_digit() {
        idx += 1;
    }
    idx
}

#[inline]
fn strip_leading_zeros(digits: &[u8]) -> &[u8] {
    let mut start = 0usize;
    while start < digits.len() && digits[start] == b'0' {
        start += 1;
    }
    &digits[start..]
}

#[inline]
fn next_char(s: &str, byte_idx: usize) -> char {
    s[byte_idx..].chars().next().expect("valid UTF-8 boundary")
}

#[inline]
fn cmp_char_case_insensitive(a: char, b: char) -> Ordering {
    if a == b {
        return Ordering::Equal;
    }
    a.to_lowercase().cmp(b.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry<'a>(
        is_dir: bool,
        name: &'a str,
        mtime_ft: u64,
        type_label: &'a str,
        size: u64,
    ) -> SortKey<'a> {
        SortKey {
            is_dir,
            name,
            mtime_ft,
            type_label,
            size,
        }
    }

    #[test]
    fn natural_numeric_ordering() {
        assert_eq!(natural_cmp("file2", "file10"), Ordering::Less);
        assert_eq!(natural_cmp("file10", "file2"), Ordering::Greater);
        assert_eq!(natural_cmp("img1.png", "img2.png"), Ordering::Less);
        assert_eq!(natural_cmp("img2.png", "img10.png"), Ordering::Less);
        assert_eq!(natural_cmp("v1.2.10", "v1.2.2"), Ordering::Greater);
    }

    #[test]
    fn natural_case_insensitive() {
        assert_eq!(natural_cmp("File2", "file10"), Ordering::Less);
        assert_eq!(natural_cmp("Alpha", "alpha"), Ordering::Equal);
        assert_eq!(natural_cmp("README.md", "readme.md"), Ordering::Equal);
        assert_eq!(natural_cmp("a1b", "A1B"), Ordering::Equal);
        assert_eq!(natural_cmp("b", "A"), Ordering::Greater);
    }

    #[test]
    fn natural_leading_zeros() {
        assert_eq!(natural_cmp("file01", "file1"), Ordering::Less);
        assert_eq!(natural_cmp("file001", "file01"), Ordering::Less);
        assert_eq!(natural_cmp("file02", "file10"), Ordering::Less);
        assert_eq!(natural_cmp("file01a", "file1b"), Ordering::Less);
        assert_eq!(natural_cmp("file1a", "file01b"), Ordering::Less);
        assert_eq!(natural_cmp("00", "0"), Ordering::Less);
    }

    #[test]
    fn natural_huge_numbers_no_overflow() {
        let a = "item9999999999999999999999999999999999999999";
        let b = "item10000000000000000000000000000000000000000";
        assert_eq!(natural_cmp(a, b), Ordering::Less);
        assert_eq!(natural_cmp(b, a), Ordering::Greater);
        assert_eq!(natural_cmp(a, a), Ordering::Equal);
    }

    #[test]
    fn natural_prefix_and_empty() {
        assert_eq!(natural_cmp("", ""), Ordering::Equal);
        assert_eq!(natural_cmp("", "a"), Ordering::Less);
        assert_eq!(natural_cmp("a", ""), Ordering::Greater);
        assert_eq!(natural_cmp("file", "file1"), Ordering::Less);
        assert_eq!(natural_cmp("file1", "file"), Ordering::Greater);
    }

    #[test]
    fn natural_unicode_case_folding() {
        assert_eq!(natural_cmp("Łódź2", "łódź10"), Ordering::Less);
        assert_eq!(natural_cmp("Świat", "świat"), Ordering::Equal);
        assert_eq!(natural_cmp("Über1", "über2"), Ordering::Less);
    }

    #[test]
    fn folders_always_first_asc_and_desc() {
        let folder = entry(true, "Zebra", 10, "Folder", 0);
        let file = entry(false, "Alpha", 999, "Text", 5000);

        for col in [
            SortColumn::Name,
            SortColumn::Date,
            SortColumn::Type,
            SortColumn::Size,
        ] {
            for asc in [true, false] {
                assert_eq!(compare_entries(col, asc, folder, file), Ordering::Less);
                assert_eq!(compare_entries(col, asc, file, folder), Ordering::Greater);
            }
        }
    }

    #[test]
    fn sort_by_name_asc_and_desc() {
        let mut items = vec![
            entry(false, "file10.txt", 0, "TXT", 0),
            entry(true, "dir2", 0, "Folder", 0),
            entry(false, "file2.txt", 0, "TXT", 0),
            entry(true, "dir10", 0, "Folder", 0),
            entry(false, "File1.txt", 0, "TXT", 0),
        ];

        sort_by_key(&mut items, SortColumn::Name, true, |e| *e);
        let names: Vec<_> = items.iter().map(|e| e.name).collect();
        assert_eq!(names, vec!["dir2", "dir10", "File1.txt", "file2.txt", "file10.txt"]);

        sort_by_key(&mut items, SortColumn::Name, false, |e| *e);
        let names: Vec<_> = items.iter().map(|e| e.name).collect();
        assert_eq!(names, vec!["dir10", "dir2", "file10.txt", "file2.txt", "File1.txt"]);
    }

    #[test]
    fn sort_by_date_with_name_tiebreak() {
        let mut items = vec![
            entry(false, "note10.txt", 200, "TXT", 1),
            entry(false, "note2.txt", 200, "TXT", 1),
            entry(false, "old.txt", 100, "TXT", 1),
            entry(true, "folder", 50, "Folder", 0),
        ];

        sort_by_key(&mut items, SortColumn::Date, true, |e| *e);
        assert_eq!(
            items.iter().map(|e| e.name).collect::<Vec<_>>(),
            vec!["folder", "old.txt", "note2.txt", "note10.txt"]
        );

        sort_by_key(&mut items, SortColumn::Date, false, |e| *e);
        assert_eq!(
            items.iter().map(|e| e.name).collect::<Vec<_>>(),
            vec!["folder", "note2.txt", "note10.txt", "old.txt"]
        );
    }

    #[test]
    fn sort_by_type_and_size() {
        let mut items = vec![
            entry(false, "b10.png", 0, "PNG", 300),
            entry(false, "a.txt", 0, "TXT", 100),
            entry(false, "b2.png", 0, "PNG", 300),
            entry(false, "c.bin", 0, "BIN", 200),
        ];

        sort_by_key(&mut items, SortColumn::Type, true, |e| *e);
        assert_eq!(
            items.iter().map(|e| e.name).collect::<Vec<_>>(),
            vec!["c.bin", "b2.png", "b10.png", "a.txt"]
        );

        sort_by_key(&mut items, SortColumn::Type, false, |e| *e);
        assert_eq!(
            items.iter().map(|e| e.name).collect::<Vec<_>>(),
            vec!["a.txt", "b2.png", "b10.png", "c.bin"]
        );

        sort_by_key(&mut items, SortColumn::Size, true, |e| *e);
        assert_eq!(
            items.iter().map(|e| e.name).collect::<Vec<_>>(),
            vec!["a.txt", "c.bin", "b2.png", "b10.png"]
        );

        sort_by_key(&mut items, SortColumn::Size, false, |e| *e);
        assert_eq!(
            items.iter().map(|e| e.name).collect::<Vec<_>>(),
            vec!["b2.png", "b10.png", "c.bin", "a.txt"]
        );
    }

    #[test]
    fn sort_column_cycle() {
        assert_eq!(SortColumn::Name.next(), SortColumn::Date);
        assert_eq!(SortColumn::Date.next(), SortColumn::Size);
        assert_eq!(SortColumn::Size.next(), SortColumn::Type);
        assert_eq!(SortColumn::Type.next(), SortColumn::Name);
    }
}
