//! Fast, zero-dependency Explorer search query parser, matcher, and ranker.
//!
//! Supported query syntax (tokens are whitespace-separated, all terms ANDed):
//! - Substring terms: `cargo`, `"my file"`
//! - Wildcards: `*.rs`, `test_?.txt`, `foo*bar` (`*` matches 0+ chars, `?` matches 1 char)
//! - Extension shorthand: `.json`, `.rs`, `.tar.gz`
//! - Size filters: `>1mb`, `<50kb`, `>=100b`, `<=1.5gb`, `=0`, `size:>10kb`
//!   (uses binary 1024-based units: `b`, `k`/`kb`/`kib`, `m`/`mb`/`mib`, `g`/`gb`/`gib`, `t`/`tb`/`tib`)

/// Size comparison operator for a [`SizeFilter`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizeOp {
    /// Strictly greater than (`>`).
    Gt,
    /// Greater than or equal to (`>=`).
    Ge,
    /// Strictly less than (`<`).
    Lt,
    /// Less than or equal to (`<=`).
    Le,
    /// Equal to (`=`).
    Eq,
}

impl SizeOp {
    #[inline]
    fn matches(self, actual: u64, target: u64) -> bool {
        match self {
            SizeOp::Gt => actual > target,
            SizeOp::Ge => actual >= target,
            SizeOp::Lt => actual < target,
            SizeOp::Le => actual <= target,
            SizeOp::Eq => actual == target,
        }
    }
}

/// A parsed file-size predicate (e.g. `>1mb`, `<50kb`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SizeFilter {
    pub op: SizeOp,
    pub bytes: u64,
}

impl SizeFilter {
    /// Returns `true` if `size` satisfies this filter.
    #[inline]
    pub fn matches(self, size: u64) -> bool {
        self.op.matches(size, self.bytes)
    }
}

/// A single filename-matching term in a parsed query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueryTerm {
    /// Case-insensitive substring match.
    Substring(String),
    /// Case-insensitive wildcard glob (`*` and `?`).
    Wildcard {
        pattern: String,
        /// Number of non-wildcard characters (used for ranking specificity).
        literal_len: usize,
    },
    /// Case-insensitive extension shorthand (stored lowercased with leading `.`, e.g. `.json`).
    Extension(String),
}

/// Parsed representation of an Explorer search query.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SearchQuery {
    pub raw: String,
    pub terms: Vec<QueryTerm>,
    pub size_filters: Vec<SizeFilter>,
}

/// Parse an Explorer search query string into a [`SearchQuery`].
///
/// # Examples
/// ```
/// let q = parse_query("*.rs >10kb");
/// assert!(q.matches("main.rs", 16 * 1024, false));
/// assert!(!q.matches("main.rs", 1024, false));
/// ```
pub fn parse_query(input: &str) -> SearchQuery {
    let mut terms = Vec::new();
    let mut size_filters = Vec::new();

    for token in tokenize(input) {
        if token.is_empty() {
            continue;
        }
        if let Some(filter) = parse_size_filter(&token) {
            size_filters.push(filter);
            continue;
        }
        let lower = token.to_lowercase();
        if lower.contains('*') || lower.contains('?') {
            let literal_len = lower.chars().filter(|&c| c != '*' && c != '?').count();
            terms.push(QueryTerm::Wildcard {
                pattern: lower,
                literal_len,
            });
        } else if lower.starts_with('.') && lower.len() > 1 {
            terms.push(QueryTerm::Extension(lower));
        } else {
            terms.push(QueryTerm::Substring(lower));
        }
    }

    SearchQuery {
        raw: input.to_string(),
        terms,
        size_filters,
    }
}

impl SearchQuery {
    /// Returns `true` when the query contains no filename terms and no size filters.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.terms.is_empty() && self.size_filters.is_empty()
    }

    /// Returns `true` when the query has at least one size predicate.
    #[inline]
    pub fn has_size_filters(&self) -> bool {
        !self.size_filters.is_empty()
    }

    /// Returns `true` if `size` satisfies all size filters (directories never match size filters).
    #[inline]
    pub fn matches_size(&self, size: u64, is_dir: bool) -> bool {
        if self.size_filters.is_empty() {
            return true;
        }
        if is_dir {
            return false;
        }
        self.size_filters.iter().all(|f| f.matches(size))
    }

    /// Returns `true` if the entry matches all terms and size filters.
    #[inline]
    pub fn matches(&self, name: &str, size: u64, is_dir: bool) -> bool {
        self.score(name, size, is_dir).is_some()
    }

    /// Match an entry and return its relevance score (higher is better), or `None` if no match.
    pub fn score(&self, name: &str, size: u64, is_dir: bool) -> Option<u32> {
        if !self.matches_size(size, is_dir) {
            return None;
        }
        if self.terms.is_empty() {
            return Some(0);
        }

        // Fast zero-allocation path for pure ASCII filenames and patterns.
        let mut stack_buf = [0u8; 256];
        let lower_owned;
        let name_lower: &str = if name.is_ascii() && name.len() <= stack_buf.len() {
            for (dst, &src) in stack_buf.iter_mut().zip(name.as_bytes()) {
                *dst = src.to_ascii_lowercase();
            }
            // Safe because every input byte is ASCII and remains valid UTF-8 after lowercasing.
            std::str::from_utf8(&stack_buf[..name.len()]).unwrap_or("")
        } else {
            lower_owned = name.to_lowercase();
            &lower_owned
        };

        let mut total_score: u32 = 0;

        for term in &self.terms {
            let term_score = match term {
                QueryTerm::Extension(ext) => {
                    if name_lower.ends_with(ext.as_str()) {
                        let mut s = 250u32;
                        if name_lower == ext.as_str() {
                            s += 750;
                        }
                        s
                    } else {
                        return None;
                    }
                }
                QueryTerm::Wildcard {
                    pattern,
                    literal_len,
                } => {
                    if wildcard_match(pattern, name_lower) {
                        let mut s = 200u32 + (*literal_len as u32).saturating_mul(10);
                        if pattern == name_lower {
                            s += 800;
                        } else if !pattern.starts_with('*')
                            && !pattern.starts_with('?')
                            && name_lower.starts_with(
                                pattern.split(['*', '?']).next().unwrap_or(""),
                            )
                        {
                            s += 100;
                        }
                        s
                    } else {
                        return None;
                    }
                }
                QueryTerm::Substring(needle) => {
                    let pos = name_lower.find(needle.as_str())?;
                    score_substring(name_lower, needle, pos)
                }
            };
            total_score = total_score.saturating_add(term_score);
        }

        // Mild tie-breaker favoring shorter filenames when scores otherwise tie.
        let len_penalty = (name_lower.len() as u32).min(64);
        Some(total_score.saturating_add(64 - len_penalty))
    }

    /// Filter `items` by this query and return matching references sorted by descending score,
    /// with case-insensitive alphabetical tie-breaking.
    pub fn filter_and_rank<'a, T>(
        &self,
        items: &'a [T],
        name_fn: impl Fn(&T) -> &str,
        size_fn: impl Fn(&T) -> u64,
        is_dir_fn: impl Fn(&T) -> bool,
    ) -> Vec<(&'a T, u32)> {
        let mut results: Vec<(&'a T, u32)> = items
            .iter()
            .filter_map(|item| {
                let s = self.score(name_fn(item), size_fn(item), is_dir_fn(item))?;
                Some((item, s))
            })
            .collect();

        results.sort_by(|(a, sa), (b, sb)| {
            sb.cmp(sa)
                .then_with(|| cmp_ascii_icase(name_fn(a), name_fn(b)))
        });

        results
    }
}

#[inline]
fn score_substring(name_lower: &str, needle: &str, pos: usize) -> u32 {
    if name_lower == needle {
        return 1000;
    }

    let mut score = 100u32;

    if pos == 0 {
        score += 400;
    } else if let Some(prev) = name_lower[..pos].chars().next_back() {
        if matches!(prev, '_' | '-' | '.' | ' ' | '/' | '\\' | '(' | '[') {
            score += 200;
        }
    }

    // Coverage bonus: 0..=100 based on needle length vs total filename length.
    let name_len = name_lower.len().max(1);
    let coverage = ((needle.len() * 100) / name_len).min(100) as u32;
    score += coverage;

    // Earlier position bonus: up to 50 points.
    score += (50u32).saturating_sub(pos.min(50) as u32);

    score
}

#[inline]
fn cmp_ascii_icase(a: &str, b: &str) -> std::cmp::Ordering {
    let mut ia = a.bytes().map(|c| c.to_ascii_lowercase());
    let mut ib = b.bytes().map(|c| c.to_ascii_lowercase());
    loop {
        match (ia.next(), ib.next()) {
            (Some(x), Some(y)) if x != y => return x.cmp(&y),
            (Some(_), Some(_)) => continue,
            (Some(_), None) => return std::cmp::Ordering::Greater,
            (None, Some(_)) => return std::cmp::Ordering::Less,
            (None, None) => return std::cmp::Ordering::Equal,
        }
    }
}

/// Tokenize input on whitespace while preserving double-quoted phrases.
fn tokenize(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;

    for ch in input.chars() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
            }
            c if c.is_whitespace() && !in_quotes => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }

    if !current.is_empty() {
        tokens.push(current);
    }

    tokens
}

/// Parse a size filter token such as `>10kb`, `<=1.5mb`, `=0`, or `size:>1mb`.
fn parse_size_filter(token: &str) -> Option<SizeFilter> {
    let stripped = token
        .strip_prefix("size:")
        .or_else(|| token.strip_prefix("SIZE:"))
        .unwrap_or(token);

    let (op, rest) = if let Some(r) = stripped.strip_prefix(">=") {
        (SizeOp::Ge, r)
    } else if let Some(r) = stripped.strip_prefix("<=") {
        (SizeOp::Le, r)
    } else if let Some(r) = stripped.strip_prefix('>') {
        (SizeOp::Gt, r)
    } else if let Some(r) = stripped.strip_prefix('<') {
        (SizeOp::Lt, r)
    } else if let Some(r) = stripped.strip_prefix('=') {
        (SizeOp::Eq, r)
    } else {
        return None;
    };

    if rest.is_empty() {
        return None;
    }

    let split_idx = rest
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(rest.len());

    let (num_str, unit_str) = rest.split_at(split_idx);
    if num_str.is_empty() {
        return None;
    }

    let multiplier: f64 = match unit_str.to_ascii_lowercase().as_str() {
        "" | "b" => 1.0,
        "k" | "kb" | "kib" => 1024.0,
        "m" | "mb" | "mib" => 1024.0 * 1024.0,
        "g" | "gb" | "gib" => 1024.0 * 1024.0 * 1024.0,
        "t" | "tb" | "tib" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };

    let bytes = if num_str.contains('.') {
        let val: f64 = num_str.parse().ok()?;
        if !val.is_finite() || val < 0.0 {
            return None;
        }
        let scaled = val * multiplier;
        if scaled >= u64::MAX as f64 {
            u64::MAX
        } else {
            scaled.round() as u64
        }
    } else {
        let val: u64 = num_str.parse().ok()?;
        val.saturating_mul(multiplier as u64)
    };

    Some(SizeFilter { op, bytes })
}

/// Non-recursive wildcard matcher supporting `*` (0+ chars) and `?` (single char).
///
/// Uses the classic two-pointer backtracking algorithm to guarantee zero allocations
/// and avoid exponential blowup on adversarial patterns like `*a*a*a*a*b`.
pub fn wildcard_match(pattern: &str, text: &str) -> bool {
    if pattern.is_ascii() && text.is_ascii() {
        return wildcard_match_bytes(pattern.as_bytes(), text.as_bytes());
    }

    let pat: Vec<char> = pattern.chars().collect();
    let txt: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star_pi: Option<usize> = None;
    let mut star_ti: usize = 0;

    while ti < txt.len() {
        if pi < pat.len() && (pat[pi] == '?' || pat[pi] == txt[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < pat.len() && pat[pi] == '*' {
            star_pi = Some(pi);
            star_ti = ti;
            pi += 1;
        } else if let Some(sp) = star_pi {
            pi = sp + 1;
            star_ti += 1;
            ti = star_ti;
        } else {
            return false;
        }
    }

    while pi < pat.len() && pat[pi] == '*' {
        pi += 1;
    }

    pi == pat.len()
}

#[inline]
fn wildcard_match_bytes(pat: &[u8], txt: &[u8]) -> bool {
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star_pi: Option<usize> = None;
    let mut star_ti: usize = 0;

    while ti < txt.len() {
        if pi < pat.len() && (pat[pi] == b'?' || pat[pi] == txt[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < pat.len() && pat[pi] == b'*' {
            star_pi = Some(pi);
            star_ti = ti;
            pi += 1;
        } else if let Some(sp) = star_pi {
            pi = sp + 1;
            star_ti += 1;
            ti = star_ti;
        } else {
            return false;
        }
    }

    while pi < pat.len() && pat[pi] == b'*' {
        pi += 1;
    }

    pi == pat.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_query_matches_everything() {
        let q = parse_query("   ");
        assert!(q.is_empty());
        assert!(!q.has_size_filters());
        assert_eq!(q.score("anything.txt", 0, false), Some(0));
        assert_eq!(q.score("folder", 0, true), Some(0));
    }

    #[test]
    fn wildcard_and_size_combined() {
        let q = parse_query("*.rs >10kb");
        assert_eq!(q.terms.len(), 1);
        assert_eq!(q.size_filters.len(), 1);
        assert!(q.matches("main.rs", 10 * 1024 + 1, false));
        assert!(!q.matches("main.rs", 10 * 1024, false));
        assert!(!q.matches("main.rs", 512, false));
        assert!(!q.matches("main.js", 50 * 1024, false));
        // Directories do not match size filters.
        assert!(!q.matches("src.rs", 50 * 1024, true));
    }

    #[test]
    fn question_mark_wildcard() {
        let q = parse_query("img_??.png");
        assert!(q.matches("img_01.png", 100, false));
        assert!(q.matches("IMG_ab.PNG", 100, false));
        assert!(!q.matches("img_1.png", 100, false));
        assert!(!q.matches("img_123.png", 100, false));
    }

    #[test]
    fn extension_shorthand() {
        let q = parse_query(".json");
        assert!(q.matches("package.json", 42, false));
        assert!(q.matches("CONFIG.JSON", 42, false));
        assert!(!q.matches("package.json.bak", 42, false));
        assert!(!q.matches("json", 42, false));

        let q2 = parse_query(".tar.gz");
        assert!(q2.matches("archive.tar.gz", 1024, false));
        assert!(!q2.matches("archive.gz", 1024, false));
    }

    #[test]
    fn size_filter_units_and_ops() {
        assert_eq!(
            parse_query(">1mb").size_filters,
            vec![SizeFilter {
                op: SizeOp::Gt,
                bytes: 1024 * 1024
            }]
        );
        assert_eq!(
            parse_query("<50kb").size_filters,
            vec![SizeFilter {
                op: SizeOp::Lt,
                bytes: 50 * 1024
            }]
        );
        assert_eq!(
            parse_query(">=1.5gb").size_filters,
            vec![SizeFilter {
                op: SizeOp::Ge,
                bytes: (1.5 * 1024.0 * 1024.0 * 1024.0) as u64
            }]
        );
        assert_eq!(
            parse_query("<=512b").size_filters,
            vec![SizeFilter {
                op: SizeOp::Le,
                bytes: 512
            }]
        );
        assert_eq!(
            parse_query("=0").size_filters,
            vec![SizeFilter {
                op: SizeOp::Eq,
                bytes: 0
            }]
        );
        assert_eq!(
            parse_query("size:>2k").size_filters,
            vec![SizeFilter {
                op: SizeOp::Gt,
                bytes: 2048
            }]
        );

        let range = parse_query(">=10kb <=100kb");
        assert!(range.matches("a.bin", 10 * 1024, false));
        assert!(range.matches("a.bin", 50 * 1024, false));
        assert!(range.matches("a.bin", 100 * 1024, false));
        assert!(!range.matches("a.bin", 9 * 1024, false));
        assert!(!range.matches("a.bin", 101 * 1024, false));
    }

    #[test]
    fn quoted_phrase_substring() {
        let q = parse_query("\"my file\"");
        assert_eq!(q.terms.len(), 1);
        assert!(q.matches("My File.txt", 10, false));
        assert!(!q.matches("my_file.txt", 10, false));
    }

    #[test]
    fn non_size_angle_bracket_falls_back_to_substring() {
        let q = parse_query(">notsize");
        assert!(q.size_filters.is_empty());
        assert_eq!(q.terms.len(), 1);
        assert!(q.matches("foo>notsize", 1, false));
    }

    #[test]
    fn ranking_prefers_exact_then_prefix_then_boundary_then_substring() {
        let items = [
            ("my_super_main.rs", 100u64, false),
            ("main_window.rs", 100u64, false),
            ("main", 100u64, false),
            ("domain.rs", 100u64, false),
        ];
        let q = parse_query("main");
        let ranked = q.filter_and_rank(&items, |x| x.0, |x| x.1, |x| x.2);
        let names: Vec<&str> = ranked.iter().map(|(item, _)| item.0).collect();
        assert_eq!(
            names,
            vec!["main", "main_window.rs", "my_super_main.rs", "domain.rs"]
        );
    }

    #[test]
    fn wildcard_adversarial_and_unicode() {
        // Must terminate quickly without exponential backtracking.
        assert!(!wildcard_match("*a*a*a*a*a*a*a*a*b", "aaaaaaaaaaaaaaaaaaaa"));
        assert!(wildcard_match("*a*b", "xxaxxb"));
        // Unicode support.
        let q = parse_query("über*.txt");
        assert!(q.matches("Über_Alles.txt", 10, false));
        assert!(!q.matches("unter_alles.txt", 10, false));
    }

    #[test]
    fn multi_term_and_matching() {
        let q = parse_query("report 2026 .pdf <5mb");
        assert!(q.matches("annual_report_2026.pdf", 2 * 1024 * 1024, false));
        assert!(!q.matches("annual_report_2025.pdf", 2 * 1024 * 1024, false));
        assert!(!q.matches("annual_report_2026.docx", 2 * 1024 * 1024, false));
        assert!(!q.matches("annual_report_2026.pdf", 6 * 1024 * 1024, false));
    }

    #[test]
    fn extension_exact_match_ranks_highest() {
        let q = parse_query(".json");
        let items = [("very_long_config.json", 10, false), (".json", 10, false)];
        let ranked = q.filter_and_rank(&items, |x| x.0, |x| x.1, |x| x.2);
        assert_eq!(ranked[0].0 .0, ".json");
    }

    #[test]
    fn long_filename_exceeding_stack_buffer() {
        let mut name = "a".repeat(300);
        name.push_str("_needle.rs");
        let q = parse_query("needle .rs");
        assert!(q.matches(&name, 100, false));
    }
}
