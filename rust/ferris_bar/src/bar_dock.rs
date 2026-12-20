//! macOS-style dock magnification physics for native Rust FerrisBar.
//!
//! Pure `std` port of the magnification loop, exponential smoothing,
//! idle convergence detection (so the render loop sleeps at 0 FPS when
//! settled), cached slot centers, hit-testing, and active-pill / badge
//! rectangle math from `FerrisBar.cs`.

use std::f64::consts::PI;

/// Axis-aligned rectangle in dock / wrap coordinates (logical pixels).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DockRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl DockRect {
    #[inline]
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    #[inline]
    pub fn right(&self) -> f64 {
        self.x + self.w
    }

    #[inline]
    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }

    #[inline]
    pub fn center_x(&self) -> f64 {
        self.x + self.w * 0.5
    }

    #[inline]
    pub fn center_y(&self) -> f64 {
        self.y + self.h * 0.5
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.w <= 0.0 || self.h <= 0.0
    }

    #[inline]
    pub fn contains(&self, px: f64, py: f64) -> bool {
        !self.is_empty() && px >= self.x && px <= self.right() && py >= self.y && py <= self.bottom()
    }
}

/// Configuration for dock magnification physics.
///
/// Defaults match `FerrisBar.cs`:
/// - `radius = 115.0`
/// - `max_scale = 1.32` (clamped to `1.10..=1.60`)
/// - `base_lift_at_132 = -4.5`
/// - `stiffness = 24.0`
/// - `min_dt = 0.001`, `max_dt = 0.05`
/// - `scale_epsilon = 0.001`, `lift_epsilon = 0.03`
/// - `move_throttle_secs = 0.004`
/// - `pivot_y = 0.85`
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DockConfig {
    pub enabled: bool,
    pub radius: f64,
    pub max_scale: f64,
    pub base_lift_at_132: f64,
    pub stiffness: f64,
    pub min_dt: f64,
    pub max_dt: f64,
    pub scale_epsilon: f64,
    pub lift_epsilon: f64,
    pub move_throttle_secs: f64,
    pub pivot_y: f64,
}

impl Default for DockConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            radius: 115.0,
            max_scale: 1.32,
            base_lift_at_132: -4.5,
            stiffness: 24.0,
            min_dt: 0.001,
            max_dt: 0.05,
            scale_epsilon: 0.001,
            lift_epsilon: 0.03,
            move_throttle_secs: 0.004,
            pivot_y: 0.85,
        }
    }
}

impl DockConfig {
    /// Minimum allowed peak magnification factor (`FerrisBar.cs`).
    pub const MIN_MAG_SCALE: f64 = 1.10;
    /// Maximum allowed peak magnification factor (`FerrisBar.cs`).
    pub const MAX_MAG_SCALE: f64 = 1.60;

    /// Returns a copy with `max_scale` clamped to `1.10..=1.60`.
    #[inline]
    pub fn with_max_scale(mut self, max_scale: f64) -> Self {
        self.max_scale = clamp_mag_scale(max_scale);
        self
    }

    /// Peak vertical lift (negative = upward) for the configured `max_scale`.
    #[inline]
    pub fn max_lift(&self) -> f64 {
        ((self.max_scale - 1.0) / 0.32) * self.base_lift_at_132
    }

    /// Computes `(target_scale, target_lift_y)` for a horizontal distance `dist`
    /// from the cursor to an item's center using cosine-squared falloff.
    pub fn target_for_distance(&self, dist: f64) -> (f64, f64) {
        if !self.enabled || self.radius <= 0.0 || !dist.is_finite() {
            return (1.0, 0.0);
        }
        let d = dist.abs();
        if d >= self.radius {
            return (1.0, 0.0);
        }
        let cos_val = ((d / self.radius) * (PI * 0.5)).cos();
        let t = cos_val * cos_val;
        let scale = 1.0 + (self.max_scale - 1.0) * t;
        let lift = self.max_lift() * t;
        (scale, lift)
    }
}

/// Clamps magnification scale to `[1.10, 1.60]`.
#[inline]
pub fn clamp_mag_scale(scale: f64) -> f64 {
    if !scale.is_finite() {
        return 1.32;
    }
    scale.clamp(DockConfig::MIN_MAG_SCALE, DockConfig::MAX_MAG_SCALE)
}

/// Computes the frame-rate independent exponential smoothing factor
/// `1.0 - exp(-stiffness * dt)`.
#[inline]
pub fn exp_alpha(stiffness: f64, dt: f64) -> f64 {
    if dt <= 0.0 || stiffness <= 0.0 || !dt.is_finite() || !stiffness.is_finite() {
        return 0.0;
    }
    (1.0 - (-stiffness * dt).exp()).clamp(0.0, 1.0)
}

/// Frame-rate independent exponential lerp (`60 / 140 / 144 / 240 Hz`).
#[inline]
pub fn exp_lerp(current: f64, target: f64, stiffness: f64, dt: f64) -> f64 {
    current + (target - current) * exp_alpha(stiffness, dt)
}

/// Computes the default dock button `(width, height)` for a bar height.
/// Matches `FerrisBar.cs`: `height = max(34, bar_height - 10)`, `width = height + 2`.
#[inline]
pub fn default_button_size(bar_height: f64) -> (f64, f64) {
    let h = (bar_height - 10.0).max(34.0);
    (h + 2.0, h)
}

/// Formats the stacked-window badge label (`"2"`..`"9"`, `"9+"`), or `None` for `<= 1`.
#[inline]
pub fn badge_label_for_count(count: usize) -> Option<String> {
    if count <= 1 {
        None
    } else if count > 9 {
        Some("9+".to_string())
    } else {
        Some(count.to_string())
    }
}

/// Single dock slot with animated magnification state and cached center X.
#[derive(Debug, Clone, PartialEq)]
pub struct DockItem {
    pub id: String,
    /// Untransformed layout rectangle inside the dock wrap container.
    pub slot: DockRect,
    pub cur_scale: f64,
    pub target_scale: f64,
    pub cur_y: f64,
    pub target_y: f64,
    pub cached_center_x: Option<f64>,
    pub visible: bool,
    pub is_running: bool,
    pub is_active: bool,
    pub window_count: usize,
}

impl DockItem {
    pub fn new(id: impl Into<String>, slot: DockRect) -> Self {
        Self {
            id: id.into(),
            slot,
            cur_scale: 1.0,
            target_scale: 1.0,
            cur_y: 0.0,
            target_y: 0.0,
            cached_center_x: None,
            visible: true,
            is_running: false,
            is_active: false,
            window_count: 0,
        }
    }

    pub fn with_state(mut self, is_running: bool, is_active: bool, window_count: usize) -> Self {
        self.is_running = is_running;
        self.is_active = is_active;
        self.window_count = window_count;
        self
    }

    /// Returns the cached horizontal center of the untransformed slot,
    /// computing and caching it on first access.
    #[inline]
    pub fn center_x(&mut self) -> f64 {
        if let Some(cx) = self.cached_center_x {
            cx
        } else {
            let cx = self.slot.center_x();
            self.cached_center_x = Some(cx);
            cx
        }
    }

    /// Clears the cached center X so it will be recomputed after relayout.
    #[inline]
    pub fn invalidate_center(&mut self) {
        self.cached_center_x = None;
    }

    /// True if `cur_scale` / `cur_y` have not yet snapped to their targets.
    #[inline]
    pub fn is_moving(&self, scale_eps: f64, lift_eps: f64) -> bool {
        (self.target_scale - self.cur_scale).abs() > scale_eps
            || (self.target_y - self.cur_y).abs() > lift_eps
    }

    /// True if the item is exactly at rest `(1.0, 0.0)`.
    #[inline]
    pub fn is_at_rest(&self) -> bool {
        self.cur_scale == 1.0
            && self.target_scale == 1.0
            && self.cur_y == 0.0
            && self.target_y == 0.0
    }

    /// Computes the transformed bounding rectangle after applying `cur_scale`
    /// about `(0.5, pivot_y)` and translating vertically by `cur_y`.
    pub fn transformed_rect(&self, pivot_y: f64) -> DockRect {
        let s = self.cur_scale;
        let ox = self.slot.x + self.slot.w * 0.5;
        let oy = self.slot.y + self.slot.h * pivot_y;
        let w = self.slot.w * s;
        let h = self.slot.h * s;
        let x = ox - (ox - self.slot.x) * s;
        let y = oy - (oy - self.slot.y) * s + self.cur_y;
        DockRect::new(x, y, w, h)
    }

    /// Computes the active/running indicator pill rectangle in wrap coordinates.
    ///
    /// Matches `FerrisBar.cs`:
    /// - active: `16 x 3` px
    /// - running (inactive): `6 x 3` px
    /// - not running: `None`
    /// Centered horizontally, `2.0` px above the bottom edge of the item.
    pub fn active_pill_rect(&self, pivot_y: f64) -> Option<DockRect> {
        let base_w = if self.is_active {
            16.0
        } else if self.is_running {
            6.0
        } else {
            return None;
        };
        const BASE_H: f64 = 3.0;
        const BOTTOM_MARGIN: f64 = 2.0;

        let s = self.cur_scale;
        let bounds = self.transformed_rect(pivot_y);
        let w = base_w * s;
        let h = BASE_H * s;
        let x = bounds.center_x() - w * 0.5;
        let y = bounds.bottom() - (BOTTOM_MARGIN + BASE_H) * s;
        Some(DockRect::new(x, y, w, h))
    }

    /// Computes the stacked-window count badge rectangle in wrap coordinates.
    ///
    /// Matches `FerrisBar.cs`:
    /// - hidden (`None`) when `window_count <= 1`
    /// - `height = 13.0`, `min_width = 13.0` (`17.0` for `"9+"`), top-right
    ///   with `1.0` px inset, scaled alongside the dock item.
    pub fn badge_rect(&self, pivot_y: f64) -> Option<DockRect> {
        let label = badge_label_for_count(self.window_count)?;
        const BASE_H: f64 = 13.0;
        const MIN_W: f64 = 13.0;
        const MARGIN: f64 = 1.0;

        let base_w = if label.len() > 1 { 17.0 } else { MIN_W };
        let s = self.cur_scale;
        let bounds = self.transformed_rect(pivot_y);
        let w = base_w * s;
        let h = BASE_H * s;
        let x = bounds.right() - (MARGIN * s) - w;
        let y = bounds.y + MARGIN * s;
        Some(DockRect::new(x, y, w, h))
    }

    /// Returns the display label for the item's count badge, if visible.
    #[inline]
    pub fn badge_label(&self) -> Option<String> {
        badge_label_for_count(self.window_count)
    }
}

/// Lays out a slice of `DockItem`s horizontally, centered within `bar_width`,
/// vertically centered within `bar_height`, and invalidates cached centers.
///
/// Returns the total strip width (including margins between items).
pub fn layout_centered_strip(
    items: &mut [DockItem],
    bar_width: f64,
    bar_height: f64,
    margin_x: f64,
) -> f64 {
    let visible_count = items.iter().filter(|it| it.visible).count();
    if visible_count == 0 {
        return 0.0;
    }
    let gap = margin_x.max(0.0) * 2.0;
    let total_items_w: f64 = items.iter().filter(|it| it.visible).map(|it| it.slot.w).sum();
    let total_w = total_items_w + gap * (visible_count.saturating_sub(1) as f64);

    let mut cursor_x = (bar_width - total_w) * 0.5;
    for item in items.iter_mut() {
        item.invalidate_center();
        if !item.visible {
            continue;
        }
        item.slot.x = cursor_x;
        item.slot.y = (bar_height - item.slot.h) * 0.5;
        cursor_x += item.slot.w + gap;
    }
    total_w
}

/// Coordinates dock magnification targets, frame-rate independent animation,
/// idle convergence detection (0 FPS sleep), hit-testing, and overlay rects.
#[derive(Debug, Clone)]
pub struct DockAnimator {
    config: DockConfig,
    items: Vec<DockItem>,
    animating: bool,
    last_mouse_calc: Option<f64>,
}

impl DockAnimator {
    pub fn new(config: DockConfig) -> Self {
        Self {
            config: config.with_max_scale(config.max_scale),
            items: Vec::new(),
            animating: false,
            last_mouse_calc: None,
        }
    }

    pub fn with_items(config: DockConfig, items: Vec<DockItem>) -> Self {
        let mut anim = Self::new(config);
        anim.set_items(items);
        anim
    }

    #[inline]
    pub fn config(&self) -> &DockConfig {
        &self.config
    }

    #[inline]
    pub fn items(&self) -> &[DockItem] {
        &self.items
    }

    #[inline]
    pub fn items_mut(&mut self) -> &mut [DockItem] {
        &mut self.items
    }

    /// True while at least one item is actively animating toward its target.
    /// When `false`, the host render loop should stop ticking and sleep at 0 FPS.
    #[inline]
    pub fn is_animating(&self) -> bool {
        self.animating
    }

    /// Replaces the dock items, invalidates cached centers, and updates
    /// whether the animation loop needs to run.
    pub fn set_items(&mut self, mut items: Vec<DockItem>) {
        let mut any_pending = false;
        for item in &mut items {
            item.invalidate_center();
            if item.is_moving(self.config.scale_epsilon, self.config.lift_epsilon)
                || item.cur_scale != item.target_scale
                || item.cur_y != item.target_y
            {
                any_pending = true;
            }
        }
        self.items = items;
        self.animating = any_pending;
        self.last_mouse_calc = None;
    }

    /// Enables or disables magnification. Disabling resets all items to rest.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.config.enabled = enabled;
        if !enabled {
            self.reset();
        }
    }

    /// Updates peak magnification scale (clamped to `1.10..=1.60`).
    pub fn set_max_scale(&mut self, max_scale: f64) {
        self.config.max_scale = clamp_mag_scale(max_scale);
    }

    /// Invalidates all cached slot center X values (call on layout/resize/DPI change).
    pub fn invalidate_centers(&mut self) {
        for item in &mut self.items {
            item.invalidate_center();
        }
    }

    /// Computes and caches center X for all visible items with positive width.
    pub fn ensure_centers_cached(&mut self) {
        for item in &mut self.items {
            if item.visible && !item.slot.is_empty() {
                let _ = item.center_x();
            }
        }
    }

    /// Updates magnification targets for cursor position `mouse_x` at timestamp
    /// `now_secs`, throttling updates by `config.move_throttle_secs` (default 4 ms).
    ///
    /// Returns `true` if any item's target changed (and wakes the animation loop).
    pub fn update_mouse(&mut self, mouse_x: f64, now_secs: f64) -> bool {
        if !self.config.enabled {
            return false;
        }
        if let Some(last) = self.last_mouse_calc {
            if now_secs >= last && (now_secs - last) < self.config.move_throttle_secs {
                return false;
            }
        }
        self.last_mouse_calc = Some(now_secs);
        self.update_mouse_unthrottled(mouse_x)
    }

    /// Updates magnification targets immediately without mouse-move throttling.
    ///
    /// Returns `true` if any item's target changed (and wakes the animation loop).
    pub fn update_mouse_unthrottled(&mut self, mouse_x: f64) -> bool {
        if !self.config.enabled {
            return false;
        }
        let scale_eps = self.config.scale_epsilon;
        let lift_eps = self.config.lift_epsilon;
        let cfg = self.config;
        let mut any_changed = false;

        for item in &mut self.items {
            if !item.visible || item.slot.w <= 0.0 {
                continue;
            }
            let cx = item.center_x();
            let dist = (mouse_x - cx).abs();
            let (new_scale, new_lift) = cfg.target_for_distance(dist);

            if (new_scale - item.target_scale).abs() > scale_eps
                || (new_lift - item.target_y).abs() > lift_eps
            {
                item.target_scale = new_scale;
                item.target_y = new_lift;
                any_changed = true;
            }
        }

        if any_changed {
            self.animating = true;
        }
        any_changed
    }

    /// Sets every item's target back to rest `(scale = 1.0, y = 0.0)`.
    ///
    /// Returns `true` if any item needs to animate back to rest.
    pub fn reset(&mut self) -> bool {
        let mut needs_anim = false;
        for item in &mut self.items {
            if item.target_scale != 1.0
                || item.target_y != 0.0
                || item.cur_scale != 1.0
                || item.cur_y != 0.0
            {
                item.target_scale = 1.0;
                item.target_y = 0.0;
                needs_anim = true;
            }
        }
        self.animating = needs_anim;
        needs_anim
    }

    /// Advances all dock items by `dt_secs` (clamped to `[min_dt, max_dt]`)
    /// using frame-rate independent exponential smoothing.
    ///
    /// When every item converges within `scale_epsilon` / `lift_epsilon`, it
    /// snaps cleanly to its target and sets `animating = false` so the render
    /// loop can sleep at 0 FPS.
    ///
    /// Returns `self.is_animating()` (`true` = keep ticking, `false` = sleep).
    pub fn step(&mut self, dt_secs: f64) -> bool {
        let dt = if dt_secs.is_finite() {
            dt_secs.clamp(self.config.min_dt, self.config.max_dt)
        } else {
            self.config.min_dt
        };

        let alpha = exp_alpha(self.config.stiffness, dt);
        let scale_eps = self.config.scale_epsilon;
        let lift_eps = self.config.lift_epsilon;
        let mut any_moving = false;

        for item in &mut self.items {
            let ds = item.target_scale - item.cur_scale;
            let dy = item.target_y - item.cur_y;

            if ds.abs() > scale_eps || dy.abs() > lift_eps {
                item.cur_scale += ds * alpha;
                item.cur_y += dy * alpha;
                any_moving = true;
            } else if item.cur_scale != item.target_scale || item.cur_y != item.target_y {
                item.cur_scale = item.target_scale;
                item.cur_y = item.target_y;
            }
        }

        self.animating = any_moving;
        any_moving
    }

    /// Hit-tests `(x, y)` against visible items' **transformed** bounds.
    /// If magnified items overlap, picks the one whose center X is closest to `x`.
    pub fn hit_test(&self, x: f64, y: f64) -> Option<usize> {
        let mut best: Option<(usize, f64)> = None;
        for (idx, item) in self.items.iter().enumerate() {
            if !item.visible || item.slot.is_empty() {
                continue;
            }
            let rect = item.transformed_rect(self.config.pivot_y);
            if rect.contains(x, y) {
                let dist = (x - rect.center_x()).abs();
                match best {
                    None => best = Some((idx, dist)),
                    Some((_, best_dist)) if dist < best_dist => best = Some((idx, dist)),
                    _ => {}
                }
            }
        }
        best.map(|(idx, _)| idx)
    }

    /// Hit-tests `(x, y)` against visible items' **untransformed** layout slots.
    pub fn hit_test_slot(&self, x: f64, y: f64) -> Option<usize> {
        self.items
            .iter()
            .position(|item| item.visible && item.slot.contains(x, y))
    }

    /// Returns the active/running pill rectangle for item `index`, if visible.
    pub fn active_pill_rect(&self, index: usize) -> Option<DockRect> {
        let item = self.items.get(index)?;
        if !item.visible {
            return None;
        }
        item.active_pill_rect(self.config.pivot_y)
    }

    /// Returns the stacked-window badge rectangle for item `index`, if `count > 1`.
    pub fn badge_rect(&self, index: usize) -> Option<DockRect> {
        let item = self.items.get(index)?;
        if !item.visible {
            return None;
        }
        item.badge_rect(self.config.pivot_y)
    }

    /// Returns the badge text for item `index`, if `count > 1`.
    pub fn badge_label(&self, index: usize) -> Option<String> {
        let item = self.items.get(index)?;
        if !item.visible {
            return None;
        }
        item.badge_label()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_dock(count: usize) -> DockAnimator {
        let (bw, bh) = default_button_size(48.0);
        let mut items: Vec<DockItem> = (0..count)
            .map(|i| DockItem::new(format!("app-{i}"), DockRect::new(0.0, 0.0, bw, bh)))
            .collect();
        layout_centered_strip(&mut items, 800.0, 48.0, 2.0);
        DockAnimator::with_items(DockConfig::default(), items)
    }

    #[test]
    fn exp_lerp_is_frame_rate_independent() {
        let s60 = (0..6).fold(1.0, |v, _| exp_lerp(v, 1.32, 24.0, 1.0 / 60.0));
        let s144 = (0..14).fold(1.0, |v, _| exp_lerp(v, 1.32, 24.0, 1.0 / 144.0));
        let s240 = (0..24).fold(1.0, |v, _| exp_lerp(v, 1.32, 24.0, 1.0 / 240.0));
        // Over ~0.1s all refresh rates converge to roughly the same value.
        assert!((s60 - s240).abs() < 0.02, "s60={s60} s240={s240}");
        assert!((s144 - s240).abs() < 0.02, "s144={s144} s240={s240}");
        assert_eq!(exp_lerp(1.0, 2.0, 24.0, 0.0), 1.0);
    }

    #[test]
    fn config_clamps_mag_scale_and_computes_cosine_falloff() {
        let low = DockConfig::default().with_max_scale(0.5);
        assert_eq!(low.max_scale, 1.10);
        let high = DockConfig::default().with_max_scale(3.0);
        assert_eq!(high.max_scale, 1.60);

        let cfg = DockConfig::default();
        let (s0, y0) = cfg.target_for_distance(0.0);
        assert!((s0 - 1.32).abs() < 1e-9);
        assert!((y0 - (-4.5)).abs() < 1e-9);

        let (s_mid, _) = cfg.target_for_distance(cfg.radius * 0.5);
        assert!((s_mid - 1.16).abs() < 1e-9);

        let (s_out, y_out) = cfg.target_for_distance(cfg.radius);
        assert_eq!((s_out, y_out), (1.0, 0.0));
        assert_eq!(cfg.target_for_distance(cfg.radius + 50.0), (1.0, 0.0));
    }

    #[test]
    fn caches_and_invalidates_slot_centers() {
        let mut dock = sample_dock(3);
        assert!(dock.items().iter().all(|it| it.cached_center_x.is_none()));

        dock.ensure_centers_cached();
        let c0 = dock.items()[0].cached_center_x.unwrap();
        let c1 = dock.items()[1].cached_center_x.unwrap();
        let c2 = dock.items()[2].cached_center_x.unwrap();
        assert!(c0 < c1 && c1 < c2);

        // Moving slot without invalidating keeps cached center.
        let old_x = dock.items()[0].slot.x;
        dock.items_mut()[0].slot.x += 50.0;
        assert_eq!(dock.items_mut()[0].center_x(), c0);

        // Invalidating recomputes from new slot position.
        dock.invalidate_centers();
        assert!(dock.items()[0].cached_center_x.is_none());
        assert!((dock.items_mut()[0].center_x() - (c0 + 50.0)).abs() < 1e-9);
        dock.items_mut()[0].slot.x = old_x;
    }

    #[test]
    fn mouse_update_throttles_and_wakes_loop() {
        let mut dock = sample_dock(5);
        assert!(!dock.is_animating());

        let cx = dock.items()[2].slot.center_x();
        assert!(dock.update_mouse(cx, 1.000));
        assert!(dock.is_animating());
        assert!((dock.items()[2].target_scale - 1.32).abs() < 1e-9);

        // Within 4 ms throttle window -> ignored.
        let cx0 = dock.items()[0].slot.center_x();
        assert!(!dock.update_mouse(cx0, 1.002));
        assert!((dock.items()[2].target_scale - 1.32).abs() < 1e-9);

        // After throttle window -> accepted.
        assert!(dock.update_mouse(cx0, 1.005));
        assert!((dock.items()[0].target_scale - 1.32).abs() < 1e-9);
    }

    #[test]
    fn idle_convergence_stops_render_loop_at_zero_fps() {
        let mut dock = sample_dock(4);
        let cx = dock.items()[1].slot.center_x();
        assert!(dock.update_mouse_unthrottled(cx));
        assert!(dock.is_animating());

        // Step at 60 Hz until converged.
        let mut ticks = 0;
        while dock.step(1.0 / 60.0) {
            ticks += 1;
            assert!(ticks < 120, "failed to converge within 2s");
        }
        assert!(!dock.is_animating());
        assert_eq!(dock.items()[1].cur_scale, dock.items()[1].target_scale);
        assert_eq!(dock.items()[1].cur_y, dock.items()[1].target_y);

        // Reset animates back to rest and converges back to 0 FPS sleep.
        assert!(dock.reset());
        assert!(dock.is_animating());
        let mut reset_ticks = 0;
        while dock.step(1.0 / 60.0) {
            reset_ticks += 1;
            assert!(reset_ticks < 120, "reset failed to converge within 2s");
        }
        assert!(!dock.is_animating());
        assert!(dock.items().iter().all(|it| it.is_at_rest()));
    }

    #[test]
    fn hit_testing_uses_transformed_bounds_and_prefers_closest_center() {
        let mut dock = sample_dock(5);
        let mid_cx = dock.items()[2].slot.center_x();
        let mid_cy = dock.items()[2].slot.center_y();

        // Untransformed slot hit.
        assert_eq!(dock.hit_test_slot(mid_cx, mid_cy), Some(2));
        assert_eq!(dock.hit_test(mid_cx, mid_cy), Some(2));
        assert_eq!(dock.hit_test(10.0, mid_cy), None);

        // Magnify item 2 upward and outward.
        dock.update_mouse_unthrottled(mid_cx);
        for _ in 0..60 {
            dock.step(1.0 / 60.0);
        }
        let base_top = dock.items()[2].slot.y;
        let transformed = dock.items()[2].transformed_rect(dock.config().pivot_y);
        assert!(transformed.y < base_top);
        assert!(transformed.w > dock.items()[2].slot.w);

        // Point lifted above the original slot hits the magnified item.
        assert_eq!(dock.hit_test_slot(mid_cx, base_top - 2.0), None);
        assert_eq!(dock.hit_test(mid_cx, base_top - 2.0), Some(2));
    }

    #[test]
    fn active_pill_and_badge_rects_match_item_state() {
        let mut dock = sample_dock(3);
        dock.items_mut()[0] = dock.items()[0].clone().with_state(false, false, 0);
        dock.items_mut()[1] = dock.items()[1].clone().with_state(true, false, 3);
        dock.items_mut()[2] = dock.items()[2].clone().with_state(true, true, 12);

        // Not running: no pill, no badge.
        assert_eq!(dock.active_pill_rect(0), None);
        assert_eq!(dock.badge_rect(0), None);
        assert_eq!(dock.badge_label(0), None);

        // Running inactive with 3 windows: 6x3 pill, 13x13 badge "3".
        let p1 = dock.active_pill_rect(1).unwrap();
        assert!((p1.w - 6.0).abs() < 1e-9);
        assert!((p1.h - 3.0).abs() < 1e-9);
        assert!((p1.center_x() - dock.items()[1].slot.center_x()).abs() < 1e-9);
        assert_eq!(dock.badge_label(1).as_deref(), Some("3"));
        let b1 = dock.badge_rect(1).unwrap();
        assert!((b1.w - 13.0).abs() < 1e-9);
        assert!((b1.h - 13.0).abs() < 1e-9);

        // Active with 12 windows: 16x3 pill, wider badge "9+".
        let p2 = dock.active_pill_rect(2).unwrap();
        assert!((p2.w - 16.0).abs() < 1e-9);
        assert!((p2.h - 3.0).abs() < 1e-9);
        assert_eq!(dock.badge_label(2).as_deref(), Some("9+"));
        let b2 = dock.badge_rect(2).unwrap();
        assert!(b2.w > b1.w);
        assert!((b2.right() - (dock.items()[2].slot.right() - 1.0)).abs() < 1e-9);
    }

    #[test]
    fn disabled_dock_ignores_mouse_and_resets() {
        let mut dock = sample_dock(3);
        let cx = dock.items()[1].slot.center_x();
        assert!(dock.update_mouse_unthrottled(cx));
        dock.step(1.0 / 60.0);
        assert!(dock.items()[1].cur_scale > 1.0);

        dock.set_enabled(false);
        assert!(!dock.update_mouse_unthrottled(cx));
        assert_eq!(dock.items()[1].target_scale, 1.0);
        assert_eq!(dock.items()[1].target_y, 0.0);
        while dock.step(1.0 / 60.0) {}
        assert!(dock.items()[1].is_at_rest());
    }

    #[test]
    fn default_button_size_and_badge_labels() {
        assert_eq!(default_button_size(48.0), (40.0, 38.0));
        assert_eq!(default_button_size(30.0), (36.0, 34.0));
        assert_eq!(badge_label_for_count(0), None);
        assert_eq!(badge_label_for_count(1), None);
        assert_eq!(badge_label_for_count(2).as_deref(), Some("2"));
        assert_eq!(badge_label_for_count(9).as_deref(), Some("9"));
        assert_eq!(badge_label_for_count(10).as_deref(), Some("9+"));
    }
}
