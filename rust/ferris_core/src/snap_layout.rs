//! Windows 11 snap-zone geometry and edge-drag hit testing.
//!
//! Pure-Rust port of the snap layout geometry from `FerrisSnapOverlay.cs`.
//! Zero external crates (`std` only, edition 2021).

/// Maximum allowed DWM invisible drop-shadow inset per edge (matches `FerrisSnapOverlay.cs`).
pub const MAX_FRAME_INSET: i32 = 32;

/// Default outer padding (in pixels) applied to computed snap zone rects.
pub const DEFAULT_PADDING: i32 = 0;

/// Default edge-drag activation band (in pixels) for [`hit_test_edge_drag`].
pub const DEFAULT_EDGE_THRESHOLD: i32 = 16;

/// Axis-aligned integer screen rectangle `(x, y, width, height)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    /// Creates a new rectangle from origin and dimensions.
    #[inline]
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Right edge (`x + width`, saturating).
    #[inline]
    pub const fn right(self) -> i32 {
        self.x.saturating_add(self.width)
    }

    /// Bottom edge (`y + height`, saturating).
    #[inline]
    pub const fn bottom(self) -> i32 {
        self.y.saturating_add(self.height)
    }

    /// Returns `true` when width or height is non-positive.
    #[inline]
    pub const fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    /// Returns `true` if point `(px, py)` lies inside this rectangle (inclusive of edges).
    #[inline]
    pub const fn contains_inclusive(self, px: i32, py: i32) -> bool {
        !self.is_empty()
            && px >= self.x
            && px <= self.right()
            && py >= self.y
            && py <= self.bottom()
    }
}

/// Per-edge pixel insets (for invisible DWM shadow borders or asymmetric padding).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Insets {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Insets {
    /// Returns `true` when every inset is in `0..=MAX_FRAME_INSET`.
    #[inline]
    pub const fn is_valid_dwm_inset(self) -> bool {
        self.left >= 0
            && self.left <= MAX_FRAME_INSET
            && self.top >= 0
            && self.top <= MAX_FRAME_INSET
            && self.right >= 0
            && self.right <= MAX_FRAME_INSET
            && self.bottom >= 0
            && self.bottom <= MAX_FRAME_INSET
    }
}

/// Supported Windows 11 snap layout zones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SnapZone {
    Left,
    Right,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    LeftThird,
    MidThird,
    RightThird,
    Maximize,
}

impl SnapZone {
    /// All snap zones in stable display order.
    pub const ALL: [SnapZone; 10] = [
        SnapZone::Left,
        SnapZone::Right,
        SnapZone::TopLeft,
        SnapZone::TopRight,
        SnapZone::BottomLeft,
        SnapZone::BottomRight,
        SnapZone::LeftThird,
        SnapZone::MidThird,
        SnapZone::RightThird,
        SnapZone::Maximize,
    ];

    /// Human-readable label for overlay UI tooltips/status text.
    #[inline]
    pub const fn label(self) -> &'static str {
        match self {
            SnapZone::Left => "Left Half",
            SnapZone::Right => "Right Half",
            SnapZone::TopLeft => "Top Left",
            SnapZone::TopRight => "Top Right",
            SnapZone::BottomLeft => "Bottom Left",
            SnapZone::BottomRight => "Bottom Right",
            SnapZone::LeftThird => "Left Third",
            SnapZone::MidThird => "Middle Third",
            SnapZone::RightThird => "Right Third",
            SnapZone::Maximize => "Maximize",
        }
    }
}

/// Insets `rect` uniformly by `padding` pixels on all four sides.
///
/// Non-positive padding is a no-op. Resulting width/height are clamped to `>= 0`.
#[inline]
pub fn apply_padding(rect: Rect, padding: i32) -> Rect {
    if padding <= 0 || rect.is_empty() {
        return rect;
    }
    let double_pad = padding.saturating_mul(2);
    let width = rect.width.saturating_sub(double_pad).max(0);
    let height = rect.height.saturating_sub(double_pad).max(0);
    Rect {
        x: rect.x.saturating_add(padding),
        y: rect.y.saturating_add(padding),
        width,
        height,
    }
}

/// Expands `target` to compensate for invisible DWM drop-shadow borders so
/// visible window edges sit flush against the snap zone bounds.
///
/// If any inset is outside `0..=MAX_FRAME_INSET`, `target` is returned unchanged.
#[inline]
pub fn compensate_frame_inset(target: Rect, inset: Insets) -> Rect {
    if !inset.is_valid_dwm_inset() {
        return target;
    }
    Rect {
        x: target.x.saturating_sub(inset.left),
        y: target.y.saturating_sub(inset.top),
        width: target
            .width
            .saturating_add(inset.left)
            .saturating_add(inset.right),
        height: target
            .height
            .saturating_add(inset.top)
            .saturating_add(inset.bottom),
    }
}

/// Computes the target rectangle for `zone` inside `work_area` with uniform
/// `padding` pixels applied to every edge of the resulting zone.
///
/// Uses integer division matching `FerrisSnapOverlay.cs`, assigning remainder
/// pixels to the rightmost/bottommost zone so adjacent unpadded zones tile
/// `work_area` exactly with zero gaps and zero overlaps.
pub fn zone_rect(work_area: Rect, zone: SnapZone, padding: i32) -> Rect {
    if work_area.is_empty() {
        return Rect::default();
    }

    let total_w = work_area.width;
    let total_h = work_area.height;
    let half_w = total_w / 2;
    let half_h = total_h / 2;
    let third_w = total_w / 3;
    let two_thirds_w = third_w.saturating_mul(2);

    let raw = match zone {
        SnapZone::Left => Rect::new(work_area.x, work_area.y, half_w, total_h),
        SnapZone::Right => Rect::new(
            work_area.x.saturating_add(half_w),
            work_area.y,
            total_w - half_w,
            total_h,
        ),
        SnapZone::TopLeft => Rect::new(work_area.x, work_area.y, half_w, half_h),
        SnapZone::TopRight => Rect::new(
            work_area.x.saturating_add(half_w),
            work_area.y,
            total_w - half_w,
            half_h,
        ),
        SnapZone::BottomLeft => Rect::new(
            work_area.x,
            work_area.y.saturating_add(half_h),
            half_w,
            total_h - half_h,
        ),
        SnapZone::BottomRight => Rect::new(
            work_area.x.saturating_add(half_w),
            work_area.y.saturating_add(half_h),
            total_w - half_w,
            total_h - half_h,
        ),
        SnapZone::LeftThird => Rect::new(work_area.x, work_area.y, third_w, total_h),
        SnapZone::MidThird => Rect::new(
            work_area.x.saturating_add(third_w),
            work_area.y,
            third_w,
            total_h,
        ),
        SnapZone::RightThird => Rect::new(
            work_area.x.saturating_add(two_thirds_w),
            work_area.y,
            total_w - two_thirds_w,
            total_h,
        ),
        SnapZone::Maximize => work_area,
    };

    apply_padding(raw, padding)
}

/// Determines which [`SnapZone`] (if any) is targeted when dragging a window
/// edge/titlebar to screen coordinates `(cursor_x, cursor_y)` inside `work_area`.
///
/// Corners take priority over edges. The top center edge maps to
/// [`SnapZone::Maximize`], left/right edges map to halves, and the bottom
/// center edge returns `None`.
pub fn hit_test_edge_drag(
    work_area: Rect,
    cursor_x: i32,
    cursor_y: i32,
    threshold: i32,
) -> Option<SnapZone> {
    if threshold <= 0 || !work_area.contains_inclusive(cursor_x, cursor_y) {
        return None;
    }

    let left = work_area.x;
    let top = work_area.y;
    let right = work_area.right();
    let bottom = work_area.bottom();

    let near_left = cursor_x < left.saturating_add(threshold);
    let near_right = cursor_x >= right.saturating_sub(threshold);
    let near_top = cursor_y < top.saturating_add(threshold);
    let near_bottom = cursor_y >= bottom.saturating_sub(threshold);

    match (near_left, near_right, near_top, near_bottom) {
        (true, _, true, _) => Some(SnapZone::TopLeft),
        (_, true, true, _) => Some(SnapZone::TopRight),
        (true, _, _, true) => Some(SnapZone::BottomLeft),
        (_, true, _, true) => Some(SnapZone::BottomRight),
        (_, _, true, _) => Some(SnapZone::Maximize),
        (true, _, _, _) => Some(SnapZone::Left),
        (_, true, _, _) => Some(SnapZone::Right),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FHD: Rect = Rect::new(0, 0, 1920, 1080);

    #[test]
    fn halves_tile_work_area_exactly() {
        let left = zone_rect(FHD, SnapZone::Left, 0);
        let right = zone_rect(FHD, SnapZone::Right, 0);
        assert_eq!(left, Rect::new(0, 0, 960, 1080));
        assert_eq!(right, Rect::new(960, 0, 960, 1080));
        assert_eq!(left.right(), right.x);
        assert_eq!(left.width + right.width, FHD.width);
    }

    #[test]
    fn quarters_tile_work_area_with_odd_dimensions() {
        let wa = Rect::new(100, 40, 1921, 1039);
        let tl = zone_rect(wa, SnapZone::TopLeft, 0);
        let tr = zone_rect(wa, SnapZone::TopRight, 0);
        let bl = zone_rect(wa, SnapZone::BottomLeft, 0);
        let br = zone_rect(wa, SnapZone::BottomRight, 0);

        assert_eq!(tl, Rect::new(100, 40, 960, 519));
        assert_eq!(tr, Rect::new(1060, 40, 961, 519));
        assert_eq!(bl, Rect::new(100, 559, 960, 520));
        assert_eq!(br, Rect::new(1060, 559, 961, 520));

        assert_eq!(tl.right(), tr.x);
        assert_eq!(tl.bottom(), bl.y);
        assert_eq!(tr.bottom(), br.y);
        assert_eq!(bl.right(), br.x);
        assert_eq!(tr.right(), wa.right());
        assert_eq!(br.bottom(), wa.bottom());
    }

    #[test]
    fn thirds_tile_work_area_including_remainder() {
        let wa = Rect::new(0, 0, 1000, 800);
        let l = zone_rect(wa, SnapZone::LeftThird, 0);
        let m = zone_rect(wa, SnapZone::MidThird, 0);
        let r = zone_rect(wa, SnapZone::RightThird, 0);

        assert_eq!(l, Rect::new(0, 0, 333, 800));
        assert_eq!(m, Rect::new(333, 0, 333, 800));
        assert_eq!(r, Rect::new(666, 0, 334, 800));
        assert_eq!(l.right(), m.x);
        assert_eq!(m.right(), r.x);
        assert_eq!(r.right(), wa.right());
    }

    #[test]
    fn maximize_matches_work_area() {
        assert_eq!(zone_rect(FHD, SnapZone::Maximize, 0), FHD);
        assert_eq!(
            zone_rect(FHD, SnapZone::Maximize, 8),
            Rect::new(8, 8, 1904, 1064)
        );
    }

    #[test]
    fn padding_insets_zones_and_clamps_to_zero() {
        let padded = zone_rect(FHD, SnapZone::Left, 10);
        assert_eq!(padded, Rect::new(10, 10, 940, 1060));

        let unchanged = zone_rect(FHD, SnapZone::Left, -5);
        assert_eq!(unchanged, Rect::new(0, 0, 960, 1080));

        let collapsed = apply_padding(Rect::new(0, 0, 10, 10), 20);
        assert_eq!(collapsed, Rect::new(20, 20, 0, 0));
        assert!(collapsed.is_empty());
    }

    #[test]
    fn empty_work_area_returns_default_rect() {
        assert_eq!(zone_rect(Rect::new(0, 0, 0, 1080), SnapZone::Left, 4), Rect::default());
        assert_eq!(zone_rect(Rect::new(0, 0, 1920, -1), SnapZone::Maximize, 0), Rect::default());
    }

    #[test]
    fn hit_test_edge_drag_corners_edges_and_interior() {
        let t = 16;
        assert_eq!(hit_test_edge_drag(FHD, 0, 0, t), Some(SnapZone::TopLeft));
        assert_eq!(hit_test_edge_drag(FHD, 1919, 0, t), Some(SnapZone::TopRight));
        assert_eq!(hit_test_edge_drag(FHD, 0, 1079, t), Some(SnapZone::BottomLeft));
        assert_eq!(
            hit_test_edge_drag(FHD, 1919, 1079, t),
            Some(SnapZone::BottomRight)
        );
        assert_eq!(hit_test_edge_drag(FHD, 960, 0, t), Some(SnapZone::Maximize));
        assert_eq!(hit_test_edge_drag(FHD, 0, 540, t), Some(SnapZone::Left));
        assert_eq!(hit_test_edge_drag(FHD, 1919, 540, t), Some(SnapZone::Right));
        assert_eq!(hit_test_edge_drag(FHD, 1920, 540, t), Some(SnapZone::Right));
        assert_eq!(hit_test_edge_drag(FHD, 960, 540, t), None);
        assert_eq!(hit_test_edge_drag(FHD, 960, 1079, t), None);
    }

    #[test]
    fn hit_test_edge_drag_out_of_bounds_and_invalid_threshold() {
        assert_eq!(hit_test_edge_drag(FHD, -1, 540, 16), None);
        assert_eq!(hit_test_edge_drag(FHD, 1921, 540, 16), None);
        assert_eq!(hit_test_edge_drag(FHD, 960, -1, 16), None);
        assert_eq!(hit_test_edge_drag(FHD, 960, 1081, 16), None);
        assert_eq!(hit_test_edge_drag(FHD, 0, 0, 0), None);
        assert_eq!(hit_test_edge_drag(FHD, 0, 0, -4), None);
    }

    #[test]
    fn hit_test_edge_drag_negative_monitor_coords() {
        let secondary = Rect::new(-1920, 0, 1920, 1080);
        assert_eq!(
            hit_test_edge_drag(secondary, -1920, 0, 16),
            Some(SnapZone::TopLeft)
        );
        assert_eq!(
            hit_test_edge_drag(secondary, -1, 540, 16),
            Some(SnapZone::Right)
        );
        assert_eq!(
            hit_test_edge_drag(secondary, -960, 540, 16),
            None
        );
    }

    #[test]
    fn compensate_frame_inset_applies_valid_and_rejects_invalid() {
        let target = Rect::new(0, 0, 960, 1080);
        let valid = Insets {
            left: 7,
            top: 0,
            right: 7,
            bottom: 7,
        };
        assert_eq!(
            compensate_frame_inset(target, valid),
            Rect::new(-7, 0, 974, 1087)
        );

        let too_large = Insets {
            left: MAX_FRAME_INSET + 1,
            top: 0,
            right: 0,
            bottom: 0,
        };
        assert_eq!(compensate_frame_inset(target, too_large), target);

        let negative = Insets {
            left: -1,
            top: 0,
            right: 0,
            bottom: 0,
        };
        assert_eq!(compensate_frame_inset(target, negative), target);
    }

    #[test]
    fn all_zones_have_non_empty_labels() {
        assert_eq!(SnapZone::ALL.len(), 10);
        for zone in SnapZone::ALL {
            assert!(!zone.label().is_empty());
        }
    }
}
