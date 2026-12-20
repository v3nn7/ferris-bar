//! Zero-allocation, Unicode-safe fuzzy matcher and scorer for Launcher/Switcher.
//!
//! Uses only `std` with no heap allocations on the scoring hot path.
//! A return value `< 0` (`NO_MATCH`) strictly indicates that `query` does not
//! match `candidate` as a subsequence. Any valid match returns a score `>= 0`.

use std::panic::{catch_unwind, AssertUnwindSafe};

/// Returned by [`fuzzy_score`] and [`ferris_fuzzy_score`] when no match exists
/// (or on invalid FFI inputs).
pub const NO_MATCH: i32 = -1;

// Scoring weights tuned for app launchers, command palettes, and window switchers.
const BASE_MATCH_SCORE: i32 = 10;
const START_OF_STRING_BONUS: i32 = 24;
const WORD_BOUNDARY_BONUS: i32 = 20;
const CONSECUTIVE_BONUS: i32 = 16;
const CONSECUTIVE_RAMP_CAP: i32 = 8;
const EXACT_CASE_BONUS: i32 = 6;
const FULL_PREFIX_BONUS: i32 = 30;
const EXACT_FULL_MATCH_BONUS: i32 = 40;
const EXACT_FULL_CASE_BONUS: i32 = 10;

const FIRST_GAP_PENALTY: i32 = 3;
const SUBSEQUENT_GAP_PENALTY: i32 = 1;
const MAX_LEADING_PENALTY: i32 = 15;
const MAX_LENGTH_PENALTY: i32 = 20;

// Bounded start-position trials prevent quadratic worst cases on repetitive inputs.
const MAX_BOUNDARY_TRIALS: usize = 16;
const MAX_OTHER_TRIALS: usize = 16;

/// Returns `true` if `c` is a Unicode combining diacritical mark.
#[inline]
fn is_combining_mark(c: char) -> bool {
    matches!(
        c as u32,
        0x0300..=0x036F
            | 0x1AB0..=0x1AFF
            | 0x1DC0..=0x1DFF
            | 0x20D0..=0x20FF
            | 0xFE20..=0xFE2F
    )
}

/// Zero-alloc representative case-fold for a single character.
/// Handles ASCII fast path, Greek final sigma (`ς` -> `σ`), and Turkish `İ` -> `i`.
#[inline]
fn fold_char(c: char) -> char {
    if c.is_ascii() {
        return c.to_ascii_lowercase();
    }
    match c {
        '\u{03C2}' => '\u{03C3}', // Greek final sigma -> medial sigma
        '\u{0130}' => 'i',        // Turkish dotted capital I -> i
        _ => c.to_lowercase().next().unwrap_or(c),
    }
}

/// Compares a query char with its pre-folded value against a candidate char `cc`
/// without heap allocation or redundant `qc.to_lowercase()` calls.
#[inline]
fn char_eq_ci_pre(qc: char, qc_folded: char, cc: char) -> bool {
    if qc == cc {
        return true;
    }
    if qc.is_ascii() && cc.is_ascii() {
        return qc_folded == cc.to_ascii_lowercase();
    }
    let cc_folded = fold_char(cc);
    if qc_folded == cc_folded {
        return true;
    }
    if qc.is_ascii() {
        return false;
    }
    qc.to_lowercase().eq(cc.to_lowercase())
}

/// Returns `true` if `c` starts a new word given the immediately preceding base character.
#[inline]
fn is_word_boundary(prev: Option<char>, c: char) -> bool {
    if is_combining_mark(c) {
        return false;
    }
    match prev {
        None => true,
        Some(p) => {
            if is_combining_mark(p) {
                return false;
            }
            if !p.is_alphanumeric() {
                return true;
            }
            if p.is_lowercase() && c.is_uppercase() {
                return true;
            }
            (p.is_alphabetic() && c.is_ascii_digit())
                || (p.is_ascii_digit() && c.is_alphabetic())
        }
    }
}

/// Attempts to score `query` against `candidate` starting from a known match of the
/// first query character at `(start_char_idx, start_byte_idx)`.
///
/// Returns `None` if the remaining query characters cannot match in order.
fn score_from_start(
    first_q: char,
    rest_q: &str,
    candidate: &str,
    start_char_idx: usize,
    start_byte_idx: usize,
    first_c: char,
    first_is_boundary: bool,
) -> Option<(i32, usize, bool)> {
    let mut score: i32 = BASE_MATCH_SCORE;
    let mut all_exact_case = first_q == first_c;
    if all_exact_case {
        score = score.saturating_add(EXACT_CASE_BONUS);
    }

    if start_char_idx == 0 {
        score = score.saturating_add(START_OF_STRING_BONUS);
    } else {
        if first_is_boundary {
            score = score.saturating_add(WORD_BOUNDARY_BONUS);
        }
        let lead = (start_char_idx.min(MAX_LEADING_PENALTY as usize)) as i32;
        score = score.saturating_sub(lead);
    }

    let mut consecutive_run: i32 = 1;
    let mut all_consecutive = true;
    let mut gap_len: usize = 0;
    let mut matched_count: usize = 1;
    let mut prev_char = Some(first_c);

    let after_first = start_byte_idx + first_c.len_utf8();
    let mut cand_iter = candidate[after_first..].chars();

    for qc in rest_q.chars() {
        let qc_folded = fold_char(qc);
        let mut found = false;
        while let Some(cc) = cand_iter.next() {
            if char_eq_ci_pre(qc, qc_folded, cc) {
                score = score.saturating_add(BASE_MATCH_SCORE);

                if qc == cc {
                    score = score.saturating_add(EXACT_CASE_BONUS);
                } else {
                    all_exact_case = false;
                }

                if gap_len == 0 {
                    let ramp = consecutive_run.min(CONSECUTIVE_RAMP_CAP);
                    score = score.saturating_add(CONSECUTIVE_BONUS.saturating_add(ramp));
                    consecutive_run = consecutive_run.saturating_add(1);
                } else {
                    all_consecutive = false;
                    consecutive_run = 1;
                    let extra_gap = (gap_len.saturating_sub(1)).min(1024) as i32;
                    let gap_penalty = FIRST_GAP_PENALTY
                        .saturating_add(extra_gap.saturating_mul(SUBSEQUENT_GAP_PENALTY));
                    score = score.saturating_sub(gap_penalty);

                    if is_word_boundary(prev_char, cc) {
                        score = score.saturating_add(WORD_BOUNDARY_BONUS);
                    }
                }

                gap_len = 0;
                if !is_combining_mark(cc) {
                    prev_char = Some(cc);
                }
                matched_count = matched_count.saturating_add(1);
                found = true;
                break;
            } else {
                gap_len = gap_len.saturating_add(1);
                if !is_combining_mark(cc) {
                    prev_char = Some(cc);
                }
            }
        }

        if !found {
            return None;
        }
    }

    if start_char_idx == 0 && all_consecutive {
        score = score.saturating_add(FULL_PREFIX_BONUS);
    }

    Some((score, matched_count, all_exact_case))
}

/// Computes a fuzzy match score for `query` against `candidate`.
///
/// - Returns `0` for an empty `query` (matches everything with neutral score).
/// - Returns [`NO_MATCH`] (`-1`) if `query` is not a case-insensitive subsequence of `candidate`.
/// - Returns a score `>= 0` on match, with strong bonuses for:
///   - prefix / start-of-string matches
///   - word-boundary matches (separators, CamelCase, letter/digit transitions)
///   - consecutive character runs
///   - exact case matches
///   - exact full-string matches
///
/// Completely zero-allocation and safe for arbitrary Unicode strings.
pub fn fuzzy_score(query: &str, candidate: &str) -> i32 {
    if query.is_empty() {
        return 0;
    }
    if candidate.is_empty() {
        return NO_MATCH;
    }

    let mut q_chars = query.chars();
    let first_q = match q_chars.next() {
        Some(c) => c,
        None => return 0,
    };
    let first_q_folded = fold_char(first_q);
    let rest_q = q_chars.as_str();

    let mut best_score: Option<i32> = None;
    let mut best_exact_case = false;
    let mut best_matched_count: usize = 0;

    let mut prev: Option<char> = None;
    let mut char_idx: usize = 0;
    let mut boundary_trials: usize = 0;
    let mut other_trials: usize = 0;

    for (byte_idx, cc) in candidate.char_indices() {
        if char_eq_ci_pre(first_q, first_q_folded, cc) {
            let boundary = is_word_boundary(prev, cc);
            let should_try = if boundary {
                if boundary_trials < MAX_BOUNDARY_TRIALS {
                    boundary_trials += 1;
                    true
                } else {
                    false
                }
            } else if other_trials < MAX_OTHER_TRIALS {
                other_trials += 1;
                true
            } else {
                false
            };

            if should_try {
                if let Some((s, matched, exact_case)) =
                    score_from_start(first_q, rest_q, candidate, char_idx, byte_idx, cc, boundary)
                {
                    if best_score.map_or(true, |b| s > b) {
                        best_score = Some(s);
                        best_exact_case = exact_case;
                        best_matched_count = matched;
                    }
                } else if best_score.is_none() {
                    // Since this was the earliest occurrence of `first_q` and the rest of
                    // `query` couldn't match in the remaining suffix, no later start can match.
                    return NO_MATCH;
                }
            }
        }
        if !is_combining_mark(cc) {
            prev = Some(cc);
        }
        char_idx += 1;
    }

    let mut final_score = match best_score {
        Some(s) => s,
        None => return NO_MATCH,
    };

    let cand_char_len = char_idx;
    if cand_char_len == best_matched_count {
        final_score = final_score.saturating_add(EXACT_FULL_MATCH_BONUS);
        if best_exact_case {
            final_score = final_score.saturating_add(EXACT_FULL_CASE_BONUS);
        }
    } else if cand_char_len > best_matched_count {
        let extra = (cand_char_len - best_matched_count) / 4;
        let len_penalty = (extra.min(MAX_LENGTH_PENALTY as usize)) as i32;
        final_score = final_score.saturating_sub(len_penalty);
    }

    // Strictly guarantee non-negative scores for all valid matches.
    final_score.max(0)
}

/// Convenience predicate returning `true` when `query` fuzzy-matches `candidate`.
#[inline]
pub fn is_fuzzy_match(query: &str, candidate: &str) -> bool {
    fuzzy_score(query, candidate) >= 0
}

/// Panic-safe C ABI wrapper around [`fuzzy_score`] for UTF-8 byte slices.
///
/// Returns `< 0` (`NO_MATCH`) on no match, null pointer with non-zero length,
/// or invalid UTF-8 input. Never unwinds across the FFI boundary.
///
/// # Safety
/// - If `query_len > 0`, `query_ptr` must be valid for reads of `query_len` bytes.
/// - If `cand_len > 0`, `cand_ptr` must be valid for reads of `cand_len` bytes.
#[no_mangle]
pub unsafe extern "C" fn ferris_fuzzy_score(
    query_ptr: *const u8,
    query_len: usize,
    cand_ptr: *const u8,
    cand_len: usize,
) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        let query_bytes = if query_len == 0 {
            &[]
        } else {
            if query_ptr.is_null() {
                return NO_MATCH;
            }
            std::slice::from_raw_parts(query_ptr, query_len)
        };

        let cand_bytes = if cand_len == 0 {
            &[]
        } else {
            if cand_ptr.is_null() {
                return NO_MATCH;
            }
            std::slice::from_raw_parts(cand_ptr, cand_len)
        };

        let query = match std::str::from_utf8(query_bytes) {
            Ok(s) => s,
            Err(_) => return NO_MATCH,
        };
        let candidate = match std::str::from_utf8(cand_bytes) {
            Ok(s) => s,
            Err(_) => return NO_MATCH,
        };

        fuzzy_score(query, candidate)
    }))
    .unwrap_or(NO_MATCH)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_query_matches_with_zero() {
        assert_eq!(fuzzy_score("", ""), 0);
        assert_eq!(fuzzy_score("", "FerrisBar"), 0);
        assert!(is_fuzzy_match("", "anything"));
    }

    #[test]
    fn empty_candidate_or_missing_chars_no_match() {
        assert_eq!(fuzzy_score("a", ""), NO_MATCH);
        assert_eq!(fuzzy_score("xyz", "abc"), NO_MATCH);
        assert_eq!(fuzzy_score("abc", "ab"), NO_MATCH);
        assert_eq!(fuzzy_score("ba", "ab"), NO_MATCH);
        assert!(!is_fuzzy_match("firefox", "chrome"));
    }

    #[test]
    fn exact_match_beats_prefix_beats_substring() {
        let exact = fuzzy_score("code", "code");
        let exact_ci = fuzzy_score("code", "Code");
        let prefix = fuzzy_score("code", "Code - Insiders");
        let boundary = fuzzy_score("code", "Visual Studio Code");
        let substring = fuzzy_score("code", "encode_value");

        assert!(exact > exact_ci, "exact={exact} exact_ci={exact_ci}");
        assert!(exact_ci > prefix, "exact_ci={exact_ci} prefix={prefix}");
        assert!(prefix > boundary, "prefix={prefix} boundary={boundary}");
        assert!(boundary > substring, "boundary={boundary} substring={substring}");
        assert!(substring >= 0);
    }

    #[test]
    fn word_boundary_and_camelcase_bonus() {
        let camel = fuzzy_score("fb", "FerrisBar");
        let sep = fuzzy_score("fb", "ferris_bar");
        let mid = fuzzy_score("fb", "fibber");

        assert!(camel > mid, "camel={camel} mid={mid}");
        assert!(sep > mid, "sep={sep} mid={mid}");
    }

    #[test]
    fn acronym_matching_for_launcher() {
        let vsc = fuzzy_score("vsc", "Visual Studio Code");
        let other = fuzzy_score("vsc", "avocado sauce");
        assert!(vsc > other, "vsc={vsc} other={other}");
    }

    #[test]
    fn consecutive_match_bonus() {
        let tight = fuzzy_score("git", "git_bash");
        let loose = fuzzy_score("git", "g_i_t_bash");
        assert!(tight > loose, "tight={tight} loose={loose}");
    }

    #[test]
    fn picks_better_later_word_boundary_start() {
        let score = fuzzy_score("fb", "foobar_fb");
        let only_early = fuzzy_score("fb", "foobar");
        assert!(score > only_early, "score={score} only_early={only_early}");
    }

    #[test]
    fn shorter_candidate_preferred_on_tie() {
        let short = fuzzy_score("term", "Terminal");
        let long = fuzzy_score("term", "Terminal - Administrator PowerShell Session Window");
        assert!(short > long, "short={short} long={long}");
    }

    #[test]
    fn exact_case_bonus_applies() {
        let match_case = fuzzy_score("Bar", "FerrisBar");
        let diff_case = fuzzy_score("bar", "FerrisBar");
        assert!(match_case > diff_case, "match_case={match_case} diff_case={diff_case}");
    }

    #[test]
    fn unicode_polish_and_accented_chars() {
        assert!(fuzzy_score("zażółć", "Zażółć gęślą jaźń") > 0);
        assert!(fuzzy_score("łódź", "ŁÓDŹ") > 0);
        assert!(fuzzy_score("café", "CAFÉ") > 0);
        assert_eq!(fuzzy_score("ś", "s"), NO_MATCH);
        assert!(fuzzy_score("😀", "Ferris 😀 Bar") >= 0);
    }

    #[test]
    fn combining_marks_not_word_boundaries_and_special_casefolds() {
        // Combining acute accent (U+0301) is not a word separator.
        assert!(!is_word_boundary(Some('\u{0301}'), 'x'));
        assert!(!is_word_boundary(Some('e'), '\u{0301}'));

        // Combining mark right after base letter shouldn't boost mid-word match over real word boundary.
        let after_mark = fuzzy_score("x", "e\u{0301}xample");
        let after_sep = fuzzy_score("x", "e_xample");
        assert!(after_sep > after_mark, "after_sep={after_sep} after_mark={after_mark}");

        // Greek final sigma matches medial sigma.
        assert!(fuzzy_score("σ", "ς") >= 0);
        assert!(fuzzy_score("ς", "σ") >= 0);

        // Turkish dotted capital I matches ASCII i.
        assert!(fuzzy_score("İ", "i") >= 0);
        assert!(fuzzy_score("i", "İ") >= 0);
        assert!(fuzzy_score("istanbul", "İstanbul") >= 0);

        // Non-ASCII letter <-> digit boundary.
        assert!(is_word_boundary(Some('ł'), '2'));
        assert!(is_word_boundary(Some('2'), 'Ł'));
    }

    #[test]
    fn huge_gap_match_still_non_negative() {
        let mut cand = String::from("a");
        for _ in 0..300 {
            cand.push('_');
        }
        cand.push('z');
        let s = fuzzy_score("az", &cand);
        assert!(s >= 0, "expected >= 0 for valid match, got {s}");
    }

    #[test]
    fn adversarial_repetitive_input_fast_and_correct() {
        let cand = "a".repeat(2000) + "b";
        let query = "ab";
        assert!(fuzzy_score(query, &cand) >= 0);
        assert_eq!(fuzzy_score("ac", &cand), NO_MATCH);
    }

    #[test]
    fn ffi_helper_valid_and_invalid_inputs() {
        unsafe {
            let q = "vsc";
            let c = "Visual Studio Code";
            assert_eq!(
                ferris_fuzzy_score(q.as_ptr(), q.len(), c.as_ptr(), c.len()),
                fuzzy_score(q, c)
            );

            // Empty query with null pointer returns 0.
            assert_eq!(ferris_fuzzy_score(std::ptr::null(), 0, c.as_ptr(), c.len()), 0);
            // Non-zero length with null pointer returns NO_MATCH.
            assert_eq!(ferris_fuzzy_score(std::ptr::null(), 3, c.as_ptr(), c.len()), NO_MATCH);
            assert_eq!(ferris_fuzzy_score(q.as_ptr(), q.len(), std::ptr::null(), 3), NO_MATCH);
            // Invalid UTF-8 returns NO_MATCH.
            let bad = [0xFFu8, 0xFEu8];
            assert_eq!(ferris_fuzzy_score(bad.as_ptr(), bad.len(), c.as_ptr(), c.len()), NO_MATCH);
            assert_eq!(ferris_fuzzy_score(q.as_ptr(), q.len(), bad.as_ptr(), bad.len()), NO_MATCH);
        }
    }
}
