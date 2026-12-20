//! Delayed hover tooltip state machine and viewport clamping for Ferris Files.
//!
//! Zero external dependencies; edition 2021 pure `std`.
//! Provides:
//! - Configurable hover show delay (500ms default)
//! - Instant target swap when a tooltip is already visible
//! - Same-target update without resetting the pending timer
//! - Viewport-clamped placement with smart edge flipping

/// Default delay before a newly hovered tooltip becomes visible (milliseconds).
pub const DEFAULT_SHOW_DELAY_MS: u64 = 500;

/// Default horizontal offset from the anchor/cursor position (pixels).
pub const DEFAULT_CURSOR_OFFSET_X: i32 = 12;

/// Default vertical offset from the anchor/cursor position (pixels).
pub const DEFAULT_CURSOR_OFFSET_Y: i32 = 18;

/// Default minimum inset margin from viewport edges (pixels).
pub const DEFAULT_VIEWPORT_MARGIN: i32 = 6;

/// 2D point in client/viewport coordinates (pixels).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TooltipPoint {
    pub x: i32,
    pub y: i32,
}

impl TooltipPoint {
    #[inline]
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// 2D dimensions in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TooltipSize {
    pub width: i32,
    pub height: i32,
}

impl TooltipSize {
    #[inline]
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }
}

/// Axis-aligned rectangle in client/viewport coordinates (pixels).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TooltipRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl TooltipRect {
    #[inline]
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    #[inline]
    pub const fn right(self) -> i32 {
        self.x.saturating_add(self.width)
    }

    #[inline]
    pub const fn bottom(self) -> i32 {
        self.y.saturating_add(self.height)
    }

    #[inline]
    pub const fn contains(self, point: TooltipPoint) -> bool {
        point.x >= self.x && point.x < self.right() && point.y >= self.y && point.y < self.bottom()
    }
}

/// Timing and layout configuration for [`TooltipController`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooltipConfig {
    pub show_delay_ms: u64,
    pub cursor_offset_x: i32,
    pub cursor_offset_y: i32,
    pub viewport_margin: i32,
}

impl Default for TooltipConfig {
    fn default() -> Self {
        Self {
            show_delay_ms: DEFAULT_SHOW_DELAY_MS,
            cursor_offset_x: DEFAULT_CURSOR_OFFSET_X,
            cursor_offset_y: DEFAULT_CURSOR_OFFSET_Y,
            viewport_margin: DEFAULT_VIEWPORT_MARGIN,
        }
    }
}

/// A hoverable UI element requesting a tooltip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TooltipTarget {
    pub id: u64,
    pub text: String,
    pub anchor: TooltipPoint,
    pub size: TooltipSize,
}

impl TooltipTarget {
    pub fn new(id: u64, text: impl Into<String>, anchor: TooltipPoint, size: TooltipSize) -> Self {
        Self {
            id,
            text: text.into(),
            anchor,
            size,
        }
    }
}

/// Current state of the tooltip state machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TooltipState {
    Hidden,
    Pending {
        target: TooltipTarget,
        entered_at_ms: u64,
    },
    Visible {
        target: TooltipTarget,
        shown_at_ms: u64,
    },
}

/// Delayed hover tooltip controller with instant swap while visible.
#[derive(Clone, Debug)]
pub struct TooltipController {
    config: TooltipConfig,
    viewport: TooltipSize,
    state: TooltipState,
}

impl TooltipController {
    /// Creates a new controller with default timing and layout settings.
    pub fn new(viewport: TooltipSize) -> Self {
        Self::with_config(viewport, TooltipConfig::default())
    }

    /// Creates a new controller with explicit configuration.
    pub fn with_config(viewport: TooltipSize, config: TooltipConfig) -> Self {
        Self {
            config,
            viewport: TooltipSize::new(viewport.width.max(0), viewport.height.max(0)),
            state: TooltipState::Hidden,
        }
    }

    /// Updates the viewport dimensions used for clamping.
    #[inline]
    pub fn set_viewport(&mut self, viewport: TooltipSize) {
        self.viewport = TooltipSize::new(viewport.width.max(0), viewport.height.max(0));
    }

    #[inline]
    pub const fn viewport(&self) -> TooltipSize {
        self.viewport
    }

    #[inline]
    pub const fn config(&self) -> TooltipConfig {
        self.config
    }

    #[inline]
    pub fn state(&self) -> &TooltipState {
        &self.state
    }

    #[inline]
    pub fn is_visible(&self) -> bool {
        matches!(self.state, TooltipState::Visible { .. })
    }

    #[inline]
    pub fn is_pending(&self) -> bool {
        matches!(self.state, TooltipState::Pending { .. })
    }

    /// Returns the currently visible target, if any.
    pub fn visible_target(&self) -> Option<&TooltipTarget> {
        match &self.state {
            TooltipState::Visible { target, .. } => Some(target),
            TooltipState::Hidden | TooltipState::Pending { .. } => None,
        }
    }

    /// Returns the ID of the pending or visible target, if any.
    pub fn active_target_id(&self) -> Option<u64> {
        match &self.state {
            TooltipState::Hidden => None,
            TooltipState::Pending { target, .. } | TooltipState::Visible { target, .. } => {
                Some(target.id)
            }
        }
    }

    /// Handles pointer hover over `target` at timestamp `now_ms`.
    ///
    /// - From `Hidden`, enters `Pending` and starts the show delay timer.
    /// - From `Pending` with the same target ID, updates text/anchor/size in
    ///   place without resetting the timer.
    /// - From `Pending` with a different target ID, restarts the delay timer.
    /// - From `Visible` with a different target ID, swaps immediately to the
    ///   new target without waiting for the show delay.
    /// - Empty text hides the tooltip.
    pub fn hover(&mut self, target: TooltipTarget, now_ms: u64) {
        if target.text.is_empty() {
            self.state = TooltipState::Hidden;
            return;
        }

        match &mut self.state {
            TooltipState::Hidden => {
                self.state = TooltipState::Pending {
                    target,
                    entered_at_ms: now_ms,
                };
            }
            TooltipState::Pending {
                target: current,
                entered_at_ms,
            } => {
                if current.id == target.id {
                    *current = target;
                } else {
                    *current = target;
                    *entered_at_ms = now_ms;
                }
            }
            TooltipState::Visible {
                target: current,
                shown_at_ms,
            } => {
                if current.id == target.id {
                    *current = target;
                } else {
                    *current = target;
                    *shown_at_ms = now_ms;
                }
            }
        }
    }

    /// Clears the tooltip when the pointer leaves all hoverable targets.
    #[inline]
    pub fn leave(&mut self) {
        self.state = TooltipState::Hidden;
    }

    /// Dismisses the tooltip (e.g. on click, scroll, or key press).
    #[inline]
    pub fn dismiss(&mut self) {
        self.state = TooltipState::Hidden;
    }

    /// Advances the state machine to `now_ms`.
    ///
    /// Returns `true` if the tooltip transitioned from `Pending` to `Visible`.
    pub fn tick(&mut self, now_ms: u64) -> bool {
        let should_show = match &self.state {
            TooltipState::Pending { entered_at_ms, .. } => {
                now_ms.saturating_sub(*entered_at_ms) >= self.config.show_delay_ms
            }
            TooltipState::Hidden | TooltipState::Visible { .. } => false,
        };

        if !should_show {
            return false;
        }

        if let TooltipState::Pending { target, .. } =
            std::mem::replace(&mut self.state, TooltipState::Hidden)
        {
            self.state = TooltipState::Visible {
                target,
                shown_at_ms: now_ms,
            };
            true
        } else {
            false
        }
    }

    /// Returns milliseconds remaining until a pending tooltip becomes visible,
    /// suitable for scheduling a UI timer. Returns `None` when not pending.
    pub fn time_until_show_ms(&self, now_ms: u64) -> Option<u64> {
        match &self.state {
            TooltipState::Pending { entered_at_ms, .. } => {
                let elapsed = now_ms.saturating_sub(*entered_at_ms);
                Some(self.config.show_delay_ms.saturating_sub(elapsed))
            }
            TooltipState::Hidden | TooltipState::Visible { .. } => None,
        }
    }

    /// Computes the viewport-clamped rectangle for the currently visible tooltip.
    pub fn visible_rect(&self) -> Option<TooltipRect> {
        match &self.state {
            TooltipState::Visible { target, .. } => Some(clamp_tooltip_rect(
                target.anchor,
                target.size,
                self.viewport,
                self.config.cursor_offset_x,
                self.config.cursor_offset_y,
                self.config.viewport_margin,
            )),
            TooltipState::Hidden | TooltipState::Pending { .. } => None,
        }
    }
}

/// Computes a tooltip placement rectangle relative to `anchor`, flipping across
/// the anchor when overflowing the right or bottom edge, and clamping strictly
/// within `viewport` respecting `margin`.
pub fn clamp_tooltip_rect(
    anchor: TooltipPoint,
    size: TooltipSize,
    viewport: TooltipSize,
    offset_x: i32,
    offset_y: i32,
    margin: i32,
) -> TooltipRect {
    let vw = viewport.width.max(0);
    let vh = viewport.height.max(0);
    let w = size.width.max(0);
    let h = size.height.max(0);
    let m = margin.max(0);

    let mut x = anchor.x.saturating_add(offset_x);
    let mut y = anchor.y.saturating_add(offset_y);

    // Flip horizontally to the left of the anchor if it overflows the right edge.
    let max_x = vw.saturating_sub(m).saturating_sub(w);
    if x > max_x {
        let flipped_x = anchor.x.saturating_sub(w).saturating_sub(offset_x.abs());
        if flipped_x >= m {
            x = flipped_x;
        }
    }

    // Flip vertically above the anchor if it overflows the bottom edge.
    let max_y = vh.saturating_sub(m).saturating_sub(h);
    if y > max_y {
        let flipped_y = anchor.y.saturating_sub(h).saturating_sub(offset_y.abs());
        if flipped_y >= m {
            y = flipped_y;
        }
    }

    x = clamp_axis(x, w, vw, m);
    y = clamp_axis(y, h, vh, m);

    TooltipRect::new(x, y, w, h)
}

#[inline]
fn clamp_axis(pos: i32, len: i32, viewport_len: i32, margin: i32) -> i32 {
    let min_pos = if viewport_len >= margin.saturating_mul(2) {
        margin
    } else {
        0
    };
    let max_pos = viewport_len.saturating_sub(min_pos).saturating_sub(len);
    if max_pos < min_pos {
        min_pos
    } else {
        pos.clamp(min_pos, max_pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(id: u64, text: &str, x: i32, y: i32, w: i32, h: i32) -> TooltipTarget {
        TooltipTarget::new(id, text, TooltipPoint::new(x, y), TooltipSize::new(w, h))
    }

    #[test]
    fn shows_after_500ms_delay() {
        let mut ctrl = TooltipController::new(TooltipSize::new(1280, 720));
        assert!(!ctrl.is_visible());
        assert!(!ctrl.is_pending());

        ctrl.hover(target(1, "Downloads", 100, 100, 120, 28), 1_000);
        assert!(ctrl.is_pending());
        assert!(!ctrl.is_visible());
        assert_eq!(ctrl.active_target_id(), Some(1));
        assert_eq!(ctrl.time_until_show_ms(1_000), Some(500));
        assert_eq!(ctrl.time_until_show_ms(1_250), Some(250));

        assert!(!ctrl.tick(1_499));
        assert!(!ctrl.is_visible());
        assert_eq!(ctrl.visible_rect(), None);

        assert!(ctrl.tick(1_500));
        assert!(ctrl.is_visible());
        assert!(!ctrl.is_pending());
        assert_eq!(ctrl.time_until_show_ms(1_500), None);
        assert_eq!(
            ctrl.visible_target().map(|t| t.text.as_str()),
            Some("Downloads")
        );

        // Subsequent tick while already visible reports no transition.
        assert!(!ctrl.tick(2_000));
    }

    #[test]
    fn instant_swap_when_already_visible() {
        let mut ctrl = TooltipController::new(TooltipSize::new(1280, 720));
        ctrl.hover(target(1, "File A", 50, 50, 100, 24), 0);
        assert!(ctrl.tick(500));
        assert!(ctrl.is_visible());

        // Moving to target 2 swaps immediately without waiting another 500ms.
        ctrl.hover(target(2, "File B", 200, 80, 140, 24), 600);
        assert!(ctrl.is_visible());
        assert_eq!(ctrl.active_target_id(), Some(2));
        assert_eq!(
            ctrl.visible_target().map(|t| t.text.as_str()),
            Some("File B")
        );
        assert_eq!(
            ctrl.state(),
            &TooltipState::Visible {
                target: target(2, "File B", 200, 80, 140, 24),
                shown_at_ms: 600,
            }
        );
    }

    #[test]
    fn same_target_hover_preserves_pending_timer() {
        let mut ctrl = TooltipController::new(TooltipSize::new(1280, 720));
        ctrl.hover(target(1, "Initial", 100, 100, 80, 24), 100);
        ctrl.hover(target(1, "Updated", 108, 104, 96, 24), 450);

        assert!(ctrl.is_pending());
        assert_eq!(ctrl.time_until_show_ms(450), Some(150));
        assert!(ctrl.tick(600));
        assert_eq!(
            ctrl.visible_target().map(|t| t.text.as_str()),
            Some("Updated")
        );
        assert_eq!(
            ctrl.visible_target().map(|t| t.anchor),
            Some(TooltipPoint::new(108, 104))
        );
    }

    #[test]
    fn different_target_while_pending_restarts_delay() {
        let mut ctrl = TooltipController::new(TooltipSize::new(1280, 720));
        ctrl.hover(target(1, "First", 100, 100, 80, 24), 0);
        assert!(!ctrl.tick(400));

        ctrl.hover(target(2, "Second", 200, 100, 80, 24), 400);
        assert!(!ctrl.tick(500));
        assert!(!ctrl.tick(899));
        assert!(ctrl.tick(900));
        assert_eq!(ctrl.active_target_id(), Some(2));
    }

    #[test]
    fn leave_and_dismiss_reset_to_hidden_and_require_new_delay() {
        let mut ctrl = TooltipController::new(TooltipSize::new(1280, 720));
        ctrl.hover(target(1, "Info", 100, 100, 80, 24), 0);
        assert!(ctrl.tick(500));
        assert!(ctrl.is_visible());

        ctrl.leave();
        assert!(!ctrl.is_visible());
        assert!(!ctrl.is_pending());
        assert_eq!(ctrl.active_target_id(), None);
        assert_eq!(ctrl.visible_rect(), None);

        // Re-entering after leave waits full 500ms again.
        ctrl.hover(target(2, "Info 2", 100, 100, 80, 24), 550);
        assert!(!ctrl.tick(1_049));
        assert!(ctrl.tick(1_050));
        assert!(ctrl.is_visible());

        ctrl.dismiss();
        assert!(!ctrl.is_visible());
    }

    #[test]
    fn empty_text_hides_tooltip() {
        let mut ctrl = TooltipController::new(TooltipSize::new(1280, 720));
        ctrl.hover(target(1, "Visible", 50, 50, 80, 24), 0);
        assert!(ctrl.tick(500));
        assert!(ctrl.is_visible());

        ctrl.hover(target(2, "", 60, 60, 80, 24), 550);
        assert!(!ctrl.is_visible());
        assert!(!ctrl.is_pending());
    }

    #[test]
    fn clamp_keeps_tooltip_inside_viewport_normal_and_edges() {
        let vp = TooltipSize::new(800, 600);
        let sz = TooltipSize::new(150, 40);

        // Normal position near top-left.
        let r = clamp_tooltip_rect(TooltipPoint::new(100, 100), sz, vp, 12, 18, 6);
        assert_eq!(r, TooltipRect::new(112, 118, 150, 40));

        // Near bottom-right corner: flips left and above anchor.
        let r = clamp_tooltip_rect(TooltipPoint::new(790, 590), sz, vp, 12, 18, 6);
        assert!(r.x >= 6 && r.right() <= vp.width - 6);
        assert!(r.y >= 6 && r.bottom() <= vp.height - 6);
        assert_eq!(r, TooltipRect::new(628, 532, 150, 40));

        // Negative anchor clamps cleanly to top-left margin.
        let r = clamp_tooltip_rect(TooltipPoint::new(-50, -30), sz, vp, 12, 18, 6);
        assert_eq!(r, TooltipRect::new(6, 6, 150, 40));
    }

    #[test]
    fn clamp_handles_viewport_smaller_than_tooltip() {
        let vp = TooltipSize::new(100, 30);
        let sz = TooltipSize::new(180, 60);
        let r = clamp_tooltip_rect(TooltipPoint::new(50, 20), sz, vp, 12, 18, 6);
        assert_eq!(r, TooltipRect::new(6, 6, 180, 60));

        let tiny_vp = TooltipSize::new(8, 8);
        let r_tiny = clamp_tooltip_rect(TooltipPoint::new(4, 4), sz, tiny_vp, 12, 18, 6);
        assert_eq!(r_tiny, TooltipRect::new(0, 0, 180, 60));
    }

    #[test]
    fn visible_rect_updates_on_viewport_resize() {
        let mut ctrl = TooltipController::new(TooltipSize::new(1024, 768));
        ctrl.hover(target(1, "Wide tooltip", 600, 400, 200, 40), 0);
        assert!(ctrl.tick(500));
        assert_eq!(
            ctrl.visible_rect(),
            Some(TooltipRect::new(612, 418, 200, 40))
        );

        ctrl.set_viewport(TooltipSize::new(640, 420));
        let r = ctrl.visible_rect().unwrap();
        assert!(r.x >= 6 && r.right() <= 640 - 6);
        assert!(r.y >= 6 && r.bottom() <= 420 - 6);
    }

    #[test]
    fn rect_contains_boundary_semantics() {
        let r = TooltipRect::new(10, 20, 100, 40);
        assert!(r.contains(TooltipPoint::new(10, 20)));
        assert!(r.contains(TooltipPoint::new(109, 59)));
        assert!(!r.contains(TooltipPoint::new(110, 20)));
        assert!(!r.contains(TooltipPoint::new(10, 60)));
        assert!(!r.contains(TooltipPoint::new(9, 20)));
    }
}
