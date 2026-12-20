//! Explorer-style type-ahead jump for file lists (standard library only, edition 2021).
//!
//! Typing characters incrementally jumps to the first matching filename within an
//! 800 ms reset window. Matching is case-insensitive (ASCII and Unicode), and
//! repeatedly pressing the same letter cycles through all matching entries.

use std::time::{Duration, Instant};

/// Default inactivity window after which the type-ahead query resets (800 ms).
pub const DEFAULT_RESET_WINDOW: Duration = Duration::from_millis(800);

/// Stateful Explorer-style type-ahead matcher for a list of filenames.
#[derive(Debug, Clone)]
pub struct TypeAhead {
    query: String,
    last_input: Option<Instant>,
    reset_window: Duration,
}

impl Default for TypeAhead {
    fn default() -> Self {
        Self::new()
    }
}

impl TypeAhead {
    /// Creates a new [`TypeAhead`] using [`DEFAULT_RESET_WINDOW`] (800 ms).
    pub fn new() -> Self {
        Self::with_reset_window(DEFAULT_RESET_WINDOW)
    }

    /// Creates a new [`TypeAhead`] with a custom inactivity reset window.
    pub fn with_reset_window(reset_window: Duration) -> Self {
        Self {
            query: String::new(),
            last_input: None,
            reset_window,
        }
    }

    /// Returns the configured inactivity reset window.
    pub fn reset_window(&self) -> Duration {
        self.reset_window
    }

    /// Returns the current buffered query string.
    pub fn query(&self) -> &str {
        &self.query
    }

    /// Returns `true` if the query buffer is empty.
    pub fn is_empty(&self) -> bool {
        self.query.is_empty()
    }

    /// Returns `true` if a non-empty query is still within the reset window at `now`.
    pub fn is_active_at(&self, now: Instant) -> bool {
        if self.query.is_empty() {
            return false;
        }
        self.last_input
            .map(|last| now.saturating_duration_since(last) < self.reset_window)
            .unwrap_or(false)
    }

    /// Returns `true` if a non-empty query is still within the reset window right now.
    pub fn is_active(&self) -> bool {
        self.is_active_at(Instant::now())
    }

    /// Clears the current query buffer and timestamp.
    pub fn reset(&mut self) {
        self.query.clear();
        self.last_input = None;
    }

    /// Clears the query if the reset window has elapsed as of `now`.
    /// Returns `true` if the query was expired and cleared.
    pub fn expire_if_needed(&mut self, now: Instant) -> bool {
        if let Some(last) = self.last_input {
            if now.saturating_duration_since(last) >= self.reset_window {
                self.reset();
                return true;
            }
        }
        false
    }

    /// Processes a typed character using [`Instant::now`] and returns the index
    /// of the matching entry in `items`, if any.
    pub fn push_char<S: AsRef<str>>(
        &mut self,
        ch: char,
        items: &[S],
        current: Option<usize>,
    ) -> Option<usize> {
        self.push_char_at(ch, items, current, Instant::now())
    }

    /// Processes a typed character at the given timestamp `now` and returns the
    /// index of the matching entry in `items`, if any.
    ///
    /// Behavior:
    /// - Control characters are ignored.
    /// - A leading space when the query is empty/expired is ignored (matching
    ///   Explorer where Space toggles selection instead of starting a search).
    /// - If the inactivity window (`>= reset_window`) has elapsed, the previous
    ///   query is cleared before handling `ch`.
    /// - Pressing the same single letter repeatedly cycles forward through all
    ///   entries starting with that letter, wrapping around the end of the list.
    /// - Multi-character queries match from `current` onward (inclusive) and
    ///   wrap around to the start if needed.
    pub fn push_char_at<S: AsRef<str>>(
        &mut self,
        ch: char,
        items: &[S],
        current: Option<usize>,
        now: Instant,
    ) -> Option<usize> {
        if ch.is_control() {
            return None;
        }

        self.expire_if_needed(now);

        if self.query.is_empty() && ch == ' ' {
            return None;
        }

        let current = current.filter(|&idx| idx < items.len());
        let is_fresh = self.query.is_empty();
        let is_repeat_single = !is_fresh && is_single_char_match(&self.query, ch);

        if !is_repeat_single {
            self.query.push(ch);
        }
        self.last_input = Some(now);

        if items.is_empty() {
            return None;
        }

        let start = if is_fresh || is_repeat_single {
            current.map(|idx| (idx + 1) % items.len()).unwrap_or(0)
        } else {
            current.unwrap_or(0)
        };

        find_prefix_match(items, &self.query, start)
    }

    /// Removes the last typed character (if still within the reset window) and
    /// refreshes the timestamp. Returns `true` if a character was removed.
    pub fn backspace_at(&mut self, now: Instant) -> bool {
        if self.expire_if_needed(now) {
            return false;
        }
        if self.query.pop().is_some() {
            if self.query.is_empty() {
                self.last_input = None;
            } else {
                self.last_input = Some(now);
            }
            true
        } else {
            false
        }
    }

    /// Removes the last typed character using [`Instant::now`].
    pub fn backspace(&mut self) -> bool {
        self.backspace_at(Instant::now())
    }
}

/// Returns `true` when `query` contains exactly one Unicode scalar value and it
/// equals `ch` case-insensitively.
fn is_single_char_match(query: &str, ch: char) -> bool {
    let mut chars = query.chars();
    match (chars.next(), chars.next()) {
        (Some(first), None) => first.to_lowercase().eq(ch.to_lowercase()),
        _ => false,
    }
}

/// Searches `items` starting at `start`, wrapping around once, and returns the
/// index of the first entry that starts with `needle` (case-insensitive).
fn find_prefix_match<S: AsRef<str>>(items: &[S], needle: &str, start: usize) -> Option<usize> {
    let len = items.len();
    if len == 0 || needle.is_empty() {
        return None;
    }
    let start = start % len;
    for offset in 0..len {
        let idx = (start + offset) % len;
        if starts_with_ignore_case(items[idx].as_ref(), needle) {
            return Some(idx);
        }
    }
    None
}

/// Returns `true` if `haystack` starts with `needle` under Unicode lowercase
/// folding without allocating.
pub fn starts_with_ignore_case(haystack: &str, needle: &str) -> bool {
    let mut h_iter = haystack.chars().flat_map(char::to_lowercase);
    let mut n_iter = needle.chars().flat_map(char::to_lowercase);
    loop {
        match (n_iter.next(), h_iter.next()) {
            (None, _) => return true,
            (Some(_), None) => return false,
            (Some(nc), Some(hc)) if nc != hc => return false,
            (Some(_), Some(_)) => continue,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILES: &[&str] = &[
        "Alpha.txt",
        "apple.rs",
        "Apricot.md",
        "beta.txt",
        "gamma.png",
        "über.log",
        "umbrella.txt",
    ];

    #[test]
    fn default_reset_window_is_800ms() {
        let ta = TypeAhead::new();
        assert_eq!(ta.reset_window(), Duration::from_millis(800));
        assert!(ta.is_empty());
        assert_eq!(ta.query(), "");
    }

    #[test]
    fn case_insensitive_single_letter_jump() {
        let mut ta = TypeAhead::new();
        let t0 = Instant::now();
        assert_eq!(ta.push_char_at('B', FILES, None, t0), Some(3));
        assert_eq!(ta.query(), "B");
    }

    #[test]
    fn multi_char_prefix_narrows_match() {
        let mut ta = TypeAhead::new();
        let t0 = Instant::now();
        assert_eq!(ta.push_char_at('a', FILES, None, t0), Some(0));
        assert_eq!(
            ta.push_char_at('p', FILES, Some(0), t0 + Duration::from_millis(200)),
            Some(1)
        );
        assert_eq!(
            ta.push_char_at('r', FILES, Some(1), t0 + Duration::from_millis(400)),
            Some(2)
        );
        assert_eq!(ta.query(), "apr");
    }

    #[test]
    fn repeat_letter_cycles_and_wraps() {
        let mut ta = TypeAhead::new();
        let t0 = Instant::now();
        // First 'a' -> Alpha.txt (0)
        assert_eq!(ta.push_char_at('a', FILES, None, t0), Some(0));
        // Repeat 'a' -> apple.rs (1)
        assert_eq!(
            ta.push_char_at('a', FILES, Some(0), t0 + Duration::from_millis(150)),
            Some(1)
        );
        // Repeat 'A' (different case) -> Apricot.md (2)
        assert_eq!(
            ta.push_char_at('A', FILES, Some(1), t0 + Duration::from_millis(300)),
            Some(2)
        );
        // Repeat 'a' wraps back -> Alpha.txt (0)
        assert_eq!(
            ta.push_char_at('a', FILES, Some(2), t0 + Duration::from_millis(450)),
            Some(0)
        );
        // Query remains single character during repeat cycling.
        assert_eq!(ta.query(), "a");
    }

    #[test]
    fn reset_after_800ms_window() {
        let mut ta = TypeAhead::new();
        let t0 = Instant::now();
        assert_eq!(ta.push_char_at('a', FILES, None, t0), Some(0));
        assert!(ta.is_active_at(t0 + Duration::from_millis(799)));
        assert!(!ta.is_active_at(t0 + Duration::from_millis(800)));

        // Exactly at 800ms the old query resets before processing 'g'.
        assert_eq!(
            ta.push_char_at('g', FILES, Some(0), t0 + Duration::from_millis(800)),
            Some(4)
        );
        assert_eq!(ta.query(), "g");
    }

    #[test]
    fn window_extends_on_each_keystroke() {
        let mut ta = TypeAhead::new();
        let t0 = Instant::now();
        assert_eq!(ta.push_char_at('a', FILES, None, t0), Some(0));
        // 600ms later is still inside the window
        assert_eq!(
            ta.push_char_at('p', FILES, Some(0), t0 + Duration::from_millis(600)),
            Some(1)
        );
        // 1200ms after t0 is only 600ms after the last keystroke
        assert_eq!(
            ta.push_char_at('r', FILES, Some(1), t0 + Duration::from_millis(1200)),
            Some(2)
        );
        assert_eq!(ta.query(), "apr");
    }

    #[test]
    fn multi_char_keeps_current_if_it_still_matches() {
        let mut ta = TypeAhead::new();
        let t0 = Instant::now();
        assert_eq!(ta.push_char_at('a', FILES, Some(0), t0), Some(1)); // apple.rs
        // Pressing 'p' stays on apple.rs since it already starts with "ap".
        assert_eq!(
            ta.push_char_at('p', FILES, Some(1), t0 + Duration::from_millis(100)),
            Some(1)
        );
        // Pressing 'r' advances to Apricot.md.
        assert_eq!(
            ta.push_char_at('r', FILES, Some(1), t0 + Duration::from_millis(200)),
            Some(2)
        );
    }

    #[test]
    fn unicode_case_insensitive_match() {
        let mut ta = TypeAhead::new();
        let t0 = Instant::now();
        assert_eq!(ta.push_char_at('Ü', FILES, None, t0), Some(5));
        assert!(starts_with_ignore_case("über.log", "ÜB"));
        assert!(!starts_with_ignore_case("umbrella.txt", "Ü"));
    }

    #[test]
    fn ignores_control_chars_and_leading_space() {
        let mut ta = TypeAhead::new();
        let t0 = Instant::now();
        assert_eq!(ta.push_char_at('\n', FILES, None, t0), None);
        assert_eq!(ta.push_char_at(' ', FILES, None, t0), None);
        assert!(ta.is_empty());

        let spaced = ["my file.txt", "my doc.txt"];
        assert_eq!(ta.push_char_at('m', &spaced, None, t0), Some(0));
        assert_eq!(
            ta.push_char_at('y', &spaced, Some(0), t0 + Duration::from_millis(100)),
            Some(0)
        );
        assert_eq!(
            ta.push_char_at(' ', &spaced, Some(0), t0 + Duration::from_millis(200)),
            Some(0)
        );
        assert_eq!(
            ta.push_char_at('d', &spaced, Some(0), t0 + Duration::from_millis(300)),
            Some(1)
        );
        assert_eq!(ta.query(), "my d");
    }

    #[test]
    fn handles_empty_list_no_match_and_oob_current() {
        let mut ta = TypeAhead::new();
        let t0 = Instant::now();
        let empty: &[&str] = &[];
        assert_eq!(ta.push_char_at('a', empty, None, t0), None);

        ta.reset();
        assert_eq!(ta.push_char_at('z', FILES, Some(99), t0), None);
        assert_eq!(ta.query(), "z");

        ta.reset();
        assert_eq!(ta.push_char_at('a', FILES, Some(99), t0), Some(0));
    }

    #[test]
    fn backspace_and_reset_work() {
        let mut ta = TypeAhead::new();
        let t0 = Instant::now();
        assert!(!ta.backspace_at(t0));
        ta.push_char_at('a', FILES, None, t0);
        ta.push_char_at('p', FILES, Some(0), t0 + Duration::from_millis(100));
        assert_eq!(ta.query(), "ap");
        assert!(ta.backspace_at(t0 + Duration::from_millis(200)));
        assert_eq!(ta.query(), "a");
        assert!(ta.backspace_at(t0 + Duration::from_millis(300)));
        assert!(ta.is_empty());
        assert!(!ta.is_active_at(t0 + Duration::from_millis(300)));
    }
}
