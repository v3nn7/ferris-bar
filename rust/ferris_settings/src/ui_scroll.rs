//! Sleek Windows 11 rounded overlay scrollbar state machine for `ferris-settings.exe`.
//!
//! Zero external crates (`std` only, Rust edition 2021). Designed to drop cleanly
//! into the existing Win32 GDI `i32` coordinate system used in `main.rs`.

/// Minimum rendered thumb height in pixels so long pages remain easy to grab.
pub const MIN_THUMB_PX: i32 = 32;

/// Resting thumb width in pixels.
pub const THUMB_WIDTH_REST_PX: i32 = 6;

/// Expanded thumb width in pixels while hovered or dragging.
pub const THUMB_WIDTH_HOVER_PX: i32 = 9;

/// Default right inset from the window's content edge in pixels.
pub const RIGHT_MARGIN_PX: i32 = 4;

/// Standard Win32 `WHEEL_DELTA` value for one mouse-wheel detent.
pub const WHEEL_DELTA: i32 = 120;

/// Default scroll distance in pixels for one mouse-wheel detent.
pub const DEFAULT_WHEEL_STEP_PX: i32 = 48;

/// Axis-aligned pixel rectangle for the rendered scrollbar thumb.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThumbRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl ThumbRect {
    #[inline]
    pub const fn width(&self) -> i32 {
        self.right - self.left
    }

    #[inline]
    pub const fn height(&self) -> i32 {
        self.bottom - self.top
    }

    /// Pill corner radius matching the Win11 rounded scrollbar appearance.
    #[inline]
    pub fn corner_radius(&self) -> i32 {
        (self.width().min(self.height()) / 2).max(1)
    }

    /// Inclusive-top/left, exclusive-bottom/right hit test matching Win32 `PtInRect`.
    #[inline]
    pub const fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

/// Geometry describing the scrollable viewport and vertical scrollbar track.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackMetrics {
    pub right_edge: i32,
    pub top: i32,
    pub bottom: i32,
    pub viewport_h: i32,
    pub content_h: i32,
    pub right_margin: i32,
}

impl TrackMetrics {
    #[inline]
    pub const fn new(
        right_edge: i32,
        top: i32,
        bottom: i32,
        viewport_h: i32,
        content_h: i32,
    ) -> Self {
        Self {
            right_edge,
            top,
            bottom,
            viewport_h,
            content_h,
            right_margin: RIGHT_MARGIN_PX,
        }
    }

    #[inline]
    pub fn height(&self) -> i32 {
        (self.bottom - self.top).max(0)
    }

    #[inline]
    pub fn max_scroll(&self) -> i32 {
        (self.content_h - self.viewport_h).max(0)
    }
}

/// Pure state machine for vertical scrollbar position, hover, drag, and auto-hide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollState {
    pub scroll_y: i32,
    pub max_scroll: i32,
    pub hovered: bool,
    pub dragging: bool,
    drag_grab_offset_y: i32,
    drag_track_top: i32,
    drag_track_h: i32,
    drag_thumb_h: i32,
    auto_hide_ticks: u32,
    visible_ttl_ticks: u32,
}

impl Default for ScrollState {
    fn default() -> Self {
        Self::new()
    }
}

impl ScrollState {
    /// Creates a new scrollbar state at offset 0 with auto-hide disabled.
    #[inline]
    pub const fn new() -> Self {
        Self {
            scroll_y: 0,
            max_scroll: 0,
            hovered: false,
            dragging: false,
            drag_grab_offset_y: 0,
            drag_track_top: 0,
            drag_track_h: 0,
            drag_thumb_h: 0,
            auto_hide_ticks: 0,
            visible_ttl_ticks: 0,
        }
    }

    /// Enables idle auto-hide after `ttl_ticks` without scroll, hover, or drag activity.
    ///
    /// Passing `0` disables idle auto-hide (the thumb still hides automatically when
    /// the page fits inside the viewport).
    #[inline]
    pub const fn with_auto_hide_ticks(mut self, ttl_ticks: u32) -> Self {
        self.visible_ttl_ticks = ttl_ticks;
        self.auto_hide_ticks = 0;
        self
    }

    /// Updates `max_scroll` from viewport and content heights, then clamps `scroll_y`.
    pub fn set_content(&mut self, viewport_h: i32, content_h: i32) {
        self.max_scroll = (content_h - viewport_h).max(0);
        self.clamp();
        if self.max_scroll == 0 {
            self.hovered = false;
            self.dragging = false;
            self.auto_hide_ticks = 0;
        }
    }

    /// Clamps `max_scroll >= 0` and `0 <= scroll_y <= max_scroll`.
    pub fn clamp(&mut self) {
        if self.max_scroll < 0 {
            self.max_scroll = 0;
        }
        self.scroll_y = self.scroll_y.clamp(0, self.max_scroll);
    }

    /// Returns `true` when content overflows the viewport.
    #[inline]
    pub const fn is_scrollable(&self) -> bool {
        self.max_scroll > 0
    }

    /// Returns `true` when the scrollbar thumb should currently be drawn.
    #[inline]
    pub const fn is_visible(&self) -> bool {
        if self.max_scroll <= 0 {
            return false;
        }
        if self.visible_ttl_ticks == 0 {
            return true;
        }
        self.hovered || self.dragging || self.auto_hide_ticks > 0
    }

    /// Auto-hide predicate: `true` when the scrollbar should be hidden.
    #[inline]
    pub const fn should_auto_hide(&self) -> bool {
        !self.is_visible()
    }

    /// Refreshes the idle auto-hide countdown when scrollable.
    #[inline]
    pub fn poke_activity(&mut self) {
        if self.visible_ttl_ticks > 0 && self.max_scroll > 0 {
            self.auto_hide_ticks = self.visible_ttl_ticks;
        }
    }

    /// Advances the auto-hide countdown by `elapsed` ticks.
    ///
    /// Returns `true` if the thumb transitioned from visible to hidden.
    pub fn tick(&mut self, elapsed: u32) -> bool {
        if self.visible_ttl_ticks == 0 || self.max_scroll <= 0 || self.hovered || self.dragging {
            return false;
        }
        let was_visible = self.is_visible();
        self.auto_hide_ticks = self.auto_hide_ticks.saturating_sub(elapsed);
        was_visible && !self.is_visible()
    }

    /// Current rendered thumb width (`6px` rest, `9px` hovered or dragging).
    #[inline]
    pub const fn thumb_width(&self) -> i32 {
        if self.hovered || self.dragging {
            THUMB_WIDTH_HOVER_PX
        } else {
            THUMB_WIDTH_REST_PX
        }
    }

    /// Applies a Win32 mouse-wheel delta (`+120` scrolls up, `-120` scrolls down).
    ///
    /// Supports both discrete detents and fractional precision-touchpad deltas.
    /// Returns `true` if `scroll_y` changed.
    pub fn wheel(&mut self, delta: i32, step_px: i32) -> bool {
        self.clamp();
        if self.max_scroll == 0 || delta == 0 || step_px == 0 {
            return false;
        }
        let prev = self.scroll_y;
        let offset = -((delta as f64 / WHEEL_DELTA as f64) * step_px as f64).round() as i32;
        self.scroll_y = self.scroll_y.saturating_add(offset);
        self.clamp();
        self.poke_activity();
        self.scroll_y != prev
    }

    /// Updates hover state directly, returning `true` if it changed.
    pub fn set_hovered(&mut self, hovered: bool) -> bool {
        let next = hovered && self.is_scrollable();
        if self.hovered == next {
            return false;
        }
        self.hovered = next;
        if next {
            self.poke_activity();
        }
        true
    }

    /// Updates hover state from a pointer position against the track's hit target.
    pub fn update_hover(&mut self, pointer_x: i32, pointer_y: i32, track: TrackMetrics) -> bool {
        if self.dragging {
            return false;
        }
        let hit = self
            .hit_rect(track)
            .map_or(false, |r| r.contains(pointer_x, pointer_y));
        self.set_hovered(hit)
    }

    /// Computes the thumb rectangle to render for `track`, or `None` when hidden.
    pub fn thumb_rect(&self, track: TrackMetrics) -> Option<ThumbRect> {
        let max_scroll = track.max_scroll();
        let track_h = track.height();
        if max_scroll <= 0 || track_h <= 0 {
            return None;
        }
        if self.visible_ttl_ticks > 0 && !(self.hovered || self.dragging || self.auto_hide_ticks > 0)
        {
            return None;
        }
        Some(self.compute_rect(track, max_scroll, track_h, self.thumb_width()))
    }

    /// Begins a thumb drag if `(pointer_x, pointer_y)` hits the thumb's grab target.
    pub fn begin_drag(&mut self, pointer_x: i32, pointer_y: i32, track: TrackMetrics) -> bool {
        self.set_content(track.viewport_h, track.content_h);
        if !self.is_scrollable() {
            return false;
        }
        let Some(hit) = self.hit_rect(track) else {
            return false;
        };
        if !hit.contains(pointer_x, pointer_y) {
            return false;
        }
        self.dragging = true;
        self.hovered = true;
        self.drag_grab_offset_y = pointer_y - hit.top;
        self.drag_track_top = track.top;
        self.drag_track_h = track.height();
        self.drag_thumb_h = hit.height();
        self.poke_activity();
        true
    }

    /// Updates `scroll_y` while dragging based on the current pointer Y coordinate.
    ///
    /// Returns `true` if `scroll_y` changed.
    pub fn update_drag(&mut self, pointer_y: i32) -> bool {
        if !self.dragging {
            return false;
        }
        self.clamp();
        let prev = self.scroll_y;
        let travel = (self.drag_track_h - self.drag_thumb_h).max(0);
        if travel == 0 || self.max_scroll == 0 {
            self.scroll_y = 0;
            return self.scroll_y != prev;
        }
        let min_top = self.drag_track_top;
        let max_top = self.drag_track_top + travel;
        let thumb_top = (pointer_y - self.drag_grab_offset_y).clamp(min_top, max_top);
        let frac = (thumb_top - min_top) as f64 / travel as f64;
        self.scroll_y = (frac * self.max_scroll as f64).round() as i32;
        self.clamp();
        self.poke_activity();
        self.scroll_y != prev
    }

    /// Ends an active drag. Returns `true` if a drag was active.
    pub fn end_drag(&mut self) -> bool {
        if !self.dragging {
            return false;
        }
        self.dragging = false;
        self.poke_activity();
        true
    }

    /// Resets scroll offset and interaction flags (e.g. when switching settings pages).
    pub fn reset(&mut self) {
        self.scroll_y = 0;
        self.hovered = false;
        self.dragging = false;
        self.drag_grab_offset_y = 0;
        self.drag_track_top = 0;
        self.drag_track_h = 0;
        self.drag_thumb_h = 0;
        self.auto_hide_ticks = 0;
    }

    /// Computes the thumb hit box using the wider hover width so grabbing is effortless.
    fn hit_rect(&self, track: TrackMetrics) -> Option<ThumbRect> {
        let max_scroll = track.max_scroll();
        let track_h = track.height();
        if max_scroll <= 0 || track_h <= 0 {
            return None;
        }
        Some(self.compute_rect(track, max_scroll, track_h, THUMB_WIDTH_HOVER_PX))
    }

    fn compute_rect(
        &self,
        track: TrackMetrics,
        max_scroll: i32,
        track_h: i32,
        width: i32,
    ) -> ThumbRect {
        let viewport_h = track.viewport_h.max(1) as f64;
        let content_h = track.content_h.max(1) as f64;
        let ratio = (viewport_h / content_h).clamp(0.0, 1.0);
        let thumb_h = ((track_h as f64 * ratio).round() as i32)
            .max(MIN_THUMB_PX)
            .min(track_h);
        let travel = (track_h - thumb_h).max(0);
        let clamped_y = self.scroll_y.clamp(0, max_scroll);
        let top = if travel == 0 {
            track.top
        } else {
            track.top + ((clamped_y as f64 / max_scroll as f64) * travel as f64).round() as i32
        };
        let right = track.right_edge - track.right_margin;
        ThumbRect {
            left: right - width,
            top,
            right,
            bottom: top + thumb_h,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_track(viewport_h: i32, content_h: i32) -> TrackMetrics {
        TrackMetrics::new(900, 80, 580, viewport_h, content_h)
    }

    #[test]
    fn auto_hides_when_content_fits_viewport() {
        let mut s = ScrollState::new();
        let track = sample_track(500, 420);
        s.set_content(track.viewport_h, track.content_h);

        assert!(!s.is_scrollable());
        assert!(!s.is_visible());
        assert!(s.should_auto_hide());
        assert_eq!(s.thumb_rect(track), None);
        assert!(!s.wheel(-WHEEL_DELTA, DEFAULT_WHEEL_STEP_PX));
        assert!(!s.begin_drag(892, 120, track));
    }

    #[test]
    fn clamp_bounds_scroll_offset() {
        let mut s = ScrollState::new();
        s.set_content(400, 1000);
        assert_eq!(s.max_scroll, 600);

        s.scroll_y = -150;
        s.clamp();
        assert_eq!(s.scroll_y, 0);

        s.scroll_y = 9999;
        s.clamp();
        assert_eq!(s.scroll_y, 600);

        s.set_content(1200, 1000);
        assert_eq!(s.max_scroll, 0);
        assert_eq!(s.scroll_y, 0);
    }

    #[test]
    fn wheel_scrolls_and_clamps() {
        let mut s = ScrollState::new();
        s.set_content(400, 600);

        // Negative delta scrolls down.
        assert!(s.wheel(-WHEEL_DELTA, 50));
        assert_eq!(s.scroll_y, 50);

        // Precision half-detent scrolls proportionally.
        assert!(s.wheel(-(WHEEL_DELTA / 2), 50));
        assert_eq!(s.scroll_y, 75);

        // Large scroll down clamps at max_scroll.
        assert!(s.wheel(-WHEEL_DELTA * 10, 50));
        assert_eq!(s.scroll_y, 200);
        assert!(!s.wheel(-WHEEL_DELTA, 50));

        // Positive delta scrolls back up and clamps at 0.
        assert!(s.wheel(WHEEL_DELTA * 10, 50));
        assert_eq!(s.scroll_y, 0);
        assert!(!s.wheel(WHEEL_DELTA, 50));
    }

    #[test]
    fn thumb_width_expands_on_hover_and_drag() {
        let mut s = ScrollState::new();
        let track = sample_track(500, 1500);
        s.set_content(track.viewport_h, track.content_h);

        let rest = s.thumb_rect(track).expect("thumb should be visible");
        assert_eq!(rest.width(), THUMB_WIDTH_REST_PX);
        assert_eq!(rest.corner_radius(), THUMB_WIDTH_REST_PX / 2);

        assert!(s.set_hovered(true));
        let hover = s.thumb_rect(track).expect("thumb should remain visible");
        assert_eq!(hover.width(), THUMB_WIDTH_HOVER_PX);
        assert_eq!(hover.right, rest.right);
        assert_eq!(hover.corner_radius(), THUMB_WIDTH_HOVER_PX / 2);

        assert!(s.begin_drag(hover.left + 2, hover.top + 10, track));
        assert!(!s.update_hover(0, 0, track));
        assert!(s.dragging);
        assert_eq!(s.thumb_width(), THUMB_WIDTH_HOVER_PX);

        assert!(s.end_drag());
        assert!(!s.dragging);
    }

    #[test]
    fn min_thumb_height_enforced_for_very_tall_pages() {
        let mut s = ScrollState::new();
        // Extreme content height: 200px viewport vs 50,000px content.
        let track = TrackMetrics::new(900, 100, 300, 200, 50_000);
        s.set_content(track.viewport_h, track.content_h);

        let thumb = s.thumb_rect(track).expect("thumb should be visible");
        assert_eq!(thumb.height(), MIN_THUMB_PX);
        assert_eq!(thumb.top, track.top);

        s.scroll_y = s.max_scroll;
        let bottom_thumb = s.thumb_rect(track).expect("thumb should be visible");
        assert_eq!(bottom_thumb.height(), MIN_THUMB_PX);
        assert_eq!(bottom_thumb.bottom, track.bottom);
    }

    #[test]
    fn drag_tracks_pointer_and_clamps_to_track() {
        let mut s = ScrollState::new();
        let track = sample_track(500, 1500); // max_scroll = 1000, track_h = 500
        s.set_content(track.viewport_h, track.content_h);

        let thumb = s.thumb_rect(track).expect("thumb visible");
        assert_eq!(thumb.height(), 167); // round(500 * 500 / 1500)

        // Miss outside thumb does not start drag.
        assert!(!s.begin_drag(400, 200, track));

        // Grab thumb near its top (+10px).
        let grab_y = thumb.top + 10;
        assert!(s.begin_drag(thumb.right - 2, grab_y, track));

        // Drag halfway down available travel.
        let travel = track.height() - thumb.height();
        assert!(s.update_drag(grab_y + travel / 2));
        assert!((s.scroll_y - 500).abs() <= 2);

        // Drag far past the bottom clamps at max_scroll.
        assert!(s.update_drag(track.bottom + 500));
        assert_eq!(s.scroll_y, 1000);

        // Drag far above the top clamps at 0.
        assert!(s.update_drag(track.top - 500));
        assert_eq!(s.scroll_y, 0);

        assert!(s.end_drag());
        assert!(!s.update_drag(300));
    }

    #[test]
    fn idle_auto_hide_ticks_down_and_wakes_on_interaction() {
        let mut s = ScrollState::new().with_auto_hide_ticks(10);
        let track = sample_track(400, 1200);
        s.set_content(track.viewport_h, track.content_h);

        assert!(s.should_auto_hide());
        assert_eq!(s.thumb_rect(track), None);

        // Scrolling reveals thumb and refreshes TTL.
        assert!(s.wheel(-WHEEL_DELTA, 40));
        assert!(s.is_visible());
        assert!(s.thumb_rect(track).is_some());

        // Partial tick keeps it visible; reaching 0 hides it.
        assert!(!s.tick(6));
        assert!(s.is_visible());
        assert!(s.tick(4));
        assert!(s.should_auto_hide());
        assert_eq!(s.thumb_rect(track), None);

        // Hover keeps thumb visible even when ticking.
        assert!(s.set_hovered(true));
        assert!(!s.tick(50));
        assert!(s.is_visible());

        // Leaving hover allows countdown to expire.
        assert!(s.set_hovered(false));
        assert!(s.tick(10));
        assert!(s.should_auto_hide());
    }

    #[test]
    fn reset_clears_offset_and_interaction_state() {
        let mut s = ScrollState::new().with_auto_hide_ticks(10);
        let track = sample_track(400, 1000);
        s.set_content(track.viewport_h, track.content_h);
        s.wheel(-WHEEL_DELTA * 2, 50);
        let thumb = s.thumb_rect(track).expect("thumb visible");
        assert!(s.begin_drag(thumb.right - 2, thumb.top + 5, track));

        s.reset();
        assert_eq!(s.scroll_y, 0);
        assert!(!s.hovered);
        assert!(!s.dragging);
        assert!(s.should_auto_hide());
    }
}
