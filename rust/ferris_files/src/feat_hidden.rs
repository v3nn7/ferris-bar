//! Hidden, system, and dotfile visibility rules for `ferris_files`.
//!
//! Zero external crates; compatible with Rust edition 2021.

/// Win32 `FILE_ATTRIBUTE_HIDDEN`.
pub const FILE_ATTRIBUTE_HIDDEN: u32 = 0x0000_0002;
/// Win32 `FILE_ATTRIBUTE_SYSTEM`.
pub const FILE_ATTRIBUTE_SYSTEM: u32 = 0x0000_0004;
/// Win32 `FILE_ATTRIBUTE_DIRECTORY`.
pub const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x0000_0010;

/// Visibility toggle modes for the file list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VisibilityMode {
    /// Show all entries, including hidden, dotfiles, and protected system files.
    ShowAll,
    /// Hide system entries (attribute or known OS metadata), while showing
    /// regular hidden files and dotfiles.
    HideSystem,
    /// Hide system entries, entries with the hidden attribute, and dotfiles.
    #[default]
    HideHiddenAndDot,
}

impl VisibilityMode {
    /// Cycles through visibility modes in UI toggle order.
    pub fn next(self) -> Self {
        match self {
            VisibilityMode::HideHiddenAndDot => VisibilityMode::HideSystem,
            VisibilityMode::HideSystem => VisibilityMode::ShowAll,
            VisibilityMode::ShowAll => VisibilityMode::HideHiddenAndDot,
        }
    }

    /// Returns `true` if regular hidden-attribute entries are visible.
    pub fn shows_hidden(self) -> bool {
        matches!(self, VisibilityMode::ShowAll | VisibilityMode::HideSystem)
    }

    /// Returns `true` if protected/system entries are visible.
    pub fn shows_system(self) -> bool {
        matches!(self, VisibilityMode::ShowAll)
    }

    /// Returns `true` if Unix-style dotfiles (`.*`) are visible.
    pub fn shows_dotfiles(self) -> bool {
        matches!(self, VisibilityMode::ShowAll | VisibilityMode::HideSystem)
    }

    /// Full Polish label for menus and tooltips.
    pub fn label_pl(self) -> &'static str {
        match self {
            VisibilityMode::ShowAll => "Pokaż wszystkie",
            VisibilityMode::HideSystem => "Ukryj systemowe",
            VisibilityMode::HideHiddenAndDot => "Ukryj ukryte i pliki .*",
        }
    }

    /// Compact Polish label for toolbar pills or status badges.
    pub fn short_label_pl(self) -> &'static str {
        match self {
            VisibilityMode::ShowAll => "Wszystkie",
            VisibilityMode::HideSystem => "Bez systemowych",
            VisibilityMode::HideHiddenAndDot => "Standardowe",
        }
    }

    /// Stable ASCII serialization key.
    pub fn as_key(self) -> &'static str {
        match self {
            VisibilityMode::ShowAll => "show_all",
            VisibilityMode::HideSystem => "hide_system",
            VisibilityMode::HideHiddenAndDot => "hide_hidden_and_dot",
        }
    }

    /// Parses a mode from its ASCII key (case-insensitive).
    pub fn from_key(key: &str) -> Option<Self> {
        match key.trim().to_ascii_lowercase().as_str() {
            "show_all" | "all" => Some(VisibilityMode::ShowAll),
            "hide_system" | "no_system" => Some(VisibilityMode::HideSystem),
            "hide_hidden_and_dot" | "hide_hidden" | "default" | "standard" => {
                Some(VisibilityMode::HideHiddenAndDot)
            }
            _ => None,
        }
    }
}

/// Breakdown of hidden/system/dotfile flags for a single entry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HiddenFlags {
    pub is_hidden_attr: bool,
    pub is_system_attr: bool,
    pub is_dotfile: bool,
    pub is_known_system_name: bool,
}

impl HiddenFlags {
    /// Computes visibility flags from an entry name (or path) and Win32 attributes.
    pub fn from_name_and_attrs(name: &str, attrs: u32) -> Self {
        let base = basename(name);
        Self {
            is_hidden_attr: (attrs & FILE_ATTRIBUTE_HIDDEN) != 0,
            is_system_attr: (attrs & FILE_ATTRIBUTE_SYSTEM) != 0,
            is_dotfile: is_dotfile(base),
            is_known_system_name: is_known_system_name(base),
        }
    }

    /// Returns `true` if the entry is classified as a system file or folder.
    pub fn is_system(self) -> bool {
        self.is_system_attr || self.is_known_system_name
    }

    /// Returns `true` if the entry is hidden under any rule (hidden attr, dotfile, or system).
    pub fn is_hidden(self) -> bool {
        self.is_hidden_attr || self.is_dotfile || self.is_system()
    }

    /// Returns `true` if this entry should be filtered out under `mode`.
    pub fn is_hidden_in_mode(self, mode: VisibilityMode) -> bool {
        match mode {
            VisibilityMode::ShowAll => false,
            VisibilityMode::HideSystem => self.is_system(),
            VisibilityMode::HideHiddenAndDot => self.is_hidden(),
        }
    }

    /// Returns `true` if the entry should be rendered dimmed when shown.
    pub fn is_dimmed(self) -> bool {
        self.is_hidden()
    }

    /// Suggested icon/label opacity percentage when the entry is rendered.
    pub fn opacity_pct(self) -> u8 {
        if self.is_system() {
            50
        } else if self.is_hidden_attr || self.is_dotfile {
            65
        } else {
            100
        }
    }
}

/// Summary counts produced by [`count_hidden`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HiddenCounts {
    pub total: usize,
    pub visible: usize,
    pub hidden: usize,
    pub system: usize,
    pub dotfiles: usize,
}

/// Returns the final path component, handling both `\` and `/` separators and trailing slashes.
fn basename(path: &str) -> &str {
    let trimmed = path.trim_end_matches(['\\', '/']);
    if trimmed.is_empty() {
        return "";
    }
    match trimmed.rsplit_once(['\\', '/']) {
        Some((_, name)) => name,
        None => trimmed,
    }
}

/// Returns `true` if `name` is a Unix-style dotfile or dot-directory (excluding `.` and `..`).
pub fn is_dotfile(name: &str) -> bool {
    let base = basename(name);
    base.starts_with('.') && base != "." && base != ".."
}

/// Returns `true` if `name` matches a well-known Windows protected/metadata entry.
pub fn is_known_system_name(name: &str) -> bool {
    let base = basename(name);
    if base.is_empty() {
        return false;
    }
    let lower = base.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "desktop.ini"
            | "thumbs.db"
            | "$recycle.bin"
            | "system volume information"
            | "pagefile.sys"
            | "hiberfil.sys"
            | "swapfile.sys"
            | "dumpstack.log"
            | "dumpstack.log.tmp"
            | "ntuser.dat"
            | "ntuser.ini"
            | "bootmgr"
            | "bootnxt"
    ) {
        return true;
    }
    lower.starts_with("ntuser.dat.") || lower.starts_with("ntuser.dat{")
}

/// Returns `true` if an entry is considered hidden (hidden attr, system attr, dotfile,
/// or well-known Windows system entry).
pub fn is_hidden_entry(name: &str, attrs: u32) -> bool {
    HiddenFlags::from_name_and_attrs(name, attrs).is_hidden()
}

/// Returns `true` if an entry should be hidden under the given [`VisibilityMode`].
pub fn is_hidden_entry_with_mode(name: &str, attrs: u32, mode: VisibilityMode) -> bool {
    HiddenFlags::from_name_and_attrs(name, attrs).is_hidden_in_mode(mode)
}

/// Returns `true` if an entry should be displayed under the given [`VisibilityMode`].
pub fn should_show_entry(name: &str, attrs: u32, mode: VisibilityMode) -> bool {
    !is_hidden_entry_with_mode(name, attrs, mode)
}

/// Filters a slice of entries according to `mode`.
pub fn filter_visible<'a, T, F>(
    items: &'a [T],
    mode: VisibilityMode,
    mut describe: F,
) -> Vec<&'a T>
where
    F: FnMut(&'a T) -> (&'a str, u32),
{
    items
        .iter()
        .filter(|item| {
            let (name, attrs) = describe(item);
            should_show_entry(name, attrs, mode)
        })
        .collect()
}

/// Computes total, visible, hidden, system, and dotfile counts for `items` under `mode`.
pub fn count_hidden<T, F>(items: &[T], mode: VisibilityMode, mut describe: F) -> HiddenCounts
where
    F: FnMut(&T) -> (&str, u32),
{
    let mut counts = HiddenCounts {
        total: items.len(),
        ..HiddenCounts::default()
    };
    for item in items {
        let (name, attrs) = describe(item);
        let flags = HiddenFlags::from_name_and_attrs(name, attrs);
        if flags.is_system() {
            counts.system += 1;
        }
        if flags.is_dotfile {
            counts.dotfiles += 1;
        }
        if flags.is_hidden_in_mode(mode) {
            counts.hidden += 1;
        } else {
            counts.visible += 1;
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dotfile_detection() {
        assert!(is_dotfile(".gitignore"));
        assert!(is_dotfile(".env"));
        assert!(is_dotfile(".config"));
        assert!(is_dotfile("C:\\Users\\test\\.ssh"));
        assert!(is_dotfile("/home/user/.bashrc/"));
        assert!(!is_dotfile("."));
        assert!(!is_dotfile(".."));
        assert!(!is_dotfile("notes.txt"));
        assert!(!is_dotfile("file.with.dots"));
        assert!(!is_dotfile(""));
    }

    #[test]
    fn known_system_names_are_case_insensitive() {
        assert!(is_known_system_name("desktop.ini"));
        assert!(is_known_system_name("Desktop.INI"));
        assert!(is_known_system_name("Thumbs.db"));
        assert!(is_known_system_name("$RECYCLE.BIN"));
        assert!(is_known_system_name("C:\\System Volume Information\\"));
        assert!(is_known_system_name("pagefile.sys"));
        assert!(is_known_system_name("hiberfil.sys"));
        assert!(is_known_system_name("swapfile.sys"));
        assert!(is_known_system_name("NTUSER.DAT"));
        assert!(is_known_system_name("ntuser.dat.LOG1"));
        assert!(is_known_system_name("ntuser.dat{abc}.TM.blf"));
        assert!(!is_known_system_name("my_desktop.ini.bak"));
        assert!(!is_known_system_name("README.md"));
        assert!(!is_known_system_name(""));
    }

    #[test]
    fn is_hidden_entry_combines_attrs_and_names() {
        assert!(!is_hidden_entry("report.pdf", 0));
        assert!(!is_hidden_entry("Projects", FILE_ATTRIBUTE_DIRECTORY));
        assert!(is_hidden_entry("secret.txt", FILE_ATTRIBUTE_HIDDEN));
        assert!(is_hidden_entry("kernel.sys", FILE_ATTRIBUTE_SYSTEM));
        assert!(is_hidden_entry(
            "both.dat",
            FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM
        ));
        assert!(is_hidden_entry(".env", 0));
        assert!(is_hidden_entry("desktop.ini", 0));
    }

    #[test]
    fn visibility_mode_rules() {
        let normal = ("notes.txt", 0);
        let hidden = ("cache.dat", FILE_ATTRIBUTE_HIDDEN);
        let dot = (".gitignore", 0);
        let sys_attr = ("os.sys", FILE_ATTRIBUTE_SYSTEM);
        let sys_name = ("Thumbs.db", 0);

        // ShowAll shows everything.
        for (name, attrs) in [normal, hidden, dot, sys_attr, sys_name] {
            assert!(should_show_entry(name, attrs, VisibilityMode::ShowAll));
        }

        // HideSystem hides system entries only.
        assert!(should_show_entry(
            normal.0,
            normal.1,
            VisibilityMode::HideSystem
        ));
        assert!(should_show_entry(
            hidden.0,
            hidden.1,
            VisibilityMode::HideSystem
        ));
        assert!(should_show_entry(dot.0, dot.1, VisibilityMode::HideSystem));
        assert!(!should_show_entry(
            sys_attr.0,
            sys_attr.1,
            VisibilityMode::HideSystem
        ));
        assert!(!should_show_entry(
            sys_name.0,
            sys_name.1,
            VisibilityMode::HideSystem
        ));

        // HideHiddenAndDot hides hidden, dot, and system entries.
        assert!(should_show_entry(
            normal.0,
            normal.1,
            VisibilityMode::HideHiddenAndDot
        ));
        for (name, attrs) in [hidden, dot, sys_attr, sys_name] {
            assert!(!should_show_entry(
                name,
                attrs,
                VisibilityMode::HideHiddenAndDot
            ));
        }
    }

    #[test]
    fn visibility_mode_cycle_labels_and_keys() {
        assert_eq!(VisibilityMode::default(), VisibilityMode::HideHiddenAndDot);
        assert_eq!(
            VisibilityMode::HideHiddenAndDot.next(),
            VisibilityMode::HideSystem
        );
        assert_eq!(VisibilityMode::HideSystem.next(), VisibilityMode::ShowAll);
        assert_eq!(
            VisibilityMode::ShowAll.next(),
            VisibilityMode::HideHiddenAndDot
        );

        for mode in [
            VisibilityMode::ShowAll,
            VisibilityMode::HideSystem,
            VisibilityMode::HideHiddenAndDot,
        ] {
            assert_eq!(VisibilityMode::from_key(mode.as_key()), Some(mode));
            assert!(!mode.label_pl().is_empty());
            assert!(!mode.short_label_pl().is_empty());
        }
        assert_eq!(VisibilityMode::from_key("ALL"), Some(VisibilityMode::ShowAll));
        assert_eq!(VisibilityMode::from_key("unknown"), None);
    }

    #[test]
    fn flags_dimming_and_opacity() {
        let normal = HiddenFlags::from_name_and_attrs("main.rs", 0);
        let dot = HiddenFlags::from_name_and_attrs(".env", 0);
        let hidden = HiddenFlags::from_name_and_attrs("tmp", FILE_ATTRIBUTE_HIDDEN);
        let sys = HiddenFlags::from_name_and_attrs("desktop.ini", FILE_ATTRIBUTE_HIDDEN);

        assert!(!normal.is_dimmed());
        assert_eq!(normal.opacity_pct(), 100);
        assert!(dot.is_dimmed());
        assert_eq!(dot.opacity_pct(), 65);
        assert!(hidden.is_dimmed());
        assert_eq!(hidden.opacity_pct(), 65);
        assert!(sys.is_dimmed());
        assert_eq!(sys.opacity_pct(), 50);
    }

    #[test]
    fn filter_and_count_helpers() {
        let entries = [
            ("src", FILE_ATTRIBUTE_DIRECTORY),
            ("main.rs", 0),
            (".gitignore", 0),
            ("secret.bak", FILE_ATTRIBUTE_HIDDEN),
            ("desktop.ini", FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM),
        ];

        let std_vis = filter_visible(&entries, VisibilityMode::HideHiddenAndDot, |e| *e);
        assert_eq!(std_vis.len(), 2);
        assert_eq!(std_vis[0].0, "src");
        assert_eq!(std_vis[1].0, "main.rs");

        let no_sys = filter_visible(&entries, VisibilityMode::HideSystem, |e| *e);
        assert_eq!(no_sys.len(), 4);

        let all = filter_visible(&entries, VisibilityMode::ShowAll, |e| *e);
        assert_eq!(all.len(), 5);

        let counts = count_hidden(&entries, VisibilityMode::HideHiddenAndDot, |e| *e);
        assert_eq!(
            counts,
            HiddenCounts {
                total: 5,
                visible: 2,
                hidden: 3,
                system: 1,
                dotfiles: 1,
            }
        );
    }
}
