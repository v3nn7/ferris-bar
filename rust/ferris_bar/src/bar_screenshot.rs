//! Screenshot selection and toolbar model for FerrisBar (std-only, zero external crates).
//!
//! Pure-logic port of `modules/FerrisScreenshot.cs`:
//! - `ShotMode::{Region, Window, Fullscreen}` capture modes
//! - Drag-rectangle normalization, canvas clamping, and DIP-to-pixel projection
//! - Minimum drag threshold enforcement (`MIN_SELECTION_PX = 2`)
//! - Top toolbar pill layout, centering/clamping, and hit-testing
//! - Size-badge placement around the active selection cutout
//! - Pure-std `ferris_YYYYMMDD_HHMMSS[_N].png` filename timestamp generator
//! - `SelectionState` interaction model (mouse down/move/up, mode switch, cancel)

use std::fmt;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Minimum width and height in physical pixels required to accept a region drag.
/// Mirrors `MIN_SELECTION_PX` in `FerrisScreenshot.cs`.
pub const MIN_SELECTION_PX: i32 = 2;

/// Minimum DIP size before selection visuals (border + size badge) are shown.
pub const MIN_VISUAL_DIP: f64 = 1.0;

/// Maximum collision suffix tried when generating a unique screenshot filename.
/// Mirrors `while (File.Exists(path) && suffix < 1000)` in `FerrisScreenshot.cs`.
pub const MAX_FILENAME_SUFFIX: u32 = 1000;

/// Default top offset of the floating toolbar pill from the primary monitor's top edge (DIP).
pub const TOOLBAR_TOP_OFFSET_DIP: f64 = 18.0;

/// Default edge margin used when clamping the floating toolbar pill within the canvas (DIP).
pub const TOOLBAR_MARGIN_DIP: f64 = 8.0;

/// Default padding inside the toolbar pill (horizontal, vertical).
pub const TOOLBAR_PAD_X_DIP: f64 = 6.0;
pub const TOOLBAR_PAD_Y_DIP: f64 = 5.0;

/// Default divider width and horizontal margin between action buttons and Cancel.
pub const TOOLBAR_DIVIDER_WIDTH_DIP: f64 = 1.0;
pub const TOOLBAR_DIVIDER_MARGIN_X_DIP: f64 = 6.0;

/// Default outer horizontal margin for each toolbar button.
pub const TOOLBAR_BTN_MARGIN_X_DIP: f64 = 2.0;

/// Default toolbar button height.
pub const TOOLBAR_BTN_HEIGHT_DIP: f64 = 28.0;

/// Default luminance threshold for picking dark vs. light foreground text.
pub const FOREGROUND_LUMINANCE_THRESHOLD: f64 = 150.0;

/// Capture mode for the screenshot overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShotMode {
    /// Freehand drag rectangle across the frozen virtual screen.
    Region,
    /// Snap selection to an application window rectangle.
    Window,
    /// Capture the full virtual screen immediately.
    Fullscreen,
}

impl Default for ShotMode {
    fn default() -> Self {
        ShotMode::Region
    }
}

impl ShotMode {
    /// Short stable identifier string.
    pub const fn as_str(self) -> &'static str {
        match self {
            ShotMode::Region => "region",
            ShotMode::Window => "window",
            ShotMode::Fullscreen => "fullscreen",
        }
    }

    /// Polish UI label matching `FerrisScreenshot.cs` toolbar text.
    pub const fn label(self) -> &'static str {
        match self {
            ShotMode::Region => "Zrzut",
            ShotMode::Window => "Okno",
            ShotMode::Fullscreen => "Pe\u{0142}ny ekran",
        }
    }
}

impl fmt::Display for ShotMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Action triggered by clicking a button in the top toolbar pill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToolbarAction {
    SelectMode(ShotMode),
    Record,
    Cancel,
}

/// Result of hit-testing a point against the top toolbar pill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolbarHit {
    /// Point is outside the visible toolbar pill.
    Outside,
    /// Point is inside the pill background/padding/divider (absorbs drag start).
    PillBackground,
    /// Point hit a specific toolbar button.
    Button(ToolbarAction),
}

/// 2D point in DIP (device-independent pixel) coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// Clamps this point into `[0, max_w] x [0, max_h]`.
    /// If either bound is non-positive, returns `self` unchanged (mirrors `ClampToCanvas`).
    pub fn clamp_to_canvas(self, max_w: f64, max_h: f64) -> Self {
        if max_w <= 0.0 || max_h <= 0.0 {
            return self;
        }
        Self {
            x: self.x.clamp(0.0, max_w),
            y: self.y.clamp(0.0, max_h),
        }
    }
}

/// 2D size in DIP coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SizeF {
    pub width: f64,
    pub height: f64,
}

impl SizeF {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Axis-aligned rectangle in floating-point DIP coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectF {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl RectF {
    pub const EMPTY: Self = Self {
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
    };

    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns `true` when width or height is non-positive.
    pub fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }

    pub fn right(self) -> f64 {
        self.x + self.width
    }

    pub fn bottom(self) -> f64 {
        self.y + self.height
    }

    /// Inclusive hit test against rectangle boundaries.
    pub fn contains(self, p: Point) -> bool {
        !self.is_empty()
            && p.x >= self.x
            && p.x <= self.right()
            && p.y >= self.y
            && p.y <= self.bottom()
    }
}

/// Axis-aligned rectangle in integer physical pixel coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RectI {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl RectI {
    pub const EMPTY: Self = Self {
        x: 0,
        y: 0,
        width: 0,
        height: 0,
    };

    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns `true` when width or height is non-positive.
    pub const fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    /// Returns `true` if this rectangle meets the minimum screenshot size threshold.
    pub const fn meets_min_threshold(self) -> bool {
        self.width >= MIN_SELECTION_PX && self.height >= MIN_SELECTION_PX
    }

    /// Formats the size badge text (`"W × H px"`).
    pub fn format_size_badge(self) -> String {
        format!("{} \u{00D7} {} px", self.width.max(0), self.height.max(0))
    }
}

/// Normalizes a drag from `anchor` to `current` into a non-negative-size rectangle.
/// Handles drags in any quadrant (up-left, up-right, down-left, down-right).
pub fn normalize_drag_rect(anchor: Point, current: Point) -> RectF {
    let x = anchor.x.min(current.x);
    let y = anchor.y.min(current.y);
    let width = (current.x - anchor.x).abs();
    let height = (current.y - anchor.y).abs();
    RectF::new(x, y, width, height)
}

/// Clamps both endpoints of a drag to `[0, canvas_w] x [0, canvas_h]` and normalizes it.
pub fn normalize_clamped_drag_rect(
    anchor: Point,
    current: Point,
    canvas_w: f64,
    canvas_h: f64,
) -> RectF {
    let a = anchor.clamp_to_canvas(canvas_w, canvas_h);
    let b = current.clamp_to_canvas(canvas_w, canvas_h);
    normalize_drag_rect(a, b)
}

/// Projects a DIP selection rectangle onto integer physical pixel coordinates of a snapshot.
/// Mirrors `ComputePixelRect` in `FerrisScreenshot.cs`.
pub fn compute_pixel_rect(
    dip_rect: RectF,
    canvas_w: f64,
    canvas_h: f64,
    src_w: i32,
    src_h: i32,
) -> RectI {
    if dip_rect.is_empty() || canvas_w <= 0.0 || canvas_h <= 0.0 || src_w <= 0 || src_h <= 0 {
        return RectI::EMPTY;
    }

    let scale_x = (src_w as f64) / canvas_w;
    let scale_y = (src_h as f64) / canvas_h;

    let mut x = (dip_rect.x * scale_x).round() as i32;
    let mut y = (dip_rect.y * scale_y).round() as i32;
    let mut w = (dip_rect.width * scale_x).round() as i32;
    let mut h = (dip_rect.height * scale_y).round() as i32;

    if x < 0 {
        x = 0;
    }
    if y < 0 {
        y = 0;
    }
    if x >= src_w || y >= src_h {
        return RectI::EMPTY;
    }
    if x + w > src_w {
        w = src_w - x;
    }
    if y + h > src_h {
        h = src_h - y;
    }
    if w < 0 {
        w = 0;
    }
    if h < 0 {
        h = 0;
    }

    RectI::new(x, y, w, h)
}

/// Returns `true` if `rect` meets the minimum drag threshold (`MIN_SELECTION_PX`).
pub const fn meets_min_drag_threshold(rect: RectI) -> bool {
    rect.width >= MIN_SELECTION_PX && rect.height >= MIN_SELECTION_PX
}

/// Returns `true` if `rect` is large enough in DIPs to display the cutout border & size badge.
pub fn should_show_selection_visuals(rect: RectF) -> bool {
    !rect.is_empty() && rect.width >= MIN_VISUAL_DIP && rect.height >= MIN_VISUAL_DIP
}

/// Computes the top-left position for the selection size badge relative to `selection_dip`.
/// Mirrors `UpdateSelectionVisuals` in `FerrisScreenshot.cs`.
pub fn compute_size_badge_position(
    selection_dip: RectF,
    badge_size: SizeF,
    canvas_w: f64,
    canvas_h: f64,
) -> Point {
    let mut badge_x = selection_dip.x;
    if badge_x + badge_size.width > canvas_w - 4.0 {
        badge_x = canvas_w - badge_size.width - 4.0;
    }
    if badge_x < 4.0 {
        badge_x = 4.0;
    }

    let mut badge_y = selection_dip.y - badge_size.height - 6.0;
    if badge_y < 4.0 {
        badge_y = selection_dip.y + selection_dip.height + 6.0;
        if badge_y + badge_size.height > canvas_h - 4.0 {
            badge_y = (selection_dip.y + 6.0).max(4.0);
        }
    }

    Point::new(badge_x, badge_y)
}

/// Returns `true` when dark foreground text should be used on top of `(r, g, b)`.
/// Mirrors `GetReadableForeground` in `FerrisScreenshot.cs`.
pub fn prefers_dark_foreground(r: u8, g: u8, b: u8) -> bool {
    let luminance = 0.299 * (r as f64) + 0.587 * (g as f64) + 0.114 * (b as f64);
    luminance > FOREGROUND_LUMINANCE_THRESHOLD
}

/// A positioned button inside the floating top toolbar pill.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolbarButton {
    pub action: ToolbarAction,
    pub label: &'static str,
    pub rect: RectF,
}

/// Layout metrics and hit-test geometry for the floating top toolbar pill.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolbarLayout {
    pub visible: bool,
    pub pill_rect: RectF,
    pub buttons: Vec<ToolbarButton>,
}

impl ToolbarLayout {
    /// Builds the default top toolbar pill centered on `primary_bounds` within `virtual_bounds`.
    /// Button order mirrors `FerrisScreenshot.cs` with `ShotMode::Window` included:
    /// `[Zrzut (Region)] [Okno (Window)] [Pełny ekran (Fullscreen)] [Nagraj (Record)] | [Anuluj (Cancel)]`
    pub fn build(
        virtual_bounds: RectI,
        primary_bounds: RectI,
        canvas_w: f64,
        canvas_h: f64,
    ) -> Self {
        let specs: &[(ToolbarAction, &'static str, f64)] = &[
            (ToolbarAction::SelectMode(ShotMode::Region), ShotMode::Region.label(), 64.0),
            (ToolbarAction::SelectMode(ShotMode::Window), ShotMode::Window.label(), 60.0),
            (
                ToolbarAction::SelectMode(ShotMode::Fullscreen),
                ShotMode::Fullscreen.label(),
                94.0,
            ),
            (ToolbarAction::Record, "Nagraj", 68.0),
        ];
        let cancel_spec: (ToolbarAction, &'static str, f64) =
            (ToolbarAction::Cancel, "Anuluj", 66.0);

        let mut content_w = 0.0;
        for &(_, _, btn_w) in specs {
            content_w += btn_w + TOOLBAR_BTN_MARGIN_X_DIP * 2.0;
        }
        // Divider between action buttons and Cancel.
        content_w += TOOLBAR_DIVIDER_WIDTH_DIP + TOOLBAR_DIVIDER_MARGIN_X_DIP * 2.0;
        content_w += cancel_spec.2 + TOOLBAR_BTN_MARGIN_X_DIP * 2.0;

        let pill_w = content_w + TOOLBAR_PAD_X_DIP * 2.0;
        let pill_h = TOOLBAR_BTN_HEIGHT_DIP + TOOLBAR_PAD_Y_DIP * 2.0;

        let scale_x = if virtual_bounds.width > 0 && canvas_w > 0.0 {
            canvas_w / (virtual_bounds.width as f64)
        } else {
            1.0
        };
        let scale_y = if virtual_bounds.height > 0 && canvas_h > 0.0 {
            canvas_h / (virtual_bounds.height as f64)
        } else {
            1.0
        };

        let primary_left_dip = ((primary_bounds.x - virtual_bounds.x) as f64) * scale_x;
        let primary_top_dip = ((primary_bounds.y - virtual_bounds.y) as f64) * scale_y;
        let primary_width_dip = (primary_bounds.width as f64) * scale_x;

        let mut pill_left = primary_left_dip + (primary_width_dip - pill_w) / 2.0;
        let mut pill_top = primary_top_dip + TOOLBAR_TOP_OFFSET_DIP;

        if pill_left < TOOLBAR_MARGIN_DIP {
            pill_left = TOOLBAR_MARGIN_DIP;
        }
        if canvas_w > 0.0 && pill_left + pill_w > canvas_w - TOOLBAR_MARGIN_DIP {
            pill_left = (canvas_w - pill_w - TOOLBAR_MARGIN_DIP).max(TOOLBAR_MARGIN_DIP);
        }
        if pill_top < TOOLBAR_MARGIN_DIP {
            pill_top = TOOLBAR_MARGIN_DIP;
        }

        let pill_rect = RectF::new(pill_left, pill_top, pill_w, pill_h);
        let btn_y = pill_top + TOOLBAR_PAD_Y_DIP;
        let mut cursor_x = pill_left + TOOLBAR_PAD_X_DIP;

        let mut buttons = Vec::with_capacity(specs.len() + 1);
        for &(action, label, btn_w) in specs {
            cursor_x += TOOLBAR_BTN_MARGIN_X_DIP;
            buttons.push(ToolbarButton {
                action,
                label,
                rect: RectF::new(cursor_x, btn_y, btn_w, TOOLBAR_BTN_HEIGHT_DIP),
            });
            cursor_x += btn_w + TOOLBAR_BTN_MARGIN_X_DIP;
        }

        cursor_x += TOOLBAR_DIVIDER_MARGIN_X_DIP * 2.0 + TOOLBAR_DIVIDER_WIDTH_DIP;
        cursor_x += TOOLBAR_BTN_MARGIN_X_DIP;
        buttons.push(ToolbarButton {
            action: cancel_spec.0,
            label: cancel_spec.1,
            rect: RectF::new(cursor_x, btn_y, cancel_spec.2, TOOLBAR_BTN_HEIGHT_DIP),
        });

        Self {
            visible: true,
            pill_rect,
            buttons,
        }
    }

    /// Hit-tests `point` against the toolbar pill and its buttons.
    /// Returns `ToolbarHit::Outside` when the toolbar is hidden.
    pub fn hit_test(&self, point: Point) -> ToolbarHit {
        if !self.visible || !self.pill_rect.contains(point) {
            return ToolbarHit::Outside;
        }

        for btn in &self.buttons {
            if btn.rect.contains(point) {
                return ToolbarHit::Button(btn.action);
            }
        }

        ToolbarHit::PillBackground
    }
}

/// Event outcome returned by `SelectionState::on_pointer_up`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureOutcome {
    /// Drag was not active or was ignored.
    Ignored,
    /// Selection was smaller than `MIN_SELECTION_PX`; state was reset and toolbar restored.
    RejectedTooSmall,
    /// Valid selection ready to crop/save.
    Committed { mode: ShotMode, pixel_rect: RectI },
    /// User clicked the Cancel button on the toolbar.
    Cancelled,
    /// User clicked the Record button on the toolbar.
    RecordRequested,
}

/// Interaction model for the screenshot overlay window.
#[derive(Debug, Clone, PartialEq)]
pub struct SelectionState {
    pub mode: ShotMode,
    pub virtual_bounds: RectI,
    pub canvas_size: SizeF,
    pub snapshot_size: (i32, i32),
    pub toolbar: ToolbarLayout,
    pub is_dragging: bool,
    pub is_closed: bool,
    pub anchor: Point,
    pub selection_dip: RectF,
}

impl SelectionState {
    /// Creates a new active screenshot overlay state in `ShotMode::Region`.
    pub fn new(
        virtual_bounds: RectI,
        primary_bounds: RectI,
        canvas_w: f64,
        canvas_h: f64,
        snapshot_w: i32,
        snapshot_h: i32,
    ) -> Self {
        let toolbar = ToolbarLayout::build(virtual_bounds, primary_bounds, canvas_w, canvas_h);
        Self {
            mode: ShotMode::Region,
            virtual_bounds,
            canvas_size: SizeF::new(canvas_w, canvas_h),
            snapshot_size: (snapshot_w, snapshot_h),
            toolbar,
            is_dragging: false,
            is_closed: false,
            anchor: Point::new(0.0, 0.0),
            selection_dip: RectF::EMPTY,
        }
    }

    /// Handles a left mouse button press on the overlay.
    /// Clicks inside the toolbar never start a region drag.
    pub fn on_pointer_down(&mut self, point: Point) -> CaptureOutcome {
        if self.is_closed {
            return CaptureOutcome::Ignored;
        }

        match self.toolbar.hit_test(point) {
            ToolbarHit::Button(ToolbarAction::Cancel) => {
                self.cancel();
                return CaptureOutcome::Cancelled;
            }
            ToolbarHit::Button(ToolbarAction::Record) => {
                self.cancel();
                return CaptureOutcome::RecordRequested;
            }
            ToolbarHit::Button(ToolbarAction::SelectMode(ShotMode::Fullscreen)) => {
                self.mode = ShotMode::Fullscreen;
                let full = RectI::new(0, 0, self.snapshot_size.0.max(0), self.snapshot_size.1.max(0));
                self.is_closed = true;
                self.is_dragging = false;
                return CaptureOutcome::Committed {
                    mode: ShotMode::Fullscreen,
                    pixel_rect: full,
                };
            }
            ToolbarHit::Button(ToolbarAction::SelectMode(mode)) => {
                self.mode = mode;
                self.reset_selection();
                return CaptureOutcome::Ignored;
            }
            ToolbarHit::PillBackground => {
                return CaptureOutcome::Ignored;
            }
            ToolbarHit::Outside => {}
        }

        let clamped = point.clamp_to_canvas(self.canvas_size.width, self.canvas_size.height);
        self.is_dragging = true;
        self.anchor = clamped;
        self.selection_dip = RectF::new(clamped.x, clamped.y, 0.0, 0.0);
        self.toolbar.visible = false;
        CaptureOutcome::Ignored
    }

    /// Updates the active drag selection while the left mouse button is held.
    pub fn on_pointer_move(&mut self, point: Point) -> bool {
        if !self.is_dragging || self.is_closed {
            return false;
        }

        self.selection_dip = normalize_clamped_drag_rect(
            self.anchor,
            point,
            self.canvas_size.width,
            self.canvas_size.height,
        );
        true
    }

    /// Finalizes the active drag selection on left mouse button release.
    pub fn on_pointer_up(&mut self, point: Point) -> CaptureOutcome {
        if !self.is_dragging || self.is_closed {
            return CaptureOutcome::Ignored;
        }

        self.is_dragging = false;
        self.selection_dip = normalize_clamped_drag_rect(
            self.anchor,
            point,
            self.canvas_size.width,
            self.canvas_size.height,
        );

        let pixel_rect = self.current_pixel_rect();
        if !meets_min_drag_threshold(pixel_rect) {
            self.reset_selection();
            return CaptureOutcome::RejectedTooSmall;
        }

        self.is_closed = true;
        CaptureOutcome::Committed {
            mode: self.mode,
            pixel_rect,
        }
    }

    /// Projects the current DIP selection rectangle into physical pixels.
    pub fn current_pixel_rect(&self) -> RectI {
        compute_pixel_rect(
            self.selection_dip,
            self.canvas_size.width,
            self.canvas_size.height,
            self.snapshot_size.0,
            self.snapshot_size.1,
        )
    }

    /// Resets selection visuals and restores toolbar visibility.
    pub fn reset_selection(&mut self) {
        self.is_dragging = false;
        self.selection_dip = RectF::EMPTY;
        self.toolbar.visible = true;
    }

    /// Cancels and closes the overlay (Esc / right-click / Cancel button).
    pub fn cancel(&mut self) {
        self.is_dragging = false;
        self.is_closed = true;
        self.selection_dip = RectF::EMPTY;
    }
}

/// Pure calendar timestamp fields used for screenshot filenames.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TimestampParts {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

impl TimestampParts {
    /// Formats as `YYYYMMDD_HHMMSS` (mirrors `DateTime.Now.ToString("yyyyMMdd_HHmmss")`).
    pub fn format_compact(self) -> String {
        format!(
            "{:04}{:02}{:02}_{:02}{:02}{:02}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }

    /// Converts Unix epoch seconds (UTC) into civil calendar components.
    /// Uses Howard Hinnant's branch-free `civil_from_days` algorithm.
    pub fn from_unix_secs(unix_secs: i64) -> Self {
        let days = unix_secs.div_euclid(86_400);
        let secs_of_day = unix_secs.rem_euclid(86_400) as u32;

        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097) as u64; // [0, 146096]
        let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
        let y = (yoe as i64) + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
        let mp = (5 * doy + 2) / 153; // [0, 11]
        let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
        let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
        let year = if m <= 2 { y + 1 } else { y };

        Self {
            year: year as i32,
            month: m as u32,
            day: d as u32,
            hour: secs_of_day / 3_600,
            minute: (secs_of_day % 3_600) / 60,
            second: secs_of_day % 60,
        }
    }

    /// Returns UTC timestamp components for `SystemTime::now()`.
    pub fn now_utc() -> Self {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        Self::from_unix_secs(secs)
    }
}

/// Generates a screenshot filename `ferris_YYYYMMDD_HHMMSS.png` for the given Unix timestamp.
pub fn screenshot_filename_from_unix_secs(unix_secs: i64) -> String {
    let stamp = TimestampParts::from_unix_secs(unix_secs).format_compact();
    format!("ferris_{stamp}.png")
}

/// Generates a screenshot filename using the current UTC wall-clock time.
pub fn screenshot_filename_now() -> String {
    let stamp = TimestampParts::now_utc().format_compact();
    format!("ferris_{stamp}.png")
}

/// Generates a non-colliding screenshot filename using a caller-supplied existence predicate.
/// Mirrors `ferris_{stamp}.png` / `ferris_{stamp}_{suffix}.png` (`1..MAX_FILENAME_SUFFIX`).
pub fn unique_screenshot_filename<F>(unix_secs: i64, mut exists: F) -> String
where
    F: FnMut(&str) -> bool,
{
    let stamp = TimestampParts::from_unix_secs(unix_secs).format_compact();
    let base = format!("ferris_{stamp}.png");
    if !exists(&base) {
        return base;
    }

    for suffix in 1..MAX_FILENAME_SUFFIX {
        let candidate = format!("ferris_{stamp}_{suffix}.png");
        if !exists(&candidate) {
            return candidate;
        }
    }

    format!("ferris_{stamp}_{MAX_FILENAME_SUFFIX}.png")
}

/// Convenience helper that checks candidate filenames directly on disk inside `dir`.
pub fn unique_screenshot_path(dir: &Path, unix_secs: i64) -> std::path::PathBuf {
    let name = unique_screenshot_filename(unix_secs, |candidate| dir.join(candidate).exists());
    dir.join(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shot_mode_labels_and_default() {
        assert_eq!(ShotMode::default(), ShotMode::Region);
        assert_eq!(ShotMode::Region.as_str(), "region");
        assert_eq!(ShotMode::Window.as_str(), "window");
        assert_eq!(ShotMode::Fullscreen.as_str(), "fullscreen");
        assert_eq!(ShotMode::Region.label(), "Zrzut");
        assert_eq!(ShotMode::Window.label(), "Okno");
        assert_eq!(ShotMode::Fullscreen.label(), "Pe\u{0142}ny ekran");
        assert_eq!(format!("{}", ShotMode::Window), "window");
    }

    #[test]
    fn normalize_drag_all_quadrants() {
        let expected = RectF::new(10.0, 20.0, 100.0, 50.0);
        // Down-right
        assert_eq!(
            normalize_drag_rect(Point::new(10.0, 20.0), Point::new(110.0, 70.0)),
            expected
        );
        // Up-left
        assert_eq!(
            normalize_drag_rect(Point::new(110.0, 70.0), Point::new(10.0, 20.0)),
            expected
        );
        // Down-left
        assert_eq!(
            normalize_drag_rect(Point::new(110.0, 20.0), Point::new(10.0, 70.0)),
            expected
        );
        // Up-right
        assert_eq!(
            normalize_drag_rect(Point::new(10.0, 70.0), Point::new(110.0, 20.0)),
            expected
        );
    }

    #[test]
    fn normalize_clamped_drag_clips_to_canvas() {
        let r = normalize_clamped_drag_rect(
            Point::new(-25.0, 10.0),
            Point::new(1950.0, 1100.0),
            1920.0,
            1080.0,
        );
        assert_eq!(r, RectF::new(0.0, 10.0, 1920.0, 1070.0));
    }

    #[test]
    fn pixel_rect_scaling_and_clamping() {
        // 150% DPI: canvas 1280x720, snapshot 1920x1080.
        let px = compute_pixel_rect(RectF::new(100.0, 50.0, 200.0, 100.0), 1280.0, 720.0, 1920, 1080);
        assert_eq!(px, RectI::new(150, 75, 300, 150));
        assert_eq!(px.format_size_badge(), "300 \u{00D7} 150 px");

        // Overflow right/bottom edge gets clamped to snapshot bounds.
        let edge = compute_pixel_rect(RectF::new(1200.0, 700.0, 200.0, 100.0), 1280.0, 720.0, 1920, 1080);
        assert_eq!(edge, RectI::new(1800, 1050, 120, 30));

        // Completely empty or out-of-bounds returns RectI::EMPTY.
        assert_eq!(
            compute_pixel_rect(RectF::EMPTY, 1280.0, 720.0, 1920, 1080),
            RectI::EMPTY
        );
        assert_eq!(
            compute_pixel_rect(RectF::new(2000.0, 0.0, 50.0, 50.0), 1280.0, 720.0, 1920, 1080),
            RectI::EMPTY
        );
    }

    #[test]
    fn min_drag_threshold_enforced() {
        assert!(!meets_min_drag_threshold(RectI::new(0, 0, 0, 0)));
        assert!(!meets_min_drag_threshold(RectI::new(10, 10, 1, 10)));
        assert!(!meets_min_drag_threshold(RectI::new(10, 10, 10, 1)));
        assert!(meets_min_drag_threshold(RectI::new(10, 10, 2, 2)));
        assert!(meets_min_drag_threshold(RectI::new(10, 10, 300, 200)));
        assert!(RectI::new(0, 0, MIN_SELECTION_PX, MIN_SELECTION_PX).meets_min_threshold());
    }

    #[test]
    fn toolbar_centering_and_hit_test() {
        // Primary monitor offset to the right of a left secondary monitor.
        let virt = RectI::new(-1920, 0, 3840, 1080);
        let primary = RectI::new(0, 0, 1920, 1080);
        let tb = ToolbarLayout::build(virt, primary, 3840.0, 1080.0);

        assert!(tb.visible);
        let center_x = tb.pill_rect.x + tb.pill_rect.width / 2.0;
        assert!((center_x - (1920.0 + 960.0)).abs() < 0.001);
        assert!((tb.pill_rect.y - TOOLBAR_TOP_OFFSET_DIP).abs() < 0.001);

        // Outside pill
        assert_eq!(tb.hit_test(Point::new(0.0, 0.0)), ToolbarHit::Outside);
        // Pill padding edge
        assert_eq!(
            tb.hit_test(Point::new(tb.pill_rect.x + 1.0, tb.pill_rect.y + 1.0)),
            ToolbarHit::PillBackground
        );

        // Every button center hits its exact action.
        for btn in &tb.buttons {
            let p = Point::new(btn.rect.x + btn.rect.width / 2.0, btn.rect.y + btn.rect.height / 2.0);
            assert_eq!(tb.hit_test(p), ToolbarHit::Button(btn.action));
        }

        // Hidden toolbar never hits.
        let mut hidden = tb.clone();
        hidden.visible = false;
        let p = Point::new(center_x, tb.pill_rect.y + tb.pill_rect.height / 2.0);
        assert_eq!(hidden.hit_test(p), ToolbarHit::Outside);
    }

    #[test]
    fn toolbar_clamps_on_narrow_canvas() {
        let virt = RectI::new(0, 0, 300, 200);
        let primary = RectI::new(0, 0, 300, 200);
        let tb = ToolbarLayout::build(virt, primary, 300.0, 200.0);
        assert_eq!(tb.pill_rect.x, TOOLBAR_MARGIN_DIP);
        assert_eq!(tb.pill_rect.y, TOOLBAR_TOP_OFFSET_DIP);
    }

    #[test]
    fn selection_state_drag_and_toolbar_interactions() {
        let bounds = RectI::new(0, 0, 1920, 1080);
        let mut state = SelectionState::new(bounds, bounds, 1920.0, 1080.0, 1920, 1080);

        // Clicking pill background must not start a drag.
        let bg_pt = Point::new(state.toolbar.pill_rect.x + 1.0, state.toolbar.pill_rect.y + 1.0);
        assert_eq!(state.on_pointer_down(bg_pt), CaptureOutcome::Ignored);
        assert!(!state.is_dragging);
        assert!(state.toolbar.visible);

        // Switch mode to Window via toolbar button.
        let win_btn = state
            .toolbar
            .buttons
            .iter()
            .find(|b| b.action == ToolbarAction::SelectMode(ShotMode::Window))
            .unwrap()
            .rect;
        assert_eq!(
            state.on_pointer_down(Point::new(win_btn.x + 5.0, win_btn.y + 5.0)),
            CaptureOutcome::Ignored
        );
        assert_eq!(state.mode, ShotMode::Window);

        // Too-small drag rejects and restores toolbar.
        assert_eq!(state.on_pointer_down(Point::new(100.0, 200.0)), CaptureOutcome::Ignored);
        assert!(state.is_dragging);
        assert!(!state.toolbar.visible);
        assert!(state.on_pointer_move(Point::new(101.0, 201.0)));
        assert_eq!(
            state.on_pointer_up(Point::new(101.0, 200.5)),
            CaptureOutcome::RejectedTooSmall
        );
        assert!(!state.is_dragging);
        assert!(!state.is_closed);
        assert!(state.toolbar.visible);
        assert!(state.selection_dip.is_empty());

        // Valid reverse drag commits.
        state.on_pointer_down(Point::new(500.0, 400.0));
        state.on_pointer_move(Point::new(300.0, 250.0));
        assert_eq!(
            state.on_pointer_up(Point::new(300.0, 250.0)),
            CaptureOutcome::Committed {
                mode: ShotMode::Window,
                pixel_rect: RectI::new(300, 250, 200, 150),
            }
        );
        assert!(state.is_closed);
    }

    #[test]
    fn selection_state_fullscreen_and_cancel() {
        let bounds = RectI::new(0, 0, 1280, 720);
        let mut s1 = SelectionState::new(bounds, bounds, 1280.0, 720.0, 1920, 1080);
        let full_btn = s1
            .toolbar
            .buttons
            .iter()
            .find(|b| b.action == ToolbarAction::SelectMode(ShotMode::Fullscreen))
            .unwrap()
            .rect;
        assert_eq!(
            s1.on_pointer_down(Point::new(full_btn.x + 5.0, full_btn.y + 5.0)),
            CaptureOutcome::Committed {
                mode: ShotMode::Fullscreen,
                pixel_rect: RectI::new(0, 0, 1920, 1080),
            }
        );

        let mut s2 = SelectionState::new(bounds, bounds, 1280.0, 720.0, 1920, 1080);
        let cancel_btn = s2
            .toolbar
            .buttons
            .iter()
            .find(|b| b.action == ToolbarAction::Cancel)
            .unwrap()
            .rect;
        assert_eq!(
            s2.on_pointer_down(Point::new(cancel_btn.x + 5.0, cancel_btn.y + 5.0)),
            CaptureOutcome::Cancelled
        );
        assert!(s2.is_closed);
    }

    #[test]
    fn size_badge_placement_and_luminance() {
        // Normal placement: above top-left of selection.
        let p = compute_size_badge_position(
            RectF::new(100.0, 100.0, 200.0, 150.0),
            SizeF::new(80.0, 22.0),
            1920.0,
            1080.0,
        );
        assert_eq!(p, Point::new(100.0, 72.0));

        // Near top edge: flips below selection.
        let p_top = compute_size_badge_position(
            RectF::new(0.0, 2.0, 200.0, 100.0),
            SizeF::new(80.0, 22.0),
            1920.0,
            1080.0,
        );
        assert_eq!(p_top, Point::new(4.0, 108.0));

        // Near bottom and top (full height selection): clamps inside selection.
        let p_inner = compute_size_badge_position(
            RectF::new(1900.0, 2.0, 20.0, 1076.0),
            SizeF::new(80.0, 22.0),
            1920.0,
            1080.0,
        );
        assert_eq!(p_inner, Point::new(1836.0, 8.0));

        assert!(prefers_dark_foreground(255, 255, 255));
        assert!(!prefers_dark_foreground(20, 20, 28));
    }

    #[test]
    fn filename_timestamp_generator_and_collisions() {
        // Unix epoch
        assert_eq!(
            screenshot_filename_from_unix_secs(0),
            "ferris_19700101_000000.png"
        );
        // Leap day: 2024-02-29 23:59:59 UTC = 1709251199
        assert_eq!(
            screenshot_filename_from_unix_secs(1_709_251_199),
            "ferris_20240229_235959.png"
        );
        // Next second rolls cleanly to March 1
        assert_eq!(
            screenshot_filename_from_unix_secs(1_709_251_200),
            "ferris_20240301_000000.png"
        );

        // Collision suffixing
        let existing = [
            "ferris_20240301_000000.png",
            "ferris_20240301_000000_1.png",
        ];
        let picked = unique_screenshot_filename(1_709_251_200, |name| existing.contains(&name));
        assert_eq!(picked, "ferris_20240301_000000_2.png");

        // Current wall clock format sanity
        let now_name = screenshot_filename_now();
        assert!(now_name.starts_with("ferris_"));
        assert!(now_name.ends_with(".png"));
        assert_eq!(now_name.len(), "ferris_YYYYMMDD_HHMMSS.png".len());
    }
}
