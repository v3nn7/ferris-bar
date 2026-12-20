//! Per-tab navigation history stack with consecutive-path deduplication and a
//! configurable maximum depth cap.

use std::path::{Path, PathBuf};

/// Default maximum number of entries retained in a [`NavHistory`] stack.
pub const DEFAULT_MAX_DEPTH: usize = 64;

/// Browser-style back/forward navigation history for a single tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavHistory {
    entries: Vec<PathBuf>,
    /// Index of the current entry in `entries`. Always `< entries.len()` when
    /// `entries` is non-empty, and `0` when empty.
    cursor: usize,
    max_depth: usize,
}

impl Default for NavHistory {
    fn default() -> Self {
        Self::new()
    }
}

impl NavHistory {
    /// Creates an empty history stack using [`DEFAULT_MAX_DEPTH`].
    pub fn new() -> Self {
        Self::with_max_depth(DEFAULT_MAX_DEPTH)
    }

    /// Creates an empty history stack capped at `max_depth` entries.
    ///
    /// A `max_depth` of `0` is clamped to `1` so the current path can always be
    /// represented.
    pub fn with_max_depth(max_depth: usize) -> Self {
        Self {
            entries: Vec::new(),
            cursor: 0,
            max_depth: max_depth.max(1),
        }
    }

    /// Returns the currently active path, if any.
    pub fn current(&self) -> Option<&Path> {
        self.entries.get(self.cursor).map(PathBuf::as_path)
    }

    /// Returns the number of entries currently stored.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if no paths have been recorded yet.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns the configured maximum depth.
    pub fn max_depth(&self) -> usize {
        self.max_depth
    }

    /// Returns `true` if navigating backward is possible.
    pub fn can_back(&self) -> bool {
        !self.entries.is_empty() && self.cursor > 0
    }

    /// Returns `true` if navigating forward is possible.
    pub fn can_forward(&self) -> bool {
        !self.entries.is_empty() && self.cursor + 1 < self.entries.len()
    }

    /// Records a visit to `path`.
    ///
    /// - Consecutive identical paths (compared to [`Self::current`]) are ignored.
    /// - Forward history past the current position is discarded.
    /// - If the stack exceeds `max_depth`, the oldest entries are evicted.
    pub fn push(&mut self, path: impl Into<PathBuf>) {
        let path = path.into();

        if self.current() == Some(path.as_path()) {
            return;
        }

        if self.entries.is_empty() {
            self.entries.push(path);
            self.cursor = 0;
            return;
        }

        // Drop any forward entries beyond the current cursor.
        self.entries.truncate(self.cursor + 1);
        self.entries.push(path);
        self.cursor = self.entries.len() - 1;

        // Enforce the maximum depth cap by dropping the oldest entries.
        if self.entries.len() > self.max_depth {
            let overflow = self.entries.len() - self.max_depth;
            self.entries.drain(0..overflow);
            self.cursor = self.cursor.saturating_sub(overflow);
        }
    }

    /// Moves one step backward and returns the new current path, if available.
    pub fn go_back(&mut self) -> Option<&Path> {
        if !self.can_back() {
            return None;
        }
        self.cursor -= 1;
        self.current()
    }

    /// Moves one step forward and returns the new current path, if available.
    pub fn go_forward(&mut self) -> Option<&Path> {
        if !self.can_forward() {
            return None;
        }
        self.cursor += 1;
        self.current()
    }

    /// Clears all history entries.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.cursor = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> PathBuf {
        PathBuf::from(s)
    }

    #[test]
    fn empty_history() {
        let mut h = NavHistory::new();
        assert!(h.is_empty());
        assert_eq!(h.len(), 0);
        assert_eq!(h.current(), None);
        assert!(!h.can_back());
        assert!(!h.can_forward());
        assert_eq!(h.go_back(), None);
        assert_eq!(h.go_forward(), None);
    }

    #[test]
    fn push_and_navigate_back_forward() {
        let mut h = NavHistory::new();
        h.push("/a");
        h.push("/b");
        h.push("/c");

        assert_eq!(h.len(), 3);
        assert_eq!(h.current(), Some(p("/c").as_path()));
        assert!(h.can_back());
        assert!(!h.can_forward());

        assert_eq!(h.go_back(), Some(p("/b").as_path()));
        assert!(h.can_back());
        assert!(h.can_forward());

        assert_eq!(h.go_back(), Some(p("/a").as_path()));
        assert!(!h.can_back());
        assert!(h.can_forward());
        assert_eq!(h.go_back(), None);

        assert_eq!(h.go_forward(), Some(p("/b").as_path()));
        assert_eq!(h.go_forward(), Some(p("/c").as_path()));
        assert!(!h.can_forward());
        assert_eq!(h.go_forward(), None);
    }

    #[test]
    fn dedupe_consecutive_identical_paths() {
        let mut h = NavHistory::new();
        h.push("/a");
        h.push("/a");
        h.push("/a");
        assert_eq!(h.len(), 1);
        assert!(!h.can_back());

        h.push("/b");
        h.push("/b");
        h.push("/a");
        // /a -> /b -> /a is allowed because they are not consecutive.
        assert_eq!(h.len(), 3);
        assert_eq!(h.go_back(), Some(p("/b").as_path()));
        // Pushing the current path while in the middle must not drop forward history.
        h.push("/b");
        assert_eq!(h.len(), 3);
        assert!(h.can_forward());
        assert_eq!(h.go_forward(), Some(p("/a").as_path()));
    }

    #[test]
    fn push_truncates_forward_branch() {
        let mut h = NavHistory::new();
        h.push("/a");
        h.push("/b");
        h.push("/c");

        assert_eq!(h.go_back(), Some(p("/b").as_path()));
        h.push("/d");

        assert_eq!(h.len(), 3);
        assert!(!h.can_forward());
        assert_eq!(h.go_forward(), None);
        assert_eq!(h.current(), Some(p("/d").as_path()));
        assert_eq!(h.go_back(), Some(p("/b").as_path()));
        assert_eq!(h.go_back(), Some(p("/a").as_path()));
        assert_eq!(h.go_back(), None);
    }

    #[test]
    fn max_depth_cap_evicts_oldest() {
        let mut h = NavHistory::with_max_depth(3);
        assert_eq!(h.max_depth(), 3);

        h.push("/1");
        h.push("/2");
        h.push("/3");
        h.push("/4");
        h.push("/5");

        assert_eq!(h.len(), 3);
        assert_eq!(h.current(), Some(p("/5").as_path()));
        assert_eq!(h.go_back(), Some(p("/4").as_path()));
        assert_eq!(h.go_back(), Some(p("/3").as_path()));
        assert_eq!(h.go_back(), None);
    }

    #[test]
    fn zero_max_depth_clamped_to_one() {
        let mut h = NavHistory::with_max_depth(0);
        assert_eq!(h.max_depth(), 1);

        h.push("/a");
        h.push("/b");
        assert_eq!(h.len(), 1);
        assert_eq!(h.current(), Some(p("/b").as_path()));
        assert!(!h.can_back());
        assert!(!h.can_forward());
    }

    #[test]
    fn clear_resets_state() {
        let mut h = NavHistory::new();
        h.push("/a");
        h.push("/b");
        h.clear();

        assert!(h.is_empty());
        assert_eq!(h.current(), None);
        assert!(!h.can_back());
        assert!(!h.can_forward());

        h.push("/c");
        assert_eq!(h.len(), 1);
        assert_eq!(h.current(), Some(p("/c").as_path()));
    }

    #[test]
    fn default_uses_default_max_depth() {
        let h = NavHistory::default();
        assert_eq!(h.max_depth(), DEFAULT_MAX_DEPTH);
        assert!(h.is_empty());
    }
}
