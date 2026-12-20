//! Fast FNV-1a 64-bit hashing and bounded deduplicating clipboard history.
//!
//! Zero external crates (`std` only), no `unsafe` code.

use std::collections::vec_deque::Iter;
use std::collections::VecDeque;

/// FNV-1a 64-bit offset basis.
pub const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;

/// FNV-1a 64-bit prime.
pub const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// Default maximum number of entries retained in [`ClipHistory`].
pub const MAX_CLIP_ENTRIES: usize = 40;

/// Default maximum UTF-8 byte length stored per entry.
pub const DEFAULT_MAX_ENTRY_BYTES: usize = 65_536;

/// Compute the 64-bit FNV-1a hash of an arbitrary byte slice.
#[inline]
pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

/// Compute the 64-bit FNV-1a hash of a UTF-8 string slice.
#[inline]
pub fn fnv1a_64_str(s: &str) -> u64 {
    fnv1a_64(s.as_bytes())
}

/// Truncate `s` to at most `max_bytes` bytes without ever splitting a UTF-8
/// codepoint boundary.
#[inline]
pub fn truncate_utf8(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// A single stored clipboard history entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipEntry {
    /// 64-bit FNV-1a hash of `text`.
    pub hash: u64,
    /// Stored UTF-8 text (already safely truncated if needed).
    pub text: String,
    /// Whether this entry is pinned (exempt from eviction and `clear_unpinned`).
    pub pinned: bool,
    /// Monotonic sequence number assigned on insert or promotion.
    pub seq: u64,
}

/// Bounded deduplicating ring-buffer clipboard history with pin support.
///
/// Entries are ordered newest-first (`front()` / index `0` is the most recent).
/// When full, the oldest *unpinned* entry is evicted before inserting a new one.
/// If every slot is occupied by a pinned entry, new unpinned insertions are
/// refused so pinned items are never silently lost.
#[derive(Debug, Clone)]
pub struct ClipHistory {
    entries: VecDeque<ClipEntry>,
    max_entries: usize,
    max_entry_bytes: usize,
    next_seq: u64,
}

impl Default for ClipHistory {
    fn default() -> Self {
        Self::new()
    }
}

impl ClipHistory {
    /// Create a history buffer with [`MAX_CLIP_ENTRIES`] (40) entries and
    /// [`DEFAULT_MAX_ENTRY_BYTES`] (64 KiB) per-entry UTF-8 truncation limit.
    pub fn new() -> Self {
        Self::with_limits(MAX_CLIP_ENTRIES, DEFAULT_MAX_ENTRY_BYTES)
    }

    /// Create a history buffer with a custom entry cap and the default
    /// per-entry byte limit.
    pub fn with_capacity(max_entries: usize) -> Self {
        Self::with_limits(max_entries, DEFAULT_MAX_ENTRY_BYTES)
    }

    /// Create a history buffer with custom entry count and per-entry byte caps.
    pub fn with_limits(max_entries: usize, max_entry_bytes: usize) -> Self {
        Self {
            entries: VecDeque::with_capacity(max_entries),
            max_entries,
            max_entry_bytes,
            next_seq: 1,
        }
    }

    /// Number of entries currently stored.
    #[inline]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the history contains no entries.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Configured maximum number of entries.
    #[inline]
    pub fn max_entries(&self) -> usize {
        self.max_entries
    }

    /// Configured maximum UTF-8 byte length per entry.
    #[inline]
    pub fn max_entry_bytes(&self) -> usize {
        self.max_entry_bytes
    }

    /// Number of currently pinned entries.
    pub fn pinned_count(&self) -> usize {
        self.entries.iter().filter(|e| e.pinned).count()
    }

    /// Most recent entry, if any.
    #[inline]
    pub fn latest(&self) -> Option<&ClipEntry> {
        self.entries.front()
    }

    /// Retrieve an entry by index (`0` = newest).
    #[inline]
    pub fn get(&self, index: usize) -> Option<&ClipEntry> {
        self.entries.get(index)
    }

    /// Find an entry by its FNV-1a 64-bit hash.
    pub fn find_by_hash(&self, hash: u64) -> Option<&ClipEntry> {
        self.entries.iter().find(|e| e.hash == hash)
    }

    /// Iterate over entries from newest to oldest.
    #[inline]
    pub fn iter(&self) -> Iter<'_, ClipEntry> {
        self.entries.iter()
    }

    /// Push clipboard text into the history.
    ///
    /// - Safely truncates `text` to `max_entry_bytes` on a UTF-8 char boundary.
    /// - Ignores empty strings (or strings truncated to empty) and zero capacity.
    /// - Deduplicates by hash + exact text: an existing match is promoted to
    ///   the front while preserving its `pinned` flag.
    /// - Evicts the oldest unpinned entry when full.
    ///
    /// Returns `true` if the history changed (inserted or promoted), `false`
    /// if ignored, already most recent, or all slots are pinned.
    pub fn push(&mut self, text: &str) -> bool {
        if self.max_entries == 0 {
            return false;
        }
        let truncated = truncate_utf8(text, self.max_entry_bytes);
        if truncated.is_empty() {
            return false;
        }

        let hash = fnv1a_64_str(truncated);

        // Deduplicate by hash first, confirming exact equality to avoid collisions.
        if let Some(pos) = self
            .entries
            .iter()
            .position(|e| e.hash == hash && e.text == truncated)
        {
            if pos == 0 {
                return false;
            }
            if let Some(mut existing) = self.entries.remove(pos) {
                existing.seq = self.alloc_seq();
                self.entries.push_front(existing);
                return true;
            }
            return false;
        }

        // Evict oldest unpinned entry if full.
        if self.entries.len() >= self.max_entries {
            match self.entries.iter().rposition(|e| !e.pinned) {
                Some(evict_idx) => {
                    self.entries.remove(evict_idx);
                }
                None => return false,
            }
        }

        let seq = self.alloc_seq();
        self.entries.push_front(ClipEntry {
            hash,
            text: truncated.to_owned(),
            pinned: false,
            seq,
        });
        true
    }

    /// Toggle the pinned state of the entry matching `hash`.
    /// Returns `Some(new_pinned_state)` if found, `None` otherwise.
    pub fn toggle_pin(&mut self, hash: u64) -> Option<bool> {
        let entry = self.entries.iter_mut().find(|e| e.hash == hash)?;
        entry.pinned = !entry.pinned;
        Some(entry.pinned)
    }

    /// Explicitly set the pinned state of the entry matching `hash`.
    /// Returns `true` if the entry was found.
    pub fn set_pin(&mut self, hash: u64, pinned: bool) -> bool {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.hash == hash) {
            entry.pinned = pinned;
            true
        } else {
            false
        }
    }

    /// Remove and return the entry matching `hash`, if present.
    pub fn remove(&mut self, hash: u64) -> Option<ClipEntry> {
        let pos = self.entries.iter().position(|e| e.hash == hash)?;
        self.entries.remove(pos)
    }

    /// Remove all unpinned entries while keeping pinned entries in order.
    pub fn clear_unpinned(&mut self) {
        self.entries.retain(|e| e.pinned);
    }

    /// Remove all entries, including pinned ones.
    pub fn clear_all(&mut self) {
        self.entries.clear();
    }

    #[inline]
    fn alloc_seq(&mut self) -> u64 {
        let s = self.next_seq;
        self.next_seq = self.next_seq.wrapping_add(1);
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fnv1a_known_vectors() {
        assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a_64(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a_64(b"foobar"), 0x8594_4171_f739_67e8);
        assert_eq!(fnv1a_64_str("foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn truncate_utf8_respects_char_boundaries() {
        let s = "aąb🦀c"; // 'a'(1) 'ą'(2) 'b'(1) '🦀'(4) 'c'(1) = 9 bytes
        assert_eq!(truncate_utf8(s, 0), "");
        assert_eq!(truncate_utf8(s, 1), "a");
        assert_eq!(truncate_utf8(s, 2), "a");
        assert_eq!(truncate_utf8(s, 3), "aą");
        assert_eq!(truncate_utf8(s, 4), "aąb");
        assert_eq!(truncate_utf8(s, 5), "aąb");
        assert_eq!(truncate_utf8(s, 7), "aąb");
        assert_eq!(truncate_utf8(s, 8), "aąb🦀");
        assert_eq!(truncate_utf8(s, 9), s);
        assert_eq!(truncate_utf8(s, 100), s);
    }

    #[test]
    fn default_limit_is_40_and_evicts_oldest_unpinned() {
        let mut h = ClipHistory::new();
        assert_eq!(h.max_entries(), 40);
        assert!(h.is_empty());

        for i in 0..45 {
            assert!(h.push(&format!("item-{i}")));
        }

        assert_eq!(h.len(), 40);
        assert_eq!(h.latest().unwrap().text, "item-44");
        assert_eq!(h.get(39).unwrap().text, "item-5");
        assert!(h.find_by_hash(fnv1a_64_str("item-0")).is_none());
        assert!(h.find_by_hash(fnv1a_64_str("item-4")).is_none());
    }

    #[test]
    fn deduplicates_and_preserves_pin_on_promote() {
        let mut h = ClipHistory::new();
        assert!(h.push("alpha"));
        assert!(h.push("beta"));
        assert!(h.push("gamma"));

        // Duplicate of latest is a no-op.
        assert!(!h.push("gamma"));
        assert_eq!(h.len(), 3);

        // Pin alpha and re-push it; it should move to front and stay pinned.
        let alpha_hash = fnv1a_64_str("alpha");
        assert_eq!(h.toggle_pin(alpha_hash), Some(true));
        let old_seq = h.find_by_hash(alpha_hash).unwrap().seq;

        assert!(h.push("alpha"));
        assert_eq!(h.len(), 3);
        let top = h.latest().unwrap();
        assert_eq!(top.text, "alpha");
        assert!(top.pinned);
        assert!(top.seq > old_seq);
    }

    #[test]
    fn eviction_skips_pinned_entries() {
        let mut h = ClipHistory::with_capacity(3);
        h.push("first");
        h.push("second");
        h.push("third");

        let first_hash = fnv1a_64_str("first");
        assert!(h.set_pin(first_hash, true));

        // Buffer is [third, second, first(pinned)].
        // Pushing fourth must evict `second`, keeping `first`.
        assert!(h.push("fourth"));
        assert_eq!(h.len(), 3);
        assert_eq!(h.get(0).unwrap().text, "fourth");
        assert_eq!(h.get(1).unwrap().text, "third");
        assert_eq!(h.get(2).unwrap().text, "first");
        assert!(h.get(2).unwrap().pinned);
    }

    #[test]
    fn refuses_new_entry_when_all_slots_pinned() {
        let mut h = ClipHistory::with_capacity(2);
        h.push("p1");
        h.push("p2");
        assert!(h.set_pin(fnv1a_64_str("p1"), true));
        assert!(h.set_pin(fnv1a_64_str("p2"), true));
        assert_eq!(h.pinned_count(), 2);

        assert!(!h.push("new"));
        assert_eq!(h.len(), 2);
        assert!(h.find_by_hash(fnv1a_64_str("new")).is_none());
    }

    #[test]
    fn push_truncates_utf8_and_ignores_empty() {
        let mut h = ClipHistory::with_limits(10, 5);
        assert!(!h.push(""));
        assert!(h.push("🦀é")); // 6 bytes -> truncated to "🦀" (4 bytes)
        assert_eq!(h.latest().unwrap().text, "🦀");
        assert_eq!(h.latest().unwrap().hash, fnv1a_64_str("🦀"));
        // Pushing the already-stored truncated form is a dedup no-op.
        assert!(!h.push("🦀"));

        let mut h2 = ClipHistory::with_limits(10, 2);
        assert!(!h2.push("🦀")); // truncates to ""
        assert!(h2.is_empty());
    }

    #[test]
    fn zero_capacity_rejects_pushes() {
        let mut h = ClipHistory::with_capacity(0);
        assert!(!h.push("hello"));
        assert!(h.is_empty());
    }

    #[test]
    fn remove_and_clear_operations() {
        let mut h = ClipHistory::new();
        h.push("a");
        h.push("b");
        h.push("c");
        h.set_pin(fnv1a_64_str("b"), true);

        let removed = h.remove(fnv1a_64_str("a"));
        assert_eq!(removed.unwrap().text, "a");
        assert!(h.remove(fnv1a_64_str("missing")).is_none());

        h.clear_unpinned();
        assert_eq!(h.len(), 1);
        assert_eq!(h.latest().unwrap().text, "b");

        h.clear_all();
        assert!(h.is_empty());
    }
}
