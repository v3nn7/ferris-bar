//! Dark Windows 11 Fluent 2 context menu model and geometry helpers.
//!
//! Zero external dependencies; pure Rust (edition 2021) suitable for unit
//! testing directly with `rustc --edition 2021 --crate-type lib --test`.

/// Action represented by a context menu entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MenuAction {
    Open,
    OpenInNewTab,
    OpenWith,
    Cut,
    Copy,
    Paste,
    CopyPath,
    Rename,
    Delete,
    Properties,
    NewFolder,
    NewFile,
    Refresh,
    SelectAll,
    OpenTerminal,
    SortByName,
    SortByDate,
    SortBySize,
    ViewDetails,
    ViewGrid,
    ToggleHidden,
    Separator,
}

/// A single item (or visual separator) in a Fluent context menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuItem {
    pub action: MenuAction,
    pub label: &'static str,
    /// Unicode codepoint in `Segoe Fluent Icons` (`'\0'` for separators).
    pub icon: char,
    /// Keyboard shortcut hint shown right-aligned (e.g. `"Ctrl+C"`, `"F2"`, `"Del"`).
    pub shortcut: &'static str,
    pub enabled: bool,
    pub is_separator: bool,
}

impl MenuItem {
    /// Creates an interactive context menu item.
    #[inline]
    pub const fn action(
        action: MenuAction,
        label: &'static str,
        icon: char,
        shortcut: &'static str,
        enabled: bool,
    ) -> Self {
        Self {
            action,
            label,
            icon,
            shortcut,
            enabled,
            is_separator: false,
        }
    }

    /// Creates a horizontal visual divider between menu groups.
    #[inline]
    pub const fn separator() -> Self {
        Self {
            action: MenuAction::Separator,
            label: "",
            icon: '\0',
            shortcut: "",
            enabled: false,
            is_separator: true,
        }
    }

    /// Returns `true` when this item can be hovered, clicked, or focused.
    #[inline]
    pub const fn is_selectable(&self) -> bool {
        !self.is_separator && self.enabled
    }
}

/// Win32 `COLORREF` (`0x00BBGGRR`) packing helper for `0xRRGGBB` literals.
#[inline]
pub const fn colorref_from_hex(rgb: u32) -> u32 {
    let r = (rgb >> 16) & 0xFF;
    let g = (rgb >> 8) & 0xFF;
    let b = rgb & 0xFF;
    r | (g << 8) | (b << 16)
}

/// Color tokens for the dark Windows 11 Fluent 2 popup menu surface.
/// Values are Win32 `COLORREF` (`0x00BBGGRR`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuTheme {
    pub bg_popup: u32,
    pub border: u32,
    pub text_primary: u32,
    pub text_shortcut: u32,
    pub text_disabled: u32,
    pub hover_bg: u32,
    pub separator: u32,
    pub danger_accent: u32,
}

/// Default Windows 11 neutral dark Fluent context menu palette.
pub const FLUENT_DARK: MenuTheme = MenuTheme {
    bg_popup: colorref_from_hex(0x2B2B2B),
    border: colorref_from_hex(0x3D3D3D),
    text_primary: colorref_from_hex(0xF3F3F3),
    text_shortcut: colorref_from_hex(0x9E9E9E),
    text_disabled: colorref_from_hex(0x6E6E6E),
    hover_bg: colorref_from_hex(0x383838),
    separator: colorref_from_hex(0x3C3C3C),
    danger_accent: colorref_from_hex(0xFF7B72),
};

// ============================================================================
// Segoe Fluent Icons codepoints
// ============================================================================

pub mod icons {
    pub const OPEN_FILE: char = '\u{E8E5}';
    pub const ADD_TAB: char = '\u{E710}';
    pub const OPEN_WITH: char = '\u{E7AC}';
    pub const CUT: char = '\u{E8C6}';
    pub const COPY: char = '\u{E8C8}';
    pub const PASTE: char = '\u{E77F}';
    pub const COPY_LINK: char = '\u{E71B}';
    pub const RENAME: char = '\u{E8AC}';
    pub const DELETE: char = '\u{E74D}';
    pub const INFO: char = '\u{E946}';
    pub const NEW_FOLDER: char = '\u{E8F4}';
    pub const NEW_FILE: char = '\u{E7C3}';
    pub const REFRESH: char = '\u{E72C}';
    pub const SELECT_ALL: char = '\u{E8B3}';
    pub const SORT: char = '\u{E8CB}';
    pub const CALENDAR: char = '\u{E787}';
    pub const SIZE_BAR: char = '\u{E9D9}';
    pub const VIEW_DETAILS: char = '\u{E8FD}';
    pub const VIEW_GRID: char = '\u{F0E2}';
    pub const EYE_SHOW: char = '\u{E7B3}';
    pub const EYE_HIDE: char = '\u{ED1A}';
    pub const TERMINAL: char = '\u{E756}';
}

// ============================================================================
// Menu builders (Polish labels)
// ============================================================================

/// Builds the Fluent context menu for one or more selected files/folders.
pub fn build_item_menu(is_dir: bool, has_clipboard: bool, multi_select: bool) -> Vec<MenuItem> {
    let mut items = Vec::with_capacity(14);

    items.push(MenuItem::action(
        MenuAction::Open,
        "Otwórz",
        icons::OPEN_FILE,
        "Enter",
        !multi_select,
    ));

    if !multi_select {
        if is_dir {
            items.push(MenuItem::action(
                MenuAction::OpenInNewTab,
                "Otwórz w nowej karcie",
                icons::ADD_TAB,
                "Ctrl+Klik",
                true,
            ));
        } else {
            items.push(MenuItem::action(
                MenuAction::OpenWith,
                "Otwórz za pomocą…",
                icons::OPEN_WITH,
                "",
                true,
            ));
        }
    }

    items.push(MenuItem::separator());

    items.push(MenuItem::action(
        MenuAction::Cut,
        "Wytnij",
        icons::CUT,
        "Ctrl+X",
        true,
    ));
    items.push(MenuItem::action(
        MenuAction::Copy,
        "Kopiuj",
        icons::COPY,
        "Ctrl+C",
        true,
    ));

    if is_dir && !multi_select {
        items.push(MenuItem::action(
            MenuAction::Paste,
            "Wklej",
            icons::PASTE,
            "Ctrl+V",
            has_clipboard,
        ));
    }

    items.push(MenuItem::action(
        MenuAction::CopyPath,
        "Kopiuj jako ścieżkę",
        icons::COPY_LINK,
        "Ctrl+Shift+C",
        !multi_select,
    ));

    items.push(MenuItem::separator());

    items.push(MenuItem::action(
        MenuAction::Rename,
        "Zmień nazwę",
        icons::RENAME,
        "F2",
        !multi_select,
    ));
    items.push(MenuItem::action(
        MenuAction::Delete,
        "Usuń",
        icons::DELETE,
        "Del",
        true,
    ));

    items.push(MenuItem::separator());

    items.push(MenuItem::action(
        MenuAction::Properties,
        "Właściwości",
        icons::INFO,
        "Alt+Enter",
        true,
    ));

    items
}

/// Builds the Fluent context menu for the empty directory background.
pub fn build_bg_menu(has_clipboard: bool, show_hidden: bool) -> Vec<MenuItem> {
    let hidden_label = if show_hidden {
        "Ukryj ukryte pliki"
    } else {
        "Pokaż ukryte pliki"
    };
    let hidden_icon = if show_hidden {
        icons::EYE_HIDE
    } else {
        icons::EYE_SHOW
    };

    vec![
        MenuItem::action(
            MenuAction::NewFolder,
            "Nowy folder",
            icons::NEW_FOLDER,
            "Ctrl+Shift+N",
            true,
        ),
        MenuItem::action(MenuAction::NewFile, "Nowy plik", icons::NEW_FILE, "", true),
        MenuItem::separator(),
        MenuItem::action(
            MenuAction::Paste,
            "Wklej",
            icons::PASTE,
            "Ctrl+V",
            has_clipboard,
        ),
        MenuItem::action(MenuAction::Refresh, "Odśwież", icons::REFRESH, "F5", true),
        MenuItem::action(
            MenuAction::SelectAll,
            "Zaznacz wszystko",
            icons::SELECT_ALL,
            "Ctrl+A",
            true,
        ),
        MenuItem::separator(),
        MenuItem::action(
            MenuAction::SortByName,
            "Sortuj: Nazwa",
            icons::SORT,
            "",
            true,
        ),
        MenuItem::action(
            MenuAction::SortByDate,
            "Sortuj: Data",
            icons::CALENDAR,
            "",
            true,
        ),
        MenuItem::action(
            MenuAction::SortBySize,
            "Sortuj: Rozmiar",
            icons::SIZE_BAR,
            "",
            true,
        ),
        MenuItem::separator(),
        MenuItem::action(
            MenuAction::ViewDetails,
            "Widok: Szczegóły",
            icons::VIEW_DETAILS,
            "",
            true,
        ),
        MenuItem::action(
            MenuAction::ViewGrid,
            "Widok: Kafelki",
            icons::VIEW_GRID,
            "",
            true,
        ),
        MenuItem::action(
            MenuAction::ToggleHidden,
            hidden_label,
            hidden_icon,
            "Ctrl+H",
            true,
        ),
        MenuItem::separator(),
        MenuItem::action(
            MenuAction::OpenTerminal,
            "Otwórz w Terminalu",
            icons::TERMINAL,
            "",
            true,
        ),
        MenuItem::action(
            MenuAction::Properties,
            "Właściwości",
            icons::INFO,
            "Alt+Enter",
            true,
        ),
    ]
}

// ============================================================================
// Geometry, layout, viewport clamping, hit-testing, and keyboard navigation
// ============================================================================

pub const ITEM_HEIGHT: i32 = 32;
pub const SEPARATOR_HEIGHT: i32 = 9;
pub const PADDING_Y: i32 = 4;
pub const PADDING_X: i32 = 6;
pub const MIN_MENU_WIDTH: i32 = 220;
pub const MAX_MENU_WIDTH: i32 = 340;
pub const VIEWPORT_MARGIN: i32 = 8;
pub const CORNER_RADIUS: i32 = 8;

/// Axis-aligned rectangle in screen or client pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl MenuRect {
    #[inline]
    pub const fn right(&self) -> i32 {
        self.x + self.w
    }

    #[inline]
    pub const fn bottom(&self) -> i32 {
        self.y + self.h
    }

    #[inline]
    pub const fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
}

/// Estimates the rendered menu dimensions `(width, height)` for a list of items.
pub fn measure_menu_size(items: &[MenuItem]) -> (i32, i32) {
    // Fixed horizontal chrome: outer padding + icon gutter + label/shortcut gap + right inset.
    const CHROME_W: i32 = PADDING_X * 2 + 28 + 20 + 12;
    const AVG_CHAR_W: i32 = 7;

    let mut max_content_w: i32 = 0;
    let mut height: i32 = PADDING_Y * 2;

    for item in items {
        if item.is_separator {
            height += SEPARATOR_HEIGHT;
            continue;
        }
        height += ITEM_HEIGHT;
        let label_chars = item.label.chars().count() as i32;
        let shortcut_chars = item.shortcut.chars().count() as i32;
        let row_w = CHROME_W + label_chars * AVG_CHAR_W + shortcut_chars * AVG_CHAR_W;
        if row_w > max_content_w {
            max_content_w = row_w;
        }
    }

    let width = max_content_w.clamp(MIN_MENU_WIDTH, MAX_MENU_WIDTH);
    (width, height)
}

/// Positions a popup menu at `(anchor_x, anchor_y)` and clamps it strictly
/// inside the viewport `(vp_x, vp_y, vp_w, vp_h)` with `margin` pixels of
/// breathing room so it never clips off-screen (including negative multi-monitor
/// coordinates).
///
/// When the menu would overflow the right or bottom edge, it flips to the left
/// or above the anchor point before applying final bounds clamping.
#[allow(clippy::too_many_arguments)]
pub fn clamp_popup_rect(
    anchor_x: i32,
    anchor_y: i32,
    menu_w: i32,
    menu_h: i32,
    vp_x: i32,
    vp_y: i32,
    vp_w: i32,
    vp_h: i32,
    margin: i32,
) -> MenuRect {
    let m = margin.max(0);
    let safe_w = (vp_w - m * 2).max(0);
    let safe_h = (vp_h - m * 2).max(0);
    let w = menu_w.max(0);
    let h = menu_h.max(0);

    let min_x = vp_x + m;
    let max_x = if safe_w >= w {
        vp_x + vp_w - m - w
    } else {
        min_x
    };
    let min_y = vp_y + m;
    let max_y = if safe_h >= h {
        vp_y + vp_h - m - h
    } else {
        min_y
    };

    let raw_x = if anchor_x + w > vp_x + vp_w - m {
        anchor_x - w
    } else {
        anchor_x
    };
    let raw_y = if anchor_y + h > vp_y + vp_h - m {
        anchor_y - h
    } else {
        anchor_y
    };

    MenuRect {
        x: raw_x.clamp(min_x, max_x),
        y: raw_y.clamp(min_y, max_y),
        w,
        h,
    }
}

/// Returns the bounding rectangle for item `index` inside `menu`.
pub fn item_rect_at(items: &[MenuItem], menu: &MenuRect, index: usize) -> Option<MenuRect> {
    if index >= items.len() {
        return None;
    }
    let mut y = menu.y + PADDING_Y;
    for (i, item) in items.iter().enumerate() {
        let h = if item.is_separator {
            SEPARATOR_HEIGHT
        } else {
            ITEM_HEIGHT
        };
        if i == index {
            return Some(MenuRect {
                x: menu.x + PADDING_X,
                y,
                w: (menu.w - PADDING_X * 2).max(0),
                h,
            });
        }
        y += h;
    }
    None
}

/// Hit-tests `(px, py)` against the popup menu and returns the index of the
/// hovered selectable item, or `None` for padding, separators, disabled items,
/// or points outside the menu.
pub fn hit_test_menu(items: &[MenuItem], menu: &MenuRect, px: i32, py: i32) -> Option<usize> {
    if !menu.contains(px, py) {
        return None;
    }
    let x_min = menu.x + PADDING_X;
    let x_max = menu.x + menu.w - PADDING_X;
    if px < x_min || px >= x_max {
        return None;
    }

    let mut y = menu.y + PADDING_Y;
    for (i, item) in items.iter().enumerate() {
        let h = if item.is_separator {
            SEPARATOR_HEIGHT
        } else {
            ITEM_HEIGHT
        };
        if py >= y && py < y + h {
            return if item.is_selectable() { Some(i) } else { None };
        }
        y += h;
    }
    None
}

/// Advances keyboard focus to the next selectable item, wrapping around and
/// skipping separators and disabled entries.
pub fn next_selectable_index(
    items: &[MenuItem],
    current: Option<usize>,
    forward: bool,
) -> Option<usize> {
    let len = items.len();
    if len == 0 {
        return None;
    }
    let start = match current {
        Some(idx) if idx < len => {
            if forward {
                (idx + 1) % len
            } else {
                (idx + len - 1) % len
            }
        }
        _ => {
            if forward {
                0
            } else {
                len - 1
            }
        }
    };

    for step in 0..len {
        let idx = if forward {
            (start + step) % len
        } else {
            (start + len - step) % len
        };
        if items[idx].is_selectable() {
            return Some(idx);
        }
    }
    None
}

// ============================================================================
// Unit tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colorref_packs_rgb_to_bgr() {
        assert_eq!(colorref_from_hex(0x112233), 0x0033_2211);
        assert_eq!(FLUENT_DARK.bg_popup, 0x002B_2B2B);
        assert_eq!(FLUENT_DARK.text_primary, 0x00F3_F3F3);
    }

    #[test]
    fn item_menu_file_vs_dir_entries() {
        let file_menu = build_item_menu(false, true, false);
        assert!(file_menu.iter().any(|i| i.action == MenuAction::OpenWith));
        assert!(!file_menu.iter().any(|i| i.action == MenuAction::OpenInNewTab));
        assert!(!file_menu.iter().any(|i| i.action == MenuAction::Paste));

        let dir_menu = build_item_menu(true, false, false);
        assert!(dir_menu.iter().any(|i| i.action == MenuAction::OpenInNewTab));
        assert!(!dir_menu.iter().any(|i| i.action == MenuAction::OpenWith));
        let paste = dir_menu
            .iter()
            .find(|i| i.action == MenuAction::Paste)
            .unwrap();
        assert!(!paste.enabled);
    }

    #[test]
    fn item_menu_multi_select_disables_single_actions() {
        let multi = build_item_menu(false, true, true);
        let open = multi.iter().find(|i| i.action == MenuAction::Open).unwrap();
        let rename = multi.iter().find(|i| i.action == MenuAction::Rename).unwrap();
        let delete = multi.iter().find(|i| i.action == MenuAction::Delete).unwrap();
        let copy = multi.iter().find(|i| i.action == MenuAction::Copy).unwrap();
        assert!(!open.enabled);
        assert!(!rename.enabled);
        assert!(delete.enabled);
        assert!(copy.enabled);
    }

    #[test]
    fn bg_menu_polish_labels_icons_and_shortcuts() {
        let bg = build_bg_menu(false, false);
        assert_eq!(bg[0].label, "Nowy folder");
        assert_eq!(bg[0].shortcut, "Ctrl+Shift+N");
        assert_eq!(bg[0].icon, icons::NEW_FOLDER);

        let paste = bg.iter().find(|i| i.action == MenuAction::Paste).unwrap();
        assert!(!paste.enabled);
        assert_eq!(paste.shortcut, "Ctrl+V");

        let toggle_hidden = bg
            .iter()
            .find(|i| i.action == MenuAction::ToggleHidden)
            .unwrap();
        assert_eq!(toggle_hidden.label, "Pokaż ukryte pliki");
        assert_eq!(toggle_hidden.icon, icons::EYE_SHOW);

        let bg_shown = build_bg_menu(true, true);
        let paste_on = bg_shown
            .iter()
            .find(|i| i.action == MenuAction::Paste)
            .unwrap();
        assert!(paste_on.enabled);
        let toggle_shown = bg_shown
            .iter()
            .find(|i| i.action == MenuAction::ToggleHidden)
            .unwrap();
        assert_eq!(toggle_shown.label, "Ukryj ukryte pliki");
        assert_eq!(toggle_shown.icon, icons::EYE_HIDE);
    }

    #[test]
    fn all_non_separator_items_have_icons_and_labels() {
        for menu in [
            build_item_menu(false, true, false),
            build_item_menu(true, true, false),
            build_bg_menu(true, false),
        ] {
            for item in menu {
                if item.is_separator {
                    assert_eq!(item.action, MenuAction::Separator);
                    assert_eq!(item.icon, '\0');
                    assert!(!item.is_selectable());
                } else {
                    assert!(!item.label.is_empty());
                    assert_ne!(item.icon, '\0');
                }
            }
        }
    }

    #[test]
    fn measure_menu_size_matches_height_formula() {
        let items = vec![
            MenuItem::action(MenuAction::Open, "Otwórz", icons::OPEN_FILE, "Enter", true),
            MenuItem::separator(),
            MenuItem::action(MenuAction::Delete, "Usuń", icons::DELETE, "Del", true),
        ];
        let (w, h) = measure_menu_size(&items);
        assert!(w >= MIN_MENU_WIDTH && w <= MAX_MENU_WIDTH);
        assert_eq!(h, PADDING_Y * 2 + ITEM_HEIGHT * 2 + SEPARATOR_HEIGHT);
    }

    #[test]
    fn clamp_popup_rect_keeps_menu_inside_viewport() {
        // Normal interior position stays anchored.
        let r = clamp_popup_rect(100, 120, 240, 300, 0, 0, 1920, 1080, 8);
        assert_eq!(r, MenuRect { x: 100, y: 120, w: 240, h: 300 });

        // Near bottom-right flips left and up.
        let r2 = clamp_popup_rect(1900, 1060, 240, 300, 0, 0, 1920, 1080, 8);
        assert_eq!(r2.x, 1900 - 240);
        assert_eq!(r2.y, 1060 - 300);
        assert!(r2.right() <= 1920 - 8);
        assert!(r2.bottom() <= 1080 - 8);

        // Far outside left/top clamps to margin.
        let r3 = clamp_popup_rect(-50, -20, 240, 300, 0, 0, 1920, 1080, 8);
        assert_eq!(r3.x, 8);
        assert_eq!(r3.y, 8);
    }

    #[test]
    fn clamp_popup_rect_supports_negative_monitor_and_tiny_viewport() {
        let r = clamp_popup_rect(-100, 100, 240, 300, -1920, 0, 1920, 1080, 8);
        assert_eq!(r.x, -100 - 240);
        assert!(r.x >= -1920 + 8);
        assert!(r.right() <= -8);

        // Menu larger than viewport pins cleanly to top-left margin.
        let tiny = clamp_popup_rect(50, 50, 400, 500, 0, 0, 200, 200, 8);
        assert_eq!(tiny.x, 8);
        assert_eq!(tiny.y, 8);
    }

    #[test]
    fn hit_test_and_item_rect_skip_separators_and_disabled() {
        let items = vec![
            MenuItem::action(MenuAction::Open, "Otwórz", icons::OPEN_FILE, "Enter", true),
            MenuItem::separator(),
            MenuItem::action(MenuAction::Paste, "Wklej", icons::PASTE, "Ctrl+V", false),
            MenuItem::action(MenuAction::Copy, "Kopiuj", icons::COPY, "Ctrl+C", true),
        ];
        let (w, h) = measure_menu_size(&items);
        let menu = MenuRect { x: 10, y: 20, w, h };

        let r0 = item_rect_at(&items, &menu, 0).unwrap();
        assert_eq!(hit_test_menu(&items, &menu, r0.x + 4, r0.y + 4), Some(0));

        let r1 = item_rect_at(&items, &menu, 1).unwrap();
        assert_eq!(hit_test_menu(&items, &menu, r1.x + 4, r1.y + 2), None);

        let r2 = item_rect_at(&items, &menu, 2).unwrap();
        assert_eq!(hit_test_menu(&items, &menu, r2.x + 4, r2.y + 4), None);

        let r3 = item_rect_at(&items, &menu, 3).unwrap();
        assert_eq!(hit_test_menu(&items, &menu, r3.x + 4, r3.y + 4), Some(3));

        // Outside menu returns None.
        assert_eq!(hit_test_menu(&items, &menu, 0, 0), None);
        assert!(item_rect_at(&items, &menu, 99).is_none());
    }

    #[test]
    fn keyboard_navigation_wraps_and_skips_unselectable() {
        let items = vec![
            MenuItem::separator(),
            MenuItem::action(MenuAction::Open, "Otwórz", icons::OPEN_FILE, "Enter", true),
            MenuItem::action(MenuAction::Paste, "Wklej", icons::PASTE, "Ctrl+V", false),
            MenuItem::separator(),
            MenuItem::action(MenuAction::Delete, "Usuń", icons::DELETE, "Del", true),
        ];

        assert_eq!(next_selectable_index(&items, None, true), Some(1));
        assert_eq!(next_selectable_index(&items, Some(1), true), Some(4));
        assert_eq!(next_selectable_index(&items, Some(4), true), Some(1));
        assert_eq!(next_selectable_index(&items, None, false), Some(4));
        assert_eq!(next_selectable_index(&items, Some(4), false), Some(1));
        assert_eq!(next_selectable_index(&items, Some(1), false), Some(4));

        assert_eq!(next_selectable_index(&[], None, true), None);
        assert_eq!(next_selectable_index(&[MenuItem::separator()], None, true), None);
    }
}
