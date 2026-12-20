//! Built-in colored `diff` command with unified hunk output.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::color;

const DEFAULT_CONTEXT: usize = 3;
const MAX_LCS_CELLS: usize = 4_000_000;

/// Attempt to execute the built-in `diff` command.
///
/// Returns `None` if `argv[0]` is not `"diff"`.
/// Exit codes follow POSIX `diff`: `0` if identical, `1` if different, `2` on error.
pub fn try_run(cwd: &Path, argv: &[String]) -> Option<i32> {
    if argv.first().map(String::as_str) != Some("diff") {
        return None;
    }
    Some(run(cwd, &argv[1..]))
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct DiffOptions {
    context: usize,
    brief: bool,
    ignore_case: bool,
    no_color: bool,
    show_help: bool,
    left: String,
    right: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Edit {
    Equal(usize, usize),
    Delete(usize),
    Insert(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Hunk {
    old_start: usize,
    old_count: usize,
    new_start: usize,
    new_count: usize,
    edits: Vec<Edit>,
}

fn run(cwd: &Path, args: &[String]) -> i32 {
    let opts = match parse_args(args) {
        Ok(o) => o,
        Err(msg) => {
            let _ = writeln!(io::stderr(), "diff: {msg}");
            return 2;
        }
    };

    if opts.show_help {
        print_usage();
        return 0;
    }

    let left_path = resolve_path(cwd, &opts.left);
    let right_path = resolve_path(cwd, &opts.right);

    let left_bytes = match read_regular_file(&left_path, &opts.left) {
        Ok(b) => b,
        Err(msg) => {
            let _ = writeln!(io::stderr(), "diff: {msg}");
            return 2;
        }
    };
    let right_bytes = match read_regular_file(&right_path, &opts.right) {
        Ok(b) => b,
        Err(msg) => {
            let _ = writeln!(io::stderr(), "diff: {msg}");
            return 2;
        }
    };

    if left_bytes == right_bytes {
        return 0;
    }

    if is_binary(&left_bytes) || is_binary(&right_bytes) {
        let _ = writeln!(
            io::stdout(),
            "Binary files {} and {} differ",
            opts.left,
            opts.right
        );
        return 1;
    }

    let left_text = String::from_utf8_lossy(&left_bytes);
    let right_text = String::from_utf8_lossy(&right_bytes);
    let left_lines = split_lines(&left_text);
    let right_lines = split_lines(&right_text);

    let edits = compute_edits(&left_lines, &right_lines, opts.ignore_case);
    let hunks = build_hunks(&edits, opts.context);

    if hunks.is_empty() {
        return 0;
    }

    let mut stdout = io::stdout().lock();
    if opts.brief {
        let _ = writeln!(stdout, "Files {} and {} differ", opts.left, opts.right);
        return 1;
    }

    let use_color = !opts.no_color && color::enabled();
    let rendered = format_unified(&opts.left, &opts.right, &left_lines, &right_lines, &hunks, use_color);
    let _ = write!(stdout, "{rendered}");
    1
}

fn print_usage() {
    let mut stdout = io::stdout();
    let _ = writeln!(
        stdout,
        "Usage: diff [OPTION]... FILE1 FILE2\n\
         Compare files line by line.\n\
         \n\
         Options:\n\
         \x20 -u, --unified[=NUM]   output NUM (default 3) lines of unified context\n\
         \x20 -U NUM                output NUM lines of unified context\n\
         \x20 -q, --brief           report only when files differ\n\
         \x20 -i, --ignore-case     ignore case differences in line contents\n\
         \x20 --no-color            disable ANSI color output\n\
         \x20 -h, --help            display this help and exit"
    );
}

fn parse_args(args: &[String]) -> Result<DiffOptions, String> {
    let mut context = DEFAULT_CONTEXT;
    let mut brief = false;
    let mut ignore_case = false;
    let mut no_color = false;
    let mut show_help = false;
    let mut positional: Vec<String> = Vec::new();
    let mut end_of_opts = false;

    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if end_of_opts {
            positional.push(args[i].clone());
            i += 1;
            continue;
        }
        match arg {
            "--" => end_of_opts = true,
            "-h" | "--help" => show_help = true,
            "-u" | "--unified" => context = DEFAULT_CONTEXT,
            "-q" | "--brief" => brief = true,
            "-i" | "--ignore-case" => ignore_case = true,
            "--no-color" => no_color = true,
            "-U" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| "option requires an argument -- 'U'".to_string())?;
                context = parse_context_num(val)?;
            }
            s if s.starts_with("--unified=") => {
                context = parse_context_num(&s["--unified=".len()..])?;
            }
            s if s.starts_with("-U") && s.len() > 2 => {
                context = parse_context_num(&s[2..])?;
            }
            s if s.starts_with("-u") && s.len() > 2 => {
                context = parse_context_num(&s[2..])?;
            }
            s if s.starts_with('-') && s.len() > 1 && !s.starts_with("--") => {
                for ch in s[1..].chars() {
                    match ch {
                        'u' => context = DEFAULT_CONTEXT,
                        'q' => brief = true,
                        'i' => ignore_case = true,
                        'h' => show_help = true,
                        other => return Err(format!("invalid option -- '{other}'")),
                    }
                }
            }
            s if s.starts_with("--") => {
                return Err(format!("unrecognized option '{s}'"));
            }
            _ => positional.push(args[i].clone()),
        }
        i += 1;
    }

    if show_help {
        return Ok(DiffOptions {
            context,
            brief,
            ignore_case,
            no_color,
            show_help: true,
            left: String::new(),
            right: String::new(),
        });
    }

    if positional.len() < 2 {
        return Err("missing operand: expected two file paths".to_string());
    }
    if positional.len() > 2 {
        return Err(format!("extra operand '{}'", positional[2]));
    }

    Ok(DiffOptions {
        context,
        brief,
        ignore_case,
        no_color,
        show_help: false,
        left: positional.remove(0),
        right: positional.remove(0),
    })
}

fn parse_context_num(raw: &str) -> Result<usize, String> {
    raw.parse::<usize>()
        .map_err(|_| format!("invalid context length '{raw}'"))
}

fn resolve_path(cwd: &Path, raw: &str) -> PathBuf {
    let p = Path::new(raw);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        cwd.join(p)
    }
}

fn read_regular_file(path: &Path, display: &str) -> Result<Vec<u8>, String> {
    let meta = fs::metadata(path).map_err(|e| format!("{display}: {e}"))?;
    if meta.is_dir() {
        return Err(format!("{display}: is a directory"));
    }
    fs::read(path).map_err(|e| format!("{display}: {e}"))
}

fn is_binary(bytes: &[u8]) -> bool {
    let sample_len = bytes.len().min(8192);
    bytes[..sample_len].contains(&0)
}

fn split_lines(text: &str) -> Vec<&str> {
    if text.is_empty() {
        return Vec::new();
    }
    text.lines().collect()
}

fn lines_equal(a: &str, b: &str, ignore_case: bool) -> bool {
    if ignore_case {
        a.eq_ignore_ascii_case(b)
    } else {
        a == b
    }
}

/// Compute an edit script transforming `old` into `new`.
///
/// Trims common prefix/suffix first, then uses DP LCS on the changed middle
/// slice (falling back to bounded lookahead if the changed region is huge).
fn compute_edits(old: &[&str], new: &[&str], ignore_case: bool) -> Vec<Edit> {
    let mut prefix = 0;
    while prefix < old.len()
        && prefix < new.len()
        && lines_equal(old[prefix], new[prefix], ignore_case)
    {
        prefix += 1;
    }

    let mut suffix = 0;
    while suffix < old.len() - prefix
        && suffix < new.len() - prefix
        && lines_equal(
            old[old.len() - 1 - suffix],
            new[new.len() - 1 - suffix],
            ignore_case,
        )
    {
        suffix += 1;
    }

    let old_mid_end = old.len() - suffix;
    let new_mid_end = new.len() - suffix;
    let old_mid = &old[prefix..old_mid_end];
    let new_mid = &new[prefix..new_mid_end];

    let mut edits = Vec::with_capacity(old.len().max(new.len()));
    for idx in 0..prefix {
        edits.push(Edit::Equal(idx, idx));
    }

    let mid_cells = old_mid.len().saturating_mul(new_mid.len());
    if old_mid.is_empty() {
        for j in 0..new_mid.len() {
            edits.push(Edit::Insert(prefix + j));
        }
    } else if new_mid.is_empty() {
        for i in 0..old_mid.len() {
            edits.push(Edit::Delete(prefix + i));
        }
    } else if mid_cells <= MAX_LCS_CELLS {
        lcs_edits(old_mid, new_mid, prefix, prefix, ignore_case, &mut edits);
    } else {
        fallback_edits(old_mid, new_mid, prefix, prefix, ignore_case, &mut edits);
    }

    for k in 0..suffix {
        edits.push(Edit::Equal(old_mid_end + k, new_mid_end + k));
    }

    edits
}

fn lcs_edits(
    old: &[&str],
    new: &[&str],
    old_offset: usize,
    new_offset: usize,
    ignore_case: bool,
    out: &mut Vec<Edit>,
) {
    let m = old.len();
    let n = new.len();
    let cols = n + 1;
    let mut dp = vec![0u32; (m + 1) * cols];

    for i in (0..m).rev() {
        for j in (0..n).rev() {
            let val = if lines_equal(old[i], new[j], ignore_case) {
                dp[(i + 1) * cols + (j + 1)] + 1
            } else {
                dp[(i + 1) * cols + j].max(dp[i * cols + (j + 1)])
            };
            dp[i * cols + j] = val;
        }
    }

    let mut i = 0;
    let mut j = 0;
    while i < m && j < n {
        if lines_equal(old[i], new[j], ignore_case) {
            out.push(Edit::Equal(old_offset + i, new_offset + j));
            i += 1;
            j += 1;
        } else if dp[(i + 1) * cols + j] >= dp[i * cols + (j + 1)] {
            out.push(Edit::Delete(old_offset + i));
            i += 1;
        } else {
            out.push(Edit::Insert(new_offset + j));
            j += 1;
        }
    }
    while i < m {
        out.push(Edit::Delete(old_offset + i));
        i += 1;
    }
    while j < n {
        out.push(Edit::Insert(new_offset + j));
        j += 1;
    }
}

/// Bounded lookahead diff used when the changed region exceeds `MAX_LCS_CELLS`.
fn fallback_edits(
    old: &[&str],
    new: &[&str],
    old_offset: usize,
    new_offset: usize,
    ignore_case: bool,
    out: &mut Vec<Edit>,
) {
    const WINDOW: usize = 64;
    let mut i = 0;
    let mut j = 0;
    while i < old.len() && j < new.len() {
        if lines_equal(old[i], new[j], ignore_case) {
            out.push(Edit::Equal(old_offset + i, new_offset + j));
            i += 1;
            j += 1;
            continue;
        }

        let mut best: Option<(usize, usize)> = None;
        let max_d = WINDOW;
        'search: for d in 1..=max_d {
            for di in 0..=d {
                let dj = d - di;
                if i + di < old.len()
                    && j + dj < new.len()
                    && lines_equal(old[i + di], new[j + dj], ignore_case)
                {
                    best = Some((di, dj));
                    break 'search;
                }
            }
        }

        if let Some((di, dj)) = best {
            for k in 0..di {
                out.push(Edit::Delete(old_offset + i + k));
            }
            for k in 0..dj {
                out.push(Edit::Insert(new_offset + j + k));
            }
            i += di;
            j += dj;
        } else {
            out.push(Edit::Delete(old_offset + i));
            out.push(Edit::Insert(new_offset + j));
            i += 1;
            j += 1;
        }
    }
    while i < old.len() {
        out.push(Edit::Delete(old_offset + i));
        i += 1;
    }
    while j < new.len() {
        out.push(Edit::Insert(new_offset + j));
        j += 1;
    }
}

fn build_hunks(edits: &[Edit], context: usize) -> Vec<Hunk> {
    let mut change_ranges: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < edits.len() {
        if !matches!(edits[i], Edit::Equal(_, _)) {
            let start = i;
            while i < edits.len() && !matches!(edits[i], Edit::Equal(_, _)) {
                i += 1;
            }
            change_ranges.push((start, i));
        } else {
            i += 1;
        }
    }

    if change_ranges.is_empty() {
        return Vec::new();
    }

    let mut groups: Vec<(usize, usize)> = Vec::new();
    for (c_start, c_end) in change_ranges {
        let h_start = c_start.saturating_sub(context);
        let h_end = (c_end + context).min(edits.len());
        if let Some(last) = groups.last_mut() {
            if h_start <= last.1 {
                last.1 = h_end.max(last.1);
                continue;
            }
        }
        groups.push((h_start, h_end));
    }

    groups
        .into_iter()
        .map(|(h_start, h_end)| {
            let slice = edits[h_start..h_end].to_vec();
            let mut old_count = 0usize;
            let mut new_count = 0usize;
            let mut old_first: Option<usize> = None;
            let mut new_first: Option<usize> = None;

            for e in &slice {
                match *e {
                    Edit::Equal(oi, ni) => {
                        old_first.get_or_insert(oi + 1);
                        new_first.get_or_insert(ni + 1);
                        old_count += 1;
                        new_count += 1;
                    }
                    Edit::Delete(oi) => {
                        old_first.get_or_insert(oi + 1);
                        old_count += 1;
                    }
                    Edit::Insert(ni) => {
                        new_first.get_or_insert(ni + 1);
                        new_count += 1;
                    }
                }
            }

            let old_start = old_first.unwrap_or_else(|| prior_old_line(edits, h_start));
            let new_start = new_first.unwrap_or_else(|| prior_new_line(edits, h_start));

            Hunk {
                old_start,
                old_count,
                new_start,
                new_count,
                edits: slice,
            }
        })
        .collect()
}

fn prior_old_line(edits: &[Edit], idx: usize) -> usize {
    edits[..idx]
        .iter()
        .rev()
        .find_map(|e| match *e {
            Edit::Equal(oi, _) | Edit::Delete(oi) => Some(oi + 1),
            Edit::Insert(_) => None,
        })
        .unwrap_or(0)
}

fn prior_new_line(edits: &[Edit], idx: usize) -> usize {
    edits[..idx]
        .iter()
        .rev()
        .find_map(|e| match *e {
            Edit::Equal(_, ni) | Edit::Insert(ni) => Some(ni + 1),
            Edit::Delete(_) => None,
        })
        .unwrap_or(0)
}

fn format_range(start: usize, count: usize) -> String {
    if count == 1 {
        format!("{start}")
    } else {
        format!("{start},{count}")
    }
}

fn format_unified(
    left_label: &str,
    right_label: &str,
    old_lines: &[&str],
    new_lines: &[&str],
    hunks: &[Hunk],
    use_color: bool,
) -> String {
    let mut out = String::new();
    let header_old = format!("--- {left_label}");
    let header_new = format!("+++ {right_label}");

    if use_color {
        out.push_str(&color::dim(&header_old));
        out.push('\n');
        out.push_str(&color::dim(&header_new));
        out.push('\n');
    } else {
        out.push_str(&header_old);
        out.push('\n');
        out.push_str(&header_new);
        out.push('\n');
    }

    for hunk in hunks {
        let hunk_hdr = format!(
            "@@ -{} +{} @@",
            format_range(hunk.old_start, hunk.old_count),
            format_range(hunk.new_start, hunk.new_count)
        );
        if use_color {
            out.push_str(&color::cyan(&hunk_hdr));
        } else {
            out.push_str(&hunk_hdr);
        }
        out.push('\n');

        for edit in &hunk.edits {
            match *edit {
                Edit::Equal(oi, _) => {
                    out.push(' ');
                    out.push_str(old_lines[oi]);
                    out.push('\n');
                }
                Edit::Delete(oi) => {
                    let line = format!("-{}", old_lines[oi]);
                    if use_color {
                        out.push_str(&color::red(&line));
                    } else {
                        out.push_str(&line);
                    }
                    out.push('\n');
                }
                Edit::Insert(ni) => {
                    let line = format!("+{}", new_lines[ni]);
                    if use_color {
                        out.push_str(&color::green(&line));
                    } else {
                        out.push_str(&line);
                    }
                    out.push('\n');
                }
            }
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn s(v: &str) -> String {
        v.to_string()
    }

    fn make_temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "ferris_diff_test_{tag}_{}_{}",
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn try_run_ignores_other_commands() {
        let dir = Path::new(".");
        assert_eq!(try_run(dir, &[s("ls")]), None);
        assert_eq!(try_run(dir, &[]), None);
    }

    #[test]
    fn parse_args_defaults_and_flags() {
        let opts = parse_args(&[s("a.txt"), s("b.txt")]).unwrap();
        assert_eq!(opts.context, 3);
        assert!(!opts.brief);
        assert!(!opts.ignore_case);
        assert!(!opts.no_color);
        assert_eq!(opts.left, "a.txt");
        assert_eq!(opts.right, "b.txt");

        let opts = parse_args(&[s("-U"), s("5"), s("-qi"), s("--no-color"), s("a"), s("b")]).unwrap();
        assert_eq!(opts.context, 5);
        assert!(opts.brief);
        assert!(opts.ignore_case);
        assert!(opts.no_color);

        let opts = parse_args(&[s("--unified=0"), s("a"), s("b")]).unwrap();
        assert_eq!(opts.context, 0);

        let opts = parse_args(&[s("-u2"), s("a"), s("b")]).unwrap();
        assert_eq!(opts.context, 2);

        let opts = parse_args(&[s("--"), s("-a"), s("-b")]).unwrap();
        assert_eq!(opts.left, "-a");
        assert_eq!(opts.right, "-b");
    }

    #[test]
    fn parse_args_errors() {
        assert!(parse_args(&[]).is_err());
        assert!(parse_args(&[s("only_one")]).is_err());
        assert!(parse_args(&[s("a"), s("b"), s("c")]).is_err());
        assert!(parse_args(&[s("-z"), s("a"), s("b")]).is_err());
        assert!(parse_args(&[s("--bogus"), s("a"), s("b")]).is_err());
        assert!(parse_args(&[s("-U"), s("nope"), s("a"), s("b")]).is_err());
        assert!(parse_args(&[s("-U")]).is_err());
    }

    #[test]
    fn identical_and_empty_inputs_produce_no_hunks() {
        let a = split_lines("");
        let b = split_lines("");
        let edits = compute_edits(&a, &b, false);
        assert!(build_hunks(&edits, 3).is_empty());

        let c = split_lines("alpha\nbeta\n");
        let edits = compute_edits(&c, &c, false);
        assert!(build_hunks(&edits, 3).is_empty());
    }

    #[test]
    fn single_line_replacement_plain_and_colored() {
        let old = split_lines("one\ntwo\nthree\n");
        let new = split_lines("one\nTWO\nthree\n");
        let edits = compute_edits(&old, &new, false);
        let hunks = build_hunks(&edits, 3);
        assert_eq!(hunks.len(), 1);

        let plain = format_unified("a.txt", "b.txt", &old, &new, &hunks, false);
        let expected = "\
--- a.txt
+++ b.txt
@@ -1,3 +1,3 @@
 one
-two
+TWO
 three
";
        assert_eq!(plain, expected);

        let colored = format_unified("a.txt", "b.txt", &old, &new, &hunks, true);
        assert!(colored.contains("\x1b[2m--- a.txt\x1b[0m"));
        assert!(colored.contains("\x1b[2m+++ b.txt\x1b[0m"));
        assert!(colored.contains("\x1b[31m-two\x1b[0m"));
        assert!(colored.contains("\x1b[32m+TWO\x1b[0m"));
        assert!(colored.contains("\x1b[36m@@ -1,3 +1,3 @@\x1b[0m"));
    }

    #[test]
    fn ignore_case_produces_no_hunks() {
        let old = split_lines("Hello\nWorld\n");
        let new = split_lines("hello\nworld\n");
        let edits = compute_edits(&old, &new, true);
        assert!(build_hunks(&edits, 3).is_empty());
    }

    #[test]
    fn separate_and_merged_hunks() {
        let old: Vec<&str> = vec![
            "l1", "l2", "l3", "l4", "l5", "l6", "l7", "l8", "l9", "l10", "l11",
        ];
        let mut new = old.clone();
        new[1] = "L2";
        new[9] = "L10";

        let edits = compute_edits(&old, &new, false);
        let sep = build_hunks(&edits, 1);
        assert_eq!(sep.len(), 2);
        assert_eq!(sep[0].old_start, 1);
        assert_eq!(sep[0].old_count, 3);
        assert_eq!(sep[1].old_start, 9);
        assert_eq!(sep[1].old_count, 3);

        let merged = build_hunks(&edits, 4);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].old_start, 1);
        assert_eq!(merged[0].old_count, 11);
    }

    #[test]
    fn insert_into_empty_and_delete_all() {
        let empty = split_lines("");
        let full = split_lines("a\nb\n");

        let edits = compute_edits(&empty, &full, false);
        let hunks = build_hunks(&edits, 3);
        let out = format_unified("empty", "full", &empty, &full, &hunks, false);
        assert!(out.contains("@@ -0,0 +1,2 @@\n+a\n+b\n"));

        let edits = compute_edits(&full, &empty, false);
        let hunks = build_hunks(&edits, 3);
        let out = format_unified("full", "empty", &full, &empty, &hunks, false);
        assert!(out.contains("@@ -1,2 +0,0 @@\n-a\n-b\n"));
    }

    #[test]
    fn zero_context_omits_equal_lines() {
        let old = split_lines("a\nb\nc\nd\ne\n");
        let new = split_lines("a\nb\nC\nd\ne\n");
        let edits = compute_edits(&old, &new, false);
        let hunks = build_hunks(&edits, 0);
        let out = format_unified("a", "b", &old, &new, &hunks, false);
        assert_eq!(out, "--- a\n+++ b\n@@ -3 +3 @@\n-c\n+C\n");
    }

    #[test]
    fn fallback_diff_handles_differences() {
        let old = split_lines("a\nb\nc\nd\n");
        let new = split_lines("a\nx\nc\nd\ny\n");
        let mut edits = Vec::new();
        fallback_edits(&old, &new, 0, 0, false, &mut edits);
        let hunks = build_hunks(&edits, 1);
        let out = format_unified("a", "b", &old, &new, &hunks, false);
        assert!(out.contains("-b\n+x\n"));
        assert!(out.contains("+y\n"));
    }

    #[test]
    fn try_run_exit_codes_with_temp_files() {
        let dir = make_temp_dir("exit_codes");
        let a = dir.join("a.txt");
        let b = dir.join("b.txt");
        let c = dir.join("c.txt");
        fs::write(&a, "hello\nworld\n").unwrap();
        fs::write(&b, "hello\nworld\n").unwrap();
        fs::write(&c, "hello\nferris\n").unwrap();

        assert_eq!(try_run(&dir, &[s("diff"), s("a.txt"), s("b.txt")]), Some(0));
        assert_eq!(
            try_run(&dir, &[s("diff"), s("-u"), s("--no-color"), s("a.txt"), s("c.txt")]),
            Some(1)
        );
        assert_eq!(
            try_run(&dir, &[s("diff"), s("-q"), s("a.txt"), s("c.txt")]),
            Some(1)
        );
        assert_eq!(
            try_run(&dir, &[s("diff"), s("missing.txt"), s("b.txt")]),
            Some(2)
        );
        assert_eq!(try_run(&dir, &[s("diff"), s("only_one.txt")]), Some(2));
        assert_eq!(try_run(&dir, &[s("diff"), s("--help")]), Some(0));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn binary_detection_and_crlf_handling() {
        assert!(is_binary(b"abc\0def"));
        assert!(!is_binary(b"hello\r\nworld\n"));
        assert_eq!(split_lines("a\r\nb\r\n"), vec!["a", "b"]);
    }
}
