//! Dual-pane Explorer layout math, draggable splitter clamping, active pane focus,
//! and optional synchronized scrolling.
//!
//! Zero external dependencies; edition 2021. Pure logic designed for `ferris_files`.

/// Default split ratio when dual-pane mode is enabled.
pub const DEFAULT_SPLIT_RATIO: f32 = 0.5;

/// Default minimum normalized split ratio.
pub const DEFAULT_MIN_RATIO: f32 = 0.2;

/// Default maximum normalized split ratio.
pub const DEFAULT_MAX_RATIO: f32 = 0.8;

/// Default logical width of the vertical splitter bar in pixels.
pub const DEFAULT_SPLITTER_WIDTH: i32 = 6;

/// Default minimum logical width of each pane in vertical split mode.
pub const DEFAULT_MIN_PANE_WIDTH: i32 = 160;

/// Explorer pane arrangement mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SplitMode {
    /// Single full-width pane.
    #[default]
    Single,
    /// Two side-by-side panes separated by a vertical draggable splitter.
    Vertical,
}

/// Which pane currently holds logical keyboard/command focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActivePane {
    /// Left pane in vertical split mode, or the sole pane in single mode.
    #[default]
    Primary,
    /// Right pane in vertical split mode.
    Secondary,
}

impl ActivePane {
    /// Returns the opposite pane.
    #[inline]
    pub const fn other(self) -> Self {
        match self {
            Self::Primary => Self::Secondary,
            Self::Secondary => Self::Primary,
        }
    }

    /// Returns `true` when this is the primary (left/only) pane.
    #[inline]
    pub const fn is_primary(self) -> bool {
        matches!(self, Self::Primary)
    }

    /// Returns `true` when this is the secondary (right) pane.
    #[inline]
    pub const fn is_secondary(self) -> bool {
        matches!(self, Self::Secondary)
    }
}

/// Integer pixel rectangle used for pane and splitter layout geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PaneRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl PaneRect {
    /// Creates a new rectangle with non-negative dimensions.
    #[inline]
    pub fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width: width.max(0),
            height: height.max(0),
        }
    }

    /// Exclusive right edge (`x + width`).
    #[inline]
    pub fn right(self) -> i32 {
        self.x.saturating_add(self.width)
    }

    /// Exclusive bottom edge (`y + height`).
    #[inline]
    pub fn bottom(self) -> i32 {
        self.y.saturating_add(self.height)
    }

    /// Returns `true` if either dimension is zero or negative.
    #[inline]
    pub fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    /// Hit-tests whether `(px, py)` falls within `[x, x + width) x [y, y + height)`.
    #[inline]
    pub fn contains(self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.right() && py >= self.y && py < self.bottom()
    }
}

/// Configuration constraints for dual-pane layout and splitter clamping.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SplitConfig {
    /// Width of the vertical splitter bar in logical pixels.
    pub splitter_width: i32,
    /// Minimum width of each pane in logical pixels.
    pub min_pane_width: i32,
    /// Minimum allowed split ratio in `(0.0, 1.0)`.
    pub min_ratio: f32,
    /// Maximum allowed split ratio in `(0.0, 1.0)`.
    pub max_ratio: f32,
}

impl Default for SplitConfig {
    fn default() -> Self {
        Self {
            splitter_width: DEFAULT_SPLITTER_WIDTH,
            min_pane_width: DEFAULT_MIN_PANE_WIDTH,
            min_ratio: DEFAULT_MIN_RATIO,
            max_ratio: DEFAULT_MAX_RATIO,
        }
    }
}

/// Computed rectangles for the current Explorer pane layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitLayout {
    pub mode: SplitMode,
    pub primary: PaneRect,
    pub splitter: Option<PaneRect>,
    pub secondary: Option<PaneRect>,
}

/// Vertical scroll state for a single pane.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ScrollState {
    pub offset_y: f32,
    pub max_scroll: f32,
}

impl ScrollState {
    /// Creates a clamped scroll state.
    pub fn new(offset_y: f32, max_scroll: f32) -> Self {
        let safe_max = if max_scroll.is_finite() {
            max_scroll.max(0.0)
        } else {
            0.0
        };
        let safe_offset = if offset_y.is_finite() {
            offset_y.clamp(0.0, safe_max)
        } else {
            0.0
        };
        Self {
            offset_y: safe_offset,
            max_scroll: safe_max,
        }
    }

    /// Returns the normalized scroll position in `[0.0, 1.0]`.
    pub fn normalized(self) -> f32 {
        if self.max_scroll <= f32::EPSILON {
            0.0
        } else {
            (self.offset_y / self.max_scroll).clamp(0.0, 1.0)
        }
    }

    /// Updates `offset_y` from a normalized position in `[0.0, 1.0]`.
    pub fn set_normalized(&mut self, ratio: f32) {
        let clamped = if ratio.is_finite() {
            ratio.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.offset_y = clamped * self.max_scroll.max(0.0);
    }

    /// Updates `offset_y` and `max_scroll` while keeping offset in bounds.
    pub fn set(&mut self, offset_y: f32, max_scroll: f32) {
        *self = Self::new(offset_y, max_scroll);
    }

    /// Scrolls vertically by `delta_y` pixels, clamping to `[0.0, max_scroll]`.
    pub fn scroll_by(&mut self, delta_y: f32) {
        if delta_y.is_finite() {
            self.offset_y = (self.offset_y + delta_y).clamp(0.0, self.max_scroll.max(0.0));
        }
    }
}

/// Computes the usable width shared by the primary and secondary panes.
#[inline]
fn usable_split_width(container_width: i32, splitter_width: i32) -> i32 {
    container_width.max(0).saturating_sub(splitter_width.max(0))
}

/// Clamps `ratio` to both the configured `[min_ratio, max_ratio]` bounds and the
/// pixel-based `min_pane_width` bounds for `container_width`.
///
/// Non-finite inputs fall back to [`DEFAULT_SPLIT_RATIO`] before clamping.
/// When `container_width` is too narrow to fit both panes at `min_pane_width`,
/// the splitter collapses toward the midpoint (`0.5`).
pub fn clamp_ratio(ratio: f32, container_width: i32, config: &SplitConfig) -> f32 {
    let base_ratio = if ratio.is_finite() {
        ratio
    } else {
        DEFAULT_SPLIT_RATIO
    };

    let cfg_min = config.min_ratio.clamp(0.05, 0.95);
    let cfg_max = config.max_ratio.clamp(cfg_min, 0.95);

    let usable = usable_split_width(container_width, config.splitter_width);
    if usable <= 0 {
        return DEFAULT_SPLIT_RATIO.clamp(cfg_min, cfg_max);
    }

    let min_px = config.min_pane_width.max(0) as f32;
    let usable_f = usable as f32;

    if min_px * 2.0 >= usable_f {
        return DEFAULT_SPLIT_RATIO.clamp(cfg_min, cfg_max);
    }

    let px_min = min_px / usable_f;
    let px_max = 1.0 - px_min;

    let effective_min = cfg_min.max(px_min);
    let effective_max = cfg_max.min(px_max);

    if effective_min > effective_max {
        return 0.5;
    }

    base_ratio.clamp(effective_min, effective_max)
}

/// Computes the pane and splitter rectangles for `bounds`, `mode`, and `ratio`.
///
/// In [`SplitMode::Vertical`], the returned pane and splitter widths always sum
/// to `bounds.width.max(0)` without gaps or overlaps.
pub fn compute_layout(
    bounds: PaneRect,
    mode: SplitMode,
    ratio: f32,
    config: &SplitConfig,
) -> SplitLayout {
    let safe_bounds = PaneRect::new(bounds.x, bounds.y, bounds.width, bounds.height);

    match mode {
        SplitMode::Single => SplitLayout {
            mode,
            primary: safe_bounds,
            splitter: None,
            secondary: None,
        },
        SplitMode::Vertical => {
            let splitter_w = config.splitter_width.max(0).min(safe_bounds.width);
            let usable = safe_bounds.width.saturating_sub(splitter_w);
            let clamped = clamp_ratio(ratio, safe_bounds.width, config);

            let primary_w = ((usable as f32) * clamped).round().clamp(0.0, usable as f32) as i32;
            let secondary_w = usable.saturating_sub(primary_w);

            let primary = PaneRect::new(safe_bounds.x, safe_bounds.y, primary_w, safe_bounds.height);
            let splitter = PaneRect::new(primary.right(), safe_bounds.y, splitter_w, safe_bounds.height);
            let secondary = PaneRect::new(splitter.right(), safe_bounds.y, secondary_w, safe_bounds.height);

            SplitLayout {
                mode,
                primary,
                splitter: Some(splitter),
                secondary: Some(secondary),
            }
        }
    }
}

/// Converts a pointer X coordinate into a clamped vertical split ratio.
///
/// The pointer position is aligned to the center of the splitter bar.
pub fn ratio_from_pointer_x(pointer_x: i32, bounds: PaneRect, config: &SplitConfig) -> f32 {
    let safe_width = bounds.width.max(0);
    let splitter_w = config.splitter_width.max(0).min(safe_width);
    let usable = safe_width.saturating_sub(splitter_w);
    if usable <= 0 {
        return DEFAULT_SPLIT_RATIO;
    }

    let half_splitter = splitter_w as f32 * 0.5;
    let raw = ((pointer_x - bounds.x) as f32 - half_splitter) / usable as f32;
    clamp_ratio(raw, safe_width, config)
}

/// Returns `true` if `(px, py)` hits the vertical splitter bar (expanded horizontally by `hit_slop`).
pub fn hit_test_splitter(layout: &SplitLayout, px: i32, py: i32, hit_slop: i32) -> bool {
    let Some(splitter) = layout.splitter else {
        return false;
    };
    let slop = hit_slop.max(0);
    let expanded = PaneRect::new(
        splitter.x.saturating_sub(slop),
        splitter.y,
        splitter.width.saturating_add(slop.saturating_mul(2)),
        splitter.height,
    );
    expanded.contains(px, py)
}

/// Returns which pane contains `(px, py)`, or `None` if the point is outside both panes
/// (for example, over the splitter bar or outside the container bounds).
pub fn hit_test_pane(layout: &SplitLayout, px: i32, py: i32) -> Option<ActivePane> {
    if layout.primary.contains(px, py) {
        return Some(ActivePane::Primary);
    }
    if let Some(secondary) = layout.secondary {
        if secondary.contains(px, py) {
            return Some(ActivePane::Secondary);
        }
    }
    None
}

/// Stateful controller for dual-pane Explorer layout, drag resizing, focus, and sync-scroll.
#[derive(Debug, Clone, PartialEq)]
pub struct SplitPaneState {
    mode: SplitMode,
    ratio: f32,
    active: ActivePane,
    sync_scroll: bool,
    dragging: bool,
    drag_start_x: i32,
    drag_start_ratio: f32,
    primary_scroll: ScrollState,
    secondary_scroll: ScrollState,
    config: SplitConfig,
}

impl Default for SplitPaneState {
    fn default() -> Self {
        Self::new()
    }
}

impl SplitPaneState {
    /// Creates a new state in single-pane mode with default configuration.
    pub fn new() -> Self {
        Self::with_config(SplitConfig::default())
    }

    /// Creates a new state in single-pane mode with a custom [`SplitConfig`].
    pub fn with_config(config: SplitConfig) -> Self {
        Self {
            mode: SplitMode::Single,
            ratio: DEFAULT_SPLIT_RATIO,
            active: ActivePane::Primary,
            sync_scroll: false,
            dragging: false,
            drag_start_x: 0,
            drag_start_ratio: DEFAULT_SPLIT_RATIO,
            primary_scroll: ScrollState::default(),
            secondary_scroll: ScrollState::default(),
            config,
        }
    }

    /// Returns the active [`SplitConfig`].
    #[inline]
    pub fn config(&self) -> &SplitConfig {
        &self.config
    }

    /// Returns the current split mode.
    #[inline]
    pub fn mode(&self) -> SplitMode {
        self.mode
    }

    /// Returns whether dual-pane vertical split mode is enabled.
    #[inline]
    pub fn is_split(&self) -> bool {
        self.mode == SplitMode::Vertical
    }

    /// Returns the current normalized split ratio.
    #[inline]
    pub fn ratio(&self) -> f32 {
        self.ratio
    }

    /// Returns the currently focused pane.
    #[inline]
    pub fn active(&self) -> ActivePane {
        self.active
    }

    /// Returns whether synchronized scrolling is enabled.
    #[inline]
    pub fn sync_scroll(&self) -> bool {
        self.sync_scroll
    }

    /// Returns whether the user is currently dragging the splitter.
    #[inline]
    pub fn is_dragging(&self) -> bool {
        self.dragging
    }

    /// Returns the scroll state of the specified pane.
    #[inline]
    pub fn scroll_state(&self, pane: ActivePane) -> ScrollState {
        match pane {
            ActivePane::Primary => self.primary_scroll,
            ActivePane::Secondary => self.secondary_scroll,
        }
    }

    /// Sets the split mode. Switching back to [`SplitMode::Single`] focuses the primary
    /// pane and cancels any active splitter drag.
    pub fn set_mode(&mut self, mode: SplitMode) {
        self.mode = mode;
        if mode == SplitMode::Single {
            self.active = ActivePane::Primary;
            self.dragging = false;
        }
    }

    /// Toggles between [`SplitMode::Single`] and [`SplitMode::Vertical`].
    /// Returns the new mode.
    pub fn toggle_split(&mut self) -> SplitMode {
        let next = match self.mode {
            SplitMode::Single => SplitMode::Vertical,
            SplitMode::Vertical => SplitMode::Single,
        };
        self.set_mode(next);
        next
    }

    /// Sets the focused pane. In [`SplitMode::Single`], focus always stays on `Primary`.
    pub fn set_active(&mut self, pane: ActivePane) {
        self.active = match self.mode {
            SplitMode::Single => ActivePane::Primary,
            SplitMode::Vertical => pane,
        };
    }

    /// Toggles active focus between `Primary` and `Secondary` when split mode is active.
    /// Returns the resulting active pane.
    pub fn toggle_active(&mut self) -> ActivePane {
        if self.mode == SplitMode::Vertical {
            self.active = self.active.other();
        } else {
            self.active = ActivePane::Primary;
        }
        self.active
    }

    /// Focuses whichever pane contains `(px, py)` inside `bounds`, if any.
    pub fn focus_at_point(&mut self, bounds: PaneRect, px: i32, py: i32) -> Option<ActivePane> {
        let layout = self.layout(bounds);
        let hit = hit_test_pane(&layout, px, py)?;
        self.set_active(hit);
        Some(self.active)
    }

    /// Sets the split ratio, clamped to `container_width` and config constraints.
    pub fn set_ratio(&mut self, ratio: f32, container_width: i32) -> f32 {
        self.ratio = clamp_ratio(ratio, container_width, &self.config);
        self.ratio
    }

    /// Resets the split ratio to [`DEFAULT_SPLIT_RATIO`], clamped for `container_width`.
    pub fn reset_ratio(&mut self, container_width: i32) -> f32 {
        self.set_ratio(DEFAULT_SPLIT_RATIO, container_width)
    }

    /// Enables or disables synchronized scrolling. When turned on in vertical split mode,
    /// aligns the inactive pane proportionally to the active pane.
    pub fn set_sync_scroll(&mut self, enabled: bool) {
        self.sync_scroll = enabled;
        if enabled && self.mode == SplitMode::Vertical {
            self.sync_from(self.active);
        }
    }

    /// Toggles synchronized scrolling and returns the new value.
    pub fn toggle_sync_scroll(&mut self) -> bool {
        self.set_sync_scroll(!self.sync_scroll);
        self.sync_scroll
    }

    /// Starts a splitter drag if `(px, py)` hits the splitter within `hit_slop`.
    pub fn begin_drag(&mut self, bounds: PaneRect, px: i32, py: i32, hit_slop: i32) -> bool {
        if self.mode != SplitMode::Vertical {
            return false;
        }
        let layout = self.layout(bounds);
        if hit_test_splitter(&layout, px, py, hit_slop) {
            self.dragging = true;
            self.drag_start_x = px;
            self.drag_start_ratio = self.ratio;
            true
        } else {
            false
        }
    }

    /// Updates the split ratio during an active splitter drag using relative pointer delta.
    /// Returns `true` if a drag is active and the state was updated.
    pub fn update_drag(&mut self, bounds: PaneRect, px: i32) -> bool {
        if !self.dragging || self.mode != SplitMode::Vertical {
            return false;
        }
        let usable = usable_split_width(bounds.width, self.config.splitter_width);
        if usable <= 0 {
            return true;
        }
        let delta_ratio = (px - self.drag_start_x) as f32 / usable as f32;
        self.ratio = clamp_ratio(self.drag_start_ratio + delta_ratio, bounds.width, &self.config);
        true
    }

    /// Ends an active splitter drag. Returns `true` if a drag was in progress.
    pub fn end_drag(&mut self) -> bool {
        let was_dragging = self.dragging;
        self.dragging = false;
        was_dragging
    }

    /// Sets the scroll offset and max scroll extent for `pane`.
    /// When `sync_scroll` is enabled in vertical split mode, propagates the normalized
    /// scroll position to the opposite pane.
    pub fn set_scroll(&mut self, pane: ActivePane, offset_y: f32, max_scroll: f32) {
        self.scroll_mut(pane).set(offset_y, max_scroll);
        if self.sync_scroll && self.mode == SplitMode::Vertical {
            self.sync_from(pane);
        }
    }

    /// Scrolls `pane` vertically by `delta_y` pixels.
    /// When `sync_scroll` is enabled in vertical split mode, propagates the normalized
    /// scroll position to the opposite pane.
    pub fn scroll_by(&mut self, pane: ActivePane, delta_y: f32) {
        self.scroll_mut(pane).scroll_by(delta_y);
        if self.sync_scroll && self.mode == SplitMode::Vertical {
            self.sync_from(pane);
        }
    }

    /// Computes the current [`SplitLayout`] for `bounds`.
    pub fn layout(&self, bounds: PaneRect) -> SplitLayout {
        compute_layout(bounds, self.mode, self.ratio, &self.config)
    }

    fn scroll_mut(&mut self, pane: ActivePane) -> &mut ScrollState {
        match pane {
            ActivePane::Primary => &mut self.primary_scroll,
            ActivePane::Secondary => &mut self.secondary_scroll,
        }
    }

    fn sync_from(&mut self, source: ActivePane) {
        let normalized = self.scroll_state(source).normalized();
        self.scroll_mut(source.other()).set_normalized(normalized);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx_eq(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn single_mode_layout_occupies_full_bounds() {
        let bounds = PaneRect::new(10, 20, 1000, 600);
        let state = SplitPaneState::new();
        let layout = state.layout(bounds);

        assert_eq!(layout.mode, SplitMode::Single);
        assert_eq!(layout.primary, bounds);
        assert_eq!(layout.splitter, None);
        assert_eq!(layout.secondary, None);
    }

    #[test]
    fn vertical_split_layout_sums_to_container_width() {
        let bounds = PaneRect::new(0, 0, 1006, 700);
        let cfg = SplitConfig::default();
        let layout = compute_layout(bounds, SplitMode::Vertical, 0.5, &cfg);

        let splitter = layout.splitter.expect("splitter rect expected");
        let secondary = layout.secondary.expect("secondary rect expected");

        assert_eq!(layout.primary.width, 500);
        assert_eq!(splitter.width, cfg.splitter_width);
        assert_eq!(secondary.width, 500);
        assert_eq!(layout.primary.right(), splitter.x);
        assert_eq!(splitter.right(), secondary.x);
        assert_eq!(
            layout.primary.width + splitter.width + secondary.width,
            bounds.width
        );
        assert_eq!(layout.primary.height, bounds.height);
        assert_eq!(splitter.height, bounds.height);
        assert_eq!(secondary.height, bounds.height);
    }

    #[test]
    fn clamp_ratio_enforces_ratio_and_pixel_bounds() {
        let cfg = SplitConfig {
            splitter_width: 6,
            min_pane_width: 200,
            min_ratio: 0.1,
            max_ratio: 0.9,
        };

        // 1006 - 6 = 1000 usable -> pixel bounds [0.2, 0.8] override [0.1, 0.9].
        assert!(approx_eq(clamp_ratio(0.05, 1006, &cfg), 0.2));
        assert!(approx_eq(clamp_ratio(0.95, 1006, &cfg), 0.8));
        assert!(approx_eq(clamp_ratio(f32::NAN, 1006, &cfg), 0.5));
        assert!(approx_eq(clamp_ratio(f32::INFINITY, 1006, &cfg), 0.5));

        // Very narrow container falls back cleanly without inverting.
        let narrow = clamp_ratio(0.1, 200, &cfg);
        assert!(approx_eq(narrow, 0.5));
    }

    #[test]
    fn draggable_splitter_hit_test_and_drag_cycle() {
        let bounds = PaneRect::new(100, 50, 1006, 500);
        let mut state = SplitPaneState::new();
        assert!(!state.begin_drag(bounds, 603, 100, 4)); // Single mode ignores drag.

        state.toggle_split();
        assert!(state.is_split());

        // Splitter sits at x = 100 + 500 = 600..606.
        assert!(!state.begin_drag(bounds, 500, 100, 2));
        assert!(state.begin_drag(bounds, 598, 100, 2));
        assert!(state.is_dragging());

        // Drag right by 100px out of 1000px usable -> ratio becomes 0.6.
        assert!(state.update_drag(bounds, 698));
        assert!(approx_eq(state.ratio(), 0.6));

        // Drag far right -> clamped to max_ratio (0.8).
        assert!(state.update_drag(bounds, 1200));
        assert!(approx_eq(state.ratio(), DEFAULT_MAX_RATIO));

        assert!(state.end_drag());
        assert!(!state.is_dragging());
        assert!(!state.end_drag());
    }

    #[test]
    fn ratio_from_pointer_centers_on_splitter() {
        let bounds = PaneRect::new(20, 0, 1006, 400);
        let cfg = SplitConfig::default();
        // Center of splitter at 50%: x = 20 + 500 + 3 = 523.
        assert!(approx_eq(ratio_from_pointer_x(523, bounds, &cfg), 0.5));
        assert!(approx_eq(ratio_from_pointer_x(0, bounds, &cfg), DEFAULT_MIN_RATIO));
        assert!(approx_eq(ratio_from_pointer_x(2000, bounds, &cfg), DEFAULT_MAX_RATIO));
    }

    #[test]
    fn active_pane_focus_and_toggle_behavior() {
        let bounds = PaneRect::new(0, 0, 1006, 600);
        let mut state = SplitPaneState::new();

        // Single mode keeps focus on Primary.
        assert_eq!(state.active(), ActivePane::Primary);
        state.set_active(ActivePane::Secondary);
        assert_eq!(state.active(), ActivePane::Primary);
        assert_eq!(state.toggle_active(), ActivePane::Primary);

        state.toggle_split();
        assert_eq!(state.focus_at_point(bounds, 700, 100), Some(ActivePane::Secondary));
        assert_eq!(state.active(), ActivePane::Secondary);

        // Clicking on splitter bar returns None and leaves focus unchanged.
        assert_eq!(state.focus_at_point(bounds, 502, 100), None);
        assert_eq!(state.active(), ActivePane::Secondary);

        assert_eq!(state.toggle_active(), ActivePane::Primary);

        // Collapsing back to Single resets focus to Primary.
        state.set_active(ActivePane::Secondary);
        state.toggle_split();
        assert_eq!(state.active(), ActivePane::Primary);
    }

    #[test]
    fn sync_scroll_propagates_proportionally_when_enabled() {
        let mut state = SplitPaneState::new();
        state.toggle_split();

        state.set_scroll(ActivePane::Primary, 100.0, 400.0);
        state.set_scroll(ActivePane::Secondary, 0.0, 1000.0);
        assert!(approx_eq(state.scroll_state(ActivePane::Secondary).offset_y, 0.0));

        // Enabling sync aligns secondary (inactive) to primary (active) ratio 0.25 -> 250.0.
        assert!(state.toggle_sync_scroll());
        assert!(approx_eq(state.scroll_state(ActivePane::Secondary).offset_y, 250.0));

        // Scrolling primary by +100 -> 200/400 = 0.5 -> secondary becomes 500.0.
        state.scroll_by(ActivePane::Primary, 100.0);
        assert!(approx_eq(state.scroll_state(ActivePane::Secondary).offset_y, 500.0));

        // Scrolling past max clamps both panes to 1.0.
        state.scroll_by(ActivePane::Secondary, 900.0);
        assert!(approx_eq(state.scroll_state(ActivePane::Secondary).offset_y, 1000.0));
        assert!(approx_eq(state.scroll_state(ActivePane::Primary).offset_y, 400.0));

        // Disabling sync decouples them again.
        state.set_sync_scroll(false);
        state.set_scroll(ActivePane::Primary, 0.0, 400.0);
        assert!(approx_eq(state.scroll_state(ActivePane::Secondary).offset_y, 1000.0));
    }

    #[test]
    fn narrow_or_empty_bounds_do_not_panic() {
        let cfg = SplitConfig::default();
        let zero = compute_layout(PaneRect::new(0, 0, 0, 0), SplitMode::Vertical, 0.5, &cfg);
        assert!(zero.primary.is_empty());
        assert!(zero.splitter.expect("splitter").is_empty());
        assert!(zero.secondary.expect("secondary").is_empty());

        let tiny = compute_layout(PaneRect::new(0, 0, 4, 100), SplitMode::Vertical, 0.3, &cfg);
        assert_eq!(tiny.splitter.expect("splitter").width, 4);
        assert_eq!(tiny.primary.width, 0);
        assert_eq!(tiny.secondary.expect("secondary").width, 0);
    }
}
