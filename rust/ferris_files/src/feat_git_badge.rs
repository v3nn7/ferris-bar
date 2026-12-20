//! Fast, zero-git-spawn `.git/HEAD` branch reader and `.gitignore` glob matcher
//! for subtle repository branch badges and ignored-entry dimming in Explorer.
//!
//! Std-only, Rust edition 2021. Never spawns `git.exe`.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

/// Maximum bytes read from `.git/HEAD`, `.git` pointer files, or `commondir`.
const MAX_META_READ_BYTES: u64 = 4096;

/// Default maximum number of parent directories walked by [`find_git_repo`].
pub const DEFAULT_MAX_DEPTH: usize = 64;

/// Parsed state of a repository's `HEAD` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitHeadState {
    /// HEAD points at a branch under `refs/heads/<name>`.
    Branch(String),
    /// Detached HEAD containing a commit hash (shortened to 7 lowercase hex chars).
    Detached(String),
    /// HEAD points at a symbolic ref outside `refs/heads/` (e.g. `refs/tags/v1`).
    Symbolic(String),
    /// Empty, unreadable, or unrecognized HEAD contents.
    Unknown,
}

impl GitHeadState {
    /// Returns the branch name if HEAD is on a branch.
    pub fn branch(&self) -> Option<&str> {
        match self {
            Self::Branch(name) => Some(name.as_str()),
            _ => None,
        }
    }

    /// Returns `true` when HEAD is on a named branch.
    pub fn is_branch(&self) -> bool {
        matches!(self, Self::Branch(_))
    }

    /// Returns `true` when HEAD is detached at a commit hash.
    pub fn is_detached(&self) -> bool {
        matches!(self, Self::Detached(_))
    }

    /// Returns a compact label suitable for displaying in a UI badge.
    pub fn badge_text(&self) -> String {
        match self {
            Self::Branch(name) => name.clone(),
            Self::Detached(sha) => format!("@{sha}"),
            Self::Symbolic(target) => target.clone(),
            Self::Unknown => String::new(),
        }
    }
}

/// Discovered Git repository metadata for a directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitRepoInfo {
    /// Working tree root containing the `.git` directory or pointer file.
    pub worktree_root: PathBuf,
    /// Resolved git metadata directory (differs from `worktree_root/.git` in worktrees/submodules).
    pub git_dir: PathBuf,
    /// Shared common git directory (`commondir`), or equal to `git_dir`.
    pub common_dir: PathBuf,
    /// Parsed `HEAD` state.
    pub head: GitHeadState,
}

impl GitRepoInfo {
    /// Returns the active branch name, if not detached.
    pub fn branch(&self) -> Option<&str> {
        self.head.branch()
    }

    /// Returns the compact badge text (branch name or `@<short-sha>`).
    pub fn badge_label(&self) -> String {
        self.head.badge_text()
    }
}

/// Small in-memory cache mapping visited directories to discovered repo info.
#[derive(Debug, Default)]
pub struct GitBadgeCache {
    entries: HashMap<PathBuf, Option<GitRepoInfo>>,
}

impl GitBadgeCache {
    /// Creates an empty cache.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns cached repo info for `dir`, scanning parent directories on a miss.
    pub fn lookup(&mut self, dir: &Path) -> Option<&GitRepoInfo> {
        if !self.entries.contains_key(dir) {
            let info = find_git_repo(dir);
            self.entries.insert(dir.to_path_buf(), info);
        }
        self.entries.get(dir).and_then(|v| v.as_ref())
    }

    /// Removes all cached entries.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Number of cached directory lookups.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` when the cache has no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Parses the contents of a `.git/HEAD` file without touching the filesystem.
pub fn parse_head_contents(raw: &str) -> GitHeadState {
    let trimmed = raw.strip_prefix('\u{feff}').unwrap_or(raw).trim();
    if trimmed.is_empty() {
        return GitHeadState::Unknown;
    }

    if let Some(target) = trimmed.strip_prefix("ref:") {
        let target = target.trim();
        if target.is_empty() {
            return GitHeadState::Unknown;
        }
        if let Some(branch) = target.strip_prefix("refs/heads/") {
            if branch.is_empty() {
                return GitHeadState::Unknown;
            }
            return GitHeadState::Branch(branch.to_string());
        }
        return GitHeadState::Symbolic(target.to_string());
    }

    if trimmed.len() >= 7 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        let short = trimmed[..7].to_ascii_lowercase();
        return GitHeadState::Detached(short);
    }

    if trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return GitHeadState::Detached(trimmed.to_ascii_lowercase());
    }

    GitHeadState::Unknown
}

/// Parses a `.git` pointer file (`gitdir: <path>`) relative to `base_dir`.
pub fn parse_gitdir_file(raw: &str, base_dir: &Path) -> Option<PathBuf> {
    let trimmed = raw.strip_prefix('\u{feff}').unwrap_or(raw).trim();
    let target = trimmed.strip_prefix("gitdir:")?.trim();
    if target.is_empty() {
        return None;
    }
    let path = Path::new(target);
    if path.is_absolute() {
        Some(path.to_path_buf())
    } else {
        Some(base_dir.join(path))
    }
}

/// Reads at most [`MAX_META_READ_BYTES`] from a small UTF-8 Git metadata file.
fn read_small_text(path: &Path) -> Option<String> {
    let file = File::open(path).ok()?;
    let mut buf = String::new();
    file.take(MAX_META_READ_BYTES).read_to_string(&mut buf).ok()?;
    Some(buf)
}

/// Reads and parses a specific `HEAD` file.
pub fn read_head_file(head_path: &Path) -> Option<GitHeadState> {
    let text = read_small_text(head_path)?;
    Some(parse_head_contents(&text))
}

/// Walks up at most `max_depth` directories from `start` to locate a Git repo.
pub fn find_git_repo_bounded(start: &Path, max_depth: usize) -> Option<GitRepoInfo> {
    let mut current = if start.is_file() {
        start.parent()?
    } else {
        start
    };

    for _ in 0..=max_depth {
        let dot_git = current.join(".git");
        if let Ok(meta) = fs::metadata(&dot_git) {
            let git_dir = if meta.is_dir() {
                dot_git
            } else if meta.is_file() {
                let text = read_small_text(&dot_git)?;
                parse_gitdir_file(&text, current)?
            } else {
                return None;
            };

            let common_dir = resolve_common_dir(&git_dir);
            let head = read_head_file(&git_dir.join("HEAD")).unwrap_or(GitHeadState::Unknown);

            return Some(GitRepoInfo {
                worktree_root: current.to_path_buf(),
                git_dir,
                common_dir,
                head,
            });
        }

        match current.parent() {
            Some(parent) => current = parent,
            None => break,
        }
    }

    None
}

/// Resolves `commondir` for linked worktrees, falling back to `git_dir`.
fn resolve_common_dir(git_dir: &Path) -> PathBuf {
    let commondir_file = git_dir.join("commondir");
    if let Some(raw) = read_small_text(&commondir_file) {
        let trimmed = raw.strip_prefix('\u{feff}').unwrap_or(&raw).trim();
        if !trimmed.is_empty() {
            let p = Path::new(trimmed);
            return if p.is_absolute() {
                p.to_path_buf()
            } else {
                git_dir.join(p)
            };
        }
    }
    git_dir.to_path_buf()
}

/// Walks up from `start` (up to [`DEFAULT_MAX_DEPTH`] levels) to locate a Git repo.
pub fn find_git_repo(start: &Path) -> Option<GitRepoInfo> {
    find_git_repo_bounded(start, DEFAULT_MAX_DEPTH)
}

/// Convenience helper returning just the parsed [`GitHeadState`] for `dir`.
pub fn read_git_head(dir: &Path) -> Option<GitHeadState> {
    find_git_repo(dir).map(|info| info.head)
}

/// Convenience helper returning a badge string (branch name or `@shortsha`) for `dir`.
pub fn read_branch_badge(dir: &Path) -> Option<String> {
    let badge = find_git_repo(dir)?.badge_label();
    if badge.is_empty() {
        None
    } else {
        Some(badge)
    }
}

// ---------------------------------------------------------------------------
// .gitignore glob matcher
// ---------------------------------------------------------------------------

/// A compiled `.gitignore` rule.
#[derive(Debug, Clone)]
struct GitignoreRule {
    negated: bool,
    dir_only: bool,
    anchored: bool,
    /// Path segments separated by `/`.
    segments: Vec<SegmentPattern>,
}

#[derive(Debug, Clone)]
enum SegmentPattern {
    /// Matches zero or more directory segments (`**`).
    DoubleStar,
    /// Matches a single segment using glob tokens.
    Glob(Vec<GlobToken>),
}

#[derive(Debug, Clone)]
enum GlobToken {
    Literal(char),
    AnyChar,
    Star,
    CharClass {
        negated: bool,
        ranges: Vec<(char, char)>,
    },
}

/// Matcher supporting standard `.gitignore` glob semantics without spawning git.
#[derive(Debug, Clone)]
pub struct GitignoreMatcher {
    rules: Vec<GitignoreRule>,
    case_sensitive: bool,
}

impl Default for GitignoreMatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl GitignoreMatcher {
    /// Creates an empty case-sensitive `.gitignore` matcher.
    pub fn new() -> Self {
        Self {
            rules: Vec::new(),
            case_sensitive: true,
        }
    }

    /// Parses rules from `.gitignore` text (case-sensitive).
    pub fn parse_str(source: &str) -> Self {
        let mut matcher = Self::new();
        matcher.add_lines(source);
        matcher
    }

    /// Parses rules from `.gitignore` text with ASCII/Unicode case-insensitive matching.
    pub fn parse_str_ignore_case(source: &str) -> Self {
        let mut matcher = Self::new();
        matcher.case_sensitive = false;
        matcher.add_lines(source);
        matcher
    }

    /// Loads rules from a `.gitignore` file on disk.
    pub fn from_file(path: &Path) -> io::Result<Self> {
        let content = fs::read_to_string(path)?;
        Ok(Self::parse_str(&content))
    }

    /// Configures case sensitivity for subsequent matches.
    pub fn set_case_sensitive(&mut self, sensitive: bool) {
        self.case_sensitive = sensitive;
    }

    /// Returns `true` when matching is case-sensitive.
    pub fn is_case_sensitive(&self) -> bool {
        self.case_sensitive
    }

    /// Parses and appends every rule line from `source`.
    pub fn add_lines(&mut self, source: &str) {
        let source = source.strip_prefix('\u{feff}').unwrap_or(source);
        for line in source.lines() {
            self.add_pattern(line);
        }
    }

    /// Parses and appends a single `.gitignore` line (ignoring blanks and comments).
    pub fn add_pattern(&mut self, raw_line: &str) {
        if let Some(rule) = compile_rule(raw_line) {
            self.rules.push(rule);
        }
    }

    /// Number of active compiled rules.
    pub fn len(&self) -> usize {
        self.rules.len()
    }

    /// Returns `true` if no rules are loaded.
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// Checks whether `rel_path` (relative to the repo root) is ignored.
    ///
    /// Accepts either `/` or `\` separators. Evaluates ancestor directories top-down
    /// first to mirror Git's directory-pruning semantics.
    pub fn is_ignored(&self, rel_path: &str, is_dir: bool) -> bool {
        if self.rules.is_empty() {
            return false;
        }
        let normalized = normalize_rel_path(rel_path);
        if normalized.is_empty() {
            return false;
        }

        let parts: Vec<&str> = normalized.split('/').filter(|s| !s.is_empty()).collect();
        if parts.is_empty() {
            return false;
        }

        // Check ancestor directories first (if a parent directory is ignored,
        // everything inside it is ignored unless the rule set never matched it).
        if parts.len() > 1 {
            for depth in 1..parts.len() {
                if self.eval_rules(&parts[..depth], true) {
                    return true;
                }
            }
        }

        self.eval_rules(&parts, is_dir)
    }

    /// Checks whether `path` inside `root` is ignored.
    pub fn is_ignored_path(&self, root: &Path, path: &Path, is_dir: bool) -> bool {
        let Ok(rel) = path.strip_prefix(root) else {
            return false;
        };
        self.is_ignored(&rel.to_string_lossy(), is_dir)
    }

    fn eval_rules(&self, parts: &[&str], is_dir: bool) -> bool {
        let mut ignored = false;
        for rule in &self.rules {
            if rule.dir_only && !is_dir {
                continue;
            }
            if rule_matches(rule, parts, self.case_sensitive) {
                ignored = !rule.negated;
            }
        }
        ignored
    }
}

fn normalize_rel_path(path: &str) -> String {
    let mut s = path.replace('\\', "/");
    while let Some(rest) = s.strip_prefix("./") {
        s = rest.to_string();
    }
    let s = s.trim_start_matches('/').trim_end_matches('/');
    s.to_string()
}

/// Trims trailing unescaped spaces from a `.gitignore` pattern line.
fn trim_trailing_unescaped_spaces(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut end = bytes.len();
    while end > 0 && bytes[end - 1] == b' ' {
        let mut backslashes = 0;
        let mut i = end - 1;
        while i > 0 && bytes[i - 1] == b'\\' {
            backslashes += 1;
            i -= 1;
        }
        if backslashes % 2 == 1 {
            break;
        }
        end -= 1;
    }
    &line[..end]
}

fn compile_rule(raw_line: &str) -> Option<GitignoreRule> {
    let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
    let line = trim_trailing_unescaped_spaces(line);
    if line.is_empty() || line.starts_with('#') {
        return None;
    }

    let (negated, mut pattern) = if let Some(rest) = line.strip_prefix('!') {
        (true, rest)
    } else {
        (false, line)
    };

    if pattern.is_empty() {
        return None;
    }

    // Handle leading escaped `#` or `!` cleanly during tokenization;
    // detect dir_only via trailing unescaped `/`.
    let dir_only = pattern.ends_with('/') && !ends_with_escaped_slash(pattern);
    if dir_only {
        pattern = &pattern[..pattern.len() - 1];
    }

    if pattern.is_empty() {
        return None;
    }

    let leading_slash = pattern.starts_with('/');
    if leading_slash {
        pattern = &pattern[1..];
    }

    let raw_segments = split_pattern_segments(pattern);
    if raw_segments.is_empty() {
        return None;
    }

    let anchored = leading_slash || raw_segments.len() > 1;
    let segments = raw_segments
        .into_iter()
        .map(|seg| {
            if seg == "**" {
                SegmentPattern::DoubleStar
            } else {
                SegmentPattern::Glob(compile_glob_tokens(seg))
            }
        })
        .collect();

    Some(GitignoreRule {
        negated,
        dir_only,
        anchored,
        segments,
    })
}

fn ends_with_escaped_slash(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.last() != Some(&b'/') {
        return false;
    }
    let mut backslashes = 0;
    let mut i = bytes.len() - 1;
    while i > 0 && bytes[i - 1] == b'\\' {
        backslashes += 1;
        i -= 1;
    }
    backslashes % 2 == 1
}

fn split_pattern_segments(pattern: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut escaped = false;
    for (idx, ch) in pattern.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '/' => {
                if idx > start {
                    out.push(&pattern[start..idx]);
                }
                start = idx + 1;
            }
            _ => {}
        }
    }
    if start < pattern.len() {
        out.push(&pattern[start..]);
    }
    out
}

fn compile_glob_tokens(segment: &str) -> Vec<GlobToken> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = segment.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        match chars[i] {
            '\\' => {
                if i + 1 < chars.len() {
                    tokens.push(GlobToken::Literal(chars[i + 1]));
                    i += 2;
                } else {
                    tokens.push(GlobToken::Literal('\\'));
                    i += 1;
                }
            }
            '*' => {
                if !matches!(tokens.last(), Some(GlobToken::Star)) {
                    tokens.push(GlobToken::Star);
                }
                i += 1;
            }
            '?' => {
                tokens.push(GlobToken::AnyChar);
                i += 1;
            }
            '[' => {
                if let Some((token, next_i)) = parse_char_class(&chars, i) {
                    tokens.push(token);
                    i = next_i;
                } else {
                    tokens.push(GlobToken::Literal('['));
                    i += 1;
                }
            }
            ch => {
                tokens.push(GlobToken::Literal(ch));
                i += 1;
            }
        }
    }

    tokens
}

fn parse_char_class(chars: &[char], start: usize) -> Option<(GlobToken, usize)> {
    let mut i = start + 1;
    if i >= chars.len() {
        return None;
    }

    let negated = if chars[i] == '!' || chars[i] == '^' {
        i += 1;
        true
    } else {
        false
    };

    let mut ranges = Vec::new();
    let first_idx = i;

    while i < chars.len() {
        if chars[i] == ']' && i > first_idx {
            return Some((GlobToken::CharClass { negated, ranges }, i + 1));
        }

        let lo = if chars[i] == '\\' && i + 1 < chars.len() {
            i += 1;
            chars[i]
        } else {
            chars[i]
        };

        if i + 2 < chars.len() && chars[i + 1] == '-' && chars[i + 2] != ']' {
            let hi = if chars[i + 2] == '\\' && i + 3 < chars.len() {
                i += 3;
                chars[i]
            } else {
                i += 2;
                chars[i]
            };
            ranges.push((lo, hi));
        } else {
            ranges.push((lo, lo));
        }
        i += 1;
    }

    None
}

fn rule_matches(rule: &GitignoreRule, parts: &[&str], case_sensitive: bool) -> bool {
    if !rule.anchored && rule.segments.len() == 1 {
        return match &rule.segments[0] {
            SegmentPattern::DoubleStar => true,
            SegmentPattern::Glob(tokens) => parts
                .last()
                .is_some_and(|name| glob_match(tokens, name, case_sensitive)),
        };
    }

    match_segments(&rule.segments, parts, case_sensitive)
}

fn match_segments(patterns: &[SegmentPattern], parts: &[&str], case_sensitive: bool) -> bool {
    let (mut pi, mut si) = (0usize, 0usize);
    let mut star_pi: Option<usize> = None;
    let mut star_si: usize = 0;

    while si < parts.len() {
        if pi < patterns.len() {
            match &patterns[pi] {
                SegmentPattern::DoubleStar => {
                    star_pi = Some(pi);
                    star_si = si;
                    pi += 1;
                    continue;
                }
                SegmentPattern::Glob(tokens) if glob_match(tokens, parts[si], case_sensitive) => {
                    pi += 1;
                    si += 1;
                    continue;
                }
                _ => {}
            }
        }

        if let Some(sp) = star_pi {
            pi = sp + 1;
            star_si += 1;
            si = star_si;
        } else {
            return false;
        }
    }

    while pi < patterns.len() && matches!(patterns[pi], SegmentPattern::DoubleStar) {
        pi += 1;
    }

    pi == patterns.len()
}

fn glob_match(tokens: &[GlobToken], text: &str, case_sensitive: bool) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let (mut ti, mut ci) = (0usize, 0usize);
    let mut star_ti: Option<usize> = None;
    let mut star_ci: usize = 0;

    while ci < chars.len() {
        if ti < tokens.len() {
            match &tokens[ti] {
                GlobToken::Star => {
                    star_ti = Some(ti);
                    star_ci = ci;
                    ti += 1;
                    continue;
                }
                GlobToken::AnyChar => {
                    ti += 1;
                    ci += 1;
                    continue;
                }
                GlobToken::Literal(c) if chars_eq(*c, chars[ci], case_sensitive) => {
                    ti += 1;
                    ci += 1;
                    continue;
                }
                GlobToken::CharClass { negated, ranges }
                    if char_in_class(chars[ci], *negated, ranges, case_sensitive) =>
                {
                    ti += 1;
                    ci += 1;
                    continue;
                }
                _ => {}
            }
        }

        if let Some(st) = star_ti {
            ti = st + 1;
            star_ci += 1;
            ci = star_ci;
        } else {
            return false;
        }
    }

    while ti < tokens.len() && matches!(tokens[ti], GlobToken::Star) {
        ti += 1;
    }

    ti == tokens.len()
}

fn chars_eq(a: char, b: char, case_sensitive: bool) -> bool {
    if case_sensitive {
        a == b
    } else {
        a.to_lowercase().eq(b.to_lowercase())
    }
}

fn char_in_class(ch: char, negated: bool, ranges: &[(char, char)], case_sensitive: bool) -> bool {
    let matched = ranges.iter().any(|&(lo, hi)| {
        if case_sensitive {
            ch >= lo && ch <= hi
        } else {
            let c = ch.to_ascii_lowercase();
            c >= lo.to_ascii_lowercase() && c <= hi.to_ascii_lowercase()
        }
    });
    if negated {
        !matched
    } else {
        matched
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "ferris_git_badge_{label}_{}_{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn parse_head_branch_and_nested_slash() {
        let s = parse_head_contents("ref: refs/heads/main\r\n");
        assert_eq!(s, GitHeadState::Branch("main".into()));
        assert_eq!(s.branch(), Some("main"));
        assert!(s.is_branch());
        assert!(!s.is_detached());
        assert_eq!(s.badge_text(), "main");

        let nested = parse_head_contents("\u{feff}ref: refs/heads/feat/git-badge\n");
        assert_eq!(nested, GitHeadState::Branch("feat/git-badge".into()));
    }

    #[test]
    fn parse_head_detached_and_symbolic_and_unknown() {
        let det = parse_head_contents("A1B2C3D4E5F60718293A4B5C6D7E8F9012345678\n");
        assert_eq!(det, GitHeadState::Detached("a1b2c3d".into()));
        assert!(det.is_detached());
        assert_eq!(det.branch(), None);
        assert_eq!(det.badge_text(), "@a1b2c3d");

        let sym = parse_head_contents("ref: refs/tags/v1.0.0\n");
        assert_eq!(sym, GitHeadState::Symbolic("refs/tags/v1.0.0".into()));

        assert_eq!(parse_head_contents(""), GitHeadState::Unknown);
        assert_eq!(parse_head_contents("not-a-valid-head"), GitHeadState::Unknown);
    }

    #[test]
    fn parse_gitdir_pointer_relative_and_absolute() {
        let base = Path::new("C:\\repo\\worktree");
        let rel = parse_gitdir_file("gitdir: ../.git/worktrees/wt1\r\n", base).unwrap();
        assert_eq!(rel, base.join("../.git/worktrees/wt1"));

        let abs_target = std::env::temp_dir().join("abs_git_dir");
        let raw = format!("gitdir: {}\n", abs_target.display());
        assert_eq!(parse_gitdir_file(&raw, base), Some(abs_target));

        assert_eq!(parse_gitdir_file("garbage", base), None);
        assert_eq!(parse_gitdir_file("gitdir:   ", base), None);
    }

    #[test]
    fn find_git_repo_dir_and_nested_subdir() {
        let root = make_temp_dir("repo_dir");
        let dot_git = root.join(".git");
        let nested = root.join("src").join("ui");
        fs::create_dir_all(&dot_git).unwrap();
        fs::create_dir_all(&nested).unwrap();
        fs::write(dot_git.join("HEAD"), "ref: refs/heads/develop\n").unwrap();

        let info = find_git_repo(&nested).expect("should discover repo");
        assert_eq!(info.worktree_root, root);
        assert_eq!(info.git_dir, dot_git);
        assert_eq!(info.common_dir, dot_git);
        assert_eq!(info.branch(), Some("develop"));
        assert_eq!(read_branch_badge(&nested).as_deref(), Some("develop"));

        let mut cache = GitBadgeCache::new();
        assert_eq!(cache.len(), 0);
        assert_eq!(cache.lookup(&nested).unwrap().branch(), Some("develop"));
        assert_eq!(cache.len(), 1);
        cache.clear();
        assert!(cache.is_empty());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn find_git_repo_worktree_gitdir_file_and_commondir() {
        let root = make_temp_dir("worktree");
        let main_git = root.join("main_repo").join(".git");
        let wt_root = root.join("wt");
        let wt_git = main_git.join("worktrees").join("wt");
        fs::create_dir_all(&wt_git).unwrap();
        fs::create_dir_all(&wt_root).unwrap();

        fs::write(wt_root.join(".git"), format!("gitdir: {}\n", wt_git.display())).unwrap();
        fs::write(wt_git.join("HEAD"), "deadbeefcafebabe0123456789abcdef01234567\n").unwrap();
        fs::write(wt_git.join("commondir"), "../..\n").unwrap();

        let info = find_git_repo(&wt_root).expect("should discover worktree");
        assert_eq!(info.worktree_root, wt_root);
        assert_eq!(info.git_dir, wt_git);
        assert_eq!(info.common_dir, wt_git.join("../.."));
        assert_eq!(info.badge_label(), "@deadbee");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn gitignore_basic_globs_comments_and_negation() {
        let gi = GitignoreMatcher::parse_str(
            "\
# Build outputs
*.log
!important.log
/root-only.txt
build/
\\#literal-hash.txt
",
        );

        assert!(gi.is_ignored("app.log", false));
        assert!(gi.is_ignored("logs/sub/app.log", false));
        assert!(!gi.is_ignored("important.log", false));
        assert!(gi.is_ignored("root-only.txt", false));
        assert!(!gi.is_ignored("sub/root-only.txt", false));
        assert!(gi.is_ignored("build", true));
        assert!(!gi.is_ignored("build", false));
        assert!(gi.is_ignored("build/out.o", false));
        assert!(gi.is_ignored("#literal-hash.txt", false));
    }

    #[test]
    fn gitignore_doublestar_question_and_char_class() {
        let gi = GitignoreMatcher::parse_str(
            "\
**/temp/**
src/**/*.bak
cache/item?.bin
file[0-9].txt
data[!a-c].csv
",
        );

        assert!(gi.is_ignored("temp/a/b", false));
        assert!(gi.is_ignored("x/temp/c.txt", false));
        assert!(gi.is_ignored("src/a.bak", false));
        assert!(gi.is_ignored("src/a/b/c.bak", false));
        assert!(!gi.is_ignored("other/a.bak", false));
        assert!(gi.is_ignored("cache/item1.bin", false));
        assert!(!gi.is_ignored("cache/item10.bin", false));
        assert!(gi.is_ignored("file7.txt", false));
        assert!(!gi.is_ignored("filex.txt", false));
        assert!(gi.is_ignored("dataz.csv", false));
        assert!(!gi.is_ignored("datab.csv", false));
    }

    #[test]
    fn gitignore_windows_separators_trailing_spaces_and_case() {
        let gi = GitignoreMatcher::parse_str("target/   \ntrail\\ \n");
        assert!(gi.is_ignored(r"target\debug\app.exe", false));
        assert!(gi.is_ignored("trail ", false));
        assert!(!gi.is_ignored("trail", false));

        let ci = GitignoreMatcher::parse_str_ignore_case("*.LOG\nReadMe.md\n");
        assert!(!ci.is_case_sensitive());
        assert!(ci.is_ignored("debug.log", false));
        assert!(ci.is_ignored("readme.MD", false));
        assert!(!gi.is_ignored("TARGET", true));
    }

    #[test]
    fn gitignore_is_ignored_path_helper() {
        let gi = GitignoreMatcher::parse_str("node_modules/\n*.tmp\n");
        let root = Path::new("C:\\proj");
        assert!(gi.is_ignored_path(root, Path::new("C:\\proj\\node_modules\\pkg\\index.js"), false));
        assert!(gi.is_ignored_path(root, Path::new("C:\\proj\\a.tmp"), false));
        assert!(!gi.is_ignored_path(root, Path::new("C:\\other\\a.tmp"), false));
    }
}
