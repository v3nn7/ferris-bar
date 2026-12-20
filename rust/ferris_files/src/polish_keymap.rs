//! Keyboard shortcut dispatcher for Windows 11 Explorer-style navigation and file actions.
//!
//! Pure standard-library module (zero external crates, Rust edition 2021).
//! Maps Win32 virtual-key codes and modifier states to [`ExplorerCmd`] values.

/// Standard Win32 virtual-key (`VK_*`) codes handled by [`map_key`].
pub mod vk {
    pub const BACK: u32 = 0x08;
    pub const RETURN: u32 = 0x0D;
    pub const ESCAPE: u32 = 0x1B;

    pub const LEFT: u32 = 0x25;
    pub const UP: u32 = 0x26;
    pub const RIGHT: u32 = 0x27;
    pub const DELETE: u32 = 0x2E;

    pub const A: u32 = 0x41;
    pub const C: u32 = 0x43;
    pub const F: u32 = 0x46;
    pub const L: u32 = 0x4C;
    pub const N: u32 = 0x4E;
    pub const T: u32 = 0x54;
    pub const V: u32 = 0x56;
    pub const W: u32 = 0x57;
    pub const X: u32 = 0x58;
    pub const Z: u32 = 0x5A;

    pub const F2: u32 = 0x71;
    pub const F5: u32 = 0x74;
}

/// High-level Explorer command dispatched from a keyboard shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExplorerCmd {
    NewTab,
    CloseTab,
    FocusAddressBar,
    FocusSearch,
    SelectAll,
    Copy,
    Cut,
    Paste,
    Undo,
    NewFolder,
    Back,
    Forward,
    Up,
    Properties,
    Rename,
    Refresh,
    Delete,
    DeletePermanent,
    Open,
    Cancel,
}

impl ExplorerCmd {
    /// Human-readable command name suitable for menus, tooltips, or accessibility labels.
    pub const fn label(self) -> &'static str {
        match self {
            Self::NewTab => "New Tab",
            Self::CloseTab => "Close Tab",
            Self::FocusAddressBar => "Focus Address Bar",
            Self::FocusSearch => "Search",
            Self::SelectAll => "Select All",
            Self::Copy => "Copy",
            Self::Cut => "Cut",
            Self::Paste => "Paste",
            Self::Undo => "Undo",
            Self::NewFolder => "New Folder",
            Self::Back => "Back",
            Self::Forward => "Forward",
            Self::Up => "Up",
            Self::Properties => "Properties",
            Self::Rename => "Rename",
            Self::Refresh => "Refresh",
            Self::Delete => "Delete",
            Self::DeletePermanent => "Delete Permanently",
            Self::Open => "Open",
            Self::Cancel => "Cancel",
        }
    }

    /// Primary display string for the shortcut.
    pub const fn shortcut(self) -> &'static str {
        match self {
            Self::NewTab => "Ctrl+T",
            Self::CloseTab => "Ctrl+W",
            Self::FocusAddressBar => "Ctrl+L",
            Self::FocusSearch => "Ctrl+F",
            Self::SelectAll => "Ctrl+A",
            Self::Copy => "Ctrl+C",
            Self::Cut => "Ctrl+X",
            Self::Paste => "Ctrl+V",
            Self::Undo => "Ctrl+Z",
            Self::NewFolder => "Ctrl+Shift+N",
            Self::Back => "Alt+Left",
            Self::Forward => "Alt+Right",
            Self::Up => "Alt+Up",
            Self::Properties => "Alt+Enter",
            Self::Rename => "F2",
            Self::Refresh => "F5",
            Self::Delete => "Delete",
            Self::DeletePermanent => "Shift+Delete",
            Self::Open => "Enter",
            Self::Cancel => "Esc",
        }
    }
}

/// Maps a Win32 virtual-key code and exact modifier state to an [`ExplorerCmd`].
///
/// Modifier matching is strict so unintended chords (such as `Ctrl+Alt+C` or
/// `Shift+Enter`) return `None`.
pub fn map_key(vk: u32, ctrl: bool, shift: bool, alt: bool) -> Option<ExplorerCmd> {
    match (ctrl, shift, alt, vk) {
        // Ctrl+<key>
        (true, false, false, vk::T) => Some(ExplorerCmd::NewTab),
        (true, false, false, vk::W) => Some(ExplorerCmd::CloseTab),
        (true, false, false, vk::L) => Some(ExplorerCmd::FocusAddressBar),
        (true, false, false, vk::F) => Some(ExplorerCmd::FocusSearch),
        (true, false, false, vk::A) => Some(ExplorerCmd::SelectAll),
        (true, false, false, vk::C) => Some(ExplorerCmd::Copy),
        (true, false, false, vk::X) => Some(ExplorerCmd::Cut),
        (true, false, false, vk::V) => Some(ExplorerCmd::Paste),
        (true, false, false, vk::Z) => Some(ExplorerCmd::Undo),

        // Ctrl+Shift+<key>
        (true, true, false, vk::N) => Some(ExplorerCmd::NewFolder),

        // Alt+<key>
        (false, false, true, vk::LEFT) => Some(ExplorerCmd::Back),
        (false, false, true, vk::RIGHT) => Some(ExplorerCmd::Forward),
        (false, false, true, vk::UP) => Some(ExplorerCmd::Up),
        (false, false, true, vk::RETURN) => Some(ExplorerCmd::Properties),

        // Shift+<key>
        (false, true, false, vk::DELETE) => Some(ExplorerCmd::DeletePermanent),

        // Unmodified keys
        (false, false, false, vk::F2) => Some(ExplorerCmd::Rename),
        (false, false, false, vk::F5) => Some(ExplorerCmd::Refresh),
        (false, false, false, vk::DELETE) => Some(ExplorerCmd::Delete),
        (false, false, false, vk::RETURN) => Some(ExplorerCmd::Open),
        (false, false, false, vk::BACK) => Some(ExplorerCmd::Back),
        (false, false, false, vk::ESCAPE) => Some(ExplorerCmd::Cancel),

        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctrl_shortcuts() {
        let cases = [
            (vk::T, ExplorerCmd::NewTab),
            (vk::W, ExplorerCmd::CloseTab),
            (vk::L, ExplorerCmd::FocusAddressBar),
            (vk::F, ExplorerCmd::FocusSearch),
            (vk::A, ExplorerCmd::SelectAll),
            (vk::C, ExplorerCmd::Copy),
            (vk::X, ExplorerCmd::Cut),
            (vk::V, ExplorerCmd::Paste),
            (vk::Z, ExplorerCmd::Undo),
        ];
        for (key, expected) in cases {
            assert_eq!(map_key(key, true, false, false), Some(expected));
        }
    }

    #[test]
    fn ctrl_shift_n_creates_folder() {
        assert_eq!(
            map_key(vk::N, true, true, false),
            Some(ExplorerCmd::NewFolder)
        );
        assert_eq!(map_key(vk::N, true, false, false), None);
        assert_eq!(map_key(vk::N, false, true, false), None);
        assert_eq!(map_key(vk::N, true, true, true), None);
    }

    #[test]
    fn alt_shortcuts() {
        let cases = [
            (vk::LEFT, ExplorerCmd::Back),
            (vk::RIGHT, ExplorerCmd::Forward),
            (vk::UP, ExplorerCmd::Up),
            (vk::RETURN, ExplorerCmd::Properties),
        ];
        for (key, expected) in cases {
            assert_eq!(map_key(key, false, false, true), Some(expected));
        }
    }

    #[test]
    fn unmodified_and_shift_delete_shortcuts() {
        assert_eq!(
            map_key(vk::F2, false, false, false),
            Some(ExplorerCmd::Rename)
        );
        assert_eq!(
            map_key(vk::F5, false, false, false),
            Some(ExplorerCmd::Refresh)
        );
        assert_eq!(
            map_key(vk::DELETE, false, false, false),
            Some(ExplorerCmd::Delete)
        );
        assert_eq!(
            map_key(vk::DELETE, false, true, false),
            Some(ExplorerCmd::DeletePermanent)
        );
        assert_eq!(
            map_key(vk::RETURN, false, false, false),
            Some(ExplorerCmd::Open)
        );
        assert_eq!(
            map_key(vk::BACK, false, false, false),
            Some(ExplorerCmd::Back)
        );
        assert_eq!(
            map_key(vk::ESCAPE, false, false, false),
            Some(ExplorerCmd::Cancel)
        );
    }

    #[test]
    fn rejects_extra_or_conflicting_modifiers() {
        // Ctrl+Alt+letter must not fire Ctrl+letter commands.
        assert_eq!(map_key(vk::C, true, false, true), None);
        assert_eq!(map_key(vk::T, true, true, false), None);
        assert_eq!(map_key(vk::W, false, false, true), None);
        assert_eq!(map_key(vk::F, true, true, true), None);

        // Navigation / action keys with unexpected modifiers.
        assert_eq!(map_key(vk::LEFT, true, false, true), None);
        assert_eq!(map_key(vk::RIGHT, false, true, true), None);
        assert_eq!(map_key(vk::UP, false, false, false), None);
        assert_eq!(map_key(vk::RETURN, false, true, false), None);
        assert_eq!(map_key(vk::RETURN, true, false, false), None);
        assert_eq!(map_key(vk::DELETE, true, false, false), None);
        assert_eq!(map_key(vk::DELETE, false, false, true), None);
        assert_eq!(map_key(vk::DELETE, true, true, false), None);
        assert_eq!(map_key(vk::F2, false, true, false), None);
        assert_eq!(map_key(vk::F5, false, false, true), None);
        assert_eq!(map_key(vk::BACK, false, true, false), None);
        assert_eq!(map_key(vk::ESCAPE, true, false, false), None);
    }

    #[test]
    fn rejects_unmapped_keys() {
        assert_eq!(map_key(0x00, false, false, false), None);
        assert_eq!(map_key(0x30, false, false, false), None);
        assert_eq!(map_key(vk::C, false, false, false), None);
        assert_eq!(map_key(0x70, false, false, false), None); // F1
    }

    #[test]
    fn metadata_labels_and_shortcuts_are_populated() {
        let all = [
            ExplorerCmd::NewTab,
            ExplorerCmd::CloseTab,
            ExplorerCmd::FocusAddressBar,
            ExplorerCmd::FocusSearch,
            ExplorerCmd::SelectAll,
            ExplorerCmd::Copy,
            ExplorerCmd::Cut,
            ExplorerCmd::Paste,
            ExplorerCmd::Undo,
            ExplorerCmd::NewFolder,
            ExplorerCmd::Back,
            ExplorerCmd::Forward,
            ExplorerCmd::Up,
            ExplorerCmd::Properties,
            ExplorerCmd::Rename,
            ExplorerCmd::Refresh,
            ExplorerCmd::Delete,
            ExplorerCmd::DeletePermanent,
            ExplorerCmd::Open,
            ExplorerCmd::Cancel,
        ];
        for cmd in all {
            assert!(!cmd.label().is_empty());
            assert!(!cmd.shortcut().is_empty());
        }
    }

    #[test]
    fn vk_letter_constants_match_ascii_uppercase() {
        assert_eq!(vk::A, u32::from(b'A'));
        assert_eq!(vk::C, u32::from(b'C'));
        assert_eq!(vk::F, u32::from(b'F'));
        assert_eq!(vk::L, u32::from(b'L'));
        assert_eq!(vk::N, u32::from(b'N'));
        assert_eq!(vk::T, u32::from(b'T'));
        assert_eq!(vk::V, u32::from(b'V'));
        assert_eq!(vk::W, u32::from(b'W'));
        assert_eq!(vk::X, u32::from(b'X'));
        assert_eq!(vk::Z, u32::from(b'Z'));
    }
}
