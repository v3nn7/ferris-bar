//! Popup coordinator and outside-click / Escape dismiss state machine for FerrisBar.
//!
//! Pure `std`-only module (zero external crates, Rust edition 2021) ported from
//! `FerrisBar.cs` (`trayPopup`, `popupDismissTimer`, `popupOpenedAt`, `lastStartToggle`).
//!
//! Features:
//! - [`PopupKind`] enumerating all 10 bar popups.
//! - Single-open exclusivity: opening a different popup closes the active one first.
//! - Outside-click & Escape dismiss state machine with open-grace period and toggle debounce.
//! - Anchor rect computation relative to [`BarEdge`] and clamped to monitor work area.

#![allow(dead_code)]

/// Default poll interval matching `FerrisBar.cs` (`popupDismissTimer`, 40 ms).
pub const DISMISS_POLL_MS: u64 = 40;

/// Grace period after opening during which Escape / outside-click are ignored
/// (matching `FerrisBar.cs`: `(DateTime.Now - popupOpenedAt).TotalMilliseconds < 180`).
pub const DISMISS_GRACE_MS: u64 = 180;

/// Minimum debounce window when toggling the same popup via hotkey / button
/// (matching `FerrisBar.cs`: `lastStartToggle` 250 ms).
pub const TOGGLE_DEBOUNCE_MS: u64 = 250;

/// Default gap between the anchor button and the opened popup card (in pixels).
pub const DEFAULT_GAP_PX: i32 = 8;

/// Default minimum inset from the monitor work-area edges (in pixels).
pub const DEFAULT_EDGE_MARGIN_PX: i32 = 6;

/// All popups managed by the FerrisBar coordinator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PopupKind {
    Launcher,
    QuickSettings,
    Audio,
    Network,
    Calendar,
    Notifications,
    Clipboard,
    Power,
    Run,
    Chevron,
}

impl PopupKind {
    /// Complete ordered list of all popup kinds.
    pub const ALL: [PopupKind; 10] = [
        PopupKind::Launcher,
        PopupKind::QuickSettings,
        PopupKind::Audio,
        PopupKind::Network,
        PopupKind::Calendar,
        PopupKind::Notifications,
        PopupKind::Clipboard,
        PopupKind::Power,
        PopupKind::Run,
        PopupKind::Chevron,
    ];

    /// Short stable identifier suitable for logging and telemetry.
    pub const fn as_str(self) -> &'static str {
        match self {
            PopupKind::Launcher => "launcher",
            PopupKind::QuickSettings => "quick_settings",
            PopupKind::Audio => "audio",
            PopupKind::Network => "network",
            PopupKind::Calendar => "calendar",
            PopupKind::Notifications => "notifications",
            PopupKind::Clipboard => "clipboard",
            PopupKind::Power => "power",
            PopupKind::Run => "run",
            PopupKind::Chevron => "chevron",
        }
    }

    /// Default logical size `(width, height)` for each popup card.
    pub const fn default_size(self) -> PopupSize {
        match self {
            PopupKind::Launcher => PopupSize::new(420, 520),
            PopupKind::QuickSettings => PopupSize::new(340, 380),
            PopupKind::Audio => PopupSize::new(300, 180),
            PopupKind::Network => PopupSize::new(320, 340),
            PopupKind::Calendar => PopupSize::new(320, 380),
            PopupKind::Notifications => PopupSize::new(340, 440),
            PopupKind::Clipboard => PopupSize::new(360, 460),
            PopupKind::Power => PopupSize::new(260, 310),
            PopupKind::Run => PopupSize::new(420, 140),
            PopupKind::Chevron => PopupSize::new(280, 420),
        }
    }

    /// Preferred alignment along the bar axis relative to its anchor button.
    pub const fn default_align(self) -> PopupAlign {
        match self {
            PopupKind::Launcher => PopupAlign::Start,
            PopupKind::Run | PopupKind::Power => PopupAlign::Center,
            PopupKind::QuickSettings
            | PopupKind::Audio
            | PopupKind::Network
            | PopupKind::Calendar
            | PopupKind::Notifications
            | PopupKind::Clipboard
            | PopupKind::Chevron => PopupAlign::End,
        }
    }

    /// Whether this popup should ignore outside-click dismissal (none by default).
    pub const fn dismiss_on_outside_click(self) -> bool {
        true
    }

    /// Whether pressing Escape closes this popup.
    pub const fn dismiss_on_escape(self) -> bool {
        true
    }
}

/// Screen edge where FerrisBar is docked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BarEdge {
    Bottom,
    Top,
    Left,
    Right,
}

/// Cross-axis alignment of a popup relative to its anchor rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PopupAlign {
    Start,
    Center,
    End,
}

/// Integer pixel dimensions for a popup surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PopupSize {
    pub width: i32,
    pub height: i32,
}

impl PopupSize {
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }
}

/// Axis-aligned integer screen rectangle (origin at top-left `(x, y)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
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
    pub const fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    /// Inclusive on left/top edges, exclusive on right/bottom edges.
    #[inline]
    pub const fn contains(self, px: i32, py: i32) -> bool {
        if self.is_empty() {
            return false;
        }
        px >= self.x && px < self.right() && py >= self.y && py < self.bottom()
    }
}

/// Reason a popup was dismissed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DismissReason {
    /// Toggled closed via the same trigger button or hotkey.
    Toggle,
    /// Closed automatically because another popup was opened.
    Replaced(PopupKind),
    /// Dismissed via Escape key.
    Escape,
    /// Dismissed via left/right click outside both popup and anchor rects.
    OutsideClick,
    /// Explicitly closed by caller code.
    Explicit,
    /// Dismissed due to focus loss or shell deactivation.
    FocusLost,
    /// Dismissed because a fullscreen application became active.
    Fullscreen,
}

/// Result of a state-machine transition on [`PopupCoordinator`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupTransition {
    /// No state change occurred (e.g. debounced toggle, grace period, inside click).
    Noop,
    /// A popup opened cleanly with no previously active popup.
    Opened { kind: PopupKind, rect: Rect },
    /// A previously active popup was replaced by a new one (single-open exclusivity).
    Replaced {
        closed: PopupKind,
        opened: PopupKind,
        rect: Rect,
    },
    /// The active popup was closed.
    Closed {
        kind: PopupKind,
        reason: DismissReason,
    },
}

/// Snapshot of the currently active popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActivePopup {
    pub kind: PopupKind,
    pub anchor_rect: Rect,
    pub popup_rect: Rect,
    pub opened_at_ms: u64,
}

impl ActivePopup {
    /// Returns true if `(px, py)` falls inside either the popup card or its anchor button.
    #[inline]
    pub const fn hit_test_self_or_anchor(&self, px: i32, py: i32) -> bool {
        self.popup_rect.contains(px, py) || self.anchor_rect.contains(px, py)
    }

    /// Returns true while still inside the post-open dismiss grace period.
    #[inline]
    pub const fn in_grace_period(&self, now_ms: u64, grace_ms: u64) -> bool {
        now_ms.saturating_sub(self.opened_at_ms) < grace_ms
    }
}

/// Computes the screen-space popup rectangle adjacent to `anchor`, aligned along
/// the bar axis, and clamped inside `work_area` with `edge_margin`.
pub fn compute_popup_rect(
    anchor: Rect,
    size: PopupSize,
    work_area: Rect,
    bar_edge: BarEdge,
    align: PopupAlign,
    gap: i32,
    edge_margin: i32,
) -> Rect {
    let w = size.width.max(0);
    let h = size.height.max(0);
    let gap = gap.max(0);
    let margin = edge_margin.max(0);

    let (mut x, mut y) = match bar_edge {
        BarEdge::Bottom => {
            let py = anchor.y.saturating_sub(gap).saturating_sub(h);
            let px = align_axis(anchor.x, anchor.width, w, align);
            (px, py)
        }
        BarEdge::Top => {
            let py = anchor.bottom().saturating_add(gap);
            let px = align_axis(anchor.x, anchor.width, w, align);
            (px, py)
        }
        BarEdge::Left => {
            let px = anchor.right().saturating_add(gap);
            let py = align_axis(anchor.y, anchor.height, h, align);
            (px, py)
        }
        BarEdge::Right => {
            let px = anchor.x.saturating_sub(gap).saturating_sub(w);
            let py = align_axis(anchor.y, anchor.height, h, align);
            (px, py)
        }
    };

    if !work_area.is_empty() {
        let min_x = work_area.x.saturating_add(margin);
        let min_y = work_area.y.saturating_add(margin);
        let max_x = work_area.right().saturating_sub(margin).saturating_sub(w);
        let max_y = work_area.bottom().saturating_sub(margin).saturating_sub(h);

        x = if max_x >= min_x {
            x.clamp(min_x, max_x)
        } else {
            min_x
        };
        y = if max_y >= min_y {
            y.clamp(min_y, max_y)
        } else {
            min_y
        };
    }

    Rect::new(x, y, w, h)
}

#[inline]
fn align_axis(anchor_start: i32, anchor_len: i32, popup_len: i32, align: PopupAlign) -> i32 {
    match align {
        PopupAlign::Start => anchor_start,
        PopupAlign::Center => anchor_start
            .saturating_add(anchor_len / 2)
            .saturating_sub(popup_len / 2),
        PopupAlign::End => anchor_start.saturating_add(anchor_len).saturating_sub(popup_len),
    }
}

/// Configuration knobs for [`PopupCoordinator`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PopupCoordinatorConfig {
    pub dismiss_grace_ms: u64,
    pub toggle_debounce_ms: u64,
    pub dismiss_poll_ms: u64,
    pub gap_px: i32,
    pub edge_margin_px: i32,
}

impl Default for PopupCoordinatorConfig {
    fn default() -> Self {
        Self {
            dismiss_grace_ms: DISMISS_GRACE_MS,
            toggle_debounce_ms: TOGGLE_DEBOUNCE_MS,
            dismiss_poll_ms: DISMISS_POLL_MS,
            gap_px: DEFAULT_GAP_PX,
            edge_margin_px: DEFAULT_EDGE_MARGIN_PX,
        }
    }
}

/// Single-open popup coordinator and outside-click / Escape dismiss state machine.
#[derive(Debug, Clone)]
pub struct PopupCoordinator {
    config: PopupCoordinatorConfig,
    active: Option<ActivePopup>,
    last_toggle: Option<(PopupKind, u64)>,
}

impl Default for PopupCoordinator {
    fn default() -> Self {
        Self::new()
    }
}

impl PopupCoordinator {
    /// Creates a new coordinator with default timings and layout margins.
    pub fn new() -> Self {
        Self::with_config(PopupCoordinatorConfig::default())
    }

    /// Creates a new coordinator with custom timings and layout margins.
    pub fn with_config(config: PopupCoordinatorConfig) -> Self {
        Self {
            config,
            active: None,
            last_toggle: None,
        }
    }

    /// Returns the coordinator configuration.
    pub const fn config(&self) -> PopupCoordinatorConfig {
        self.config
    }

    /// Returns the currently active popup, if any.
    pub const fn active(&self) -> Option<&ActivePopup> {
        self.active.as_ref()
    }

    /// Returns the kind of the currently active popup, if any.
    pub const fn active_kind(&self) -> Option<PopupKind> {
        match self.active {
            Some(a) => Some(a.kind),
            None => None,
        }
    }

    /// Returns true if any popup is currently open.
    pub const fn is_open(&self) -> bool {
        self.active.is_some()
    }

    /// Returns true if the given `kind` is the currently active popup.
    pub fn is_kind_open(&self, kind: PopupKind) -> bool {
        self.active_kind() == Some(kind)
    }

    /// Returns true if the dismiss poll timer should be running.
    pub const fn should_poll_dismiss(&self) -> bool {
        self.active.is_some()
    }

    /// Matches `FerrisBar.cs:3033`: fullscreen auto-hide is suppressed while a popup is open.
    pub const fn should_suppress_fullscreen_hide(&self) -> bool {
        self.active.is_some()
    }

    /// Opens `kind` using its default size and alignment, enforcing single-open exclusivity.
    pub fn open(
        &mut self,
        kind: PopupKind,
        anchor_rect: Rect,
        work_area: Rect,
        bar_edge: BarEdge,
        now_ms: u64,
    ) -> PopupTransition {
        self.open_with_layout(
            kind,
            anchor_rect,
            kind.default_size(),
            work_area,
            bar_edge,
            kind.default_align(),
            now_ms,
        )
    }

    /// Opens `kind` with an explicit popup size and alignment, enforcing single-open exclusivity.
    #[allow(clippy::too_many_arguments)]
    pub fn open_with_layout(
        &mut self,
        kind: PopupKind,
        anchor_rect: Rect,
        size: PopupSize,
        work_area: Rect,
        bar_edge: BarEdge,
        align: PopupAlign,
        now_ms: u64,
    ) -> PopupTransition {
        let popup_rect = compute_popup_rect(
            anchor_rect,
            size,
            work_area,
            bar_edge,
            align,
            self.config.gap_px,
            self.config.edge_margin_px,
        );
        let prev = self.active.replace(ActivePopup {
            kind,
            anchor_rect,
            popup_rect,
            opened_at_ms: now_ms,
        });
        match prev {
            Some(old) => PopupTransition::Replaced {
                closed: old.kind,
                opened: kind,
                rect: popup_rect,
            },
            None => PopupTransition::Opened {
                kind,
                rect: popup_rect,
            },
        }
    }

    /// Toggles `kind` with debounce protection (matching `lastStartToggle` in `FerrisBar.cs`).
    ///
    /// - If `kind` is already open, closes it with [`DismissReason::Toggle`].
    /// - If a different popup is open, replaces it (single-open exclusivity).
    /// - If no popup is open, opens `kind`.
    pub fn toggle(
        &mut self,
        kind: PopupKind,
        anchor_rect: Rect,
        work_area: Rect,
        bar_edge: BarEdge,
        now_ms: u64,
    ) -> PopupTransition {
        if let Some((last_kind, last_ms)) = self.last_toggle {
            if last_kind == kind
                && now_ms.saturating_sub(last_ms) < self.config.toggle_debounce_ms
            {
                return PopupTransition::Noop;
            }
        }
        self.last_toggle = Some((kind, now_ms));

        if self.is_kind_open(kind) {
            self.close(DismissReason::Toggle)
        } else {
            self.open(kind, anchor_rect, work_area, bar_edge, now_ms)
        }
    }

    /// Explicitly closes the active popup, if any.
    pub fn close(&mut self, reason: DismissReason) -> PopupTransition {
        match self.active.take() {
            Some(old) => PopupTransition::Closed {
                kind: old.kind,
                reason,
            },
            None => PopupTransition::Noop,
        }
    }

    /// Handles an Escape key press respecting the post-open grace period.
    pub fn on_escape(&mut self, now_ms: u64) -> PopupTransition {
        let Some(active) = self.active else {
            return PopupTransition::Noop;
        };
        if !active.kind.dismiss_on_escape() {
            return PopupTransition::Noop;
        }
        if active.in_grace_period(now_ms, self.config.dismiss_grace_ms) {
            return PopupTransition::Noop;
        }
        self.close(DismissReason::Escape)
    }

    /// Handles a left or right mouse button press at screen coordinates `(px, py)`.
    ///
    /// Clicks inside either `popup_rect` or `anchor_rect` keep the popup open.
    /// Clicks outside both dismiss it once the grace period has elapsed.
    pub fn on_pointer_down(&mut self, px: i32, py: i32, now_ms: u64) -> PopupTransition {
        let Some(active) = self.active else {
            return PopupTransition::Noop;
        };
        if !active.kind.dismiss_on_outside_click() {
            return PopupTransition::Noop;
        }
        if active.in_grace_period(now_ms, self.config.dismiss_grace_ms) {
            return PopupTransition::Noop;
        }
        if active.hit_test_self_or_anchor(px, py) {
            return PopupTransition::Noop;
        }
        self.close(DismissReason::OutsideClick)
    }

    /// Single tick of the dismiss poll loop (equivalent to `popupDismissTimer.Tick`).
    ///
    /// Escape is evaluated before pointer state, matching `FerrisBar.cs:3000-3018`.
    pub fn poll_dismiss(
        &mut self,
        now_ms: u64,
        escape_down: bool,
        pointer_down: bool,
        cursor: (i32, i32),
    ) -> PopupTransition {
        if self.active.is_none() {
            return PopupTransition::Noop;
        }
        if escape_down {
            let res = self.on_escape(now_ms);
            if res != PopupTransition::Noop {
                return res;
            }
        }
        if pointer_down {
            return self.on_pointer_down(cursor.0, cursor.1, now_ms);
        }
        PopupTransition::Noop
    }

    /// Recomputes the active popup's rectangle (e.g. after monitor resize or bar edge change).
    pub fn recompute_layout(
        &mut self,
        anchor_rect: Rect,
        work_area: Rect,
        bar_edge: BarEdge,
    ) -> Option<Rect> {
        let active = self.active.as_mut()?;
        active.anchor_rect = anchor_rect;
        active.popup_rect = compute_popup_rect(
            anchor_rect,
            active.kind.default_size(),
            work_area,
            bar_edge,
            active.kind.default_align(),
            self.config.gap_px,
            self.config.edge_margin_px,
        );
        Some(active.popup_rect)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: Rect = Rect::new(0, 0, 1920, 1032);
    const BAR_Y: i32 = 1032;

    fn anchor_left() -> Rect {
        Rect::new(8, BAR_Y, 44, 48)
    }

    fn anchor_right() -> Rect {
        Rect::new(1860, BAR_Y, 52, 48)
    }

    fn anchor_mid() -> Rect {
        Rect::new(920, BAR_Y, 80, 48)
    }

    #[test]
    fn all_ten_popup_kinds_have_unique_names_and_positive_sizes() {
        assert_eq!(PopupKind::ALL.len(), 10);
        for (i, &k) in PopupKind::ALL.iter().enumerate() {
            let s = k.default_size();
            assert!(s.width > 0 && s.height > 0, "bad size for {:?}", k);
            assert!(!k.as_str().is_empty());
            for &other in &PopupKind::ALL[i + 1..] {
                assert_ne!(k.as_str(), other.as_str());
            }
        }
    }

    #[test]
    fn single_open_exclusivity_replaces_previous_popup() {
        let mut coord = PopupCoordinator::new();
        assert!(!coord.is_open());
        assert!(!coord.should_poll_dismiss());
        assert!(!coord.should_suppress_fullscreen_hide());

        let t1 = coord.open(PopupKind::Audio, anchor_right(), WORK, BarEdge::Bottom, 100);
        assert!(matches!(t1, PopupTransition::Opened { kind: PopupKind::Audio, .. }));
        assert!(coord.is_kind_open(PopupKind::Audio));
        assert!(coord.should_poll_dismiss());
        assert!(coord.should_suppress_fullscreen_hide());

        let t2 = coord.open(PopupKind::Network, anchor_right(), WORK, BarEdge::Bottom, 150);
        assert!(matches!(
            t2,
            PopupTransition::Replaced {
                closed: PopupKind::Audio,
                opened: PopupKind::Network,
                ..
            }
        ));
        assert!(!coord.is_kind_open(PopupKind::Audio));
        assert!(coord.is_kind_open(PopupKind::Network));
    }

    #[test]
    fn toggle_opens_closes_and_debounces_same_kind() {
        let mut coord = PopupCoordinator::new();

        // First toggle opens Launcher.
        let t1 = coord.toggle(PopupKind::Launcher, anchor_left(), WORK, BarEdge::Bottom, 1_000);
        assert!(matches!(t1, PopupTransition::Opened { kind: PopupKind::Launcher, .. }));

        // Rapid second toggle within TOGGLE_DEBOUNCE_MS (250ms) is ignored.
        let t2 = coord.toggle(PopupKind::Launcher, anchor_left(), WORK, BarEdge::Bottom, 1_100);
        assert_eq!(t2, PopupTransition::Noop);
        assert!(coord.is_kind_open(PopupKind::Launcher));

        // After debounce window, same toggle closes it.
        let t3 = coord.toggle(PopupKind::Launcher, anchor_left(), WORK, BarEdge::Bottom, 1_260);
        assert_eq!(
            t3,
            PopupTransition::Closed {
                kind: PopupKind::Launcher,
                reason: DismissReason::Toggle,
            }
        );
        assert!(!coord.is_open());
    }

    #[test]
    fn toggle_different_kind_switches_immediately_without_debounce() {
        let mut coord = PopupCoordinator::new();
        let _ = coord.toggle(PopupKind::Launcher, anchor_left(), WORK, BarEdge::Bottom, 500);
        let t = coord.toggle(PopupKind::Clipboard, anchor_right(), WORK, BarEdge::Bottom, 520);
        assert!(matches!(
            t,
            PopupTransition::Replaced {
                closed: PopupKind::Launcher,
                opened: PopupKind::Clipboard,
                ..
            }
        ));
    }

    #[test]
    fn escape_dismiss_respects_grace_period() {
        let mut coord = PopupCoordinator::new();
        coord.open(PopupKind::Calendar, anchor_right(), WORK, BarEdge::Bottom, 2_000);

        // Inside 180 ms grace period -> ignored.
        assert_eq!(coord.on_escape(2_100), PopupTransition::Noop);
        assert_eq!(coord.on_escape(2_179), PopupTransition::Noop);
        assert!(coord.is_open());

        // At 180 ms -> dismissed.
        assert_eq!(
            coord.on_escape(2_180),
            PopupTransition::Closed {
                kind: PopupKind::Calendar,
                reason: DismissReason::Escape,
            }
        );
        assert!(!coord.is_open());
    }

    #[test]
    fn outside_click_keeps_open_on_popup_or_anchor_and_dismisses_outside() {
        let mut coord = PopupCoordinator::new();
        let anchor = anchor_right();
        let trans = coord.open(PopupKind::QuickSettings, anchor, WORK, BarEdge::Bottom, 1_000);
        let popup_rect = match trans {
            PopupTransition::Opened { rect, .. } => rect,
            other => panic!("expected Opened, got {:?}", other),
        };

        // Outside click during grace period is ignored.
        assert_eq!(coord.on_pointer_down(10, 10, 1_100), PopupTransition::Noop);

        // Click inside popup rect keeps it open.
        assert_eq!(
            coord.on_pointer_down(popup_rect.x + 5, popup_rect.y + 5, 1_500),
            PopupTransition::Noop
        );

        // Click inside anchor rect keeps it open.
        assert_eq!(
            coord.on_pointer_down(anchor.x + 5, anchor.y + 5, 1_500),
            PopupTransition::Noop
        );

        // Click outside both dismisses.
        assert_eq!(
            coord.on_pointer_down(50, 50, 1_500),
            PopupTransition::Closed {
                kind: PopupKind::QuickSettings,
                reason: DismissReason::OutsideClick,
            }
        );
        assert!(!coord.is_open());
    }

    #[test]
    fn poll_dismiss_prioritizes_escape_over_pointer() {
        let mut coord = PopupCoordinator::new();
        coord.open(PopupKind::Chevron, anchor_right(), WORK, BarEdge::Bottom, 0);

        let res = coord.poll_dismiss(500, true, true, (10, 10));
        assert_eq!(
            res,
            PopupTransition::Closed {
                kind: PopupKind::Chevron,
                reason: DismissReason::Escape,
            }
        );
    }

    #[test]
    fn poll_dismiss_outside_click_and_noop_when_closed() {
        let mut coord = PopupCoordinator::new();
        assert_eq!(coord.poll_dismiss(500, true, true, (0, 0)), PopupTransition::Noop);

        coord.open(PopupKind::Notifications, anchor_right(), WORK, BarEdge::Bottom, 100);
        assert_eq!(coord.poll_dismiss(500, false, false, (0, 0)), PopupTransition::Noop);
        assert_eq!(
            coord.poll_dismiss(500, false, true, (20, 20)),
            PopupTransition::Closed {
                kind: PopupKind::Notifications,
                reason: DismissReason::OutsideClick,
            }
        );
    }

    #[test]
    fn anchor_rect_computation_bottom_and_top_edges_clamp_to_work_area() {
        // Bottom bar, right-aligned popup clamps to work_area.right() - margin.
        let r_bottom = compute_popup_rect(
            anchor_right(),
            PopupSize::new(340, 380),
            WORK,
            BarEdge::Bottom,
            PopupAlign::End,
            8,
            6,
        );
        assert_eq!(r_bottom.right(), 1912); // anchor_right().right() == 1912 <= 1914
        assert_eq!(r_bottom.bottom(), BAR_Y - 8);
        assert_eq!(r_bottom.y, BAR_Y - 8 - 380);

        // Anchor pushed flush against right edge should clamp inside margin (1920 - 6 = 1914).
        let r_clamped = compute_popup_rect(
            Rect::new(1900, BAR_Y, 40, 48),
            PopupSize::new(300, 200),
            WORK,
            BarEdge::Bottom,
            PopupAlign::End,
            8,
            6,
        );
        assert_eq!(r_clamped.right(), 1914);

        // Top bar, start-aligned popup opens below anchor.
        let top_work = Rect::new(0, 48, 1920, 1032);
        let top_anchor = Rect::new(2, 0, 44, 48);
        let r_top = compute_popup_rect(
            top_anchor,
            PopupSize::new(420, 520),
            top_work,
            BarEdge::Top,
            PopupAlign::Start,
            8,
            6,
        );
        assert_eq!(r_top.x, 6); // clamped to min_x = 0 + 6
        assert_eq!(r_top.y, 56); // 48 + 8
    }

    #[test]
    fn anchor_rect_computation_left_right_edges_and_center_align() {
        let r_center = compute_popup_rect(
            anchor_mid(),
            PopupSize::new(420, 140),
            WORK,
            BarEdge::Bottom,
            PopupAlign::Center,
            8,
            6,
        );
        // anchor center x = 920 + 40 = 960 -> x = 960 - 210 = 750
        assert_eq!(r_center.x, 750);
        assert_eq!(r_center.bottom(), BAR_Y - 8);

        let r_left = compute_popup_rect(
            Rect::new(0, 100, 48, 40),
            PopupSize::new(260, 200),
            Rect::new(48, 0, 1872, 1080),
            BarEdge::Left,
            PopupAlign::Start,
            8,
            6,
        );
        assert_eq!(r_left.x, 56); // 48 + 8
        assert_eq!(r_left.y, 100);

        let r_right = compute_popup_rect(
            Rect::new(1872, 950, 48, 40),
            PopupSize::new(260, 200),
            Rect::new(0, 0, 1872, 1080),
            BarEdge::Right,
            PopupAlign::End,
            8,
            6,
        );
        assert_eq!(r_right.right(), 1864); // 1872 - 8
        assert_eq!(r_right.bottom(), 990); // 950 + 40
    }

    #[test]
    fn oversized_popup_clamps_to_min_margin_without_panicking() {
        let tiny_work = Rect::new(10, 20, 200, 150);
        let r = compute_popup_rect(
            Rect::new(50, 170, 40, 40),
            PopupSize::new(500, 400),
            tiny_work,
            BarEdge::Bottom,
            PopupAlign::Center,
            8,
            6,
        );
        assert_eq!(r.x, 16); // 10 + 6
        assert_eq!(r.y, 26); // 20 + 6
    }

    #[test]
    fn recompute_layout_updates_active_popup_rect() {
        let mut coord = PopupCoordinator::new();
        assert_eq!(coord.recompute_layout(anchor_right(), WORK, BarEdge::Bottom), None);

        coord.open(PopupKind::Power, anchor_mid(), WORK, BarEdge::Bottom, 100);
        let new_anchor = Rect::new(400, 0, 60, 48);
        let updated = coord
            .recompute_layout(new_anchor, Rect::new(0, 48, 1280, 672), BarEdge::Top)
            .expect("should update active popup");
        assert_eq!(updated.y, 56);
        assert_eq!(coord.active().unwrap().anchor_rect, new_anchor);
        assert_eq!(coord.active().unwrap().popup_rect, updated);
    }

    #[test]
    fn close_explicit_and_fullscreen_reasons() {
        let mut coord = PopupCoordinator::new();
        assert_eq!(coord.close(DismissReason::Explicit), PopupTransition::Noop);

        coord.open(PopupKind::Run, anchor_mid(), WORK, BarEdge::Bottom, 0);
        assert_eq!(
            coord.close(DismissReason::Fullscreen),
            PopupTransition::Closed {
                kind: PopupKind::Run,
                reason: DismissReason::Fullscreen,
            }
        );
        assert!(!coord.is_open());
    }
}
