//! Frameless window geometry, `WM_NCHITTEST` hit-testing, and `WM_NCCALCSIZE` inset helpers.
//!
//! Eliminates the duplicate native Windows `— □ ×` title bar on custom-chrome windows
//! while preserving Aero Snap, edge/corner resizing, caption dragging, and clickable
//! top-bar tabs/buttons. Zero external crates; pure `std` + Win32 constants.

/// Height of the custom frameless title/caption strip in logical pixels.
pub const CAPTION_HEIGHT: i32 = 38;

/// Width of each invisible/active resize border along edges and corners when restored.
pub const RESIZE_BORDER: i32 = 6;

/// Width of each right-aligned caption button (`—`, `□`, `×`) in pixels.
pub const CAPTION_BTN_WIDTH: i32 = 46;

// Win32 WM_NCHITTEST return codes.
pub const HTCLIENT: isize = 1;
pub const HTCAPTION: isize = 2;
pub const HTMINBUTTON: isize = 8;
pub const HTMAXBUTTON: isize = 9;
pub const HTLEFT: isize = 10;
pub const HTRIGHT: isize = 11;
pub const HTTOP: isize = 12;
pub const HTTOPLEFT: isize = 13;
pub const HTTOPRIGHT: isize = 14;
pub const HTBOTTOM: isize = 15;
pub const HTBOTTOMLEFT: isize = 16;
pub const HTBOTTOMRIGHT: isize = 17;
pub const HTCLOSE: isize = 20;

/// Logical non-client hit-test result for a frameless window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HitZone {
    Client,
    Caption,
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    MinButton,
    MaxButton,
    CloseButton,
}

impl HitZone {
    /// Converts this zone into its corresponding Win32 `WM_NCHITTEST` (`HT*`) code.
    #[inline]
    pub const fn to_nchittest(self) -> isize {
        match self {
            Self::Client => HTCLIENT,
            Self::Caption => HTCAPTION,
            Self::Left => HTLEFT,
            Self::Right => HTRIGHT,
            Self::Top => HTTOP,
            Self::Bottom => HTBOTTOM,
            Self::TopLeft => HTTOPLEFT,
            Self::TopRight => HTTOPRIGHT,
            Self::BottomLeft => HTBOTTOMLEFT,
            Self::BottomRight => HTBOTTOMRIGHT,
            Self::MinButton => HTMINBUTTON,
            Self::MaxButton => HTMAXBUTTON,
            Self::CloseButton => HTCLOSE,
        }
    }

    /// Returns `true` for minimize, maximize/restore, and close buttons.
    #[inline]
    pub const fn is_caption_button(self) -> bool {
        matches!(self, Self::MinButton | Self::MaxButton | Self::CloseButton)
    }

    /// Returns `true` for any resize edge or corner zone.
    #[inline]
    pub const fn is_resize_border(self) -> bool {
        matches!(
            self,
            Self::Left
                | Self::Right
                | Self::Top
                | Self::Bottom
                | Self::TopLeft
                | Self::TopRight
                | Self::BottomLeft
                | Self::BottomRight
        )
    }
}

/// Unpacks signed screen coordinates `(x, y)` from a Win32 `lParam` (handles negative
/// coordinates on multi-monitor setups).
#[inline]
pub const fn unpack_lparam_xy(lparam: isize) -> (i32, i32) {
    let x = (lparam as i16) as i32;
    let y = ((lparam >> 16) as i16) as i32;
    (x, y)
}

/// Returns the `(x, y, w, h)` rectangles of the `(minimize, maximize, close)` buttons
/// right-aligned inside `[0, w) × [0, CAPTION_HEIGHT)`.
#[inline]
pub const fn caption_button_rects(w: i32) -> ((i32, i32, i32, i32), (i32, i32, i32, i32), (i32, i32, i32, i32)) {
    let bw = CAPTION_BTN_WIDTH;
    let close = (w - bw, 0, bw, CAPTION_HEIGHT);
    let max = (w - bw * 2, 0, bw, CAPTION_HEIGHT);
    let min = (w - bw * 3, 0, bw, CAPTION_HEIGHT);
    (min, max, close)
}

/// Computes the `WM_NCCALCSIZE` inset `(left, top, right, bottom)` to apply to
/// `NCCALCSIZE_PARAMS.rgrc[0]`.
///
/// - When **restored** (`maximized == false`), returns `(0, 0, 0, 0)` so the client area
///   replaces the entire native frame, eliminating the duplicate OS title bar.
/// - When **maximized** (`maximized == true`), Windows overhangs the monitor edges by the
///   non-client resize frame thickness `(frame_x, frame_y)`, so all four sides are inset by
///   those clamped positive values to keep custom chrome flush with the work area.
#[inline]
pub const fn nccalcsize_inset(maximized: bool, frame_x: i32, frame_y: i32) -> (i32, i32, i32, i32) {
    if !maximized {
        return (0, 0, 0, 0);
    }
    let fx = if frame_x > 0 { frame_x } else { 0 };
    let fy = if frame_y > 0 { frame_y } else { 0 };
    (fx, fy, fx, fy)
}

#[inline]
const fn point_in_rect(px: i32, py: i32, r: (i32, i32, i32, i32)) -> bool {
    let (rx, ry, rw, rh) = r;
    rw > 0 && rh > 0 && px >= rx && px < rx + rw && py >= ry && py < ry + rh
}

/// Hit-tests a window-relative point `(x, y)` for a frameless window of size `(w, h)`.
///
/// Priority order:
/// 1. Out-of-bounds or degenerate window dimensions -> `Client`.
/// 2. Resize edges and corners (`RESIZE_BORDER`) when `!maximized`.
/// 3. Top caption band (`y < CAPTION_HEIGHT`):
///    a. Far-right caption buttons (`MinButton`, `MaxButton`, `CloseButton`), `46px` wide each.
///    b. Any rectangle in `interactive_top_rect` (tabs, `+` button, etc.) -> `Client`.
///    c. Remaining empty strip -> `Caption` (draggable title bar).
/// 4. Everything below `CAPTION_HEIGHT` -> `Client`.
pub fn hit_test_frameless(
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    maximized: bool,
    interactive_top_rect: &[(i32, i32, i32, i32)],
) -> HitZone {
    if w <= 0 || h <= 0 || x < 0 || y < 0 || x >= w || y >= h {
        return HitZone::Client;
    }

    if !maximized {
        let on_left = x < RESIZE_BORDER;
        let on_right = x >= w - RESIZE_BORDER;
        let on_top = y < RESIZE_BORDER;
        let on_bottom = y >= h - RESIZE_BORDER;

        match (on_left, on_right, on_top, on_bottom) {
            (true, _, true, _) => return HitZone::TopLeft,
            (_, true, true, _) => return HitZone::TopRight,
            (true, _, _, true) => return HitZone::BottomLeft,
            (_, true, _, true) => return HitZone::BottomRight,
            (true, _, _, _) => return HitZone::Left,
            (_, true, _, _) => return HitZone::Right,
            (_, _, true, _) => return HitZone::Top,
            (_, _, _, true) => return HitZone::Bottom,
            _ => {}
        }
    }

    if y < CAPTION_HEIGHT {
        if x >= w - CAPTION_BTN_WIDTH {
            return HitZone::CloseButton;
        }
        if x >= w - CAPTION_BTN_WIDTH * 2 {
            return HitZone::MaxButton;
        }
        if x >= w - CAPTION_BTN_WIDTH * 3 {
            return HitZone::MinButton;
        }

        for &rect in interactive_top_rect {
            if point_in_rect(x, y, rect) {
                return HitZone::Client;
            }
        }

        return HitZone::Caption;
    }

    HitZone::Client
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: i32 = 1200;
    const H: i32 = 800;

    #[test]
    fn constants_match_spec() {
        assert_eq!(CAPTION_HEIGHT, 38);
        assert_eq!(RESIZE_BORDER, 6);
        assert_eq!(CAPTION_BTN_WIDTH, 46);
    }

    #[test]
    fn resize_corners_when_restored() {
        assert_eq!(hit_test_frameless(0, 0, W, H, false, &[]), HitZone::TopLeft);
        assert_eq!(hit_test_frameless(5, 5, W, H, false, &[]), HitZone::TopLeft);
        assert_eq!(hit_test_frameless(W - 1, 0, W, H, false, &[]), HitZone::TopRight);
        assert_eq!(hit_test_frameless(W - 6, 5, W, H, false, &[]), HitZone::TopRight);
        assert_eq!(hit_test_frameless(0, H - 1, W, H, false, &[]), HitZone::BottomLeft);
        assert_eq!(hit_test_frameless(5, H - 6, W, H, false, &[]), HitZone::BottomLeft);
        assert_eq!(hit_test_frameless(W - 1, H - 1, W, H, false, &[]), HitZone::BottomRight);
        assert_eq!(hit_test_frameless(W - 6, H - 6, W, H, false, &[]), HitZone::BottomRight);
    }

    #[test]
    fn resize_edges_when_restored() {
        assert_eq!(hit_test_frameless(0, 400, W, H, false, &[]), HitZone::Left);
        assert_eq!(hit_test_frameless(5, 400, W, H, false, &[]), HitZone::Left);
        assert_eq!(hit_test_frameless(W - 1, 400, W, H, false, &[]), HitZone::Right);
        assert_eq!(hit_test_frameless(W - 6, 400, W, H, false, &[]), HitZone::Right);
        assert_eq!(hit_test_frameless(600, 0, W, H, false, &[]), HitZone::Top);
        assert_eq!(hit_test_frameless(600, 5, W, H, false, &[]), HitZone::Top);
        assert_eq!(hit_test_frameless(600, H - 1, W, H, false, &[]), HitZone::Bottom);
        assert_eq!(hit_test_frameless(600, H - 6, W, H, false, &[]), HitZone::Bottom);
    }

    #[test]
    fn no_resize_borders_when_maximized() {
        assert_eq!(hit_test_frameless(0, 0, W, H, true, &[]), HitZone::Caption);
        assert_eq!(hit_test_frameless(600, 0, W, H, true, &[]), HitZone::Caption);
        assert_eq!(hit_test_frameless(W - 1, 0, W, H, true, &[]), HitZone::CloseButton);
        assert_eq!(hit_test_frameless(0, 400, W, H, true, &[]), HitZone::Client);
        assert_eq!(hit_test_frameless(W - 1, 400, W, H, true, &[]), HitZone::Client);
        assert_eq!(hit_test_frameless(600, H - 1, W, H, true, &[]), HitZone::Client);
    }

    #[test]
    fn caption_buttons_right_aligned_46px() {
        // Close: [1154, 1200)
        assert_eq!(hit_test_frameless(W - 10, 20, W, H, false, &[]), HitZone::CloseButton);
        assert_eq!(hit_test_frameless(W - 46, 20, W, H, false, &[]), HitZone::CloseButton);
        // Max: [1108, 1154)
        assert_eq!(hit_test_frameless(W - 47, 20, W, H, false, &[]), HitZone::MaxButton);
        assert_eq!(hit_test_frameless(W - 92, 20, W, H, false, &[]), HitZone::MaxButton);
        // Min: [1062, 1108)
        assert_eq!(hit_test_frameless(W - 93, 20, W, H, false, &[]), HitZone::MinButton);
        assert_eq!(hit_test_frameless(W - 138, 20, W, H, false, &[]), HitZone::MinButton);
        // Immediately left of Min is Caption
        assert_eq!(hit_test_frameless(W - 139, 20, W, H, false, &[]), HitZone::Caption);
    }

    #[test]
    fn interactive_top_rects_return_client() {
        let tab1 = (12, 6, 180, 32);
        let plus_btn = (200, 8, 28, 28);
        let rects = [tab1, plus_btn];

        // Inside tab1 -> Client
        assert_eq!(hit_test_frameless(50, 20, W, H, false, &rects), HitZone::Client);
        // Inside plus button -> Client
        assert_eq!(hit_test_frameless(210, 20, W, H, false, &rects), HitZone::Client);
        // Gap between tab and plus -> Caption
        assert_eq!(hit_test_frameless(195, 20, W, H, false, &rects), HitZone::Caption);
        // Empty space right of plus -> Caption
        assert_eq!(hit_test_frameless(400, 20, W, H, false, &rects), HitZone::Caption);
        // Exact right edge of tab1 is exclusive -> Caption
        assert_eq!(hit_test_frameless(192, 20, W, H, false, &rects), HitZone::Caption);
    }

    #[test]
    fn caption_buttons_override_overlapping_interactive_rect() {
        let overlapping = [(W - 200, 0, 200, CAPTION_HEIGHT)];
        assert_eq!(hit_test_frameless(W - 10, 20, W, H, false, &overlapping), HitZone::CloseButton);
        assert_eq!(hit_test_frameless(W - 60, 20, W, H, false, &overlapping), HitZone::MaxButton);
        assert_eq!(hit_test_frameless(W - 110, 20, W, H, false, &overlapping), HitZone::MinButton);
        // Left of buttons still falls through to interactive rect -> Client
        assert_eq!(hit_test_frameless(W - 160, 20, W, H, false, &overlapping), HitZone::Client);
    }

    #[test]
    fn empty_or_negative_interactive_rect_ignored() {
        let bad_rects = [(100, 10, 0, 20), (100, 10, 50, -5)];
        assert_eq!(hit_test_frameless(110, 20, W, H, false, &bad_rects), HitZone::Caption);
    }

    #[test]
    fn client_area_and_caption_boundary() {
        assert_eq!(hit_test_frameless(500, CAPTION_HEIGHT - 1, W, H, false, &[]), HitZone::Caption);
        assert_eq!(hit_test_frameless(500, CAPTION_HEIGHT, W, H, false, &[]), HitZone::Client);
        assert_eq!(hit_test_frameless(500, 400, W, H, false, &[]), HitZone::Client);
    }

    #[test]
    fn out_of_bounds_and_degenerate_sizes() {
        assert_eq!(hit_test_frameless(-1, 10, W, H, false, &[]), HitZone::Client);
        assert_eq!(hit_test_frameless(10, -1, W, H, false, &[]), HitZone::Client);
        assert_eq!(hit_test_frameless(W, 10, W, H, false, &[]), HitZone::Client);
        assert_eq!(hit_test_frameless(10, H, W, H, false, &[]), HitZone::Client);
        assert_eq!(hit_test_frameless(0, 0, 0, 0, false, &[]), HitZone::Client);
        assert_eq!(hit_test_frameless(0, 0, -100, 50, false, &[]), HitZone::Client);
    }

    #[test]
    fn nccalcsize_inset_restored_and_maximized() {
        assert_eq!(nccalcsize_inset(false, 8, 8), (0, 0, 0, 0));
        assert_eq!(nccalcsize_inset(true, 8, 8), (8, 8, 8, 8));
        assert_eq!(nccalcsize_inset(true, 7, 9), (7, 9, 7, 9));
        assert_eq!(nccalcsize_inset(true, -3, -5), (0, 0, 0, 0));
    }

    #[test]
    fn nchittest_codes_and_predicates() {
        assert_eq!(HitZone::Client.to_nchittest(), HTCLIENT);
        assert_eq!(HitZone::Caption.to_nchittest(), HTCAPTION);
        assert_eq!(HitZone::MinButton.to_nchittest(), HTMINBUTTON);
        assert_eq!(HitZone::MaxButton.to_nchittest(), HTMAXBUTTON);
        assert_eq!(HitZone::CloseButton.to_nchittest(), HTCLOSE);
        assert_eq!(HitZone::TopLeft.to_nchittest(), HTTOPLEFT);
        assert_eq!(HitZone::BottomRight.to_nchittest(), HTBOTTOMRIGHT);

        assert!(HitZone::CloseButton.is_caption_button());
        assert!(HitZone::MinButton.is_caption_button());
        assert!(HitZone::MaxButton.is_caption_button());
        assert!(!HitZone::Caption.is_caption_button());

        assert!(HitZone::Left.is_resize_border());
        assert!(HitZone::TopRight.is_resize_border());
        assert!(!HitZone::Client.is_resize_border());
        assert!(!HitZone::CloseButton.is_resize_border());
    }

    #[test]
    fn unpack_lparam_handles_negative_coords() {
        let lp: isize = ((-120i16 as u16) as isize) | (((-45i16 as u16) as isize) << 16);
        assert_eq!(unpack_lparam_xy(lp), (-120, -45));
        let lp_pos: isize = (1920isize) | (1080isize << 16);
        assert_eq!(unpack_lparam_xy(lp_pos), (1920, 1080));
    }

    #[test]
    fn caption_button_rects_layout() {
        let (min, max, close) = caption_button_rects(W);
        assert_eq!(min, (W - 138, 0, 46, CAPTION_HEIGHT));
        assert_eq!(max, (W - 92, 0, 46, CAPTION_HEIGHT));
        assert_eq!(close, (W - 46, 0, 46, CAPTION_HEIGHT));
    }
}
