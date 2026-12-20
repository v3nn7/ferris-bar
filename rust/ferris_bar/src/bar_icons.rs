//! Native Win32 `HICON` cache for Rust FerrisBar.
//!
//! Zero external crates: uses `std` plus direct `shell32` / `user32` FFI
//! (`ExtractIconExW`, `SHGetFileInfoW`, `DestroyIcon`).
//!
//! Features:
//! - Alias mapping for Ferris utilities:
//!   - `ferris-files` -> `explorer.exe`
//!   - `ferris-settings` -> `SystemSettings.exe`
//!   - `ferris-taskmgr` -> `taskmgr.exe`
//! - Bounded LRU cache (default cap [`MAX_CACHE_ENTRIES`] = 128)
//! - Deterministic `Drop` cleanup destroying all cached `HICON` handles

use std::collections::{HashMap, VecDeque};
use std::ffi::c_void;

/// Default maximum number of cached `HICON` entries.
pub const MAX_CACHE_ENTRIES: usize = 128;

/// Raw Win32 icon handle (`HICON`).
pub type HIcon = *mut c_void;

/// Requested icon size slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IconSize {
    Small,
    Large,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct CacheKey {
    target: String,
    size: IconSize,
}

/// Maps FerrisBar utility aliases to their corresponding Windows executables.
///
/// Trims whitespace and surrounding quotes, and matches aliases
/// case-insensitively with or without a `.exe` extension or directory prefix.
pub fn resolve_icon_target(name: &str) -> String {
    let cleaned = name.trim().trim_matches('"').trim();
    if cleaned.is_empty() {
        return String::new();
    }

    let basename = cleaned
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(cleaned)
        .to_ascii_lowercase();

    match basename.as_str() {
        "ferris-files" | "ferris-files.exe" => "explorer.exe".to_string(),
        "ferris-settings" | "ferris-settings.exe" => "SystemSettings.exe".to_string(),
        "ferris-taskmgr" | "ferris-taskmgr.exe" => "taskmgr.exe".to_string(),
        _ => cleaned.to_string(),
    }
}

/// Normalizes a resolved target into a cache key string (case-insensitive on Windows).
fn normalize_key(target: &str) -> String {
    target.to_ascii_lowercase()
}

/// Converts a string slice to a null-terminated UTF-16 buffer for Win32 `W` APIs.
#[cfg(windows)]
fn to_wide_null(s: &str) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// Returns candidate file paths for loading an icon target.
///
/// For bare executable names (no path separator), checks `%SystemRoot%` and
/// `%SystemRoot%\System32` after trying the target directly.
#[cfg(windows)]
fn candidate_paths(target: &str) -> Vec<String> {
    let mut paths = vec![target.to_string()];
    if !target.contains('\\') && !target.contains('/') && !target.contains(':') {
        let sys_root = std::env::var("SystemRoot")
            .or_else(|_| std::env::var("WINDIR"))
            .unwrap_or_else(|_| r"C:\Windows".to_string());
        let root_path = format!(r"{}\{}", sys_root.trim_end_matches('\\'), target);
        let sys32_path = format!(r"{}\System32\{}", sys_root.trim_end_matches('\\'), target);
        paths.push(root_path);
        paths.push(sys32_path);
    }
    paths
}

#[cfg(windows)]
mod win32 {
    use super::HIcon;

    pub const SHGFI_ICON: u32 = 0x0000_0100;
    pub const SHGFI_LARGEICON: u32 = 0x0000_0000;
    pub const SHGFI_SMALLICON: u32 = 0x0000_0001;
    pub const SHGFI_USEFILEATTRIBUTES: u32 = 0x0000_0010;
    pub const FILE_ATTRIBUTE_NORMAL: u32 = 0x0000_0080;

    #[repr(C)]
    pub struct ShFileInfoW {
        pub h_icon: HIcon,
        pub i_icon: i32,
        pub dw_attributes: u32,
        pub sz_display_name: [u16; 260],
        pub sz_type_name: [u16; 80],
    }

    impl Default for ShFileInfoW {
        fn default() -> Self {
            Self {
                h_icon: std::ptr::null_mut(),
                i_icon: 0,
                dw_attributes: 0,
                sz_display_name: [0; 260],
                sz_type_name: [0; 80],
            }
        }
    }

    #[link(name = "shell32")]
    extern "system" {
        pub fn ExtractIconExW(
            lpsz_file: *const u16,
            n_icon_index: i32,
            phicon_large: *mut HIcon,
            phicon_small: *mut HIcon,
            n_icons: u32,
        ) -> u32;

        pub fn SHGetFileInfoW(
            psz_path: *const u16,
            dw_file_attributes: u32,
            psfi: *mut ShFileInfoW,
            cb_file_info: u32,
            u_flags: u32,
        ) -> usize;
    }

    #[link(name = "user32")]
    extern "system" {
        pub fn DestroyIcon(hicon: HIcon) -> i32;
    }
}

/// Calls Win32 `DestroyIcon` if `hicon` is non-null.
fn default_destroy_icon(hicon: HIcon) {
    if hicon.is_null() {
        return;
    }
    #[cfg(windows)]
    unsafe {
        let _ = win32::DestroyIcon(hicon);
    }
}

/// Extracts icon index 0 via `ExtractIconExW`.
#[cfg(windows)]
pub fn extract_icon_ex(path: &str, size: IconSize) -> Option<HIcon> {
    let wide = to_wide_null(path);
    let mut large: HIcon = std::ptr::null_mut();
    let mut small: HIcon = std::ptr::null_mut();

    let count = match size {
        IconSize::Large => unsafe {
            win32::ExtractIconExW(wide.as_ptr(), 0, &mut large, std::ptr::null_mut(), 1)
        },
        IconSize::Small => unsafe {
            win32::ExtractIconExW(wide.as_ptr(), 0, std::ptr::null_mut(), &mut small, 1)
        },
    };

    if count == 0 || count == u32::MAX {
        if !large.is_null() {
            default_destroy_icon(large);
        }
        if !small.is_null() {
            default_destroy_icon(small);
        }
        return None;
    }

    let handle = match size {
        IconSize::Large => large,
        IconSize::Small => small,
    };

    if handle.is_null() {
        None
    } else {
        Some(handle)
    }
}

/// Queries an icon handle via `SHGetFileInfoW`.
#[cfg(windows)]
pub fn sh_get_file_icon(path: &str, size: IconSize, use_file_attributes: bool) -> Option<HIcon> {
    let wide = to_wide_null(path);
    let mut sfi = win32::ShFileInfoW::default();
    let size_flag = match size {
        IconSize::Large => win32::SHGFI_LARGEICON,
        IconSize::Small => win32::SHGFI_SMALLICON,
    };
    let mut flags = win32::SHGFI_ICON | size_flag;
    let attrs = if use_file_attributes {
        flags |= win32::SHGFI_USEFILEATTRIBUTES;
        win32::FILE_ATTRIBUTE_NORMAL
    } else {
        0
    };

    let res = unsafe {
        win32::SHGetFileInfoW(
            wide.as_ptr(),
            attrs,
            &mut sfi,
            std::mem::size_of::<win32::ShFileInfoW>() as u32,
            flags,
        )
    };

    if res == 0 || sfi.h_icon.is_null() {
        None
    } else {
        Some(sfi.h_icon)
    }
}

/// Default loader: tries `ExtractIconExW` across candidate paths, then `SHGetFileInfoW`.
fn default_load_icon(target: &str, size: IconSize) -> Option<HIcon> {
    #[cfg(windows)]
    {
        if target.is_empty() {
            return None;
        }
        let candidates = candidate_paths(target);
        for candidate in &candidates {
            if let Some(icon) = extract_icon_ex(candidate, size) {
                return Some(icon);
            }
        }
        for candidate in &candidates {
            if let Some(icon) = sh_get_file_icon(candidate, size, false) {
                return Some(icon);
            }
        }
        sh_get_file_icon(target, size, true)
    }
    #[cfg(not(windows))]
    {
        let _ = (target, size);
        None
    }
}

/// Bounded LRU cache of native Win32 `HICON` handles.
///
/// All cached handles remain owned by `IconCache` and are destroyed via
/// `DestroyIcon` on eviction, [`IconCache::clear`], or [`Drop`].
pub struct IconCache {
    capacity: usize,
    entries: HashMap<CacheKey, HIcon>,
    order: VecDeque<CacheKey>,
    destroy_fn: fn(HIcon),
}

impl Default for IconCache {
    fn default() -> Self {
        Self::new()
    }
}

impl IconCache {
    /// Creates an `IconCache` with the default cap of [`MAX_CACHE_ENTRIES`] (128).
    pub fn new() -> Self {
        Self::with_capacity(MAX_CACHE_ENTRIES)
    }

    /// Creates an `IconCache` with a custom maximum capacity (clamped to `1..=MAX_CACHE_ENTRIES`).
    pub fn with_capacity(capacity: usize) -> Self {
        Self::with_destroyer(capacity, default_destroy_icon)
    }

    /// Creates an `IconCache` with a custom destructor function (useful for tests).
    fn with_destroyer(capacity: usize, destroy_fn: fn(HIcon)) -> Self {
        let cap = capacity.clamp(1, MAX_CACHE_ENTRIES);
        Self {
            capacity: cap,
            entries: HashMap::with_capacity(cap),
            order: VecDeque::with_capacity(cap),
            destroy_fn,
        }
    }

    /// Returns the number of cached icons.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if the cache is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns the configured maximum number of entries.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Returns `true` if an entry for `(name, size)` is currently cached.
    pub fn contains(&self, name: &str, size: IconSize) -> bool {
        let key = CacheKey {
            target: normalize_key(&resolve_icon_target(name)),
            size,
        };
        self.entries.contains_key(&key)
    }

    /// Looks up a cached icon and promotes it to most-recently-used.
    pub fn get(&mut self, name: &str, size: IconSize) -> Option<HIcon> {
        let resolved = resolve_icon_target(name);
        if resolved.is_empty() {
            return None;
        }
        let key = CacheKey {
            target: normalize_key(&resolved),
            size,
        };
        let icon = *self.entries.get(&key)?;
        self.touch(&key);
        Some(icon)
    }

    /// Returns a cached icon handle or loads and caches it using Win32 APIs.
    pub fn get_or_load(&mut self, name: &str, size: IconSize) -> Option<HIcon> {
        let resolved = resolve_icon_target(name);
        if resolved.is_empty() {
            return None;
        }
        let key = CacheKey {
            target: normalize_key(&resolved),
            size,
        };
        if let Some(&existing) = self.entries.get(&key) {
            self.touch(&key);
            return Some(existing);
        }

        let icon = default_load_icon(&resolved, size)?;
        self.insert_key(key, icon);
        Some(icon)
    }

    /// Inserts an already-owned `HICON` into the cache under the resolved alias of `name`.
    ///
    /// Replaces and destroys any existing handle for the same `(name, size)` key,
    /// and evicts the least-recently-used entry if the cache is at capacity.
    /// Null handles are ignored.
    pub fn insert(&mut self, name: &str, size: IconSize, icon: HIcon) {
        if icon.is_null() {
            return;
        }
        let resolved = resolve_icon_target(name);
        if resolved.is_empty() {
            (self.destroy_fn)(icon);
            return;
        }
        let key = CacheKey {
            target: normalize_key(&resolved),
            size,
        };
        self.insert_key(key, icon);
    }

    /// Removes and destroys all cached `HICON` handles.
    pub fn clear(&mut self) {
        for (_, hicon) in self.entries.drain() {
            if !hicon.is_null() {
                (self.destroy_fn)(hicon);
            }
        }
        self.order.clear();
    }

    fn insert_key(&mut self, key: CacheKey, icon: HIcon) {
        if let Some(old) = self.entries.insert(key.clone(), icon) {
            if old != icon && !old.is_null() {
                (self.destroy_fn)(old);
            }
            self.touch(&key);
            return;
        }

        while self.entries.len() > self.capacity {
            if let Some(oldest_key) = self.order.pop_front() {
                if let Some(evicted) = self.entries.remove(&oldest_key) {
                    if !evicted.is_null() {
                        (self.destroy_fn)(evicted);
                    }
                }
            } else {
                break;
            }
        }

        self.order.push_back(key);
    }

    fn touch(&mut self, key: &CacheKey) {
        if self.order.back() == Some(key) {
            return;
        }
        if let Some(pos) = self.order.iter().position(|k| k == key) {
            self.order.remove(pos);
        }
        self.order.push_back(key.clone());
    }
}

impl Drop for IconCache {
    fn drop(&mut self) {
        self.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    thread_local! {
        static DESTROYED: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
    }

    fn mock_destroy(hicon: HIcon) {
        DESTROYED.with(|list| list.borrow_mut().push(hicon as usize));
    }

    fn reset_destroyed() -> Vec<usize> {
        DESTROYED.with(|list| std::mem::take(&mut *list.borrow_mut()))
    }

    fn fake_handle(id: usize) -> HIcon {
        (id + 1) as HIcon
    }

    #[test]
    fn alias_mapping_covers_ferris_tools() {
        assert_eq!(resolve_icon_target("ferris-files"), "explorer.exe");
        assert_eq!(resolve_icon_target("ferris-files.exe"), "explorer.exe");
        assert_eq!(resolve_icon_target("FERRIS-FILES.EXE"), "explorer.exe");
        assert_eq!(
            resolve_icon_target(r#""C:\Tools\ferris-files.exe""#),
            "explorer.exe"
        );
        assert_eq!(
            resolve_icon_target("ferris-settings"),
            "SystemSettings.exe"
        );
        assert_eq!(
            resolve_icon_target("ferris-settings.exe"),
            "SystemSettings.exe"
        );
        assert_eq!(resolve_icon_target("ferris-taskmgr"), "taskmgr.exe");
        assert_eq!(resolve_icon_target("ferris-taskmgr.exe"), "taskmgr.exe");
        assert_eq!(resolve_icon_target("notepad.exe"), "notepad.exe");
        assert_eq!(resolve_icon_target("   "), "");
    }

    #[test]
    fn cache_enforces_cap_128_and_evicts_lru() {
        reset_destroyed();
        let mut cache = IconCache::with_destroyer(MAX_CACHE_ENTRIES, mock_destroy);
        assert_eq!(cache.capacity(), 128);

        for i in 0..128 {
            cache.insert(&format!("app-{i}.exe"), IconSize::Small, fake_handle(i));
        }
        assert_eq!(cache.len(), 128);
        assert!(reset_destroyed().is_empty());

        // Touch app-0 so app-1 becomes the least recently used entry.
        assert_eq!(
            cache.get("app-0.exe", IconSize::Small),
            Some(fake_handle(0))
        );

        // Inserting 129th entry must evict app-1.
        cache.insert("app-128.exe", IconSize::Small, fake_handle(128));
        assert_eq!(cache.len(), 128);
        assert!(cache.contains("app-0.exe", IconSize::Small));
        assert!(!cache.contains("app-1.exe", IconSize::Small));
        assert!(cache.contains("app-128.exe", IconSize::Small));

        let destroyed = reset_destroyed();
        assert_eq!(destroyed, vec![fake_handle(1) as usize]);

        drop(cache);
        let dropped = reset_destroyed();
        assert_eq!(dropped.len(), 128);
    }

    #[test]
    fn cache_drop_and_replace_destroy_handles() {
        reset_destroyed();
        {
            let mut cache = IconCache::with_destroyer(4, mock_destroy);
            cache.insert("ferris-files", IconSize::Large, fake_handle(10));
            assert!(cache.contains("explorer.exe", IconSize::Large));
            assert_eq!(
                cache.get("explorer.exe", IconSize::Large),
                Some(fake_handle(10))
            );

            // Replace same logical key via alias.
            cache.insert("explorer.exe", IconSize::Large, fake_handle(20));
            assert_eq!(cache.len(), 1);
            assert_eq!(reset_destroyed(), vec![fake_handle(10) as usize]);
        }
        // Drop must destroy remaining handle.
        assert_eq!(reset_destroyed(), vec![fake_handle(20) as usize]);
    }

    #[test]
    fn capacity_is_clamped_to_1_to_128() {
        let c0 = IconCache::with_destroyer(0, mock_destroy);
        assert_eq!(c0.capacity(), 1);
        let c999 = IconCache::with_destroyer(999, mock_destroy);
        assert_eq!(c999.capacity(), MAX_CACHE_ENTRIES);
    }

    #[cfg(windows)]
    #[test]
    fn win32_loads_and_caches_explorer_via_alias() {
        let mut cache = IconCache::new();
        let h1 = cache.get_or_load("ferris-files", IconSize::Small);
        assert!(h1.is_some(), "expected explorer.exe small HICON");
        let h2 = cache.get_or_load("explorer.exe", IconSize::Small);
        assert_eq!(h1, h2, "alias and target must share the same cached HICON");
        assert_eq!(cache.len(), 1);

        let large = cache.get_or_load("ferris-files", IconSize::Large);
        assert!(large.is_some(), "expected explorer.exe large HICON");
        assert_eq!(cache.len(), 2);
    }

    #[cfg(windows)]
    #[test]
    fn win32_sh_get_file_info_returns_icon() {
        let h = sh_get_file_icon("explorer.exe", IconSize::Small, true);
        assert!(h.is_some(), "SHGetFileInfoW should return a valid HICON");
        if let Some(icon) = h {
            default_destroy_icon(icon);
        }
    }
}
