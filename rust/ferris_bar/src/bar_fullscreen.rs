//! Fullscreen auto-hide state machine for native Rust FerrisBar.
//!
//! Pure `std` port of the fullscreen detection and hide/restore logic in
//! `FerrisBar.cs` (`IsPrimaryForegroundFullscreen`, `SetFullscreenHidden`,
//! `ABN_FULLSCREENAPP`, and the 250 ms polling timer).
//!
//! Features:
//! - [`Rect`] and [`is_rect_covering_monitor`] with configurable edge tolerance.
//! - [`ForegroundSample`] and [`is_ignored_shell_class`] for Win32-independent checks.
//! - [`FullscreenState`] (`Visible` / `Hidden`) with configurable enter/exit debounce ticks.
//! - Tray/launcher popup-open suppression during polling.
//! - [`TimerPauseFlags`] for pausing/resuming non-essential timers when hidden.

/// Integer screen-space rectangle matching Win32 `RECT` (`left`, `top`, `right`, `bottom`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    /// Creates a new rectangle.
    #[inline]
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    /// Returns the rectangle width (clamped at 0 for inverted rects).
    #[inline]
    pub const fn width(self) -> i32 {
        let w = self.right.saturating_sub(self.left);
        if w > 0 { w } else { 0 }
    }

    /// Returns the rectangle height (clamped at 0 for inverted rects).
    #[inline]
    pub const fn height(self) -> i32 {
        let h = self.bottom.saturating_sub(self.top);
        if h > 0 { h } else { 0 }
    }

    /// Returns `true` if the rectangle has zero or negative area.
    #[inline]
    pub const fn is_empty(self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }
}

/// Default edge tolerance (in pixels) matching `FerrisBar.cs` (`+1` / `-1`).
pub const DEFAULT_COVER_TOLERANCE_PX: i32 = 1;

/// Returns `true` when `window` covers the entire `monitor` rectangle within `tolerance` pixels.
///
/// Negative tolerances are clamped to `0`. Empty/inverted monitor rectangles return `false`.
pub fn is_rect_covering_monitor(window: Rect, monitor: Rect, tolerance: i32) -> bool {
    if monitor.is_empty() || window.is_empty() {
        return false;
    }
    let tol = if tolerance > 0 { tolerance } else { 0 };
    window.left <= monitor.left.saturating_add(tol)
        && window.top <= monitor.top.saturating_add(tol)
        && window.right >= monitor.right.saturating_sub(tol)
        && window.bottom >= monitor.bottom.saturating_sub(tol)
}

/// Returns `true` for desktop/shell window classes that must never trigger fullscreen auto-hide.
///
/// Matches `FerrisBar.cs`: `Progman`, `WorkerW`, `Shell_TrayWnd`, `Shell_SecondaryTrayWnd`.
pub fn is_ignored_shell_class(class_name: &str) -> bool {
    matches!(
        class_name,
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
    )
}

/// Pure snapshot of the current foreground window for fullscreen evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ForegroundSample {
    pub is_valid_hwnd: bool,
    pub is_self_window: bool,
    pub is_visible: bool,
    pub is_minimized: bool,
    pub is_self_pid: bool,
    pub is_ignored_class: bool,
    pub is_primary_monitor: bool,
    pub window_rect: Rect,
    pub monitor_rect: Rect,
}

impl ForegroundSample {
    /// Returns `true` if this sample represents a fullscreen window covering the primary monitor.
    pub fn is_covering_primary_fullscreen(&self, tolerance: i32) -> bool {
        if !self.is_valid_hwnd
            || self.is_self_window
            || !self.is_visible
            || self.is_minimized
            || self.is_self_pid
            || self.is_ignored_class
            || !self.is_primary_monitor
        {
            return false;
        }
        is_rect_covering_monitor(self.window_rect, self.monitor_rect, tolerance)
    }
}

/// Visibility state of the bar with respect to fullscreen detection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FullscreenState {
    #[default]
    Visible,
    Hidden,
}

/// State transition emitted by [`FullscreenController`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FullscreenTransition {
    None,
    EnterFullscreen,
    ExitFullscreen,
}

/// Pause/resume flags controlling non-essential timers and edge actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TimerPauseFlags {
    /// Pause periodic clock/app-list refresh (500 ms timer in `FerrisBar.cs`).
    pub pause_clock_and_apps: bool,
    /// Stop dock magnification render loop (`CompositionTarget.Rendering`).
    pub pause_dock_animation: bool,
    /// Pause background network icon polling.
    pub pause_network_poll: bool,
    /// Pause periodic working-set memory trimming while hidden.
    pub pause_memory_trim: bool,
    /// Whether the bar window itself should be hidden.
    pub should_hide_bar: bool,
    /// Edge action: close any open tray/launcher popup when entering fullscreen.
    pub should_close_popup: bool,
    /// Edge action: trim working set once when entering fullscreen.
    pub should_trim_memory_once: bool,
    /// Edge action: restore topmost, re-apply AppBar rect, and refresh bar on exit.
    pub should_restore_and_refresh: bool,
}

impl TimerPauseFlags {
    /// Steady-state flags when the bar is visible and timers are active.
    pub const fn active() -> Self {
        Self {
            pause_clock_and_apps: false,
            pause_dock_animation: false,
            pause_network_poll: false,
            pause_memory_trim: false,
            should_hide_bar: false,
            should_close_popup: false,
            should_trim_memory_once: false,
            should_restore_and_refresh: false,
        }
    }

    /// Steady-state flags when a fullscreen app is active and the bar is hidden.
    pub const fn paused() -> Self {
        Self {
            pause_clock_and_apps: true,
            pause_dock_animation: true,
            pause_network_poll: true,
            pause_memory_trim: true,
            should_hide_bar: true,
            should_close_popup: false,
            should_trim_memory_once: false,
            should_restore_and_refresh: false,
        }
    }

    /// Flags emitted on the `Visible -> Hidden` edge.
    pub const fn on_enter() -> Self {
        Self {
            pause_clock_and_apps: true,
            pause_dock_animation: true,
            pause_network_poll: true,
            pause_memory_trim: true,
            should_hide_bar: true,
            should_close_popup: true,
            should_trim_memory_once: true,
            should_restore_and_refresh: false,
        }
    }

    /// Flags emitted on the `Hidden -> Visible` edge.
    pub const fn on_exit() -> Self {
        Self {
            pause_clock_and_apps: false,
            pause_dock_animation: false,
            pause_network_poll: false,
            pause_memory_trim: false,
            should_hide_bar: false,
            should_close_popup: false,
            should_trim_memory_once: false,
            should_restore_and_refresh: true,
        }
    }

    /// Returns `true` if any non-essential timer is paused.
    #[inline]
    pub const fn any_paused(self) -> bool {
        self.pause_clock_and_apps
            || self.pause_dock_animation
            || self.pause_network_poll
            || self.pause_memory_trim
    }

    /// Returns a copy with one-shot edge action flags cleared.
    #[inline]
    pub const fn steady_state(self) -> Self {
        Self {
            should_close_popup: false,
            should_trim_memory_once: false,
            should_restore_and_refresh: false,
            ..self
        }
    }
}

/// Configuration for [`FullscreenController`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FullscreenConfig {
    /// Consecutive fullscreen poll ticks required to hide the bar.
    pub enter_debounce_ticks: u32,
    /// Consecutive non-fullscreen poll ticks required to restore the bar.
    pub exit_debounce_ticks: u32,
    /// Pixel tolerance passed to [`is_rect_covering_monitor`].
    pub cover_tolerance_px: i32,
    /// If `true`, polling ticks are suppressed while a bar popup is open.
    pub respect_popup_open: bool,
}

impl Default for FullscreenConfig {
    fn default() -> Self {
        Self {
            enter_debounce_ticks: 2,
            exit_debounce_ticks: 2,
            cover_tolerance_px: DEFAULT_COVER_TOLERANCE_PX,
            respect_popup_open: true,
        }
    }
}

/// Fullscreen auto-hide state machine with debounce, popup suppression, and timer pause flags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FullscreenController {
    state: FullscreenState,
    config: FullscreenConfig,
    popup_open: bool,
    pending_enter_ticks: u32,
    pending_exit_ticks: u32,
    timer_flags: TimerPauseFlags,
    shell_notify_active: bool,
}

impl Default for FullscreenController {
    fn default() -> Self {
        Self::new(FullscreenConfig::default())
    }
}

impl FullscreenController {
    /// Creates a new controller starting in [`FullscreenState::Visible`].
    pub fn new(config: FullscreenConfig) -> Self {
        Self {
            state: FullscreenState::Visible,
            config,
            popup_open: false,
            pending_enter_ticks: 0,
            pending_exit_ticks: 0,
            timer_flags: TimerPauseFlags::active(),
            shell_notify_active: false,
        }
    }

    /// Returns the current [`FullscreenState`].
    #[inline]
    pub fn state(&self) -> FullscreenState {
        self.state
    }

    /// Returns `true` when the bar is hidden for a fullscreen window.
    #[inline]
    pub fn is_hidden(&self) -> bool {
        self.state == FullscreenState::Hidden
    }

    /// Returns the active configuration.
    #[inline]
    pub fn config(&self) -> FullscreenConfig {
        self.config
    }

    /// Returns `true` if a bar popup is currently marked open.
    #[inline]
    pub fn is_popup_open(&self) -> bool {
        self.popup_open
    }

    /// Updates popup-open state.
    ///
    /// Opening a popup clears pending enter-debounce ticks so a partially accrued
    /// transition cannot fire immediately after closing the popup.
    pub fn set_popup_open(&mut self, open: bool) {
        self.popup_open = open;
        if open {
            self.pending_enter_ticks = 0;
        }
    }

    /// Returns the current [`TimerPauseFlags`] (including edge flags from the last transition).
    #[inline]
    pub fn timer_flags(&self) -> TimerPauseFlags {
        self.timer_flags
    }

    /// Returns `true` if non-essential timers should currently be paused.
    #[inline]
    pub fn timers_paused(&self) -> bool {
        self.timer_flags.any_paused()
    }

    /// Returns consecutive fullscreen ticks accrued while visible.
    #[inline]
    pub fn pending_enter_ticks(&self) -> u32 {
        self.pending_enter_ticks
    }

    /// Returns consecutive non-fullscreen ticks accrued while hidden.
    #[inline]
    pub fn pending_exit_ticks(&self) -> u32 {
        self.pending_exit_ticks
    }

    /// Returns `true` if the shell last reported `ABN_FULLSCREENAPP` as active.
    #[inline]
    pub fn shell_notify_active(&self) -> bool {
        self.shell_notify_active
    }

    /// Advances the state machine by one poll tick using a raw fullscreen boolean.
    pub fn tick(&mut self, detected_fullscreen: bool) -> FullscreenTransition {
        self.timer_flags = self.timer_flags.steady_state();

        if self.config.respect_popup_open && self.popup_open {
            return FullscreenTransition::None;
        }

        let effective_fs = detected_fullscreen || self.shell_notify_active;
        match (self.state, effective_fs) {
            (FullscreenState::Visible, true) => {
                self.pending_exit_ticks = 0;
                self.pending_enter_ticks = self.pending_enter_ticks.saturating_add(1);
                let threshold = self.config.enter_debounce_ticks.max(1);
                if self.pending_enter_ticks >= threshold {
                    self.apply_enter()
                } else {
                    FullscreenTransition::None
                }
            }
            (FullscreenState::Visible, false) => {
                self.pending_enter_ticks = 0;
                self.pending_exit_ticks = 0;
                FullscreenTransition::None
            }
            (FullscreenState::Hidden, false) => {
                self.pending_enter_ticks = 0;
                self.pending_exit_ticks = self.pending_exit_ticks.saturating_add(1);
                let threshold = self.config.exit_debounce_ticks.max(1);
                if self.pending_exit_ticks >= threshold {
                    self.apply_exit()
                } else {
                    FullscreenTransition::None
                }
            }
            (FullscreenState::Hidden, true) => {
                self.pending_enter_ticks = 0;
                self.pending_exit_ticks = 0;
                FullscreenTransition::None
            }
        }
    }

    /// Advances the state machine using a [`ForegroundSample`].
    pub fn tick_sample(&mut self, sample: &ForegroundSample) -> FullscreenTransition {
        let detected = sample.is_covering_primary_fullscreen(self.config.cover_tolerance_px);
        self.tick(detected)
    }

    /// Handles Windows shell `ABN_FULLSCREENAPP` notifications immediately (no debounce).
    ///
    /// Mirrors `FerrisBar.cs`: entering fullscreen sets `should_close_popup` and
    /// `should_trim_memory_once`; exiting restores the bar and requests a refresh.
    pub fn on_shell_fullscreen_app(&mut self, active: bool) -> FullscreenTransition {
        self.shell_notify_active = active;
        self.timer_flags = self.timer_flags.steady_state();

        if active {
            self.pending_enter_ticks = 0;
            self.pending_exit_ticks = 0;
            if self.state == FullscreenState::Visible {
                self.popup_open = false;
                self.apply_enter()
            } else {
                FullscreenTransition::None
            }
        } else {
            self.pending_enter_ticks = 0;
            self.pending_exit_ticks = 0;
            if self.state == FullscreenState::Hidden {
                self.apply_exit()
            } else {
                FullscreenTransition::None
            }
        }
    }

    /// Resets the controller to [`FullscreenState::Visible`] and clears all counters.
    pub fn reset(&mut self) {
        self.state = FullscreenState::Visible;
        self.popup_open = false;
        self.pending_enter_ticks = 0;
        self.pending_exit_ticks = 0;
        self.shell_notify_active = false;
        self.timer_flags = TimerPauseFlags::active();
    }

    fn apply_enter(&mut self) -> FullscreenTransition {
        self.state = FullscreenState::Hidden;
        self.pending_enter_ticks = 0;
        self.pending_exit_ticks = 0;
        self.timer_flags = TimerPauseFlags::on_enter();
        FullscreenTransition::EnterFullscreen
    }

    fn apply_exit(&mut self) -> FullscreenTransition {
        self.state = FullscreenState::Visible;
        self.pending_enter_ticks = 0;
        self.pending_exit_ticks = 0;
        self.timer_flags = TimerPauseFlags::on_exit();
        FullscreenTransition::ExitFullscreen
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PRIMARY_1080P: Rect = Rect::new(0, 0, 1920, 1080);

    fn fullscreen_sample(window_rect: Rect) -> ForegroundSample {
        ForegroundSample {
            is_valid_hwnd: true,
            is_self_window: false,
            is_visible: true,
            is_minimized: false,
            is_self_pid: false,
            is_ignored_class: false,
            is_primary_monitor: true,
            window_rect,
            monitor_rect: PRIMARY_1080P,
        }
    }

    #[test]
    fn rect_covering_monitor_exact_and_tolerance() {
        assert!(is_rect_covering_monitor(PRIMARY_1080P, PRIMARY_1080P, 0));
        assert!(is_rect_covering_monitor(
            Rect::new(-8, -8, 1928, 1088),
            PRIMARY_1080P,
            0
        ));
        // 1px inset allowed with default tolerance=1, rejected with tolerance=0
        let inset_1px = Rect::new(1, 1, 1919, 1079);
        assert!(is_rect_covering_monitor(
            inset_1px,
            PRIMARY_1080P,
            DEFAULT_COVER_TOLERANCE_PX
        ));
        assert!(!is_rect_covering_monitor(inset_1px, PRIMARY_1080P, 0));
        // 2px inset rejected with tolerance=1
        assert!(!is_rect_covering_monitor(
            Rect::new(2, 0, 1920, 1080),
            PRIMARY_1080P,
            DEFAULT_COVER_TOLERANCE_PX
        ));
    }

    #[test]
    fn rect_covering_monitor_handles_negative_coords_and_empty_rects() {
        let secondary = Rect::new(-1920, 0, 0, 1080);
        assert!(is_rect_covering_monitor(secondary, secondary, 1));
        assert!(!is_rect_covering_monitor(
            Rect::new(-1918, 0, 0, 1080),
            secondary,
            1
        ));
        assert!(!is_rect_covering_monitor(
            Rect::new(0, 0, 0, 1080),
            PRIMARY_1080P,
            1
        ));
        assert!(!is_rect_covering_monitor(
            PRIMARY_1080P,
            Rect::new(0, 0, 0, 0),
            1
        ));
    }

    #[test]
    fn ignored_shell_classes_match_ferris_bar() {
        assert!(is_ignored_shell_class("Progman"));
        assert!(is_ignored_shell_class("WorkerW"));
        assert!(is_ignored_shell_class("Shell_TrayWnd"));
        assert!(is_ignored_shell_class("Shell_SecondaryTrayWnd"));
        assert!(!is_ignored_shell_class("Chrome_WidgetWin_1"));
        assert!(!is_ignored_shell_class("CabinetWClass"));
    }

    #[test]
    fn foreground_sample_filters_non_qualifying_windows() {
        let base = fullscreen_sample(PRIMARY_1080P);
        assert!(base.is_covering_primary_fullscreen(1));

        let mut s = base;
        s.is_valid_hwnd = false;
        assert!(!s.is_covering_primary_fullscreen(1));

        let mut s = base;
        s.is_self_window = true;
        assert!(!s.is_covering_primary_fullscreen(1));

        let mut s = base;
        s.is_visible = false;
        assert!(!s.is_covering_primary_fullscreen(1));

        let mut s = base;
        s.is_minimized = true;
        assert!(!s.is_covering_primary_fullscreen(1));

        let mut s = base;
        s.is_self_pid = true;
        assert!(!s.is_covering_primary_fullscreen(1));

        let mut s = base;
        s.is_ignored_class = true;
        assert!(!s.is_covering_primary_fullscreen(1));

        let mut s = base;
        s.is_primary_monitor = false;
        assert!(!s.is_covering_primary_fullscreen(1));
    }

    #[test]
    fn debounce_enter_and_exit_ticks() {
        let mut ctrl = FullscreenController::new(FullscreenConfig {
            enter_debounce_ticks: 3,
            exit_debounce_ticks: 2,
            cover_tolerance_px: 1,
            respect_popup_open: true,
        });

        assert_eq!(ctrl.state(), FullscreenState::Visible);
        assert!(!ctrl.timers_paused());

        // Single flicker does not trigger fullscreen
        assert_eq!(ctrl.tick(true), FullscreenTransition::None);
        assert_eq!(ctrl.pending_enter_ticks(), 1);
        assert_eq!(ctrl.tick(false), FullscreenTransition::None);
        assert_eq!(ctrl.pending_enter_ticks(), 0);

        // 3 consecutive fullscreen ticks transition to Hidden
        assert_eq!(ctrl.tick(true), FullscreenTransition::None);
        assert_eq!(ctrl.tick(true), FullscreenTransition::None);
        assert_eq!(ctrl.tick(true), FullscreenTransition::EnterFullscreen);
        assert_eq!(ctrl.state(), FullscreenState::Hidden);
        assert!(ctrl.timers_paused());
        assert!(ctrl.timer_flags().should_close_popup);
        assert!(ctrl.timer_flags().should_trim_memory_once);

        // Next steady tick clears one-shot edge flags while keeping timers paused
        assert_eq!(ctrl.tick(true), FullscreenTransition::None);
        assert!(ctrl.timers_paused());
        assert!(!ctrl.timer_flags().should_close_popup);
        assert!(!ctrl.timer_flags().should_trim_memory_once);

        // 2 consecutive non-fullscreen ticks transition back to Visible
        assert_eq!(ctrl.tick(false), FullscreenTransition::None);
        assert_eq!(ctrl.pending_exit_ticks(), 1);
        assert_eq!(ctrl.tick(false), FullscreenTransition::ExitFullscreen);
        assert_eq!(ctrl.state(), FullscreenState::Visible);
        assert!(!ctrl.timers_paused());
        assert!(ctrl.timer_flags().should_restore_and_refresh);

        // Subsequent tick clears restore edge flag
        assert_eq!(ctrl.tick(false), FullscreenTransition::None);
        assert!(!ctrl.timer_flags().should_restore_and_refresh);
    }

    #[test]
    fn popup_open_suppresses_polling_transitions() {
        let mut ctrl = FullscreenController::new(FullscreenConfig {
            enter_debounce_ticks: 2,
            exit_debounce_ticks: 2,
            cover_tolerance_px: 1,
            respect_popup_open: true,
        });

        assert_eq!(ctrl.tick(true), FullscreenTransition::None);
        assert_eq!(ctrl.pending_enter_ticks(), 1);

        // Opening popup clears pending enter ticks and suppresses polling
        ctrl.set_popup_open(true);
        assert_eq!(ctrl.pending_enter_ticks(), 0);
        assert_eq!(ctrl.tick(true), FullscreenTransition::None);
        assert_eq!(ctrl.tick(true), FullscreenTransition::None);
        assert_eq!(ctrl.state(), FullscreenState::Visible);

        // Closing popup requires full debounce again
        ctrl.set_popup_open(false);
        assert_eq!(ctrl.tick(true), FullscreenTransition::None);
        assert_eq!(ctrl.tick(true), FullscreenTransition::EnterFullscreen);
        assert!(ctrl.is_hidden());
    }

    #[test]
    fn shell_fullscreen_notify_transitions_immediately_and_latches() {
        let mut ctrl = FullscreenController::default();
        ctrl.set_popup_open(true);

        // ABN_FULLSCREENAPP(1) enters immediately and closes popup
        assert_eq!(
            ctrl.on_shell_fullscreen_app(true),
            FullscreenTransition::EnterFullscreen
        );
        assert!(ctrl.is_hidden());
        assert!(!ctrl.is_popup_open());
        assert!(ctrl.shell_notify_active());
        assert!(ctrl.timer_flags().should_close_popup);
        assert!(ctrl.timer_flags().should_trim_memory_once);

        // Duplicate notification is a no-op
        assert_eq!(
            ctrl.on_shell_fullscreen_app(true),
            FullscreenTransition::None
        );

        // While shell notify is latched, false poll ticks do not restore early
        assert_eq!(ctrl.tick(false), FullscreenTransition::None);
        assert_eq!(ctrl.tick(false), FullscreenTransition::None);
        assert!(ctrl.is_hidden());

        // ABN_FULLSCREENAPP(0) exits immediately
        assert_eq!(
            ctrl.on_shell_fullscreen_app(false),
            FullscreenTransition::ExitFullscreen
        );
        assert!(!ctrl.is_hidden());
        assert!(!ctrl.shell_notify_active());
        assert!(!ctrl.timers_paused());
        assert!(ctrl.timer_flags().should_restore_and_refresh);
    }

    #[test]
    fn tick_sample_and_reset_work_end_to_end() {
        let mut ctrl = FullscreenController::new(FullscreenConfig {
            enter_debounce_ticks: 1,
            exit_debounce_ticks: 1,
            cover_tolerance_px: 1,
            respect_popup_open: true,
        });

        let normal = fullscreen_sample(Rect::new(100, 100, 1280, 720));
        let full = fullscreen_sample(PRIMARY_1080P);

        assert_eq!(ctrl.tick_sample(&normal), FullscreenTransition::None);
        assert_eq!(
            ctrl.tick_sample(&full),
            FullscreenTransition::EnterFullscreen
        );
        assert!(ctrl.is_hidden());
        assert!(ctrl.timer_flags().should_hide_bar);

        ctrl.reset();
        assert_eq!(ctrl.state(), FullscreenState::Visible);
        assert!(!ctrl.timers_paused());
        assert!(!ctrl.timer_flags().should_hide_bar);
        assert_eq!(ctrl.pending_enter_ticks(), 0);
        assert_eq!(ctrl.pending_exit_ticks(), 0);
    }
}
