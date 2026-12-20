//! Quick Jump (`Ctrl+P`) fuzzy path switcher over bookmarks, recent folders,
//! and immediate subdirectories with deterministic ranking.
//!
//! Pure standard library (edition 2021), zero external dependencies.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Default maximum number of ranked results kept by [`QuickJumpState`].
pub const DEFAULT_RESULT_LIMIT: usize = 50;

/// Origin of a Quick Jump candidate.
///
/// Variant order reflects deduplication priority (`Bookmark` wins over
/// `Recent`, which wins over `Subdir`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum JumpSource {
    Bookmark,
    Recent,
    Subdir,
}

impl JumpSource {
    /// Human-readable badge label for UI rendering.
    pub fn label(self) -> &'static str {
        match self {
            JumpSource::Bookmark => "Bookmark",
            JumpSource::Recent => "Recent",
            JumpSource::Subdir => "Subdir",
        }
    }

    /// Subtle ranking bonus based on candidate origin.
    pub fn source_bonus(self) -> i64 {
        match self {
            JumpSource::Bookmark => 40,
            JumpSource::Recent => 25,
            JumpSource::Subdir => 15,
        }
    }
}

/// A single destination offered by Quick Jump.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpCandidate {
    pub label: String,
    pub path: PathBuf,
    pub source: JumpSource,
    /// Optional caller-supplied boost (e.g. frecency or recency rank).
    pub boost: i64,
}

impl JumpCandidate {
    /// Creates a candidate with an explicit display label.
    pub fn new(label: impl Into<String>, path: impl Into<PathBuf>, source: JumpSource) -> Self {
        Self {
            label: label.into(),
            path: path.into(),
            source,
            boost: 0,
        }
    }

    /// Sets an additional ranking boost on this candidate.
    pub fn with_boost(mut self, boost: i64) -> Self {
        self.boost = boost;
        self
    }

    /// Creates a bookmark candidate.
    pub fn bookmark(label: impl Into<String>, path: impl Into<PathBuf>) -> Self {
        Self::new(label, path, JumpSource::Bookmark)
    }

    /// Creates a recent-folder candidate, deriving its label from the path basename.
    pub fn recent(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let label = display_label_for_path(&path);
        Self::new(label, path, JumpSource::Recent)
    }

    /// Creates an immediate-subdirectory candidate, deriving its label from the basename.
    pub fn subdir(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let label = display_label_for_path(&path);
        Self::new(label, path, JumpSource::Subdir)
    }
}

/// A ranked Quick Jump match with character highlight indices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpMatch {
    pub candidate: JumpCandidate,
    pub score: i64,
    /// Matched char indices inside `candidate.label` (when `matched_on_label` is `true`).
    pub label_indices: Vec<usize>,
    /// Matched char indices inside the full path string (when `matched_on_label` is `false`).
    pub path_indices: Vec<usize>,
    /// `true` if the winning fuzzy match came from the label rather than the full path.
    pub matched_on_label: bool,
}

/// Returns the basename of `path`, or the full path string for roots like `C:\`.
pub fn display_label_for_path(path: &Path) -> String {
    match path.file_name().and_then(|n| n.to_str()) {
        Some(name) if !name.is_empty() => name.to_string(),
        _ => path.to_string_lossy().into_owned(),
    }
}

/// Normalizes a path into a case-insensitive deduplication key using `\`.
///
/// Trailing separators are trimmed except for root paths such as `c:\` or `\`.
pub fn normalize_path_key(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let mut s: String = raw
        .chars()
        .map(|c| if c == '/' { '\\' } else { c })
        .collect();
    let lowered = s.to_lowercase();
    s = lowered;
    while s.len() > 1 && s.ends_with('\\') {
        let bytes = s.as_bytes();
        // Preserve Windows drive roots like "c:\"
        if bytes.len() == 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            break;
        }
        s.pop();
    }
    s
}

#[inline]
fn normalize_sep_char(ch: char) -> char {
    if ch == '/' {
        '\\'
    } else {
        ch
    }
}

#[inline]
fn is_boundary_sep(ch: char) -> bool {
    matches!(ch, '\\' | '/' | '-' | '_' | '.' | ' ')
}

/// Performs a case-insensitive subsequence fuzzy match of `query` inside `target`.
///
/// Treats `/` and `\` as equivalent separators so cross-platform path queries
/// match seamlessly. Returns `Some((score, char_indices))` on match, or `None`.
pub fn fuzzy_match(query: &str, target: &str) -> Option<(i64, Vec<usize>)> {
    if query.is_empty() {
        return Some((0, Vec::new()));
    }

    let q_chars: Vec<char> = query
        .chars()
        .flat_map(|c| normalize_sep_char(c).to_lowercase())
        .collect();
    let t_raw: Vec<char> = target.chars().collect();
    let t_norm: Vec<char> = t_raw
        .iter()
        .map(|&c| {
            normalize_sep_char(c)
                .to_lowercase()
                .next()
                .unwrap_or(c)
        })
        .collect();

    if q_chars.len() > t_norm.len() {
        return None;
    }

    // Greedy forward match preferring boundary/consecutive starts when possible.
    let mut best: Option<(i64, Vec<usize>)> = None;
    let first_q = q_chars[0];

    for start in 0..t_norm.len() {
        if t_norm[start] != first_q {
            continue;
        }
        if t_norm.len() - start < q_chars.len() {
            break;
        }
        let mut indices = Vec::with_capacity(q_chars.len());
        indices.push(start);
        let mut t_pos = start + 1;
        let mut matched_all = true;

        for &qc in &q_chars[1..] {
            let mut found = None;
            let mut fallback = None;
            for (idx, &tc) in t_norm.iter().enumerate().skip(t_pos) {
                if tc == qc {
                    if fallback.is_none() {
                        fallback = Some(idx);
                    }
                    let prev_idx = *indices.last().unwrap_or(&0);
                    let is_consecutive = idx == prev_idx + 1;
                    let is_boundary = idx > 0
                        && (is_boundary_sep(t_raw[idx - 1])
                            || (t_raw[idx - 1].is_lowercase() && t_raw[idx].is_uppercase()));
                    if is_consecutive || is_boundary {
                        found = Some(idx);
                        break;
                    }
                }
            }
            match found.or(fallback) {
                Some(idx) => {
                    indices.push(idx);
                    t_pos = idx + 1;
                }
                None => {
                    matched_all = false;
                    break;
                }
            }
        }

        if !matched_all {
            continue;
        }

        let score = score_match(&q_chars, &t_raw, &indices);
        if best.as_ref().map_or(true, |(bs, _)| score > *bs) {
            best = Some((score, indices));
        }
    }

    best
}

/// Convenience wrapper returning only the fuzzy match score.
pub fn fuzzy_score(query: &str, target: &str) -> Option<i64> {
    fuzzy_match(query, target).map(|(s, _)| s)
}

fn score_match(q_chars: &[char], t_raw: &[char], indices: &[usize]) -> i64 {
    let mut score: i64 = 0;
    let mut streak: i64 = 0;
    let mut prev_idx: Option<usize> = None;

    for &idx in indices {
        score += 10;
        let is_consecutive = prev_idx == Some(idx.saturating_sub(1)) && prev_idx.is_some();
        if is_consecutive {
            streak += 1;
            score += 12 + (streak.min(6) * 3);
        } else {
            streak = 0;
            if let Some(p) = prev_idx {
                let gap = (idx - p).saturating_sub(1) as i64;
                score -= gap.min(10) * 2;
            }
        }

        if idx == 0 {
            score += 18;
        } else {
            let prev = t_raw[idx - 1];
            let curr = t_raw[idx];
            if is_boundary_sep(prev) {
                score += 15;
            } else if (prev.is_lowercase() || prev.is_ascii_digit()) && curr.is_uppercase() {
                score += 12;
            }
        }

        prev_idx = Some(idx);
    }

    if indices.first() == Some(&0) {
        score += 20;
    }

    if q_chars.len() == t_raw.len() {
        score += 35;
    } else if indices.len() == q_chars.len() {
        // Prefer matches ending at the basename tail.
        let extra = t_raw.len().saturating_sub(q_chars.len()) as i64;
        score -= extra.min(64);
    }

    score
}

/// Lists immediate subdirectories of `dir`, sorted case-insensitively by name.
///
/// Unreadable directories or entries are skipped gracefully.
pub fn list_subdirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut dirs = Vec::new();
    for entry in rd.flatten() {
        let is_dir = entry.file_type().map(|ft| ft.is_dir()).unwrap_or(false);
        if is_dir {
            dirs.push(entry.path());
        }
    }
    dirs.sort_by(|a, b| cmp_ci(&display_label_for_path(a), &display_label_for_path(b)));
    dirs
}

/// Combines bookmarks, recent folders, and immediate subdirectories of
/// `current_dir`, deduplicating by normalized path while keeping the highest
/// priority source (`Bookmark` > `Recent` > `Subdir`).
pub fn collect_candidates(
    bookmarks: &[JumpCandidate],
    recent: &[JumpCandidate],
    current_dir: Option<&Path>,
) -> Vec<JumpCandidate> {
    let mut out: Vec<JumpCandidate> = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();

    let mut insert = |cand: JumpCandidate| {
        let key = normalize_path_key(&cand.path);
        match seen.get(&key).copied() {
            None => {
                let idx = out.len();
                seen.insert(key, idx);
                out.push(cand);
            }
            Some(existing_idx) => {
                let existing = &mut out[existing_idx];
                if cand.source < existing.source {
                    let boost = existing.boost.max(cand.boost);
                    *existing = cand.with_boost(boost);
                } else if cand.boost > existing.boost {
                    existing.boost = cand.boost;
                }
            }
        }
    };

    for b in bookmarks {
        insert(b.clone());
    }
    for r in recent {
        insert(r.clone());
    }
    if let Some(dir) = current_dir {
        for sub in list_subdirs(dir) {
            insert(JumpCandidate::subdir(sub));
        }
    }

    out
}

/// Ranks `candidates` for `query` and returns up to `limit` matches.
pub fn rank_candidates(query: &str, candidates: &[JumpCandidate], limit: usize) -> Vec<JumpMatch> {
    if limit == 0 {
        return Vec::new();
    }

    let trimmed = query.trim();
    let mut matches: Vec<JumpMatch> = Vec::new();

    if trimmed.is_empty() {
        for cand in candidates {
            let score = cand.source.source_bonus() + cand.boost;
            matches.push(JumpMatch {
                candidate: cand.clone(),
                score,
                label_indices: Vec::new(),
                path_indices: Vec::new(),
                matched_on_label: true,
            });
        }
    } else {
        for cand in candidates {
            let label_res = fuzzy_match(trimmed, &cand.label).map(|(s, idx)| (s + 25, idx));
            let path_str = cand.path.to_string_lossy();
            let path_res = fuzzy_match(trimmed, &path_str);

            let best = match (label_res, path_res) {
                (Some((ls, li)), Some((ps, pi))) => {
                    if ls >= ps {
                        Some((ls, li, Vec::new(), true))
                    } else {
                        Some((ps, Vec::new(), pi, false))
                    }
                }
                (Some((ls, li)), None) => Some((ls, li, Vec::new(), true)),
                (None, Some((ps, pi))) => Some((ps, Vec::new(), pi, false)),
                (None, None) => None,
            };

            if let Some((base_score, label_indices, path_indices, matched_on_label)) = best {
                let score = base_score + cand.source.source_bonus() + cand.boost;
                matches.push(JumpMatch {
                    candidate: cand.clone(),
                    score,
                    label_indices,
                    path_indices,
                    matched_on_label,
                });
            }
        }
    }

    matches.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.candidate.source.cmp(&b.candidate.source))
            .then_with(|| cmp_ci(&a.candidate.label, &b.candidate.label))
            .then_with(|| {
                cmp_ci(
                    &a.candidate.path.to_string_lossy(),
                    &b.candidate.path.to_string_lossy(),
                )
            })
    });

    matches.truncate(limit);
    matches
}

fn cmp_ci(a: &str, b: &str) -> Ordering {
    let mut ai = a.chars().flat_map(|c| c.to_lowercase());
    let mut bi = b.chars().flat_map(|c| c.to_lowercase());
    loop {
        match (ai.next(), bi.next()) {
            (Some(ac), Some(bc)) => match ac.cmp(&bc) {
                Ordering::Equal => continue,
                ord => return ord,
            },
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (None, None) => return a.cmp(b),
        }
    }
}

/// Interactive state for a `Ctrl+P` Quick Jump popup.
#[derive(Debug, Clone)]
pub struct QuickJumpState {
    is_open: bool,
    query: String,
    selected: usize,
    candidates: Vec<JumpCandidate>,
    results: Vec<JumpMatch>,
    limit: usize,
}

impl Default for QuickJumpState {
    fn default() -> Self {
        Self::new()
    }
}

impl QuickJumpState {
    /// Creates a closed Quick Jump state with [`DEFAULT_RESULT_LIMIT`].
    pub fn new() -> Self {
        Self::with_limit(DEFAULT_RESULT_LIMIT)
    }

    /// Creates a closed Quick Jump state capped at `limit` visible results.
    pub fn with_limit(limit: usize) -> Self {
        Self {
            is_open: false,
            query: String::new(),
            selected: 0,
            candidates: Vec::new(),
            results: Vec::new(),
            limit,
        }
    }

    /// Opens Quick Jump with a pre-built candidate list.
    pub fn open(&mut self, candidates: Vec<JumpCandidate>) {
        self.candidates = candidates;
        self.query.clear();
        self.selected = 0;
        self.is_open = true;
        self.recompute();
    }

    /// Opens Quick Jump by collecting bookmarks, recent folders, and optional subdirs.
    pub fn open_from_sources(
        &mut self,
        bookmarks: &[JumpCandidate],
        recent: &[JumpCandidate],
        current_dir: Option<&Path>,
    ) {
        let collected = collect_candidates(bookmarks, recent, current_dir);
        self.open(collected);
    }

    /// Closes Quick Jump and clears transient query state.
    pub fn close(&mut self) {
        self.is_open = false;
        self.query.clear();
        self.selected = 0;
        self.results.clear();
    }

    pub fn is_open(&self) -> bool {
        self.is_open
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn results(&self) -> &[JumpMatch] {
        &self.results
    }

    pub fn selected_index(&self) -> usize {
        self.selected
    }

    pub fn selected(&self) -> Option<&JumpMatch> {
        self.results.get(self.selected)
    }

    /// Replaces the query string and re-ranks results.
    pub fn set_query(&mut self, query: impl Into<String>) {
        self.query = query.into();
        self.selected = 0;
        self.recompute();
    }

    /// Appends a character to the query and re-ranks results.
    pub fn push_char(&mut self, ch: char) {
        self.query.push(ch);
        self.selected = 0;
        self.recompute();
    }

    /// Removes the last character from the query and re-ranks results.
    pub fn pop_char(&mut self) {
        if self.query.pop().is_some() {
            self.selected = 0;
            self.recompute();
        }
    }

    /// Advances selection by one row, wrapping around.
    pub fn move_next(&mut self) {
        if !self.results.is_empty() {
            self.selected = (self.selected + 1) % self.results.len();
        }
    }

    /// Moves selection up by one row, wrapping around.
    pub fn move_prev(&mut self) {
        if !self.results.is_empty() {
            self.selected = if self.selected == 0 {
                self.results.len() - 1
            } else {
                self.selected - 1
            };
        }
    }

    /// Confirms the currently highlighted item, closes Quick Jump, and returns its path.
    pub fn confirm(&mut self) -> Option<PathBuf> {
        let chosen = self.selected().map(|m| m.candidate.path.clone());
        self.close();
        chosen
    }

    fn recompute(&mut self) {
        self.results = rank_candidates(&self.query, &self.candidates, self.limit);
        if self.selected >= self.results.len() {
            self.selected = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("ff_quick_jump_{tag}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn fuzzy_match_handles_empty_and_non_match() {
        assert_eq!(fuzzy_match("", "Downloads"), Some((0, vec![])));
        assert_eq!(fuzzy_match("xyz", "Downloads"), None);
        assert_eq!(fuzzy_match("longerquery", "short"), None);
    }

    #[test]
    fn fuzzy_match_prefers_prefix_and_consecutive_matches() {
        let prefix = fuzzy_score("dow", "Downloads").unwrap();
        let scattered = fuzzy_score("dow", "DataOldWork").unwrap();
        assert!(prefix > scattered, "prefix={prefix} scattered={scattered}");

        let exact = fuzzy_score("src", "src").unwrap();
        let partial = fuzzy_score("src", "source_code").unwrap();
        assert!(exact > partial, "exact={exact} partial={partial}");
    }

    #[test]
    fn fuzzy_match_normalizes_separators_and_returns_indices() {
        let (score, indices) = fuzzy_match("proj/src", r"C:\work\proj\src").unwrap();
        assert!(score > 0);
        assert_eq!(indices.len(), "proj/src".len());
        let chars: Vec<char> = r"C:\work\proj\src".chars().collect();
        let matched: String = indices.iter().map(|&i| chars[i]).collect();
        assert_eq!(matched, r"proj\src");
    }

    #[test]
    fn normalize_path_key_deduplicates_case_and_slash() {
        assert_eq!(
            normalize_path_key(Path::new("C:/Users/Alice/Docs/")),
            normalize_path_key(Path::new(r"c:\users\alice\docs"))
        );
        assert_eq!(normalize_path_key(Path::new("C:/")), r"c:\");
        assert_eq!(normalize_path_key(Path::new(r"C:\")), r"c:\");
    }

    #[test]
    fn collect_candidates_dedups_by_priority_and_reads_subdirs() {
        let root = make_temp_dir("collect");
        let sub_a = root.join("Alpha");
        let sub_b = root.join("Beta");
        fs::create_dir_all(&sub_a).unwrap();
        fs::create_dir_all(&sub_b).unwrap();
        fs::write(root.join("ignore_me.txt"), b"file").unwrap();

        let bookmarks = vec![JumpCandidate::bookmark("Alpha Fav", &sub_a)];
        let recent = vec![
            JumpCandidate::recent(&sub_a).with_boost(10),
            JumpCandidate::recent(root.join("Gamma")).with_boost(5),
        ];

        let collected = collect_candidates(&bookmarks, &recent, Some(&root));
        assert_eq!(collected.len(), 3);

        let alpha = collected
            .iter()
            .find(|c| normalize_path_key(&c.path) == normalize_path_key(&sub_a))
            .unwrap();
        assert_eq!(alpha.source, JumpSource::Bookmark);
        assert_eq!(alpha.label, "Alpha Fav");
        assert_eq!(alpha.boost, 10);

        let beta = collected
            .iter()
            .find(|c| normalize_path_key(&c.path) == normalize_path_key(&sub_b))
            .unwrap();
        assert_eq!(beta.source, JumpSource::Subdir);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn list_subdirs_skips_missing_dir_and_files() {
        let missing = std::env::temp_dir().join("ff_quick_jump_does_not_exist_999999");
        assert!(list_subdirs(&missing).is_empty());

        let root = make_temp_dir("subdirs");
        fs::create_dir_all(root.join("zeta")).unwrap();
        fs::create_dir_all(root.join("Alpha")).unwrap();
        fs::write(root.join("notes.md"), b"hi").unwrap();

        let subs = list_subdirs(&root);
        let names: Vec<String> = subs.iter().map(|p| display_label_for_path(p)).collect();
        assert_eq!(names, vec!["Alpha", "zeta"]);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rank_candidates_orders_empty_query_by_source_and_boost() {
        let cands = vec![
            JumpCandidate::subdir(r"C:\a\Sub"),
            JumpCandidate::recent(r"C:\a\Rec").with_boost(5),
            JumpCandidate::bookmark("Book", r"C:\a\Book"),
            JumpCandidate::recent(r"C:\a\HotRec").with_boost(50),
        ];

        let ranked = rank_candidates("", &cands, 10);
        let labels: Vec<&str> = ranked.iter().map(|m| m.candidate.label.as_str()).collect();
        assert_eq!(labels, vec!["HotRec", "Book", "Rec", "Sub"]);
    }

    #[test]
    fn rank_candidates_respects_limit_and_matches_label_or_path() {
        let cands = vec![
            JumpCandidate::bookmark("Docs", r"C:\Users\Alice\Documents"),
            JumpCandidate::recent(r"C:\Users\Alice\Projects\ferris"),
            JumpCandidate::subdir(r"C:\Users\Alice\Pictures"),
        ];

        let by_path = rank_candidates("proj/fer", &cands, 10);
        assert_eq!(by_path.len(), 1);
        assert_eq!(by_path[0].candidate.label, "ferris");
        assert!(!by_path[0].matched_on_label);
        assert!(!by_path[0].path_indices.is_empty());

        let by_label = rank_candidates("doc", &cands, 10);
        assert_eq!(by_label.len(), 1);
        assert_eq!(by_label[0].candidate.label, "Docs");
        assert!(by_label[0].matched_on_label);
        assert_eq!(by_label[0].label_indices, vec![0, 1, 2]);

        assert!(rank_candidates("", &cands, 0).is_empty());
        assert_eq!(rank_candidates("", &cands, 2).len(), 2);
    }

    #[test]
    fn quick_jump_state_navigation_and_confirm() {
        let mut qj = QuickJumpState::new();
        assert!(!qj.is_open());

        let cands = vec![
            JumpCandidate::bookmark("Alpha", r"C:\Alpha"),
            JumpCandidate::recent(r"C:\Beta"),
            JumpCandidate::subdir(r"C:\Gamma"),
        ];
        qj.open(cands);
        assert!(qj.is_open());
        assert_eq!(qj.results().len(), 3);
        assert_eq!(qj.selected_index(), 0);

        qj.move_prev();
        assert_eq!(qj.selected_index(), 2);
        qj.move_next();
        assert_eq!(qj.selected_index(), 0);

        qj.push_char('b');
        qj.push_char('e');
        assert_eq!(qj.query(), "be");
        assert_eq!(qj.results().len(), 1);
        assert_eq!(qj.selected().unwrap().candidate.label, "Beta");

        qj.pop_char();
        assert_eq!(qj.query(), "b");

        let chosen = qj.confirm();
        assert_eq!(chosen, Some(PathBuf::from(r"C:\Beta")));
        assert!(!qj.is_open());
        assert!(qj.results().is_empty());
    }
}
