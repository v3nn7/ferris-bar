//! Quick filter chips bar for Ferris Files.
//!
//! Zero external dependencies; edition 2021. Provides the eight standard quick
//! filter chips (`All`, `Folders`, `Code`, `Images`, `Media`, `Archives`,
//! `Docs`, `Executables`), canonical extension sets, multi-select and
//! exclusive chip toggle state, entry filtering, per-chip badge counting, and
//! simple hit-test layout helpers.

/// Quick filter chip categories displayed in the filter bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum FilterChip {
    All = 0,
    Folders = 1,
    Code = 2,
    Images = 3,
    Media = 4,
    Archives = 5,
    Docs = 6,
    Executables = 7,
}

/// Source code, markup, config, and script extensions.
pub const CODE_EXTENSIONS: &[&str] = &[
    "rs", "c", "h", "cpp", "cc", "cxx", "hpp", "hh", "hxx", "cs", "go", "py", "pyw", "pyi",
    "js", "mjs", "cjs", "jsx", "ts", "mts", "cts", "tsx", "java", "kt", "kts", "scala",
    "swift", "m", "mm", "rb", "php", "lua", "zig", "nim", "hs", "erl", "ex", "exs", "clj",
    "dart", "r", "jl", "sql", "sh", "bash", "zsh", "fish", "ps1", "psm1", "bat", "cmd",
    "html", "htm", "css", "scss", "sass", "less", "xml", "svg", "json", "jsonc", "json5",
    "toml", "yaml", "yml", "ini", "cfg", "conf", "env", "proto", "graphql", "gql", "cmake",
    "make", "mk", "gradle", "vue", "svelte", "astro",
];

/// Raster, vector, and RAW image extensions.
pub const IMAGE_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "bmp", "webp", "ico", "cur", "tif", "tiff", "avif", "heic",
    "heif", "jxl", "svg", "psd", "ai", "eps", "raw", "cr2", "cr3", "nef", "arw", "dng", "tga",
    "dds", "exr", "hdr", "ppm", "pgm", "pbm",
];

/// Video and audio media extensions.
pub const MEDIA_EXTENSIONS: &[&str] = &[
    // Video
    "mp4", "mkv", "avi", "mov", "wmv", "flv", "webm", "m4v", "mpg", "mpeg", "ts", "mts",
    "m2ts", "3gp", "ogv", "vob", "asf", "rmvb",
    // Audio
    "mp3", "wav", "flac", "aac", "ogg", "oga", "opus", "m4a", "wma", "aiff", "aif", "alac",
    "ape", "mid", "midi", "ac3", "dts",
];

/// Archive and compressed package extensions (including compound tar suffixes).
pub const ARCHIVE_EXTENSIONS: &[&str] = &[
    "zip", "7z", "rar", "tar", "gz", "bz2", "xz", "zst", "lz4", "lzma", "cab", "iso", "img",
    "dmg", "pkg", "deb", "rpm", "whl", "jar", "war", "ear", "nupkg", "tar.gz", "tar.bz2",
    "tar.xz", "tar.zst", "tar.lz4", "tgz", "tbz2", "txz", "tzst",
];

/// Document, note, spreadsheet, presentation, and e-book extensions.
pub const DOC_EXTENSIONS: &[&str] = &[
    "pdf", "doc", "docx", "dot", "dotx", "rtf", "odt", "txt", "md", "markdown", "mdx", "rst",
    "tex", "log", "nfo", "xls", "xlsx", "xlsm", "xlsb", "csv", "tsv", "ods", "ppt", "pptx",
    "pps", "ppsx", "odp", "epub", "mobi", "azw3", "djvu", "xps",
];

/// Executable binaries, installers, and runnable packages.
pub const EXECUTABLE_EXTENSIONS: &[&str] = &[
    "exe", "msi", "msix", "appx", "com", "scr", "cpl", "dll", "sys", "drv", "ocx", "so",
    "dylib", "bin", "elf", "appimage", "run", "bat", "cmd", "ps1", "vbs", "wsf", "lnk", "pif",
];

impl FilterChip {
    /// All filter chips in canonical bar display order.
    pub const ALL: [FilterChip; 8] = [
        Self::All,
        Self::Folders,
        Self::Code,
        Self::Images,
        Self::Media,
        Self::Archives,
        Self::Docs,
        Self::Executables,
    ];

    /// Total number of chip variants.
    pub const COUNT: usize = Self::ALL.len();

    /// Zero-based canonical index (`0..8`).
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Single-bit mask for category chips (`0` for [`Self::All`]).
    pub const fn bit(self) -> u16 {
        match self {
            Self::All => 0,
            _ => 1u16 << (self as u8),
        }
    }

    /// English display label for this chip.
    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Folders => "Folders",
            Self::Code => "Code",
            Self::Images => "Images",
            Self::Media => "Media",
            Self::Archives => "Archives",
            Self::Docs => "Docs",
            Self::Executables => "Executables",
        }
    }

    /// Polish display label for this chip.
    pub const fn label_pl(self) -> &'static str {
        match self {
            Self::All => "Wszystkie",
            Self::Folders => "Foldery",
            Self::Code => "Kod",
            Self::Images => "Obrazy",
            Self::Media => "Media",
            Self::Archives => "Archiwa",
            Self::Docs => "Dokumenty",
            Self::Executables => "Programy",
        }
    }

    /// Muted Win11-style accent RGB color for active chip styling.
    pub const fn badge_rgb(self) -> (u8, u8, u8) {
        match self {
            Self::All => (148, 163, 184),         // neutral slate
            Self::Folders => (219, 178, 92),      // warm folder gold
            Self::Code => (116, 168, 219),        // muted steel blue
            Self::Images => (172, 138, 206),      // soft lavender
            Self::Media => (208, 128, 148),       // dusty rose
            Self::Archives => (202, 168, 112),    // warm ochre
            Self::Docs => (124, 158, 212),        // calm document blue
            Self::Executables => (126, 178, 160), // muted mint
        }
    }

    /// Packs [`Self::badge_rgb`] as a Win32 `COLORREF` (`0x00BBGGRR`).
    pub const fn badge_colorref(self) -> u32 {
        let (r, g, b) = self.badge_rgb();
        ((b as u32) << 16) | ((g as u32) << 8) | (r as u32)
    }

    /// Canonical lowercase extension list (without leading dots) matched by this chip.
    /// Returns an empty slice for [`Self::All`] and [`Self::Folders`].
    pub const fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::All | Self::Folders => &[],
            Self::Code => CODE_EXTENSIONS,
            Self::Images => IMAGE_EXTENSIONS,
            Self::Media => MEDIA_EXTENSIONS,
            Self::Archives => ARCHIVE_EXTENSIONS,
            Self::Docs => DOC_EXTENSIONS,
            Self::Executables => EXECUTABLE_EXTENSIONS,
        }
    }

    /// Maps shortcut digits `1..=8` to chips in canonical display order.
    pub const fn from_shortcut_digit(digit: u8) -> Option<Self> {
        match digit {
            1 => Some(Self::All),
            2 => Some(Self::Folders),
            3 => Some(Self::Code),
            4 => Some(Self::Images),
            5 => Some(Self::Media),
            6 => Some(Self::Archives),
            7 => Some(Self::Docs),
            8 => Some(Self::Executables),
            _ => None,
        }
    }

    /// Returns `true` if a normalized or raw extension string matches this chip.
    /// Leading dots and ASCII casing are ignored.
    pub fn matches_ext(self, ext: &str, is_dir: bool) -> bool {
        match self {
            Self::All => true,
            Self::Folders => is_dir,
            _ => {
                if is_dir {
                    return false;
                }
                let trimmed = ext.trim().trim_start_matches('.');
                if trimmed.is_empty() {
                    return false;
                }
                let lower = trimmed.to_ascii_lowercase();
                self.extensions().contains(&lower.as_str())
            }
        }
    }

    /// Returns `true` if a file system entry name and directory flag match this chip.
    pub fn matches(self, file_name: &str, is_dir: bool) -> bool {
        match self {
            Self::All => true,
            Self::Folders => is_dir,
            Self::Archives => {
                if is_dir {
                    return false;
                }
                if let Some(compound) = extract_compound_archive_ext(file_name) {
                    if ARCHIVE_EXTENSIONS.contains(&compound) {
                        return true;
                    }
                }
                self.matches_ext(extract_extension(file_name), false)
            }
            _ => {
                if is_dir {
                    return false;
                }
                self.matches_ext(extract_extension(file_name), false)
            }
        }
    }
}

/// Extracts the basename from a path that may contain `/` or `\` separators.
fn base_name(path_or_name: &str) -> &str {
    let trimmed = path_or_name.trim_end_matches(['/', '\\']);
    match trimmed.rfind(['/', '\\']) {
        Some(idx) => &trimmed[idx + 1..],
        None => trimmed,
    }
}

/// Extracts the last file extension (without leading dot) from a file name or path.
/// Returns `""` for dotfiles without a second dot (e.g. `.gitignore`) and trailing dots.
pub fn extract_extension(path_or_name: &str) -> &str {
    if path_or_name.ends_with(['/', '\\']) {
        return "";
    }
    let name = base_name(path_or_name);
    let Some(dot) = name.rfind('.') else {
        return "";
    };
    if dot == 0 || dot + 1 >= name.len() {
        return "";
    }
    &name[dot + 1..]
}

/// Detects common compound archive suffixes such as `.tar.gz` or `.tar.xz`.
fn extract_compound_archive_ext(path_or_name: &str) -> Option<&'static str> {
    let lower = base_name(path_or_name).to_ascii_lowercase();
    for suffix in [".tar.gz", ".tar.bz2", ".tar.xz", ".tar.zst", ".tar.lz4"] {
        if lower.len() > suffix.len() && lower.ends_with(suffix) {
            return Some(&suffix[1..]);
        }
    }
    None
}

/// Bitmask covering all non-`All` category chips.
const CATEGORY_MASK: u16 = FilterChip::Folders.bit()
    | FilterChip::Code.bit()
    | FilterChip::Images.bit()
    | FilterChip::Media.bit()
    | FilterChip::Archives.bit()
    | FilterChip::Docs.bit()
    | FilterChip::Executables.bit();

/// Toggle state for the quick filter chip bar.
///
/// An empty mask (`0`) represents [`FilterChip::All`] (no filtering).
/// Selecting one or more category chips applies OR matching across them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FilterBarState {
    active_mask: u16,
}

impl FilterBarState {
    /// Creates a new state with [`FilterChip::All`] active.
    pub const fn new() -> Self {
        Self { active_mask: 0 }
    }

    /// Creates a state initialized with a single exclusive chip.
    pub const fn with_chip(chip: FilterChip) -> Self {
        Self {
            active_mask: chip.bit(),
        }
    }

    /// Returns the raw active category bitmask (`0` means `All`).
    pub const fn mask(self) -> u16 {
        self.active_mask
    }

    /// Replaces the active mask, discarding unknown bits.
    pub fn set_from_mask(&mut self, mask: u16) {
        self.active_mask = mask & CATEGORY_MASK;
    }

    /// Returns `true` when no category chips are selected (`All` mode).
    pub const fn is_all(self) -> bool {
        self.active_mask == 0
    }

    /// Returns `true` if `chip` is currently active.
    pub const fn is_active(self, chip: FilterChip) -> bool {
        match chip {
            FilterChip::All => self.active_mask == 0,
            _ => (self.active_mask & chip.bit()) != 0,
        }
    }

    /// Resets the filter bar back to [`FilterChip::All`].
    pub fn reset(&mut self) {
        self.active_mask = 0;
    }

    /// Multi-select toggle:
    /// - Toggling `All` clears all category chips.
    /// - Toggling a category chip flips it; if none remain active, reverts to `All`.
    pub fn toggle(&mut self, chip: FilterChip) {
        match chip {
            FilterChip::All => self.active_mask = 0,
            _ => {
                self.active_mask ^= chip.bit();
                self.active_mask &= CATEGORY_MASK;
            }
        }
    }

    /// Selects `chip` exclusively (`All` clears all category chips).
    pub fn select_exclusive(&mut self, chip: FilterChip) {
        self.active_mask = chip.bit();
    }

    /// Exclusive toggle: activates only `chip`, or reverts to `All` if `chip` was
    /// already the sole active chip.
    pub fn toggle_exclusive(&mut self, chip: FilterChip) {
        if chip == FilterChip::All || self.active_mask == chip.bit() {
            self.active_mask = 0;
        } else {
            self.active_mask = chip.bit();
        }
    }

    /// Number of active category chips (`0` when [`FilterChip::All`] is active).
    pub const fn active_count(self) -> usize {
        self.active_mask.count_ones() as usize
    }

    /// Returns the active chips in canonical display order.
    /// Returns `vec![FilterChip::All]` when no category chips are selected.
    pub fn active_chips(self) -> Vec<FilterChip> {
        if self.is_all() {
            return vec![FilterChip::All];
        }
        FilterChip::ALL
            .into_iter()
            .filter(|chip| *chip != FilterChip::All && self.is_active(*chip))
            .collect()
    }

    /// Returns `true` if the entry matches the current filter state (OR across active chips).
    pub fn matches(self, file_name: &str, is_dir: bool) -> bool {
        if self.is_all() {
            return true;
        }
        for chip in FilterChip::ALL {
            if chip != FilterChip::All && self.is_active(chip) && chip.matches(file_name, is_dir) {
                return true;
            }
        }
        false
    }

    /// Filters a slice of arbitrary entries, returning references to matching items in order.
    pub fn filter_entries<'a, T, FName, FDir>(
        self,
        entries: &'a [T],
        name: FName,
        is_dir: FDir,
    ) -> Vec<&'a T>
    where
        FName: Fn(&T) -> &str,
        FDir: Fn(&T) -> bool,
    {
        if self.is_all() {
            return entries.iter().collect();
        }
        entries
            .iter()
            .filter(|entry| self.matches(name(entry), is_dir(entry)))
            .collect()
    }

    /// Computes match counts for every chip in canonical [`FilterChip::ALL`] order.
    pub fn count_matches<T, FName, FDir>(
        entries: &[T],
        name: FName,
        is_dir: FDir,
    ) -> [usize; FilterChip::COUNT]
    where
        FName: Fn(&T) -> &str,
        FDir: Fn(&T) -> bool,
    {
        let mut counts = [0usize; FilterChip::COUNT];
        counts[FilterChip::All.index()] = entries.len();
        for entry in entries {
            let entry_name = name(entry);
            let entry_is_dir = is_dir(entry);
            for chip in FilterChip::ALL {
                if chip != FilterChip::All && chip.matches(entry_name, entry_is_dir) {
                    counts[chip.index()] += 1;
                }
            }
        }
        counts
    }
}

/// Layout metrics for computing horizontal chip hit-test rectangles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FilterBarMetrics {
    pub chip_height: i32,
    pub padding_x: i32,
    pub gap: i32,
    pub min_chip_width: i32,
    pub bar_padding_left: i32,
    pub bar_padding_right: i32,
}

impl Default for FilterBarMetrics {
    fn default() -> Self {
        Self {
            chip_height: 24,
            padding_x: 10,
            gap: 6,
            min_chip_width: 44,
            bar_padding_left: 8,
            bar_padding_right: 8,
        }
    }
}

/// Bounding rectangle for a single rendered filter chip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChipHitRect {
    pub chip: FilterChip,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl ChipHitRect {
    /// Returns `true` if the point `(px, py)` lies inside this chip rectangle.
    pub const fn contains(self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.x + self.width && py >= self.y && py < self.y + self.height
    }
}

/// Lays out chips left-to-right within `bar_width`, stopping if a chip would overflow.
pub fn compute_chip_rects(
    bar_x: i32,
    bar_y: i32,
    bar_width: i32,
    metrics: FilterBarMetrics,
    label_width: impl Fn(FilterChip) -> i32,
) -> Vec<ChipHitRect> {
    let right_limit = bar_x + bar_width - metrics.bar_padding_right;
    let mut cursor_x = bar_x + metrics.bar_padding_left;
    let mut rects = Vec::with_capacity(FilterChip::COUNT);

    for chip in FilterChip::ALL {
        let width = (label_width(chip) + metrics.padding_x * 2).max(metrics.min_chip_width);
        if cursor_x + width > right_limit {
            break;
        }
        rects.push(ChipHitRect {
            chip,
            x: cursor_x,
            y: bar_y,
            width,
            height: metrics.chip_height,
        });
        cursor_x += width + metrics.gap;
    }

    rects
}

/// Returns the chip containing `(px, py)`, if any.
pub fn hit_test(rects: &[ChipHitRect], px: i32, py: i32) -> Option<FilterChip> {
    rects.iter().find(|r| r.contains(px, py)).map(|r| r.chip)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn canonical_chips_and_labels() {
        assert_eq!(FilterChip::ALL.len(), 8);
        let expected_en = [
            "All",
            "Folders",
            "Code",
            "Images",
            "Media",
            "Archives",
            "Docs",
            "Executables",
        ];
        for (i, chip) in FilterChip::ALL.into_iter().enumerate() {
            assert_eq!(chip.index(), i);
            assert_eq!(chip.label(), expected_en[i]);
            assert!(!chip.label_pl().is_empty());
            assert_eq!(FilterChip::from_shortcut_digit((i + 1) as u8), Some(chip));
            let (r, g, b) = chip.badge_rgb();
            assert_eq!(
                chip.badge_colorref(),
                ((b as u32) << 16) | ((g as u32) << 8) | (r as u32)
            );
        }
        assert_eq!(FilterChip::from_shortcut_digit(0), None);
        assert_eq!(FilterChip::from_shortcut_digit(9), None);
    }

    #[test]
    fn extension_sets_are_clean_and_unique() {
        assert!(FilterChip::All.extensions().is_empty());
        assert!(FilterChip::Folders.extensions().is_empty());

        for chip in FilterChip::ALL {
            if chip == FilterChip::All || chip == FilterChip::Folders {
                continue;
            }
            let exts = chip.extensions();
            assert!(!exts.is_empty(), "{chip:?} should have extensions");
            let mut seen = HashSet::new();
            for ext in exts {
                assert!(!ext.is_empty());
                assert!(!ext.starts_with('.'), "leading dot in {ext:?}");
                assert_eq!(*ext, ext.to_ascii_lowercase(), "not lowercase: {ext:?}");
                assert!(seen.insert(*ext), "duplicate ext {ext:?} in {chip:?}");
            }
        }
    }

    #[test]
    fn extract_extension_edge_cases() {
        assert_eq!(extract_extension("main.rs"), "rs");
        assert_eq!(extract_extension("PHOTO.JPG"), "JPG");
        assert_eq!(extract_extension("C:\\dir\\sub\\archive.tar.gz"), "gz");
        assert_eq!(extract_extension("/home/user/notes.md"), "md");
        assert_eq!(extract_extension(".gitignore"), "");
        assert_eq!(extract_extension(".env.local"), "local");
        assert_eq!(extract_extension("Makefile"), "");
        assert_eq!(extract_extension("trailing."), "");
        assert_eq!(extract_extension("dir.with.dot/"), "");
    }

    #[test]
    fn chip_matching_positive_and_negative() {
        assert!(FilterChip::All.matches("anything.xyz", false));
        assert!(FilterChip::All.matches("folder", true));

        assert!(FilterChip::Folders.matches("src", true));
        assert!(!FilterChip::Folders.matches("src", false));

        assert!(FilterChip::Code.matches("lib.rs", false));
        assert!(FilterChip::Code.matches("APP.TSX", false));
        assert!(!FilterChip::Code.matches("lib.rs", true));
        assert!(!FilterChip::Code.matches("photo.png", false));

        assert!(FilterChip::Images.matches("wallpaper.webp", false));
        assert!(FilterChip::Images.matches("shot.HEIC", false));
        assert!(!FilterChip::Images.matches("video.mp4", false));

        assert!(FilterChip::Media.matches("clip.mkv", false));
        assert!(FilterChip::Media.matches("track.flac", false));
        assert!(!FilterChip::Media.matches("icon.png", false));

        assert!(FilterChip::Archives.matches("backup.tar.gz", false));
        assert!(FilterChip::Archives.matches("bundle.TAR.XZ", false));
        assert!(FilterChip::Archives.matches("pack.7z", false));
        assert!(!FilterChip::Archives.matches("pack.7z", true));

        assert!(FilterChip::Docs.matches("report.pdf", false));
        assert!(FilterChip::Docs.matches("sheet.xlsx", false));
        assert!(FilterChip::Docs.matches("README.md", false));
        assert!(!FilterChip::Docs.matches("run.exe", false));

        assert!(FilterChip::Executables.matches("setup.msi", false));
        assert!(FilterChip::Executables.matches("tool.EXE", false));
        assert!(!FilterChip::Executables.matches("notes.txt", false));
    }

    #[test]
    fn matches_ext_accepts_dot_and_uppercase() {
        assert!(FilterChip::Code.matches_ext(".RS", false));
        assert!(FilterChip::Images.matches_ext("png", false));
        assert!(!FilterChip::Images.matches_ext("png", true));
        assert!(!FilterChip::Code.matches_ext("", false));
        assert!(!FilterChip::Code.matches_ext(".", false));
        assert!(FilterChip::Folders.matches_ext("", true));
    }

    #[test]
    fn filter_bar_state_toggle_semantics() {
        let mut state = FilterBarState::new();
        assert!(state.is_all());
        assert!(state.is_active(FilterChip::All));
        assert_eq!(state.active_count(), 0);
        assert_eq!(state.active_chips(), vec![FilterChip::All]);

        // Multi-select toggle on.
        state.toggle(FilterChip::Code);
        state.toggle(FilterChip::Images);
        assert!(!state.is_all());
        assert!(!state.is_active(FilterChip::All));
        assert!(state.is_active(FilterChip::Code));
        assert!(state.is_active(FilterChip::Images));
        assert_eq!(state.active_count(), 2);
        assert_eq!(
            state.active_chips(),
            vec![FilterChip::Code, FilterChip::Images]
        );
        assert!(state.matches("main.rs", false));
        assert!(state.matches("cat.png", false));
        assert!(!state.matches("song.mp3", false));
        assert!(!state.matches("src", true));

        // Mask round-trip ignores invalid high bits.
        let saved = state.mask();
        let mut restored = FilterBarState::new();
        restored.set_from_mask(saved | 0xFF00);
        assert_eq!(restored, state);

        // Toggle one off, then toggle the last one off -> reverts to All.
        state.toggle(FilterChip::Code);
        assert!(state.is_active(FilterChip::Images));
        assert_eq!(state.active_count(), 1);
        state.toggle(FilterChip::Images);
        assert!(state.is_all());

        // Toggling All clears any active multi-selection.
        state.toggle(FilterChip::Docs);
        state.toggle(FilterChip::Archives);
        state.toggle(FilterChip::All);
        assert!(state.is_all());

        // Exclusive toggle selects single chip, pressing again reverts to All.
        state.toggle_exclusive(FilterChip::Media);
        assert_eq!(state.active_chips(), vec![FilterChip::Media]);
        state.toggle_exclusive(FilterChip::Media);
        assert!(state.is_all());

        state.select_exclusive(FilterChip::Folders);
        assert!(state.is_active(FilterChip::Folders));
        state.reset();
        assert!(state.is_all());
    }

    #[test]
    fn filter_entries_and_counts() {
        let entries = [
            ("src", true),
            ("main.rs", false),
            ("logo.png", false),
            ("movie.mp4", false),
            ("backup.tar.gz", false),
            ("notes.md", false),
            ("installer.exe", false),
            ("unknown.zzz", false),
        ];

        let counts = FilterBarState::count_matches(&entries, |e| e.0, |e| e.1);
        assert_eq!(counts[FilterChip::All.index()], 8);
        assert_eq!(counts[FilterChip::Folders.index()], 1);
        assert_eq!(counts[FilterChip::Code.index()], 1);
        assert_eq!(counts[FilterChip::Images.index()], 1);
        assert_eq!(counts[FilterChip::Media.index()], 1);
        assert_eq!(counts[FilterChip::Archives.index()], 1);
        assert_eq!(counts[FilterChip::Docs.index()], 1);
        assert_eq!(counts[FilterChip::Executables.index()], 1);

        let mut state = FilterBarState::with_chip(FilterChip::Folders);
        state.toggle(FilterChip::Archives);
        let filtered = state.filter_entries(&entries, |e| e.0, |e| e.1);
        let names: Vec<&str> = filtered.iter().map(|e| e.0).collect();
        assert_eq!(names, vec!["src", "backup.tar.gz"]);
    }

    #[test]
    fn layout_and_hit_testing() {
        let metrics = FilterBarMetrics::default();
        let rects = compute_chip_rects(0, 10, 1000, metrics, |c| (c.label().len() as i32) * 7);
        assert_eq!(rects.len(), FilterChip::COUNT);
        for pair in rects.windows(2) {
            assert!(pair[0].x + pair[0].width + metrics.gap == pair[1].x);
        }

        let first = rects[0];
        assert_eq!(hit_test(&rects, first.x, first.y), Some(FilterChip::All));
        assert_eq!(
            hit_test(&rects, first.x + first.width - 1, first.y + first.height - 1),
            Some(FilterChip::All)
        );
        assert_eq!(hit_test(&rects, first.x + first.width, first.y), None);
        assert_eq!(hit_test(&rects, first.x, first.y + first.height), None);

        // Narrow bar clips trailing chips.
        let narrow = compute_chip_rects(0, 0, 150, metrics, |c| (c.label().len() as i32) * 7);
        assert!(narrow.len() < FilterChip::COUNT);
        assert!(!narrow.is_empty());
    }
}
