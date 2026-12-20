//! ferris-find: blazing-fast fuzzy file & Start Menu app finder. std only.
//!
//! Usage: ferris-find <query> [--dir <path>] [--apps] [--limit <N>] [--no-color]

use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;
use std::time::Instant;

const ORANGE: &str = "\x1b[1;38;2;222;94;40m";
const DIM: &str = "\x1b[2m";
const RESET: &str = "\x1b[0m";
const SKIP_DIRS: &[&str] = &[".git", "node_modules", "target"];
const DEFAULT_DEPTH: usize = 5;

// ---------------------------------------------------------------- scoring ---
const SCORE_MATCH: i32 = 16;
const BONUS_PREFIX: i32 = 24;
const BONUS_BOUNDARY: i32 = 14;
const BONUS_CAMEL: i32 = 10;
const BONUS_CONSECUTIVE: i32 = 12;
const BONUS_EXACT_CASE: i32 = 1;
const PENALTY_GAP_START: i32 = 3;
const PENALTY_GAP_EXT: i32 = 1;
const NEG: i32 = i32::MIN / 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    pub score: i32,
    /// char indices into the candidate that were matched
    pub positions: Vec<usize>,
}

#[inline]
fn fold(c: char) -> char {
    if c.is_ascii() {
        c.to_ascii_lowercase()
    } else {
        c.to_lowercase().next().unwrap_or(c)
    }
}

#[inline]
fn is_sep(c: char) -> bool {
    matches!(c, '/' | '\\' | '_' | '-' | '.' | ' ' | '(' | ')' | '[' | ']' | ',' | '+')
}

/// Positional bonus for matching candidate char at index `j`.
fn char_bonus(cand: &[char], j: usize) -> i32 {
    if j == 0 {
        return BONUS_PREFIX;
    }
    let (prev, cur) = (cand[j - 1], cand[j]);
    if is_sep(prev) {
        BONUS_BOUNDARY
    } else if prev.is_lowercase() && cur.is_uppercase() {
        BONUS_CAMEL
    } else if !prev.is_numeric() && cur.is_numeric() {
        BONUS_CAMEL / 2
    } else {
        0
    }
}

/// Optimal fuzzy alignment of `query` against `cand` (both as chars).
/// Returns None when not every query char appears in order.
pub fn fuzzy_match(query: &[char], cand: &[char]) -> Option<Match> {
    let (m, n) = (query.len(), cand.len());
    if m == 0 {
        return Some(Match { score: 0, positions: vec![] });
    }
    if m > n {
        return None;
    }
    let qf: Vec<char> = query.iter().map(|&c| fold(c)).collect();
    let cf: Vec<char> = cand.iter().map(|&c| fold(c)).collect();

    // Fast subsequence rejection.
    {
        let mut qi = 0;
        for &c in &cf {
            if c == qf[qi] {
                qi += 1;
                if qi == m {
                    break;
                }
            }
        }
        if qi < m {
            return None;
        }
    }

    let bonus: Vec<i32> = (0..n).map(|j| char_bonus(cand, j)).collect();
    // dp[i*n+j]: best score with query[i] matched at cand[j].
    // from[i*n+j]: index k of query[i-1]'s match (usize::MAX for i==0).
    let mut dp = vec![NEG; m * n];
    let mut from = vec![usize::MAX; m * n];

    for j in 0..n {
        if cf[j] == qf[0] {
            let mut s = SCORE_MATCH + bonus[j] - (j as i32).min(12) / 3; // mild lead penalty
            if cand[j] == query[0] {
                s += BONUS_EXACT_CASE;
            }
            dp[j] = s;
        }
    }
    for i in 1..m {
        let (prev_row, cur_row) = (i - 1, i);
        // best_gap: best (prev score - gap penalty) for k < j-1, carried along j.
        let mut best_gap = NEG;
        let mut best_gap_k = usize::MAX;
        for j in i..n {
            // extend gap candidates
            if best_gap > NEG {
                best_gap -= PENALTY_GAP_EXT;
            }
            if j >= 2 {
                let k = j - 2;
                let v = dp[prev_row * n + k];
                if v > NEG && v - PENALTY_GAP_START > best_gap {
                    best_gap = v - PENALTY_GAP_START;
                    best_gap_k = k;
                }
            }
            if cf[j] != qf[i] {
                continue;
            }
            let mut base = SCORE_MATCH + bonus[j];
            if cand[j] == query[i] {
                base += BONUS_EXACT_CASE;
            }
            let consec = dp[prev_row * n + j - 1];
            let mut best = NEG;
            let mut bk = usize::MAX;
            if consec > NEG {
                // consecutive run: at least as good as the boundary bonus it continues
                best = consec + BONUS_CONSECUTIVE.max(bonus[j]);
                bk = j - 1;
            }
            if best_gap > NEG && best_gap > best {
                best = best_gap;
                bk = best_gap_k;
            }
            if bk != usize::MAX {
                dp[cur_row * n + j] = best + base;
                from[cur_row * n + j] = bk;
            }
        }
    }

    let last = (m - 1) * n;
    let (mut bj, mut bs) = (usize::MAX, NEG);
    for j in (m - 1)..n {
        if dp[last + j] > bs {
            bs = dp[last + j];
            bj = j;
        }
    }
    if bj == usize::MAX {
        return None;
    }
    let mut positions = vec![0; m];
    let mut j = bj;
    for i in (0..m).rev() {
        positions[i] = j;
        j = from[i * n + j];
    }
    // Prefer shorter candidates slightly.
    let score = bs - (n as i32 - m as i32).max(0) / 8;
    Some(Match { score, positions })
}

// ------------------------------------------------------------ candidates ---
#[derive(Debug, Clone)]
pub struct Candidate {
    /// What is displayed and matched (relative path or app name).
    pub display: String,
    /// Char index where the file-name part of `display` starts.
    pub name_start: usize,
    /// Full path (shown dimmed for apps).
    pub full: PathBuf,
}

#[derive(Debug, Clone)]
pub struct Hit {
    pub idx: usize,
    pub m: Match,
}

/// Score a candidate: prefer matches fully inside the file name.
pub fn score_candidate(query: &[char], cand: &Candidate) -> Option<Match> {
    let chars: Vec<char> = cand.display.chars().collect();
    let name = &chars[cand.name_start..];
    if let Some(mut m) = fuzzy_match(query, name) {
        m.score += 32;
        for p in &mut m.positions {
            *p += cand.name_start;
        }
        return Some(m);
    }
    fuzzy_match(query, &chars)
}

/// Parallel filter + score + sort, returning the top `limit` hits.
pub fn rank(query: &str, cands: &[Candidate], limit: usize) -> Vec<Hit> {
    let q: Vec<char> = query.chars().filter(|c| !c.is_whitespace()).collect();
    let threads = thread::available_parallelism().map(|n| n.get()).unwrap_or(4).max(1);
    let chunk = (cands.len() / threads).max(256);
    let mut hits: Vec<Hit> = thread::scope(|s| {
        let handles: Vec<_> = cands
            .chunks(chunk)
            .enumerate()
            .map(|(ci, part)| {
                let q = &q;
                s.spawn(move || {
                    part.iter()
                        .enumerate()
                        .filter_map(|(i, c)| {
                            score_candidate(q, c).map(|m| Hit { idx: ci * chunk + i, m })
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    });
    let cmp = |a: &Hit, b: &Hit| {
        b.m.score
            .cmp(&a.m.score)
            .then_with(|| cands[a.idx].display.chars().count().cmp(&cands[b.idx].display.chars().count()))
            .then_with(|| cands[a.idx].display.cmp(&cands[b.idx].display))
    };
    if limit == 0 {
        hits.clear();
        return hits;
    }
    if hits.len() > limit {
        hits.select_nth_unstable_by(limit, cmp);
        hits.truncate(limit);
    }
    hits.sort_by(cmp);
    hits
}

fn make_candidate(display: String, full: PathBuf) -> Candidate {
    let trimmed = display.trim_end_matches(['/', '\\']);
    let name_start = trimmed
        .rfind(['/', '\\'])
        .map(|b| trimmed[..b].chars().count() + 1)
        .unwrap_or(0);
    Candidate { display, name_start, full }
}

fn walk(root: &Path, dir: &Path, depth: usize, max_depth: usize, out: &mut Vec<Candidate>, filter: &dyn Fn(&Path, bool) -> bool) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let Ok(ft) = e.file_type() else { continue };
        let path = e.path();
        let name = e.file_name();
        let name = name.to_string_lossy();
        if ft.is_dir() {
            if SKIP_DIRS.iter().any(|s| name.eq_ignore_ascii_case(s)) {
                continue;
            }
            if filter(&path, true) {
                let rel = path.strip_prefix(root).unwrap_or(&path);
                out.push(make_candidate(format!("{}\\", rel.display()), path.clone()));
            }
            if depth < max_depth {
                walk(root, &path, depth + 1, max_depth, out, filter);
            }
        } else if filter(&path, false) {
            let rel = path.strip_prefix(root).unwrap_or(&path).display().to_string();
            out.push(make_candidate(rel, path));
        }
    }
}

pub fn scan_files(root: &Path, max_depth: usize) -> Vec<Candidate> {
    let mut out = Vec::with_capacity(4096);
    walk(root, root, 1, max_depth, &mut out, &|_, _| true);
    out
}

pub fn app_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let sm = "Microsoft\\Windows\\Start Menu\\Programs";
    if let Ok(p) = env::var("ProgramData") {
        roots.push(Path::new(&p).join(sm));
    }
    if let Ok(p) = env::var("APPDATA") {
        roots.push(Path::new(&p).join(sm));
    }
    if let Ok(p) = env::var("USERPROFILE") {
        roots.push(Path::new(&p).join("Desktop"));
        roots.push(Path::new(&p).join("OneDrive").join("Desktop"));
    }
    if let Ok(p) = env::var("PUBLIC") {
        roots.push(Path::new(&p).join("Desktop"));
    }
    roots.into_iter().filter(|p| p.is_dir()).collect()
}

pub fn scan_apps() -> Vec<Candidate> {
    let is_app = |p: &Path, is_dir: bool| {
        !is_dir
            && p.extension()
                .map(|e| e.eq_ignore_ascii_case("lnk") || e.eq_ignore_ascii_case("url") || e.eq_ignore_ascii_case("exe"))
                .unwrap_or(false)
    };
    let mut raw = Vec::new();
    for root in app_roots() {
        walk(&root, &root, 1, 8, &mut raw, &is_app);
    }
    // Display just the app name (file stem); dedupe by name.
    let mut seen = std::collections::HashSet::new();
    raw.into_iter()
        .filter_map(|c| {
            let stem = c.full.file_stem()?.to_string_lossy().to_string();
            seen.insert(stem.to_lowercase()).then(|| Candidate { display: stem, name_start: 0, full: c.full })
        })
        .collect()
}

// ---------------------------------------------------------- highlighting ---
pub fn highlight(text: &str, positions: &[usize], color: bool) -> String {
    if !color || positions.is_empty() {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len() + positions.len() * 16);
    let mut pi = 0;
    let mut open = false;
    for (i, c) in text.chars().enumerate() {
        let hit = pi < positions.len() && positions[pi] == i;
        if hit {
            pi += 1;
            if !open {
                out.push_str(ORANGE);
                open = true;
            }
        } else if open {
            out.push_str(RESET);
            open = false;
        }
        out.push(c);
    }
    if open {
        out.push_str(RESET);
    }
    out
}

#[cfg(windows)]
fn enable_vt() -> bool {
    type Handle = *mut core::ffi::c_void;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetStdHandle(n: u32) -> Handle;
        fn GetConsoleMode(h: Handle, m: *mut u32) -> i32;
        fn SetConsoleMode(h: Handle, m: u32) -> i32;
    }
    const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
    const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;
    unsafe {
        let h = GetStdHandle(STD_OUTPUT_HANDLE);
        let mut mode = 0u32;
        if GetConsoleMode(h, &mut mode) == 0 {
            return false; // not a console (piped)
        }
        SetConsoleMode(h, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING) != 0
    }
}
#[cfg(not(windows))]
fn enable_vt() -> bool {
    true
}

// ------------------------------------------------------------------- cli ---
#[derive(Debug, PartialEq)]
pub struct Args {
    pub query: String,
    pub dir: Option<PathBuf>,
    pub apps: bool,
    pub limit: usize,
    pub color: Option<bool>,
}

pub fn parse_args<I: IntoIterator<Item = String>>(it: I) -> Result<Args, String> {
    let mut a = Args { query: String::new(), dir: None, apps: false, limit: 20, color: None };
    let mut words = Vec::new();
    let mut it = it.into_iter();
    while let Some(s) = it.next() {
        match s.as_str() {
            "--dir" | "-d" => a.dir = Some(PathBuf::from(it.next().ok_or("--dir needs a path")?)),
            "--apps" | "-a" => a.apps = true,
            "--limit" | "-n" => {
                a.limit = it.next().ok_or("--limit needs N")?.parse().map_err(|_| "--limit: invalid number")?
            }
            "--no-color" => a.color = Some(false),
            "--color" => a.color = Some(true),
            "-h" | "--help" => return Err(String::new()),
            _ => words.push(s),
        }
    }
    a.query = words.join(" ");
    if a.query.trim().is_empty() {
        return Err("missing <query>".into());
    }
    Ok(a)
}

const USAGE: &str = "ferris-find - blazing-fast fuzzy finder\n\n\
USAGE: ferris-find <query> [--dir <path>] [--apps] [--limit <N>] [--no-color]\n\n\
  --dir, -d <path>   directory to scan (default: current dir, depth 5)\n\
  --apps, -a         scan Start Menu (.lnk) + Desktop shortcuts instead of files\n\
  --limit, -n <N>    max results (default 20)\n\
  --no-color         disable ANSI highlighting";

fn main() -> ExitCode {
    let args = match parse_args(env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            if !e.is_empty() {
                eprintln!("error: {e}\n");
            }
            eprintln!("{USAGE}");
            return if e.is_empty() { ExitCode::SUCCESS } else { ExitCode::from(2) };
        }
    };
    let t0 = Instant::now();
    let color = args.color.unwrap_or_else(|| env::var_os("NO_COLOR").is_none() && enable_vt());
    let cands = if args.apps {
        scan_apps()
    } else {
        let root = args.dir.clone().unwrap_or_else(|| env::current_dir().unwrap_or_else(|_| ".".into()));
        if !root.is_dir() {
            eprintln!("error: not a directory: {}", root.display());
            return ExitCode::from(2);
        }
        scan_files(&root, DEFAULT_DEPTH)
    };
    let hits = rank(&args.query, &cands, args.limit);
    let ms = t0.elapsed().as_secs_f64() * 1000.0;

    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    let width = hits.len().to_string().len();
    for (r, h) in hits.iter().enumerate() {
        let c = &cands[h.idx];
        let line = highlight(&c.display, &h.m.positions, color);
        let _ = if args.apps {
            if color {
                writeln!(out, "{:>width$}. {line}  {DIM}{}{RESET}", r + 1, c.full.display())
            } else {
                writeln!(out, "{:>width$}. {line}  {}", r + 1, c.full.display())
            }
        } else {
            writeln!(out, "{:>width$}. {line}", r + 1)
        };
    }
    let summary = format!("{} shown / {} scanned in {:.2} ms", hits.len(), cands.len(), ms);
    let _ = if color { writeln!(out, "{DIM}{summary}{RESET}") } else { writeln!(out, "{summary}") };
    let _ = out.flush();
    if hits.is_empty() { ExitCode::from(1) } else { ExitCode::SUCCESS }
}

// ----------------------------------------------------------------- tests ---
#[cfg(test)]
mod tests {
    use super::*;

    fn ch(s: &str) -> Vec<char> {
        s.chars().collect()
    }
    fn sc(q: &str, c: &str) -> Option<i32> {
        fuzzy_match(&ch(q), &ch(c)).map(|m| m.score)
    }
    fn cand(s: &str) -> Candidate {
        make_candidate(s.to_string(), PathBuf::from(s))
    }

    #[test]
    fn rejects_non_subsequence() {
        assert!(sc("xyz", "main.rs").is_none());
        assert!(sc("sm", "ms").is_none());
        assert!(sc("toolong", "short").is_none());
    }

    #[test]
    fn case_insensitive_and_unicode() {
        assert!(sc("MAIN", "main.rs").is_some());
        assert!(sc("żół", "Żółw.txt").is_some());
        let m = fuzzy_match(&ch("łw"), &ch("żółw")).unwrap();
        assert_eq!(m.positions, vec![2, 3]);
        assert!(sc("日本", "日本語.md").is_some());
    }

    #[test]
    fn prefix_beats_middle() {
        assert!(sc("fer", "ferris.rs").unwrap() > sc("fer", "transfer.rs").unwrap());
    }

    #[test]
    fn consecutive_beats_scattered() {
        assert!(sc("abc", "abcxxxxx").unwrap() > sc("abc", "axbxcxxx").unwrap());
    }

    #[test]
    fn word_boundary_bonus() {
        assert!(sc("fb", "ferris_bar").unwrap() > sc("fb", "ferrisbar_").unwrap());
        assert!(sc("fb", "FerrisBar").unwrap() > sc("fb", "Ferrisbar").unwrap());
    }

    #[test]
    fn optimal_alignment_positions() {
        // Greedy would take the first 'b'; optimal picks the boundary one.
        let m = fuzzy_match(&ch("fb"), &ch("fooba_bar")).unwrap();
        assert_eq!(m.positions, vec![0, 6]);
        let m = fuzzy_match(&ch("main"), &ch("src/main.rs")).unwrap();
        assert_eq!(m.positions, vec![4, 5, 6, 7]);
    }

    #[test]
    fn filename_match_preferred() {
        let q = ch("main");
        let a = score_candidate(&q, &cand("src\\main.rs")).unwrap();
        let b = score_candidate(&q, &cand("m\\a\\i\\n.txt")).unwrap();
        assert!(a.score > b.score);
        assert_eq!(a.positions, vec![4, 5, 6, 7]);
    }

    #[test]
    fn rank_filters_sorts_limits() {
        let cands: Vec<_> = ["README.md", "src\\main.rs", "src\\lib.rs", "docs\\maintenance.md", "zzz.txt"]
            .iter()
            .map(|s| cand(s))
            .collect();
        let hits = rank("main", &cands, 10);
        assert_eq!(hits.len(), 2);
        assert_eq!(cands[hits[0].idx].display, "src\\main.rs");
        assert_eq!(rank("main", &cands, 1).len(), 1);
        assert!(rank("qqq", &cands, 10).is_empty());
    }

    #[test]
    fn rank_parallel_large() {
        let cands: Vec<_> = (0..5000).map(|i| cand(&format!("dir{}\\file_{i}.txt", i % 7))).collect();
        let hits = rank("file_4999", &cands, 5);
        assert_eq!(cands[hits[0].idx].display, "dir1\\file_4999.txt");
    }

    #[test]
    fn highlight_groups_runs() {
        let s = highlight("main.rs", &[0, 1, 5], true);
        assert_eq!(s, format!("{ORANGE}ma{RESET}in.{ORANGE}r{RESET}s"));
        assert_eq!(highlight("main.rs", &[0, 1], false), "main.rs");
        let s = highlight("żółw", &[3], true);
        assert_eq!(s, format!("żół{ORANGE}w{RESET}"));
    }

    #[test]
    fn name_start_computed() {
        assert_eq!(cand("a\\bc\\żd.rs").name_start, 5);
        assert_eq!(cand("x.rs").name_start, 0);
        assert_eq!(cand("src\\sub\\").name_start, 4);
        assert_eq!(cand("rust/").name_start, 0);
        // Trailing-slash directory should receive the +32 filename bonus.
        let q = ch("sub");
        let dir_hit = score_candidate(&q, &cand("src\\sub\\")).unwrap();
        let file_hit = score_candidate(&q, &cand("s\\u\\b.txt")).unwrap();
        assert!(dir_hit.score > file_hit.score);
    }

    #[test]
    fn rank_unicode_char_tiebreak_and_limit_zero() {
        let cands = vec![cand("żół"), cand("abcd")];
        // Both match "a"? No, match empty query so both score 0 and tie-break by chars().count().
        let hits = rank("", &cands, 2);
        // "żół" is 3 chars (6 UTF-8 bytes) vs "abcd" is 4 chars (4 UTF-8 bytes).
        assert_eq!(cands[hits[0].idx].display, "żół");
        assert!(rank("", &cands, 0).is_empty());
    }

    #[test]
    fn args_parsing() {
        let v = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        let a = parse_args(v("foo --apps --limit 5")).unwrap();
        assert_eq!((a.query.as_str(), a.apps, a.limit), ("foo", true, 5));
        let a = parse_args(v("--dir C:\\x bar baz")).unwrap();
        assert_eq!(a.dir, Some(PathBuf::from("C:\\x")));
        assert_eq!(a.query, "bar baz");
        assert!(parse_args(v("--apps")).is_err());
        assert!(parse_args(v("q --limit x")).is_err());
    }

    #[test]
    fn scan_skips_ignored_dirs() {
        let root = env::temp_dir().join(format!("ferris_find_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("node_modules\\pkg")).unwrap();
        fs::create_dir_all(root.join(".git")).unwrap();
        fs::create_dir_all(root.join("src\\deep")).unwrap();
        fs::write(root.join("node_modules\\pkg\\hidden.js"), "").unwrap();
        fs::write(root.join(".git\\HEAD"), "").unwrap();
        fs::write(root.join("src\\deep\\found.rs"), "").unwrap();
        let c = scan_files(&root, 5);
        let names: Vec<_> = c.iter().map(|c| c.display.as_str()).collect();
        assert!(names.contains(&"src\\deep\\found.rs"));
        assert!(!names.iter().any(|n| n.contains("hidden") || n.contains("HEAD")));
        let _ = fs::remove_dir_all(&root);
    }
}
