//! Fast, zero-dependency built-in `grep` command for `ferris-sh`.

use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

use crate::color;

const READ_BUF_CAPACITY: usize = 64 * 1024;
const BINARY_SNIFF_LEN: usize = 8 * 1024;
const SKIP_DIRS: &[&str] = &[".git", "target", "node_modules"];

/// Attempt to execute the built-in `grep` command.
///
/// Returns `Some(exit_code)` when `argv[0] == "grep"`, or `None` otherwise.
/// Exit codes follow POSIX `grep`: `0` on match, `1` on no match, `2` on error.
pub fn try_run(cwd: &Path, argv: &[String]) -> Option<i32> {
    if argv.first().map(String::as_str) != Some("grep") {
        return None;
    }
    let stdin = io::stdin();
    let stdout = io::stdout();
    let stderr = io::stderr();
    let mut reader = BufReader::with_capacity(READ_BUF_CAPACITY, stdin.lock());
    let mut out = BufWriter::with_capacity(READ_BUF_CAPACITY, stdout.lock());
    let mut err = stderr.lock();
    let code = run_with_io(
        cwd,
        &argv[1..],
        color::enabled(),
        &mut reader,
        &mut out,
        &mut err,
    );
    let _ = out.flush();
    Some(code)
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Flags {
    ignore_case: bool,
    line_numbers: bool,
    count_only: bool,
    invert: bool,
    recursive: bool,
}

#[derive(Debug, PartialEq, Eq)]
struct Options {
    flags: Flags,
    pattern: String,
    paths: Vec<String>,
}

fn parse_args(args: &[String]) -> Result<Options, String> {
    let mut flags = Flags::default();
    let mut positional: Vec<String> = Vec::new();
    let mut end_of_flags = false;

    for arg in args {
        if !end_of_flags && arg == "--" {
            end_of_flags = true;
            continue;
        }
        if !end_of_flags && arg.starts_with('-') && arg.len() > 1 {
            for ch in arg[1..].chars() {
                match ch {
                    'i' => flags.ignore_case = true,
                    'n' => flags.line_numbers = true,
                    'c' => flags.count_only = true,
                    'v' => flags.invert = true,
                    'r' | 'R' => flags.recursive = true,
                    other => {
                        return Err(format!("grep: unknown option '-{other}'"));
                    }
                }
            }
        } else {
            positional.push(arg.clone());
        }
    }

    if positional.is_empty() {
        return Err("usage: grep [-incvr] PATTERN [FILE...]".to_string());
    }

    let pattern = positional.remove(0);
    Ok(Options {
        flags,
        pattern,
        paths: positional,
    })
}

enum MatcherKind {
    Empty,
    Exact {
        needle: Vec<u8>,
        first: u8,
    },
    AsciiIgnoreCase {
        needle_lower: Vec<u8>,
        first_lower: u8,
        first_upper: u8,
    },
    UnicodeIgnoreCase {
        needle_lower: String,
    },
}

struct Matcher {
    kind: MatcherKind,
}

impl Matcher {
    fn new(pattern: &str, ignore_case: bool) -> Self {
        let kind = if pattern.is_empty() {
            MatcherKind::Empty
        } else if !ignore_case {
            let needle = pattern.as_bytes().to_vec();
            let first = needle[0];
            MatcherKind::Exact { needle, first }
        } else if pattern.is_ascii() {
            let needle_lower: Vec<u8> = pattern.bytes().map(|b| b.to_ascii_lowercase()).collect();
            let first_lower = needle_lower[0];
            let first_upper = first_lower.to_ascii_uppercase();
            MatcherKind::AsciiIgnoreCase {
                needle_lower,
                first_lower,
                first_upper,
            }
        } else {
            MatcherKind::UnicodeIgnoreCase {
                needle_lower: pattern.to_lowercase(),
            }
        };
        Self { kind }
    }

    #[inline]
    fn is_match(&self, line: &str) -> bool {
        match &self.kind {
            MatcherKind::Empty => true,
            MatcherKind::Exact { needle, first } => {
                find_exact(line.as_bytes(), needle, *first, 0).is_some()
            }
            MatcherKind::AsciiIgnoreCase {
                needle_lower,
                first_lower,
                first_upper,
            } => find_ascii_icase(
                line.as_bytes(),
                needle_lower,
                *first_lower,
                *first_upper,
                0,
            )
            .is_some(),
            MatcherKind::UnicodeIgnoreCase { needle_lower } => {
                line.to_lowercase().contains(needle_lower.as_str())
            }
        }
    }

    /// Collect non-overlapping byte-range matches `(start, end)` inside `line`.
    fn find_all(&self, line: &str) -> Vec<(usize, usize)> {
        let mut ranges = Vec::new();
        match &self.kind {
            MatcherKind::Empty => {}
            MatcherKind::Exact { needle, first } => {
                let hay = line.as_bytes();
                let nlen = needle.len();
                let mut pos = 0;
                while let Some(idx) = find_exact(hay, needle, *first, pos) {
                    ranges.push((idx, idx + nlen));
                    pos = idx + nlen;
                }
            }
            MatcherKind::AsciiIgnoreCase {
                needle_lower,
                first_lower,
                first_upper,
            } => {
                let hay = line.as_bytes();
                let nlen = needle_lower.len();
                let mut pos = 0;
                while let Some(idx) =
                    find_ascii_icase(hay, needle_lower, *first_lower, *first_upper, pos)
                {
                    ranges.push((idx, idx + nlen));
                    pos = idx + nlen;
                }
            }
            MatcherKind::UnicodeIgnoreCase { needle_lower } => {
                let needle_chars: Vec<char> = needle_lower.chars().collect();
                if needle_chars.is_empty() {
                    return ranges;
                }
                let mut byte_idx = 0;
                let char_entries: Vec<(usize, usize, char)> = line
                    .char_indices()
                    .flat_map(|(start, ch)| {
                        let end = start + ch.len_utf8();
                        ch.to_lowercase().map(move |lc| (start, end, lc))
                    })
                    .collect();
                let mut i = 0;
                while i + needle_chars.len() <= char_entries.len() {
                    let mut matched = true;
                    for (j, nc) in needle_chars.iter().enumerate() {
                        if char_entries[i + j].2 != *nc {
                            matched = false;
                            break;
                        }
                    }
                    if matched {
                        let start = char_entries[i].0;
                        let end = char_entries[i + needle_chars.len() - 1].1;
                        if start >= byte_idx {
                            ranges.push((start, end));
                            byte_idx = end;
                        }
                        i += needle_chars.len();
                    } else {
                        i += 1;
                    }
                }
            }
        }
        ranges
    }
}

#[inline]
fn find_exact(hay: &[u8], needle: &[u8], first: u8, start: usize) -> Option<usize> {
    let nlen = needle.len();
    if nlen == 0 || start + nlen > hay.len() {
        return None;
    }
    let last_start = hay.len() - nlen;
    let mut i = start;
    while i <= last_start {
        if hay[i] == first && hay[i..i + nlen] == *needle {
            return Some(i);
        }
        i += 1;
    }
    None
}

#[inline]
fn find_ascii_icase(
    hay: &[u8],
    needle_lower: &[u8],
    first_lower: u8,
    first_upper: u8,
    start: usize,
) -> Option<usize> {
    let nlen = needle_lower.len();
    if nlen == 0 || start + nlen > hay.len() {
        return None;
    }
    let last_start = hay.len() - nlen;
    let mut i = start;
    while i <= last_start {
        let b = hay[i];
        if (b == first_lower || b == first_upper)
            && hay[i..i + nlen]
                .iter()
                .zip(needle_lower.iter())
                .all(|(h, n)| h.to_ascii_lowercase() == *n)
        {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn paint_with(color_on: bool, code: fn(&str) -> String, s: &str) -> String {
    if !color_on || s.is_empty() {
        return s.to_owned();
    }
    code(s)
}

fn highlight_line(line: &str, matcher: &Matcher, color_on: bool) -> String {
    if !color_on {
        return line.to_owned();
    }
    let ranges = matcher.find_all(line);
    if ranges.is_empty() {
        return line.to_owned();
    }
    let mut out = String::with_capacity(line.len() + ranges.len() * 16);
    let mut cursor = 0;
    for (start, end) in ranges {
        if start > cursor {
            out.push_str(&line[cursor..start]);
        }
        out.push_str(&color::rust(&line[start..end]));
        cursor = end;
    }
    if cursor < line.len() {
        out.push_str(&line[cursor..]);
    }
    out
}

fn write_match_line<W: Write>(
    out: &mut W,
    label: Option<&str>,
    line_no: Option<usize>,
    content: &str,
    color_on: bool,
) -> io::Result<()> {
    let sep = paint_with(color_on, color::dim, ":");
    if let Some(name) = label {
        out.write_all(paint_with(color_on, color::cyan, name).as_bytes())?;
        out.write_all(sep.as_bytes())?;
    }
    if let Some(n) = line_no {
        let ns = n.to_string();
        out.write_all(paint_with(color_on, color::green, &ns).as_bytes())?;
        out.write_all(sep.as_bytes())?;
    }
    out.write_all(content.as_bytes())?;
    out.write_all(b"\n")
}

fn write_count_line<W: Write>(
    out: &mut W,
    label: Option<&str>,
    count: usize,
    color_on: bool,
) -> io::Result<()> {
    if let Some(name) = label {
        out.write_all(paint_with(color_on, color::cyan, name).as_bytes())?;
        out.write_all(paint_with(color_on, color::dim, ":").as_bytes())?;
    }
    writeln!(out, "{count}")
}

#[inline]
fn strip_line_ending(bytes: &[u8]) -> &[u8] {
    let b = bytes.strip_suffix(b"\n").unwrap_or(bytes);
    b.strip_suffix(b"\r").unwrap_or(b)
}

fn grep_reader<R: BufRead, W: Write>(
    reader: &mut R,
    matcher: &Matcher,
    flags: Flags,
    label: Option<&str>,
    color_on: bool,
    out: &mut W,
) -> io::Result<usize> {
    let mut buf = Vec::with_capacity(4096);
    let mut line_no: usize = 0;
    let mut matches: usize = 0;
    let highlight = color_on && !flags.invert && !flags.count_only;

    loop {
        buf.clear();
        let bytes_read = reader.read_until(b'\n', &mut buf)?;
        if bytes_read == 0 {
            break;
        }
        line_no += 1;
        let trimmed = strip_line_ending(&buf);
        let line_cow = String::from_utf8_lossy(trimmed);
        let line = line_cow.as_ref();

        let is_hit = matcher.is_match(line) ^ flags.invert;
        if is_hit {
            matches += 1;
            if !flags.count_only {
                let num = flags.line_numbers.then_some(line_no);
                if highlight {
                    let rendered = highlight_line(line, matcher, color_on);
                    write_match_line(out, label, num, &rendered, color_on)?;
                } else {
                    write_match_line(out, label, num, line, color_on)?;
                }
            }
        }
    }

    if flags.count_only {
        write_count_line(out, label, matches, color_on)?;
    }

    Ok(matches)
}

fn is_probably_binary(path: &Path) -> io::Result<bool> {
    use std::io::Read;
    let mut file = File::open(path)?;
    let mut sniff = [0u8; BINARY_SNIFF_LEN];
    let n = file.read(&mut sniff)?;
    Ok(sniff[..n].contains(&0))
}

fn grep_file<W: Write>(
    path: &Path,
    display_label: Option<&str>,
    matcher: &Matcher,
    flags: Flags,
    color_on: bool,
    out: &mut W,
) -> io::Result<usize> {
    if is_probably_binary(path)? {
        if flags.count_only {
            write_count_line(out, display_label, 0, color_on)?;
        }
        return Ok(0);
    }
    let file = File::open(path)?;
    let mut reader = BufReader::with_capacity(READ_BUF_CAPACITY, file);
    grep_reader(&mut reader, matcher, flags, display_label, color_on, out)
}

fn should_skip_dir(name: &std::ffi::OsStr) -> bool {
    let s = name.to_string_lossy();
    SKIP_DIRS.iter().any(|skip| *skip == s.as_ref())
}

fn collect_files_recursive(dir: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    let mut entries: Vec<_> = fs::read_dir(dir)?.collect::<io::Result<Vec<_>>>()?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            if !should_skip_dir(&entry.file_name()) {
                collect_files_recursive(&path, out)?;
            }
        } else if file_type.is_file() {
            out.push(path);
        }
    }
    Ok(())
}

fn format_display_path(cwd: &Path, path: &Path) -> String {
    path.strip_prefix(cwd)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn resolve_path(cwd: &Path, raw: &str) -> PathBuf {
    let p = Path::new(raw);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        cwd.join(p)
    }
}

fn run_with_io<R: BufRead, W: Write, E: Write>(
    cwd: &Path,
    args: &[String],
    color_on: bool,
    stdin: &mut R,
    out: &mut W,
    err: &mut E,
) -> i32 {
    let opts = match parse_args(args) {
        Ok(o) => o,
        Err(msg) => {
            let _ = writeln!(err, "{msg}");
            return 2;
        }
    };

    let matcher = Matcher::new(&opts.pattern, opts.flags.ignore_case);
    let mut total_matches: usize = 0;
    let mut had_error = false;

    if opts.paths.is_empty() && !opts.flags.recursive {
        match grep_reader(stdin, &matcher, opts.flags, None, color_on, out) {
            Ok(n) => total_matches += n,
            Err(e) => {
                let _ = writeln!(err, "grep: (stdin): {e}");
                had_error = true;
            }
        }
        return exit_code(total_matches, had_error);
    }

    let raw_targets: Vec<String> = if opts.paths.is_empty() {
        vec![".".to_string()]
    } else {
        opts.paths.clone()
    };

    let show_filename = opts.flags.recursive || raw_targets.len() > 1;

    for raw in &raw_targets {
        if raw == "-" {
            let label = show_filename.then_some("(standard input)");
            match grep_reader(stdin, &matcher, opts.flags, label, color_on, out) {
                Ok(n) => total_matches += n,
                Err(e) => {
                    let _ = writeln!(err, "grep: (standard input): {e}");
                    had_error = true;
                }
            }
            continue;
        }

        let resolved = resolve_path(cwd, raw);
        let meta = match fs::metadata(&resolved) {
            Ok(m) => m,
            Err(e) => {
                let _ = writeln!(err, "grep: {raw}: {e}");
                had_error = true;
                continue;
            }
        };

        if meta.is_dir() {
            if !opts.flags.recursive {
                let _ = writeln!(err, "grep: {raw}: is a directory");
                had_error = true;
                continue;
            }
            let mut files = Vec::new();
            if let Err(e) = collect_files_recursive(&resolved, &mut files) {
                let _ = writeln!(err, "grep: {raw}: {e}");
                had_error = true;
                continue;
            }
            for file in files {
                let display = format_display_path(cwd, &file);
                match grep_file(&file, Some(&display), &matcher, opts.flags, color_on, out) {
                    Ok(n) => total_matches += n,
                    Err(e) => {
                        let _ = writeln!(err, "grep: {display}: {e}");
                        had_error = true;
                    }
                }
            }
        } else {
            let label = show_filename.then_some(raw.as_str());
            match grep_file(&resolved, label, &matcher, opts.flags, color_on, out) {
                Ok(n) => total_matches += n,
                Err(e) => {
                    let _ = writeln!(err, "grep: {raw}: {e}");
                    had_error = true;
                }
            }
        }
    }

    exit_code(total_matches, had_error)
}

#[inline]
fn exit_code(total_matches: usize, had_error: bool) -> i32 {
    if had_error {
        2
    } else if total_matches > 0 {
        0
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn make_temp_dir(label: &str) -> PathBuf {
        let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "ferris_sh_grep_test_{}_{}_{}",
            std::process::id(),
            id,
            label
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|i| (*i).to_string()).collect()
    }

    fn exec(cwd: &Path, args: &[&str], stdin_data: &str) -> (i32, String, String) {
        exec_colored(cwd, args, stdin_data, false)
    }

    fn exec_colored(
        cwd: &Path,
        args: &[&str],
        stdin_data: &str,
        color_on: bool,
    ) -> (i32, String, String) {
        let mut reader = Cursor::new(stdin_data.as_bytes());
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = run_with_io(cwd, &s(args), color_on, &mut reader, &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    #[test]
    fn try_run_ignores_non_grep_commands() {
        let cwd = std::env::temp_dir();
        assert_eq!(try_run(&cwd, &[]), None);
        assert_eq!(try_run(&cwd, &s(&["ls", "-la"])), None);
        assert_eq!(try_run(&cwd, &s(&["cat", "foo.txt"])), None);
    }

    #[test]
    fn usage_and_unknown_flag_errors() {
        let cwd = std::env::temp_dir();
        let (code, out, err) = exec(&cwd, &[], "");
        assert_eq!(code, 2);
        assert!(out.is_empty());
        assert!(err.contains("usage:"));

        let (code, _, err) = exec(&cwd, &["-z", "foo"], "");
        assert_eq!(code, 2);
        assert!(err.contains("unknown option '-z'"));
    }

    #[test]
    fn stdin_exact_match_and_no_match() {
        let cwd = std::env::temp_dir();
        let input = "alpha\nbeta rust\ngamma\nRust\n";
        let (code, out, err) = exec(&cwd, &["rust"], input);
        assert_eq!(code, 0);
        assert!(err.is_empty());
        assert_eq!(out, "beta rust\n");

        let (code, out, err) = exec(&cwd, &["missing"], input);
        assert_eq!(code, 1);
        assert!(out.is_empty());
        assert!(err.is_empty());
    }

    #[test]
    fn ignore_case_ascii_and_unicode() {
        let cwd = std::env::temp_dir();
        let input = "hello\nRUST\nrUsT\nworld\n";
        let (code, out, _) = exec(&cwd, &["-i", "rust"], input);
        assert_eq!(code, 0);
        assert_eq!(out, "RUST\nrUsT\n");

        let uni = "café\nCAFÉ\ntea\n";
        let (code, out, _) = exec(&cwd, &["-i", "café"], uni);
        assert_eq!(code, 0);
        assert_eq!(out, "café\nCAFÉ\n");
    }

    #[test]
    fn line_numbers_and_combined_flags() {
        let cwd = std::env::temp_dir();
        let input = "one\nTwo ferris\nthree\nFERRIS four\n";
        let (code, out, _) = exec(&cwd, &["-in", "ferris"], input);
        assert_eq!(code, 0);
        assert_eq!(out, "2:Two ferris\n4:FERRIS four\n");
    }

    #[test]
    fn count_only_and_invert() {
        let cwd = std::env::temp_dir();
        let input = "keep\ndrop this\nkeep too\nDROP also\n";
        let (code, out, _) = exec(&cwd, &["-ic", "drop"], input);
        assert_eq!(code, 0);
        assert_eq!(out, "2\n");

        let (code, out, _) = exec(&cwd, &["-iv", "drop"], input);
        assert_eq!(code, 0);
        assert_eq!(out, "keep\nkeep too\n");

        let (code, out, _) = exec(&cwd, &["-ivc", "drop"], input);
        assert_eq!(code, 0);
        assert_eq!(out, "2\n");

        let (code, out, _) = exec(&cwd, &["-c", "nope"], input);
        assert_eq!(code, 1);
        assert_eq!(out, "0\n");
    }

    #[test]
    fn double_dash_allows_pattern_starting_with_dash() {
        let cwd = std::env::temp_dir();
        let input = "plain\n-flag\nother\n";
        let (code, out, _) = exec(&cwd, &["--", "-flag"], input);
        assert_eq!(code, 0);
        assert_eq!(out, "-flag\n");
    }

    #[test]
    fn rust_orange_highlights_multiple_matches() {
        let cwd = std::env::temp_dir();
        let input = "foo bar foo baz\n";
        let (code, out, _) = exec_colored(&cwd, &["foo"], input, true);
        assert_eq!(code, 0);
        let expected_hit = color::rust("foo");
        assert_eq!(out, format!("{expected_hit} bar {expected_hit} baz\n"));

        // Plain output when color is disabled.
        let (code, out, _) = exec_colored(&cwd, &["foo"], input, false);
        assert_eq!(code, 0);
        assert_eq!(out, "foo bar foo baz\n");

        // Empty pattern matches every line without looping.
        let (code, out, _) = exec_colored(&cwd, &[""], "abc\ndef\n", true);
        assert_eq!(code, 0);
        assert_eq!(out, "abc\ndef\n");
    }

    #[test]
    fn crlf_lines_are_stripped_cleanly() {
        let cwd = std::env::temp_dir();
        let (code, out, _) = exec(&cwd, &["-n", "hi"], "no\r\nhi there\r\n");
        assert_eq!(code, 0);
        assert_eq!(out, "2:hi there\n");
    }

    #[test]
    fn recursive_walk_skips_ignored_dirs_and_binaries() {
        let dir = make_temp_dir("recursive");
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::create_dir_all(dir.join(".git")).unwrap();
        fs::create_dir_all(dir.join("target")).unwrap();
        fs::create_dir_all(dir.join("node_modules")).unwrap();

        fs::write(dir.join("root.txt"), "needle in root\nother\n").unwrap();
        fs::write(dir.join("src/lib.rs"), "fn f() { /* needle */ }\n").unwrap();
        fs::write(dir.join("src/bin.dat"), b"needle\0binary\n").unwrap();
        fs::write(dir.join(".git/config"), "needle in git\n").unwrap();
        fs::write(dir.join("target/out.txt"), "needle in target\n").unwrap();
        fs::write(dir.join("node_modules/pkg.js"), "needle in nm\n").unwrap();

        let (code, out, err) = exec(&dir, &["-rn", "needle"], "");
        assert_eq!(code, 0);
        assert!(err.is_empty());
        assert_eq!(
            out,
            "root.txt:1:needle in root\nsrc/lib.rs:1:fn f() { /* needle */ }\n"
        );

        let (code, out, _) = exec(&dir, &["-rc", "needle"], "");
        assert_eq!(code, 0);
        assert_eq!(out, "root.txt:1\nsrc/bin.dat:0\nsrc/lib.rs:1\n");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn file_errors_and_multiple_files() {
        let dir = make_temp_dir("multi");
        fs::write(dir.join("a.txt"), "ferris\n").unwrap();
        fs::write(dir.join("b.txt"), "other\nferris\n").unwrap();

        let (code, out, err) = exec(&dir, &["-n", "ferris", "a.txt", "b.txt"], "");
        assert_eq!(code, 0);
        assert!(err.is_empty());
        assert_eq!(out, "a.txt:1:ferris\nb.txt:2:ferris\n");

        let (code, _, err) = exec(&dir, &["ferris", "missing.txt"], "");
        assert_eq!(code, 2);
        assert!(err.contains("missing.txt"));

        let (code, _, err) = exec(&dir, &["ferris", "."], "");
        assert_eq!(code, 2);
        assert!(err.contains("is a directory"));

        let _ = fs::remove_dir_all(&dir);
    }
}
