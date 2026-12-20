//! Clipboard history store ported from `FerrisClipboard.cs`.
//!
//! Pure `std` implementation (zero external crates, Rust edition 2021):
//! - Text entries (capped at [`MAX_TEXT_CHARS`]) and disk-spilled PNG image entries
//!   stored under `%TEMP%\ferris-clip-cache`.
//! - FNV-1a 64-bit deduplication (exact match verified alongside hash).
//! - Eviction caps: [`MAX_IMAGES`] = 10, [`MAX_ENTRIES`] = 40 (oldest unpinned first).
//! - Pin / unpin, delete, clear unpinned / clear all, and pinned-first search.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Maximum total entries kept in clipboard history.
pub const MAX_ENTRIES: usize = 40;
/// Maximum image entries kept in clipboard history (disk-spilled PNGs).
pub const MAX_IMAGES: usize = 10;
/// Clipboard sequence poll interval in milliseconds (matches `FerrisClipboard.cs`).
pub const POLL_INTERVAL_MS: u64 = 450;
/// Maximum length (in Unicode scalar values) stored for a single text clip.
pub const MAX_TEXT_CHARS: usize = 32_768;
/// Directory name under the OS temp folder used for spilled PNG files.
pub const CACHE_DIR_NAME: &str = "ferris-clip-cache";

const FNV_OFFSET_BASIS_64: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME_64: u64 = 0x0000_0100_0000_01b3;

/// Returns the default cache directory (`%TEMP%\ferris-clip-cache`).
pub fn default_cache_dir() -> PathBuf {
    std::env::temp_dir().join(CACHE_DIR_NAME)
}

/// Computes the 64-bit FNV-1a hash of `data`.
pub fn fnv1a_64(data: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS_64;
    for &byte in data {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME_64);
    }
    hash
}

/// Formats a 64-bit FNV-1a hash as 16 lowercase hex digits.
pub fn fnv1a_hex(data: &[u8]) -> String {
    format!("{:016x}", fnv1a_64(data))
}

/// Current Unix timestamp in seconds.
pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Current Unix timestamp in nanoseconds (used for unique cache filenames).
fn now_unix_nanos() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

/// Payload stored inside a clipboard history entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipPayload {
    Text {
        text: String,
        hash: u64,
    },
    Image {
        path: PathBuf,
        width: u32,
        height: u32,
        hash: u64,
        byte_len: usize,
    },
}

/// A single entry in the clipboard history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipEntry {
    pub id: u64,
    pub payload: ClipPayload,
    pub timestamp_secs: u64,
    pub pinned: bool,
}

impl ClipEntry {
    /// Returns `true` if this entry holds a disk-spilled PNG image.
    pub fn is_image(&self) -> bool {
        matches!(self.payload, ClipPayload::Image { .. })
    }

    /// Returns the text content if this is a text entry.
    pub fn text(&self) -> Option<&str> {
        match &self.payload {
            ClipPayload::Text { text, .. } => Some(text.as_str()),
            ClipPayload::Image { .. } => None,
        }
    }

    /// Returns the spilled PNG path if this is an image entry.
    pub fn image_path(&self) -> Option<&Path> {
        match &self.payload {
            ClipPayload::Image { path, .. } => Some(path.as_path()),
            ClipPayload::Text { .. } => None,
        }
    }

    /// Returns `(width, height)` if this is an image entry.
    pub fn image_dims(&self) -> Option<(u32, u32)> {
        match &self.payload {
            ClipPayload::Image { width, height, .. } => Some((*width, *height)),
            ClipPayload::Text { .. } => None,
        }
    }

    /// Returns the FNV-1a 64-bit hash for this entry.
    pub fn hash(&self) -> u64 {
        match &self.payload {
            ClipPayload::Text { hash, .. } | ClipPayload::Image { hash, .. } => *hash,
        }
    }

    /// Returns a compact single-line preview for text entries, or a dimension label for images.
    pub fn preview(&self) -> String {
        match &self.payload {
            ClipPayload::Text { text, .. } => format_preview(text),
            ClipPayload::Image { width, height, .. } => {
                format!("Obraz / Zrzut ekranu • {width}×{height}")
            }
        }
    }
}

/// Formats a text clip preview following `FerrisClipboard.FormatPreview`.
pub fn format_preview(text: &str) -> String {
    let slice: String = text.chars().take(512).collect();
    let cleaned = slice
        .replace("\r\n", " ↵ ")
        .replace('\n', " ↵ ")
        .replace('\r', " ↵ ");
    let trimmed = cleaned.trim();
    if trimmed.chars().count() > 180 {
        let mut head: String = trimmed.chars().take(180).collect();
        head.push('…');
        head
    } else {
        trimmed.to_string()
    }
}

/// Formats a Polish relative age label matching `FerrisClipboard.FormatTimestamp` for recent items.
pub fn format_relative_age(entry_ts: u64, now_ts: u64) -> String {
    let age = now_ts.saturating_sub(entry_ts);
    if age < 60 {
        "Przed chwilą".to_string()
    } else if age < 3600 {
        format!("{} min temu", age / 60)
    } else if age < 86_400 {
        format!("{} godz. temu", age / 3600)
    } else {
        format!("{} dn. temu", age / 86_400)
    }
}

/// In-memory clipboard history store with disk-spilled PNG image caching.
#[derive(Debug)]
pub struct ClipboardStore {
    entries: Vec<ClipEntry>,
    cache_dir: PathBuf,
    next_id: u64,
    max_entries: usize,
    max_images: usize,
    file_seq: u64,
}

impl Default for ClipboardStore {
    fn default() -> Self {
        Self::new()
    }
}

impl ClipboardStore {
    /// Creates a store backed by [`default_cache_dir`] with default caps.
    pub fn new() -> Self {
        Self::with_cache_dir(default_cache_dir())
    }

    /// Creates a store using a custom cache directory (useful for tests).
    pub fn with_cache_dir(cache_dir: PathBuf) -> Self {
        Self {
            entries: Vec::new(),
            cache_dir,
            next_id: 1,
            max_entries: MAX_ENTRIES,
            max_images: MAX_IMAGES,
            file_seq: 0,
        }
    }

    /// Returns the directory where PNG image clips are spilled.
    pub fn cache_dir(&self) -> &Path {
        &self.cache_dir
    }

    /// Returns all entries ordered most-recent first.
    pub fn entries(&self) -> &[ClipEntry] {
        &self.entries
    }

    /// Total number of entries currently stored.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if no entries are stored.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Number of image entries currently stored.
    pub fn image_count(&self) -> usize {
        self.entries.iter().filter(|e| e.is_image()).count()
    }

    /// Looks up an entry by its unique id.
    pub fn get(&self, id: u64) -> Option<&ClipEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    /// Ensures the cache directory exists and removes stale `*.png` files from it.
    ///
    /// Returns the number of deleted PNG files.
    pub fn cleanup_cache_dir(&self) -> io::Result<usize> {
        if !self.cache_dir.exists() {
            fs::create_dir_all(&self.cache_dir)?;
            return Ok(0);
        }

        let mut removed = 0usize;
        for item in fs::read_dir(&self.cache_dir)? {
            let entry = item?;
            let path = entry.path();
            if path.is_file()
                && path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .map(|ext| ext.eq_ignore_ascii_case("png"))
                    .unwrap_or(false)
            {
                if fs::remove_file(&path).is_ok() {
                    removed += 1;
                }
            }
        }
        Ok(removed)
    }

    /// Adds a text entry (or bumps an existing identical one) using the current timestamp.
    ///
    /// Whitespace-only input is ignored and returns `None`.
    pub fn add_text(&mut self, text: &str, initial: bool) -> Option<u64> {
        self.add_text_at(text, initial, now_unix_secs())
    }

    /// Adds a text entry (or bumps an existing identical one) with an explicit timestamp.
    pub fn add_text_at(&mut self, text: &str, initial: bool, timestamp_secs: u64) -> Option<u64> {
        if text.trim().is_empty() {
            return None;
        }

        let capped = truncate_chars(text, MAX_TEXT_CHARS);
        let hash = fnv1a_64(capped.as_bytes());

        if let Some(existing_idx) = self.entries.iter().position(|e| match &e.payload {
            ClipPayload::Text {
                text: cur,
                hash: cur_hash,
            } => *cur_hash == hash && cur == &capped,
            ClipPayload::Image { .. } => false,
        }) {
            let id = self.entries[existing_idx].id;
            self.entries[existing_idx].timestamp_secs = timestamp_secs;
            if !initial && existing_idx > 0 {
                let entry = self.entries.remove(existing_idx);
                self.entries.insert(0, entry);
            }
            return Some(id);
        }

        let id = self.alloc_id();
        self.entries.insert(
            0,
            ClipEntry {
                id,
                payload: ClipPayload::Text { text: capped, hash },
                timestamp_secs,
                pinned: false,
            },
        );
        self.enforce_limits();
        Some(id)
    }

    /// Adds a PNG image entry spilled to `cache_dir` (or bumps an existing duplicate).
    ///
    /// Empty bytes or zero dimensions are ignored and return `Ok(None)`.
    pub fn add_image(
        &mut self,
        png_bytes: &[u8],
        width: u32,
        height: u32,
        initial: bool,
    ) -> io::Result<Option<u64>> {
        self.add_image_at(png_bytes, width, height, initial, now_unix_secs())
    }

    /// Adds a PNG image entry with an explicit timestamp.
    pub fn add_image_at(
        &mut self,
        png_bytes: &[u8],
        width: u32,
        height: u32,
        initial: bool,
        timestamp_secs: u64,
    ) -> io::Result<Option<u64>> {
        if png_bytes.is_empty() || width == 0 || height == 0 {
            return Ok(None);
        }

        let hash = fnv1a_64(png_bytes);
        if let Some(existing_idx) = self.entries.iter().position(|e| match &e.payload {
            ClipPayload::Image {
                width: cur_w,
                height: cur_h,
                hash: cur_hash,
                byte_len,
                ..
            } => *cur_w == width && *cur_h == height && *cur_hash == hash && *byte_len == png_bytes.len(),
            ClipPayload::Text { .. } => false,
        }) {
            let id = self.entries[existing_idx].id;
            self.entries[existing_idx].timestamp_secs = timestamp_secs;
            if !initial && existing_idx > 0 {
                let entry = self.entries.remove(existing_idx);
                self.entries.insert(0, entry);
            }
            return Ok(Some(id));
        }

        let path = self.save_png_to_cache(png_bytes, hash)?;
        let id = self.alloc_id();
        self.entries.insert(
            0,
            ClipEntry {
                id,
                payload: ClipPayload::Image {
                    path,
                    width,
                    height,
                    hash,
                    byte_len: png_bytes.len(),
                },
                timestamp_secs,
                pinned: false,
            },
        );
        self.enforce_limits();
        Ok(Some(id))
    }

    /// Reads the raw PNG bytes for an image entry from disk.
    pub fn read_image_bytes(&self, id: u64) -> io::Result<Vec<u8>> {
        let entry = self.get(id).ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "clipboard entry not found")
        })?;
        match &entry.payload {
            ClipPayload::Image { path, .. } => fs::read(path),
            ClipPayload::Text { .. } => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "clipboard entry is not an image",
            )),
        }
    }

    /// Toggles the pinned flag of an entry. Returns `true` if the entry existed.
    pub fn toggle_pin(&mut self, id: u64) -> bool {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) {
            entry.pinned = !entry.pinned;
            true
        } else {
            false
        }
    }

    /// Sets the pinned flag of an entry. Returns `true` if the entry existed.
    pub fn set_pin(&mut self, id: u64, pinned: bool) -> bool {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) {
            entry.pinned = pinned;
            true
        } else {
            false
        }
    }

    /// Moves an entry to the top of the history and updates its timestamp.
    pub fn bump_to_top(&mut self, id: u64) -> bool {
        if let Some(idx) = self.entries.iter().position(|e| e.id == id) {
            self.entries[idx].timestamp_secs = now_unix_secs();
            if idx > 0 {
                let entry = self.entries.remove(idx);
                self.entries.insert(0, entry);
            }
            true
        } else {
            false
        }
    }

    /// Deletes an entry by id and removes its spilled PNG file if present.
    pub fn delete(&mut self, id: u64) -> bool {
        if let Some(idx) = self.entries.iter().position(|e| e.id == id) {
            let entry = self.entries.remove(idx);
            delete_entry_file(&entry);
            true
        } else {
            false
        }
    }

    /// Removes all unpinned entries (deleting their spilled PNG files).
    ///
    /// Returns the number of entries removed.
    pub fn clear_unpinned(&mut self) -> usize {
        let before = self.entries.len();
        let mut i = self.entries.len();
        while i > 0 {
            i -= 1;
            if !self.entries[i].pinned {
                let entry = self.entries.remove(i);
                delete_entry_file(&entry);
            }
        }
        before - self.entries.len()
    }

    /// Removes all entries including pinned ones (deleting their spilled PNG files).
    ///
    /// Returns the number of entries removed.
    pub fn clear_all(&mut self) -> usize {
        let count = self.entries.len();
        for entry in self.entries.drain(..) {
            delete_entry_file(&entry);
        }
        count
    }

    /// Searches entries case-insensitively and returns pinned matches before unpinned matches.
    pub fn search(&self, query: &str) -> Vec<&ClipEntry> {
        let filter = query.trim().to_lowercase();
        let has_filter = !filter.is_empty();

        let mut pinned = Vec::new();
        let mut unpinned = Vec::new();
        for entry in &self.entries {
            if has_filter && !matches_filter(entry, &filter) {
                continue;
            }
            if entry.pinned {
                pinned.push(entry);
            } else {
                unpinned.push(entry);
            }
        }
        pinned.extend(unpinned);
        pinned
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        id
    }

    fn save_png_to_cache(&mut self, png_bytes: &[u8], hash: u64) -> io::Result<PathBuf> {
        if !self.cache_dir.exists() {
            fs::create_dir_all(&self.cache_dir)?;
        }
        let seq = self.file_seq;
        self.file_seq = self.file_seq.wrapping_add(1);
        let name = format!("{hash:016x}_{}_{seq}.png", now_unix_nanos());
        let path = self.cache_dir.join(name);
        fs::write(&path, png_bytes)?;
        Ok(path)
    }

    fn enforce_limits(&mut self) {
        // Cap image entries separately (oldest unpinned first, then oldest pinned if all pinned).
        while self.image_count() > self.max_images {
            let remove_idx = self
                .entries
                .iter()
                .rposition(|e| e.is_image() && !e.pinned)
                .or_else(|| self.entries.iter().rposition(|e| e.is_image()));
            match remove_idx {
                Some(idx) => {
                    let entry = self.entries.remove(idx);
                    delete_entry_file(&entry);
                }
                None => break,
            }
        }

        // Evict oldest unpinned entries first so pinned favorites stay preserved.
        while self.entries.len() > self.max_entries {
            let remove_idx = self
                .entries
                .iter()
                .rposition(|e| !e.pinned)
                .unwrap_or_else(|| self.entries.len() - 1);
            let entry = self.entries.remove(remove_idx);
            delete_entry_file(&entry);
        }
    }
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    text.chars().take(max_chars).collect()
}

fn matches_filter(entry: &ClipEntry, filter_lower: &str) -> bool {
    match &entry.payload {
        ClipPayload::Text { text, .. } => text.to_lowercase().contains(filter_lower),
        ClipPayload::Image { width, height, .. } => {
            let searchable = format!(
                "obraz zrzut ekranu image screenshot {width}x{height} {width}×{height}"
            );
            searchable.contains(filter_lower)
        }
    }
}

fn delete_entry_file(entry: &ClipEntry) {
    if let ClipPayload::Image { path, .. } = &entry.payload {
        if path.exists() {
            let _ = fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static TEST_DIR_SEQ: AtomicUsize = AtomicUsize::new(0);

    struct TempCacheDir(PathBuf);

    impl TempCacheDir {
        fn new(label: &str) -> Self {
            let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "ferris-clip-test-{label}-{}-{seq}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("create temp cache dir");
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempCacheDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn fake_png(tag: u8) -> Vec<u8> {
        let mut bytes = b"\x89PNG\r\n\x1a\nFAKEIMG".to_vec();
        bytes.push(tag);
        bytes
    }

    #[test]
    fn fnv1a_known_vectors() {
        assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a_64(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a_64(b"foobar"), 0x8594_4171_f739_67e8);
        assert_eq!(fnv1a_hex(b"foobar"), "85944171f73967e8");
    }

    #[test]
    fn default_cache_dir_ends_with_ferris_clip_cache() {
        let dir = default_cache_dir();
        assert_eq!(dir.file_name().and_then(|n| n.to_str()), Some(CACHE_DIR_NAME));
    }

    #[test]
    fn add_text_ignores_whitespace_and_truncates() {
        let tmp = TempCacheDir::new("text-cap");
        let mut store = ClipboardStore::with_cache_dir(tmp.path().to_path_buf());

        assert_eq!(store.add_text("", false), None);
        assert_eq!(store.add_text("   \r\n\t  ", false), None);
        assert!(store.is_empty());

        let huge = "ą".repeat(MAX_TEXT_CHARS + 50);
        let id = store.add_text(&huge, false).expect("entry added");
        let entry = store.get(id).unwrap();
        assert_eq!(entry.text().unwrap().chars().count(), MAX_TEXT_CHARS);
    }

    #[test]
    fn add_text_dedupe_bumps_unless_initial() {
        let tmp = TempCacheDir::new("text-dedupe");
        let mut store = ClipboardStore::with_cache_dir(tmp.path().to_path_buf());

        let id1 = store.add_text_at("first", false, 10).unwrap();
        let id2 = store.add_text_at("second", false, 20).unwrap();
        assert_eq!(store.entries()[0].id, id2);
        assert_eq!(store.entries()[1].id, id1);

        // Initial capture updates timestamp without reordering.
        let id1_init = store.add_text_at("first", true, 30).unwrap();
        assert_eq!(id1_init, id1);
        assert_eq!(store.len(), 2);
        assert_eq!(store.entries()[0].id, id2);
        assert_eq!(store.get(id1).unwrap().timestamp_secs, 30);

        // Normal duplicate bumps back to index 0.
        let id1_bump = store.add_text_at("first", false, 40).unwrap();
        assert_eq!(id1_bump, id1);
        assert_eq!(store.len(), 2);
        assert_eq!(store.entries()[0].id, id1);
        assert_eq!(store.get(id1).unwrap().timestamp_secs, 40);
    }

    #[test]
    fn image_spill_dedupe_and_read_back() {
        let tmp = TempCacheDir::new("img-spill");
        let mut store = ClipboardStore::with_cache_dir(tmp.path().to_path_buf());

        assert_eq!(store.add_image(&[], 10, 10, false).unwrap(), None);
        assert_eq!(store.add_image(&fake_png(1), 0, 10, false).unwrap(), None);

        let png = fake_png(42);
        let id1 = store.add_image_at(&png, 640, 480, false, 100).unwrap().unwrap();
        let path1 = store.get(id1).unwrap().image_path().unwrap().to_path_buf();
        assert!(path1.exists());
        assert_eq!(store.read_image_bytes(id1).unwrap(), png);

        // Duplicate image reuses the same entry and does not spill a second file.
        let id_dup = store.add_image_at(&png, 640, 480, false, 200).unwrap().unwrap();
        assert_eq!(id_dup, id1);
        assert_eq!(store.image_count(), 1);
        let png_files: Vec<_> = fs::read_dir(tmp.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .collect();
        assert_eq!(png_files.len(), 1);
        assert_eq!(store.get(id1).unwrap().timestamp_secs, 200);
    }

    #[test]
    fn max_images_evicts_oldest_unpinned_and_deletes_file() {
        let tmp = TempCacheDir::new("img-cap");
        let mut store = ClipboardStore::with_cache_dir(tmp.path().to_path_buf());

        let pinned_id = store.add_image(&fake_png(0), 100, 100, false).unwrap().unwrap();
        assert!(store.set_pin(pinned_id, true));
        let pinned_path = store.get(pinned_id).unwrap().image_path().unwrap().to_path_buf();

        let first_unpinned = store.add_image(&fake_png(1), 100, 100, false).unwrap().unwrap();
        let first_unpinned_path = store
            .get(first_unpinned)
            .unwrap()
            .image_path()
            .unwrap()
            .to_path_buf();

        for tag in 2..=MAX_IMAGES as u8 {
            store.add_image(&fake_png(tag), 100, 100, false).unwrap().unwrap();
        }

        assert_eq!(store.image_count(), MAX_IMAGES);
        assert!(store.get(pinned_id).is_some());
        assert!(pinned_path.exists());
        assert!(store.get(first_unpinned).is_none());
        assert!(!first_unpinned_path.exists());
    }

    #[test]
    fn max_entries_preserves_pinned_items() {
        let tmp = TempCacheDir::new("max-entries");
        let mut store = ClipboardStore::with_cache_dir(tmp.path().to_path_buf());

        let pinned_id = store.add_text("pinned secret", false).unwrap();
        assert!(store.toggle_pin(pinned_id));

        let oldest_unpinned = store.add_text("evict me", false).unwrap();
        for i in 0..MAX_ENTRIES {
            store.add_text(&format!("item-{i}"), false).unwrap();
        }

        assert_eq!(store.len(), MAX_ENTRIES);
        assert!(store.get(pinned_id).is_some());
        assert!(store.get(oldest_unpinned).is_none());
    }

    #[test]
    fn delete_clear_unpinned_and_cleanup_cache_dir() {
        let tmp = TempCacheDir::new("delete-clear");
        let mut store = ClipboardStore::with_cache_dir(tmp.path().to_path_buf());

        let img_pinned = store.add_image(&fake_png(1), 10, 20, false).unwrap().unwrap();
        let img_del = store.add_image(&fake_png(2), 10, 20, false).unwrap().unwrap();
        let img_unpinned = store.add_image(&fake_png(3), 10, 20, false).unwrap().unwrap();
        let txt_pinned = store.add_text("keep", false).unwrap();
        let _txt_unpinned = store.add_text("drop", false).unwrap();

        store.set_pin(img_pinned, true);
        store.set_pin(txt_pinned, true);

        let path_del = store.get(img_del).unwrap().image_path().unwrap().to_path_buf();
        let path_unpinned = store
            .get(img_unpinned)
            .unwrap()
            .image_path()
            .unwrap()
            .to_path_buf();

        assert!(store.delete(img_del));
        assert!(!store.delete(9999));
        assert!(!path_del.exists());

        let removed = store.clear_unpinned();
        assert_eq!(removed, 2);
        assert_eq!(store.len(), 2);
        assert!(!path_unpinned.exists());
        assert!(store.get(img_pinned).is_some());
        assert!(store.get(txt_pinned).is_some());

        let cleared = store.clear_all();
        assert_eq!(cleared, 2);
        assert!(store.is_empty());

        // Cleanup removes any orphan PNG files left in cache_dir.
        let orphan = tmp.path().join("orphan.png");
        fs::write(&orphan, b"orphan").unwrap();
        assert_eq!(store.cleanup_cache_dir().unwrap(), 1);
        assert!(!orphan.exists());
    }

    #[test]
    fn search_orders_pinned_first_and_matches_image_keywords() {
        let tmp = TempCacheDir::new("search");
        let mut store = ClipboardStore::with_cache_dir(tmp.path().to_path_buf());

        let t1 = store.add_text("Hello Rust", false).unwrap();
        let img = store.add_image(&fake_png(9), 1920, 1080, false).unwrap().unwrap();
        let t2 = store.add_text("hello world", false).unwrap();
        store.set_pin(t1, true);

        let all = store.search("");
        assert_eq!(all.iter().map(|e| e.id).collect::<Vec<_>>(), vec![t1, t2, img]);

        let hello = store.search("HELLO");
        assert_eq!(hello.iter().map(|e| e.id).collect::<Vec<_>>(), vec![t1, t2]);

        assert_eq!(store.search("1920×1080").len(), 1);
        assert_eq!(store.search("1920x1080").len(), 1);
        assert_eq!(store.search("zrzut").len(), 1);
        assert_eq!(store.search("screenshot")[0].id, img);
        assert!(store.search("nonexistent").is_empty());
    }

    #[test]
    fn format_preview_and_relative_age() {
        assert_eq!(format_preview("  line1\r\nline2\nline3  "), "line1 ↵ line2 ↵ line3");
        let long = "x".repeat(220);
        let preview = format_preview(&long);
        assert_eq!(preview.chars().count(), 181);
        assert!(preview.ends_with('…'));

        assert_eq!(format_relative_age(100, 130), "Przed chwilą");
        assert_eq!(format_relative_age(100, 220), "2 min temu");
        assert_eq!(format_relative_age(0, 7200), "2 godz. temu");
        assert_eq!(format_relative_age(0, 172_800), "2 dn. temu");
    }
}
