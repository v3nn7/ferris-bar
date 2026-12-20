//! Win11 Fluent overlay scrollbar state machine (pure Rust, zero external crates).
//!
//! Edition 2021. Provides hover/drag/thumb hit-testing, smooth auto-hide alpha,
//! smooth pill width morphing (`6px` rest -> `10px` hover/drag), minimum `28px`
//! thumb clamping, and `wheel_delta_to_px` conversion for `WM_MOUSEWHEEL`.

/// Pill width in logical pixels at rest.
pub const REST_PILL_WIDTH: i32 = 6;

/// Pill width in logical pixels when hovered or dragging.
pub const HOVER_PILL_WIDTH: i32 = 10;

/// Minimum thumb height in logical pixels so small thumbs remain grabbable.
pub const MIN_THUMB_HEIGHT: i32 = 28;

/// Width of the pointer hit zone along the trailing edge of the viewport.
pub const TRACK_HIT_WIDTH: i32 = 16;

/// Trailing inset from the viewport right edge to the pill right edge.
pub const EDGE_MARGIN: i32 = 2;

/// Default number of lines scrolled per standard wheel notch (`120`).
pub const DEFAULT_WHEEL_LINES: f32 = 3.0;

/// Default line height in pixels (matches Explorer row height).
pub const DEFAULT_LINE_PX: f32 = 34.0;

/// Standard Windows `WHEEL_DELTA` value for one mouse wheel detent.
pub const WHEEL_DELTA_NOTCH: i32 = 120;

/// Delay in seconds before an idle scrollbar begins fading out.
pub const AUTO_HIDE_DELAY_SECS: f32 = 1.2;

/// Fade-in rate (alpha units per second approximation factor).
pub const FADE_IN_SPEED: f32 = 12.0;

/// Fade-out rate (alpha units per second approximation factor).
pub const FADE_OUT_SPEED: f32 = 3.2;

/// Pill width transition rate (normalized units per second approximation factor).
pub const WIDTH_MORPH_SPEED: f32 = 14.0;

/// Axis-aligned rectangle in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl ScrollRect {
    /// Creates a new rectangle.
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    /// Returns the exclusive right edge (`x + w`).
    pub const fn right(self) -> i32 {
        self.x + self.w
    }

    /// Returns the exclusive bottom edge (`y + h`).
    pub const fn bottom(self) -> i32 {
        self.y + self.h
    }

    /// Returns `true` if `(px, py)` falls inside `[x, x+w) x [y, y+h)`.
    pub const fn contains(self, px: i32, py: i32) -> bool {
        self.w > 0
            && self.h > 0
            && px >= self.x
            && px < self.x + self.w
            && py >= self.y
            && py < self.y + self.h
    }
}

/// Result of hit-testing a pointer position against the scrollbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollbarHit {
    None,
    Track,
    Thumb,
}

/// Computed scrollbar geometry for rendering and hit-testing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackMetrics {
    pub track: ScrollRect,
    pub thumb: ScrollRect,
    pub pill_width: i32,
    pub max_scroll: i32,
}

/// Converts a Win32 `WM_MOUSEWHEEL` signed delta into a vertical scroll offset
/// delta in pixels.
///
/// Positive `wheel_delta` (scrolling the wheel *up* / away from the user) returns
/// a negative pixel offset delta so `scroll_offset` moves toward `0`. Negative
/// `wheel_delta` (scrolling *down*) returns a positive pixel offset delta.
///
/// Non-positive `lines_per_notch` or `line_height_px` yields `0.0`.
pub fn wheel_delta_to_px(wheel_delta: i32, lines_per_notch: f32, line_height_px: f32) -> f32 {
    if wheel_delta == 0 || lines_per_notch <= 0.0 || line_height_px <= 0.0 {
        return 0.0;
    }
    let notches = wheel_delta as f32 / WHEEL_DELTA_NOTCH as f32;
    let delta = -notches * lines_per_notch * line_height_px;
    if delta == 0.0 {
        0.0
    } else {
        delta
    }
}

/// State machine for a sleek Win11 custom overlay scrollbar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScrollbarState {
    scroll_offset: f32,
    content_height: i32,
    viewport_height: i32,
    hovered_track: bool,
    hovered_thumb: bool,
    dragging: bool,
    drag_anchor_y: i32,
    drag_start_offset: f32,
    alpha: f32,
    width_t: f32,
    idle_timer: f32,
    auto_hide_delay: f32,
}

impl Default for ScrollbarState {
    fn default() -> Self {
        Self::new()
    }
}

impl ScrollbarState {
    /// Creates a new hidden scrollbar state at offset `0`.
    pub fn new() -> Self {
        Self {
            scroll_offset: 0.0,
            content_height: 0,
            viewport_height: 0,
            hovered_track: false,
            hovered_thumb: false,
            dragging: false,
            drag_anchor_y: 0,
            drag_start_offset: 0.0,
            alpha: 0.0,
            width_t: 0.0,
            idle_timer: AUTO_HIDE_DELAY_SECS,
            auto_hide_delay: AUTO_HIDE_DELAY_SECS,
        }
    }

    /// Sets the delay in seconds before an idle scrollbar fades out.
    pub fn set_auto_hide_delay(&mut self, delay_secs: f32) {
        self.auto_hide_delay = delay_secs.max(0.0);
    }

    /// Updates content and viewport heights, clamping the scroll offset.
    ///
    /// If content no longer overflows the viewport, hover/drag state and
    /// opacity are cleanly reset.
    pub fn set_metrics(&mut self, content_height: i32, viewport_height: i32) {
        self.content_height = content_height.max(0);
        self.viewport_height = viewport_height.max(0);
        let max = self.max_scroll() as f32;
        if self.scroll_offset > max {
            self.scroll_offset = max;
        } else if self.scroll_offset < 0.0 {
            self.scroll_offset = 0.0;
        }
        if !self.is_scrollable() {
            self.hovered_track = false;
            self.hovered_thumb = false;
            self.dragging = false;
            self.alpha = 0.0;
            self.width_t = 0.0;
            self.idle_timer = self.auto_hide_delay;
        }
    }

    /// Maximum valid scroll offset in logical pixels (`>= 0`).
    pub fn max_scroll(&self) -> i32 {
        (self.content_height - self.viewport_height).max(0)
    }

    /// Returns `true` when content overflows the viewport.
    pub fn is_scrollable(&self) -> bool {
        self.content_height > self.viewport_height && self.viewport_height > 0
    }

    /// Current floating-point scroll offset in logical pixels.
    pub fn scroll_offset(&self) -> f32 {
        self.scroll_offset
    }

    /// Current scroll offset rounded to the nearest pixel.
    pub fn scroll_offset_px(&self) -> i32 {
        self.scroll_offset.round() as i32
    }

    /// Sets the scroll offset, clamping to `[0, max_scroll]`.
    ///
    /// Wakes the auto-hide timer when the offset changes and returns `true`
    /// if the offset actually moved.
    pub fn set_scroll_offset(&mut self, offset: f32) -> bool {
        let max = self.max_scroll() as f32;
        let clamped = if offset.is_finite() {
            offset.clamp(0.0, max)
        } else {
            0.0
        };
        let changed = (clamped - self.scroll_offset).abs() > 0.01;
        if changed {
            self.scroll_offset = clamped;
            if self.is_scrollable() {
                self.notify_activity();
            }
        }
        changed
    }

    /// Marks user activity so the scrollbar stays visible / fades in.
    pub fn notify_activity(&mut self) {
        self.idle_timer = 0.0;
    }

    /// Returns `true` if the pointer is over the scrollbar track or thumb.
    pub fn is_hovered(&self) -> bool {
        self.hovered_track || self.hovered_thumb
    }

    /// Returns `true` if the pointer is directly over the thumb.
    pub fn is_thumb_hovered(&self) -> bool {
        self.hovered_thumb
    }

    /// Returns `true` while dragging the thumb.
    pub fn is_dragging(&self) -> bool {
        self.dragging
    }

    /// Current auto-hide opacity in `[0.0, 1.0]`.
    pub fn alpha(&self) -> f32 {
        self.alpha
    }

    /// Current auto-hide opacity mapped to `0..=255`.
    pub fn alpha_u8(&self) -> u8 {
        (self.alpha.clamp(0.0, 1.0) * 255.0).round() as u8
    }

    /// Current interpolated pill width in `[6.0, 10.0]` logical pixels.
    pub fn pill_width(&self) -> f32 {
        let rest = REST_PILL_WIDTH as f32;
        let hover = HOVER_PILL_WIDTH as f32;
        rest + (hover - rest) * self.width_t.clamp(0.0, 1.0)
    }

    /// Current pill width rounded to an integer pixel in `6..=10`.
    pub fn pill_width_px(&self) -> i32 {
        self.pill_width().round() as i32
    }

    /// Returns `true` if the scrollbar still needs timer ticks for fading,
    /// width morphing, or auto-hide countdown.
    pub fn needs_redraw(&self) -> bool {
        if !self.is_scrollable() {
            return false;
        }
        let target_alpha = self.target_alpha();
        let target_width = self.target_width_t();
        (self.alpha - target_alpha).abs() > 0.004
            || (self.width_t - target_width).abs() > 0.004
            || (!self.is_hovered() && !self.dragging && self.idle_timer < self.auto_hide_delay)
    }

    /// Applies a `WM_MOUSEWHEEL` delta and returns `true` if offset changed.
    pub fn on_wheel(&mut self, wheel_delta: i32, lines_per_notch: f32, line_height_px: f32) -> bool {
        if !self.is_scrollable() {
            return false;
        }
        let delta = wheel_delta_to_px(wheel_delta, lines_per_notch, line_height_px);
        if delta == 0.0 {
            return false;
        }
        self.notify_activity();
        self.set_scroll_offset(self.scroll_offset + delta)
    }

    /// Returns the interactive hit-zone rectangle along the trailing edge.
    pub fn track_rect(&self, viewport: ScrollRect) -> ScrollRect {
        let w = TRACK_HIT_WIDTH.min(viewport.w.max(0));
        let x = viewport.right() - w;
        ScrollRect::new(x, viewport.y, w, viewport.h.max(0))
    }

    /// Computes the pill thumb rectangle for `viewport`, or `None` if not scrollable.
    pub fn thumb_rect(&self, viewport: ScrollRect) -> Option<ScrollRect> {
        if !self.is_scrollable() || viewport.h <= 0 || viewport.w <= 0 {
            return None;
        }
        let track_h = viewport.h;
        let max_scroll = self.max_scroll() as f32;
        let ratio = (self.viewport_height as f32 / self.content_height as f32).clamp(0.0, 1.0);
        let raw_h = (track_h as f32 * ratio).round() as i32;
        let thumb_h = raw_h.max(MIN_THUMB_HEIGHT).min(track_h);

        let travel = (track_h - thumb_h).max(0);
        let progress = if max_scroll > 0.0 {
            (self.scroll_offset / max_scroll).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let thumb_y = viewport.y + (travel as f32 * progress).round() as i32;
        let pill_w = self.pill_width_px().min(viewport.w);
        let thumb_x = (viewport.right() - EDGE_MARGIN - pill_w).max(viewport.x);

        Some(ScrollRect::new(thumb_x, thumb_y, pill_w, thumb_h))
    }

    /// Computes combined track and thumb geometry, or `None` if not scrollable.
    pub fn metrics(&self, viewport: ScrollRect) -> Option<TrackMetrics> {
        let thumb = self.thumb_rect(viewport)?;
        Some(TrackMetrics {
            track: self.track_rect(viewport),
            thumb,
            pill_width: thumb.w,
            max_scroll: self.max_scroll(),
        })
    }

    /// Hit-tests `(px, py)` against the scrollbar thumb and track.
    ///
    /// The thumb hit zone expands horizontally to the full track hit zone across
    /// the thumb's vertical span so grabbing a `6px` pill is effortless.
    pub fn hit_test(&self, viewport: ScrollRect, px: i32, py: i32) -> ScrollbarHit {
        let Some(thumb) = self.thumb_rect(viewport) else {
            return ScrollbarHit::None;
        };
        let track = self.track_rect(viewport);
        if !track.contains(px, py) {
            return ScrollbarHit::None;
        }
        if py >= thumb.y && py < thumb.bottom() {
            ScrollbarHit::Thumb
        } else {
            ScrollbarHit::Track
        }
    }

    /// Updates hover state or drags the thumb when the pointer moves.
    ///
    /// Returns `true` if hover flags or scroll offset changed.
    pub fn on_pointer_move(&mut self, viewport: ScrollRect, px: i32, py: i32) -> bool {
        if !self.is_scrollable() {
            return false;
        }
        if self.dragging {
            let Some(thumb) = self.thumb_rect(viewport) else {
                return false;
            };
            let travel = (viewport.h - thumb.h).max(0);
            if travel <= 0 {
                return false;
            }
            let dy = py - self.drag_anchor_y;
            let max_scroll = self.max_scroll() as f32;
            let new_offset = self.drag_start_offset + (dy as f32 / travel as f32) * max_scroll;
            self.notify_activity();
            return self.set_scroll_offset(new_offset);
        }

        let prev_track = self.hovered_track;
        let prev_thumb = self.hovered_thumb;
        match self.hit_test(viewport, px, py) {
            ScrollbarHit::Thumb => {
                self.hovered_track = true;
                self.hovered_thumb = true;
                self.notify_activity();
            }
            ScrollbarHit::Track => {
                self.hovered_track = true;
                self.hovered_thumb = false;
                self.notify_activity();
            }
            ScrollbarHit::None => {
                self.hovered_track = false;
                self.hovered_thumb = false;
            }
        }
        prev_track != self.hovered_track || prev_thumb != self.hovered_thumb
    }

    /// Handles pointer press inside the scrollbar area.
    ///
    /// Pressing the thumb begins a drag; pressing the track jumps by one
    /// viewport height toward the pointer. Returns `true` if consumed.
    pub fn on_pointer_down(&mut self, viewport: ScrollRect, px: i32, py: i32) -> bool {
        if !self.is_scrollable() {
            return false;
        }
        match self.hit_test(viewport, px, py) {
            ScrollbarHit::Thumb => {
                self.dragging = true;
                self.hovered_track = true;
                self.hovered_thumb = true;
                self.drag_anchor_y = py;
                self.drag_start_offset = self.scroll_offset;
                self.notify_activity();
                true
            }
            ScrollbarHit::Track => {
                let Some(thumb) = self.thumb_rect(viewport) else {
                    return false;
                };
                let page = (self.viewport_height as f32 * 0.9).max(1.0);
                let delta = if py < thumb.y { -page } else { page };
                self.hovered_track = true;
                self.notify_activity();
                self.set_scroll_offset(self.scroll_offset + delta);
                true
            }
            ScrollbarHit::None => false,
        }
    }

    /// Releases any active thumb drag. Returns `true` if a drag was ended.
    pub fn on_pointer_up(&mut self) -> bool {
        if self.dragging {
            self.dragging = false;
            self.notify_activity();
            true
        } else {
            false
        }
    }

    /// Clears hover state when the pointer leaves the viewport.
    pub fn on_pointer_leave(&mut self) {
        if !self.dragging {
            self.hovered_track = false;
            self.hovered_thumb = false;
        }
    }

    /// Advances smooth auto-hide alpha and pill width morphing by `dt_secs`.
    ///
    /// Returns `true` if visual state changed and a repaint is warranted.
    pub fn tick(&mut self, dt_secs: f32) -> bool {
        if !self.is_scrollable() || dt_secs <= 0.0 || !dt_secs.is_finite() {
            return false;
        }
        let dt = dt_secs.min(0.25);
        if !self.is_hovered() && !self.dragging {
            self.idle_timer = (self.idle_timer + dt).min(self.auto_hide_delay + 1.0);
        } else {
            self.idle_timer = 0.0;
        }

        let prev_alpha = self.alpha;
        let prev_width = self.width_t;

        let target_a = self.target_alpha();
        let a_speed = if target_a > self.alpha {
            FADE_IN_SPEED
        } else {
            FADE_OUT_SPEED
        };
        let a_factor = 1.0 - (-a_speed * dt).exp();
        self.alpha += (target_a - self.alpha) * a_factor;
        if (self.alpha - target_a).abs() <= 0.004 {
            self.alpha = target_a;
        }
        self.alpha = self.alpha.clamp(0.0, 1.0);

        let target_w = self.target_width_t();
        let w_factor = 1.0 - (-WIDTH_MORPH_SPEED * dt).exp();
        self.width_t += (target_w - self.width_t) * w_factor;
        if (self.width_t - target_w).abs() <= 0.004 {
            self.width_t = target_w;
        }
        self.width_t = self.width_t.clamp(0.0, 1.0);

        (self.alpha - prev_alpha).abs() > 0.0005 || (self.width_t - prev_width).abs() > 0.0005
    }

    fn target_alpha(&self) -> f32 {
        if !self.is_scrollable() {
            0.0
        } else if self.is_hovered() || self.dragging || self.idle_timer < self.auto_hide_delay {
            1.0
        } else {
            0.0
        }
    }

    fn target_width_t(&self) -> f32 {
        if self.is_hovered() || self.dragging {
            1.0
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn viewport() -> ScrollRect {
        ScrollRect::new(0, 0, 800, 400)
    }

    #[test]
    fn wheel_delta_direction_and_scaling() {
        // Negative delta (wheel down) advances offset positively.
        assert!((wheel_delta_to_px(-120, 3.0, 34.0) - 102.0).abs() < 1e-4);
        // Positive delta (wheel up) moves offset toward 0.
        assert!((wheel_delta_to_px(120, 3.0, 34.0) + 102.0).abs() < 1e-4);
        // Half-notch scales proportionally.
        assert!((wheel_delta_to_px(-60, 3.0, 34.0) - 51.0).abs() < 1e-4);
        // Zero / invalid inputs return exact 0.0.
        assert_eq!(wheel_delta_to_px(0, 3.0, 34.0), 0.0);
        assert_eq!(wheel_delta_to_px(-120, 0.0, 34.0), 0.0);
        assert_eq!(wheel_delta_to_px(-120, 3.0, -5.0), 0.0);
    }

    #[test]
    fn non_scrollable_resets_state() {
        let mut sb = ScrollbarState::new();
        sb.set_metrics(1000, 400);
        sb.on_wheel(-120, 3.0, 34.0);
        assert!(sb.is_scrollable());
        assert_eq!(sb.max_scroll(), 600);
        assert!(sb.thumb_rect(viewport()).is_some());

        sb.set_metrics(300, 400);
        assert!(!sb.is_scrollable());
        assert_eq!(sb.max_scroll(), 0);
        assert_eq!(sb.scroll_offset(), 0.0);
        assert_eq!(sb.alpha(), 0.0);
        assert_eq!(sb.pill_width_px(), REST_PILL_WIDTH);
        assert!(sb.thumb_rect(viewport()).is_none());
    }

    #[test]
    fn thumb_enforces_min_height_28px() {
        let mut sb = ScrollbarState::new();
        sb.set_metrics(100_000, 400);
        let thumb = sb.thumb_rect(viewport()).unwrap();
        assert_eq!(thumb.h, MIN_THUMB_HEIGHT);
        assert_eq!(thumb.w, REST_PILL_WIDTH);
        assert_eq!(thumb.x, 800 - EDGE_MARGIN - REST_PILL_WIDTH);
        assert_eq!(thumb.y, 0);
    }

    #[test]
    fn thumb_reaches_bottom_at_max_scroll() {
        let mut sb = ScrollbarState::new();
        sb.set_metrics(1600, 400);
        sb.set_scroll_offset(1200.0);
        let thumb = sb.thumb_rect(viewport()).unwrap();
        assert_eq!(thumb.h, 100);
        assert_eq!(thumb.bottom(), 400);
    }

    #[test]
    fn hover_morphs_pill_width_from_6_to_10() {
        let mut sb = ScrollbarState::new();
        sb.set_metrics(1200, 400);
        assert_eq!(sb.pill_width_px(), REST_PILL_WIDTH);

        let vp = viewport();
        assert!(sb.on_pointer_move(vp, 795, 20));
        assert!(sb.is_hovered());
        assert!(sb.is_thumb_hovered());

        for _ in 0..40 {
            sb.tick(0.05);
        }
        assert_eq!(sb.pill_width_px(), HOVER_PILL_WIDTH);
        assert_eq!(sb.alpha_u8(), 255);

        sb.on_pointer_leave();
        assert!(!sb.is_hovered());
        for _ in 0..80 {
            sb.tick(0.05);
        }
        assert_eq!(sb.pill_width_px(), REST_PILL_WIDTH);
        assert_eq!(sb.alpha_u8(), 0);
    }

    #[test]
    fn hit_test_distinguishes_thumb_track_and_none() {
        let mut sb = ScrollbarState::new();
        sb.set_metrics(1600, 400);
        let vp = viewport();
        assert_eq!(sb.hit_test(vp, 400, 50), ScrollbarHit::None);
        assert_eq!(sb.hit_test(vp, 790, 50), ScrollbarHit::Thumb);
        assert_eq!(sb.hit_test(vp, 790, 250), ScrollbarHit::Track);
    }

    #[test]
    fn drag_scrolls_proportionally_and_clamps() {
        let mut sb = ScrollbarState::new();
        sb.set_metrics(1600, 400); // thumb = 100, travel = 300, max_scroll = 1200
        let vp = viewport();

        assert!(sb.on_pointer_down(vp, 792, 20));
        assert!(sb.is_dragging());

        // Dragging down 150px (half of 300px travel) => offset = 600px.
        assert!(sb.on_pointer_move(vp, 792, 170));
        assert!((sb.scroll_offset() - 600.0).abs() < 0.5);

        // Dragging far past bottom clamps to max_scroll.
        sb.on_pointer_move(vp, 792, 900);
        assert_eq!(sb.scroll_offset_px(), 1200);

        // Dragging far above top clamps to 0.
        sb.on_pointer_move(vp, 792, -500);
        assert_eq!(sb.scroll_offset_px(), 0);

        assert!(sb.on_pointer_up());
        assert!(!sb.is_dragging());
        assert!(!sb.on_pointer_up());
    }

    #[test]
    fn track_click_pages_toward_pointer() {
        let mut sb = ScrollbarState::new();
        sb.set_metrics(2000, 400);
        let vp = viewport();

        // Click below thumb => page down by ~360px.
        assert!(sb.on_pointer_down(vp, 792, 350));
        assert!((sb.scroll_offset() - 360.0).abs() < 1.0);
        assert!(!sb.is_dragging());

        // Click above thumb => page back up to 0.
        assert!(sb.on_pointer_down(vp, 792, 2));
        assert_eq!(sb.scroll_offset_px(), 0);
    }

    #[test]
    fn auto_hide_fades_in_on_wheel_and_fades_out_after_delay() {
        let mut sb = ScrollbarState::new();
        sb.set_metrics(1200, 400);
        sb.set_auto_hide_delay(0.5);
        assert_eq!(sb.alpha(), 0.0);

        assert!(sb.on_wheel(-120, DEFAULT_WHEEL_LINES, DEFAULT_LINE_PX));
        assert!(sb.needs_redraw());

        // Advance slightly to fade in.
        for _ in 0..10 {
            sb.tick(0.03);
        }
        assert!(sb.alpha() > 0.9);

        // Stay visible during idle delay (0.30 + 0.15 = 0.45 < 0.50), then fade out after delay expires.
        sb.tick(0.15);
        assert!(sb.alpha() > 0.9);
        for _ in 0..60 {
            sb.tick(0.05);
        }
        assert_eq!(sb.alpha(), 0.0);
        assert!(!sb.needs_redraw());
    }
}
