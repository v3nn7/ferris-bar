//! Multi-monitor secondary taskbar filtering and layout for FerrisBar.
//!
//! Pure-Rust (std-only, edition 2021) port of `FerrisSecondaryBar.cs`'s
//! monitor specification, bottom AppBar geometry, window eligibility and
//! monitor-affinity filtering (with fallback to primary), task strip layout,
//! and change-detection signature builder.

/// Minimum allowed logical height for a secondary bar (px).
pub const MIN_BAR_HEIGHT: i32 = 32;
/// Maximum allowed logical height for a secondary bar (px).
pub const MAX_BAR_HEIGHT: i32 = 72;
/// Default logical height for a secondary bar (px).
pub const DEFAULT_BAR_HEIGHT: i32 = 48;

/// Default background color (`#122222`).
pub const DEFAULT_BG_RGB: (u8, u8, u8) = (18, 34, 34);
/// Default Ferris accent color (`#E05A2B`).
pub const DEFAULT_ACCENT_RGB: (u8, u8, u8) = (224, 90, 43);

/// Minimum rendered height for a task button inside the bar.
pub const TASK_BUTTON_MIN_HEIGHT: i32 = 26;
/// Maximum width of a single task button inside the center strip.
pub const TASK_BUTTON_MAX_WIDTH: i32 = 190;
/// Minimum width of a task button before buttons start shrinking further.
pub const TASK_BUTTON_MIN_WIDTH: i32 = 48;
/// Horizontal gap between adjacent task buttons.
pub const TASK_BUTTON_MARGIN_RIGHT: i32 = 4;

/// Active/inactive underline indicator widths (px).
pub const INDICATOR_WIDTH_ACTIVE: i32 = 22;
pub const INDICATOR_WIDTH_INACTIVE: i32 = 8;

/// Window class names excluded from secondary taskbar mirroring.
pub const SHELL_IGNORED_CLASSES: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "Windows.UI.Core.CoreWindow",
];

/// Axis-aligned integer rectangle matching Win32 `RECT` semantics (`[left, right)` x `[top, bottom)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    #[inline]
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    #[inline]
    pub const fn from_xywh(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            left: x,
            top: y,
            right: x.saturating_add(width),
            bottom: y.saturating_add(height),
        }
    }

    #[inline]
    pub const fn width(&self) -> i32 {
        let w = self.right.saturating_sub(self.left);
        if w > 0 { w } else { 0 }
    }

    #[inline]
    pub const fn height(&self) -> i32 {
        let h = self.bottom.saturating_sub(self.top);
        if h > 0 { h } else { 0 }
    }

    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }

    #[inline]
    pub const fn center_x(&self) -> i32 {
        self.left + (self.right - self.left) / 2
    }

    #[inline]
    pub const fn center_y(&self) -> i32 {
        self.top + (self.bottom - self.top) / 2
    }

    #[inline]
    pub const fn contains_point(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }

    #[inline]
    pub fn intersection(&self, other: &Rect) -> Option<Rect> {
        let left = self.left.max(other.left);
        let top = self.top.max(other.top);
        let right = self.right.min(other.right);
        let bottom = self.bottom.min(other.bottom);
        if right > left && bottom > top {
            Some(Rect::new(left, top, right, bottom))
        } else {
            None
        }
    }

    #[inline]
    pub fn intersects(&self, other: &Rect) -> bool {
        self.intersection(other).is_some()
    }

    #[inline]
    pub fn intersection_area(&self, other: &Rect) -> i64 {
        match self.intersection(other) {
            Some(r) => i64::from(r.width()) * i64::from(r.height()),
            None => 0,
        }
    }
}

/// Snapshot of a connected display monitor.
#[derive(Debug, Clone, PartialEq)]
pub struct MonitorInfo {
    pub id: u64,
    pub device_name: String,
    pub bounds: Rect,
    pub dpi_scale: f64,
    pub is_primary: bool,
}

impl MonitorInfo {
    pub fn new(
        id: u64,
        device_name: impl Into<String>,
        bounds: Rect,
        dpi_scale: f64,
        is_primary: bool,
    ) -> Self {
        Self {
            id,
            device_name: device_name.into(),
            bounds,
            dpi_scale: sanitize_dpi_scale(dpi_scale),
            is_primary,
        }
    }
}

/// Layout specification for a single monitor's secondary taskbar instance.
#[derive(Debug, Clone, PartialEq)]
pub struct MonitorBarSpec {
    pub monitor_id: u64,
    pub device_name: String,
    pub monitor_bounds: Rect,
    pub bar_rect: Rect,
    pub dpi_scale: f64,
    pub is_primary: bool,
    pub is_fullscreen_hidden: bool,
    pub task_button_height: i32,
}

impl MonitorBarSpec {
    /// Builds a bottom-docked AppBar specification for `monitor`.
    pub fn from_monitor(monitor: &MonitorInfo, logical_height: i32) -> Self {
        let dpi_scale = sanitize_dpi_scale(monitor.dpi_scale);
        let bar_rect = compute_bar_rect(monitor.bounds, logical_height, dpi_scale);
        let task_button_height = compute_task_button_height(logical_height);
        Self {
            monitor_id: monitor.id,
            device_name: monitor.device_name.clone(),
            monitor_bounds: monitor.bounds,
            bar_rect,
            dpi_scale,
            is_primary: monitor.is_primary,
            is_fullscreen_hidden: false,
            task_button_height,
        }
    }

    /// Returns the remaining usable work area on this monitor above the docked bar.
    /// If the bar is hidden for a fullscreen app, returns the full monitor bounds.
    pub fn work_area(&self) -> Rect {
        if self.is_fullscreen_hidden {
            return self.monitor_bounds;
        }
        Rect::new(
            self.monitor_bounds.left,
            self.monitor_bounds.top,
            self.monitor_bounds.right,
            self.bar_rect.top.max(self.monitor_bounds.top),
        )
    }

    /// Updates the spec height/DPI while keeping monitor identity and fullscreen state.
    pub fn recompute_geometry(&mut self, logical_height: i32, dpi_scale: f64) {
        self.dpi_scale = sanitize_dpi_scale(dpi_scale);
        self.bar_rect = compute_bar_rect(self.monitor_bounds, logical_height, self.dpi_scale);
        self.task_button_height = compute_task_button_height(logical_height);
    }
}

/// Pure metadata for a top-level window evaluated for secondary taskbar display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecondaryWindow {
    pub hwnd: u64,
    pub pid: u32,
    pub title: String,
    pub class_name: String,
    pub exe_path: String,
    pub rect: Rect,
    pub is_visible: bool,
    pub is_active: bool,
    pub is_minimized: bool,
    pub is_tool_window: bool,
    pub is_cloaked: bool,
    pub has_owner: bool,
}

impl SecondaryWindow {
    pub fn new(hwnd: u64, pid: u32, title: impl Into<String>, rect: Rect) -> Self {
        Self {
            hwnd,
            pid,
            title: title.into(),
            class_name: String::new(),
            exe_path: String::new(),
            rect,
            is_visible: true,
            is_active: false,
            is_minimized: false,
            is_tool_window: false,
            is_cloaked: false,
            has_owner: false,
        }
    }
}

/// Sanitizes DPI scale factors (invalid, NaN, or non-positive values fall back to `1.0`).
#[inline]
pub fn sanitize_dpi_scale(dpi_scale: f64) -> f64 {
    if dpi_scale.is_finite() && dpi_scale > 0.0 {
        dpi_scale
    } else {
        1.0
    }
}

/// Clamps logical bar height into `[MIN_BAR_HEIGHT, MAX_BAR_HEIGHT]`.
#[inline]
pub fn clamp_bar_height(height: i32) -> i32 {
    height.clamp(MIN_BAR_HEIGHT, MAX_BAR_HEIGHT)
}

/// Computes physical bottom-bar height scaled by DPI and capped at half the monitor height.
pub fn compute_physical_bar_height(
    logical_height: i32,
    dpi_scale: f64,
    monitor_height: i32,
) -> i32 {
    let clamped = clamp_bar_height(logical_height);
    let scale = sanitize_dpi_scale(dpi_scale);
    let mut phys = (f64::from(clamped) * scale).round() as i32;
    if phys < 1 {
        phys = MIN_BAR_HEIGHT;
    }

    if monitor_height <= 0 {
        return phys;
    }

    let half = monitor_height / 2;
    if phys > half {
        phys = MIN_BAR_HEIGHT.max(half).min(monitor_height);
    }
    phys
}

/// Computes the bottom-docked AppBar rectangle (`ABE_BOTTOM`) for a monitor bounds rect.
pub fn compute_bar_rect(monitor_bounds: Rect, logical_height: i32, dpi_scale: f64) -> Rect {
    let phys_height =
        compute_physical_bar_height(logical_height, dpi_scale, monitor_bounds.height());
    let width = monitor_bounds.width().max(100);
    let left = monitor_bounds.left;
    let bottom = monitor_bounds.bottom;
    let top = bottom.saturating_sub(phys_height);
    Rect::new(left, top, left.saturating_add(width), bottom)
}

/// Computes the inner task button height matching `FerrisSecondaryBar.RenderTaskButtons`.
#[inline]
pub fn compute_task_button_height(logical_height: i32) -> i32 {
    (clamp_bar_height(logical_height) - 12).max(TASK_BUTTON_MIN_HEIGHT)
}

/// Returns the active/inactive bottom indicator width for a task button.
#[inline]
pub const fn indicator_width(is_active: bool) -> i32 {
    if is_active {
        INDICATOR_WIDTH_ACTIVE
    } else {
        INDICATOR_WIDTH_INACTIVE
    }
}

/// Linearly interpolates a single 8-bit color channel, clamped to `[0, 255]`.
pub fn mix_channel(a: u8, b: u8, t: f64) -> u8 {
    let val = f64::from(a) + (f64::from(b) - f64::from(a)) * t;
    if val <= 0.0 {
        0
    } else if val >= 255.0 {
        255
    } else {
        val.round() as u8
    }
}

/// Computes the translucent top border color derived from the accent RGB.
pub fn top_border_rgba(accent: (u8, u8, u8)) -> (u8, u8, u8, u8) {
    (
        70,
        mix_channel(accent.0, 255, 0.35),
        mix_channel(accent.1, 255, 0.35),
        mix_channel(accent.2, 255, 0.35),
    )
}

/// Returns `true` if `class_name` is a Windows shell class excluded from taskbars.
pub fn is_shell_ignored_class(class_name: &str) -> bool {
    SHELL_IGNORED_CLASSES.contains(&class_name)
}

/// Evaluates whether a window passes the eligibility filters from `EnumerateWindowsByMonitor`.
pub fn is_taskbar_eligible(
    win: &SecondaryWindow,
    self_pid: u32,
    excluded_hwnds: &[u64],
) -> bool {
    if win.hwnd == 0 || excluded_hwnds.contains(&win.hwnd) {
        return false;
    }
    if !win.is_visible {
        return false;
    }
    if self_pid != 0 && win.pid == self_pid {
        return false;
    }
    if win.has_owner || win.is_tool_window || win.is_cloaked {
        return false;
    }
    if win.title.trim().is_empty() {
        return false;
    }
    if is_shell_ignored_class(&win.class_name) {
        return false;
    }
    true
}

/// Returns the index of the primary monitor, falling back to `0` if none is marked primary.
pub fn find_primary_monitor_index(monitors: &[MonitorInfo]) -> Option<usize> {
    if monitors.is_empty() {
        return None;
    }
    monitors
        .iter()
        .position(|m| m.is_primary)
        .or(Some(0))
}

/// Returns a reference to the primary monitor, falling back to the first monitor if none is marked primary.
pub fn find_primary_monitor(monitors: &[MonitorInfo]) -> Option<&MonitorInfo> {
    find_primary_monitor_index(monitors).map(|idx| &monitors[idx])
}

/// Resolves which monitor owns `win_rect`:
/// 1. Monitor containing the window's center point.
/// 2. Monitor with the largest intersection area (`MONITOR_DEFAULTTONEAREST` approximation).
/// 3. Fallback to primary monitor (or index `0` if none is explicitly marked primary).
pub fn resolve_monitor_for_rect(win_rect: Rect, monitors: &[MonitorInfo]) -> Option<usize> {
    if monitors.is_empty() {
        return None;
    }

    let cx = win_rect.center_x();
    let cy = win_rect.center_y();
    if let Some(idx) = monitors.iter().position(|m| m.bounds.contains_point(cx, cy)) {
        return Some(idx);
    }

    let mut best_idx: Option<usize> = None;
    let mut best_area: i64 = 0;
    for (idx, mon) in monitors.iter().enumerate() {
        let area = win_rect.intersection_area(&mon.bounds);
        if area > best_area {
            best_area = area;
            best_idx = Some(idx);
        }
    }

    best_idx.or_else(|| find_primary_monitor_index(monitors))
}

/// Builds `MonitorBarSpec` entries for all valid non-primary monitors.
pub fn build_secondary_bar_specs(
    monitors: &[MonitorInfo],
    logical_height: i32,
) -> Vec<MonitorBarSpec> {
    monitors
        .iter()
        .filter(|m| !m.is_primary && !m.bounds.is_empty())
        .map(|m| MonitorBarSpec::from_monitor(m, logical_height))
        .collect()
}

/// Builds secondary bar specs when non-primary monitors exist; otherwise falls back to the primary monitor.
pub fn build_bar_specs_with_fallback(
    monitors: &[MonitorInfo],
    logical_height: i32,
) -> Vec<MonitorBarSpec> {
    let secondary = build_secondary_bar_specs(monitors, logical_height);
    if !secondary.is_empty() {
        return secondary;
    }
    match find_primary_monitor(monitors) {
        Some(primary) if !primary.bounds.is_empty() => {
            vec![MonitorBarSpec::from_monitor(primary, logical_height)]
        }
        _ => Vec::new(),
    }
}

/// Filters eligible windows belonging to `target_bounds`.
///
/// When `all_monitors` is non-empty, each window is assigned via [`resolve_monitor_for_rect`]
/// (center containment -> max overlap -> fallback to primary). When `all_monitors` is empty,
/// windows are matched directly against `target_bounds` by center containment or intersection.
pub fn filter_windows_for_monitor<'a>(
    windows: &'a [SecondaryWindow],
    target_bounds: Rect,
    all_monitors: &[MonitorInfo],
    self_pid: u32,
    excluded_hwnds: &[u64],
) -> Vec<&'a SecondaryWindow> {
    if target_bounds.is_empty() {
        return Vec::new();
    }

    let target_idx = all_monitors.iter().position(|m| m.bounds == target_bounds);

    windows
        .iter()
        .filter(|w| is_taskbar_eligible(w, self_pid, excluded_hwnds))
        .filter(|w| {
            if all_monitors.is_empty() {
                target_bounds.contains_point(w.rect.center_x(), w.rect.center_y())
                    || target_bounds.intersects(&w.rect)
            } else if let Some(resolved_idx) = resolve_monitor_for_rect(w.rect, all_monitors) {
                match target_idx {
                    Some(t_idx) => resolved_idx == t_idx,
                    None => all_monitors[resolved_idx].bounds == target_bounds,
                }
            } else {
                false
            }
        })
        .collect()
}

/// Groups eligible windows into `(monitor_id, windows)` buckets matching the given bar specs.
pub fn group_windows_by_monitor<'a>(
    windows: &'a [SecondaryWindow],
    specs: &[MonitorBarSpec],
    all_monitors: &[MonitorInfo],
    self_pid: u32,
    excluded_hwnds: &[u64],
) -> Vec<(u64, Vec<&'a SecondaryWindow>)> {
    let mut buckets: Vec<(u64, Vec<&'a SecondaryWindow>)> = specs
        .iter()
        .map(|s| (s.monitor_id, Vec::new()))
        .collect();

    if specs.is_empty() {
        return buckets;
    }

    for win in windows {
        if !is_taskbar_eligible(win, self_pid, excluded_hwnds) {
            continue;
        }

        let resolved_id = resolve_monitor_for_rect(win.rect, all_monitors)
            .map(|idx| all_monitors[idx].id);

        if let Some(id) = resolved_id {
            if let Some((_, list)) = buckets.iter_mut().find(|(bucket_id, _)| *bucket_id == id) {
                list.push(win);
            }
        }
    }

    buckets
}

/// Builds the change-detection signature string matching `BuildWindowSignature`:
/// `"{hwnd}|{1|0}|{trimmed_title};"` for each window in order.
pub fn build_window_signature(windows: &[&SecondaryWindow]) -> String {
    if windows.is_empty() {
        return String::new();
    }
    let mut out = String::with_capacity(windows.len() * 32);
    for win in windows {
        out.push_str(&win.hwnd.to_string());
        out.push('|');
        out.push(if win.is_active { '1' } else { '0' });
        out.push('|');
        out.push_str(win.title.trim());
        out.push(';');
    }
    out
}

/// Computes horizontal task button rectangles inside the center strip of `bar_rect`,
/// reserving `left_reserved` px (Ferris button) and `right_reserved` px (clock panel).
pub fn compute_task_button_rects(
    bar_rect: Rect,
    count: usize,
    left_reserved: i32,
    right_reserved: i32,
    logical_height: i32,
) -> Vec<Rect> {
    if count == 0 || bar_rect.is_empty() {
        return Vec::new();
    }

    let left_pad = left_reserved.max(0);
    let right_pad = right_reserved.max(0);
    let available = bar_rect.width().saturating_sub(left_pad + right_pad);
    if available <= 0 {
        return Vec::new();
    }

    let gap = TASK_BUTTON_MARGIN_RIGHT;
    let total_gaps = gap.saturating_mul((count.saturating_sub(1)) as i32);
    let raw_width = (available.saturating_sub(total_gaps)) / (count as i32);
    let btn_width = if raw_width >= TASK_BUTTON_MAX_WIDTH {
        TASK_BUTTON_MAX_WIDTH
    } else if raw_width >= TASK_BUTTON_MIN_WIDTH {
        raw_width
    } else {
        raw_width.max(1)
    };

    let btn_height = compute_task_button_height(logical_height).min(bar_rect.height());
    let top = bar_rect.top + (bar_rect.height() - btn_height) / 2;
    let start_x = bar_rect.left + left_pad;

    let mut rects = Vec::with_capacity(count);
    for i in 0..count {
        let x = start_x.saturating_add((i as i32).saturating_mul(btn_width + gap));
        if x >= bar_rect.right.saturating_sub(right_pad) {
            break;
        }
        let max_right = bar_rect.right.saturating_sub(right_pad);
        let right = x.saturating_add(btn_width).min(max_right);
        if right > x {
            rects.push(Rect::new(x, top, right, top.saturating_add(btn_height)));
        }
    }
    rects
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dual_monitors() -> Vec<MonitorInfo> {
        vec![
            MonitorInfo::new(1, r"\\.\DISPLAY1", Rect::new(0, 0, 1920, 1080), 1.0, true),
            MonitorInfo::new(
                2,
                r"\\.\DISPLAY2",
                Rect::new(1920, 0, 3840, 1080),
                1.0,
                false,
            ),
        ]
    }

    #[test]
    fn clamps_bar_height_and_scales_with_dpi() {
        assert_eq!(clamp_bar_height(10), MIN_BAR_HEIGHT);
        assert_eq!(clamp_bar_height(48), 48);
        assert_eq!(clamp_bar_height(120), MAX_BAR_HEIGHT);

        assert_eq!(compute_physical_bar_height(48, 1.0, 1080), 48);
        assert_eq!(compute_physical_bar_height(48, 1.5, 1080), 72);
        assert_eq!(compute_physical_bar_height(48, f64::NAN, 1080), 48);
        assert_eq!(compute_physical_bar_height(48, -2.0, 1080), 48);
        // Very short monitor caps bar at half height with MIN_BAR_HEIGHT floor.
        assert_eq!(compute_physical_bar_height(72, 2.0, 120), 60);
        assert_eq!(compute_physical_bar_height(72, 2.0, 40), 32);
    }

    #[test]
    fn computes_bottom_bar_rect_and_work_area() {
        let mon = MonitorInfo::new(
            2,
            r"\\.\DISPLAY2",
            Rect::new(1920, -120, 3840, 960),
            1.25,
            false,
        );
        let spec = MonitorBarSpec::from_monitor(&mon, 48);
        assert_eq!(spec.bar_rect, Rect::new(1920, 900, 3840, 960));
        assert_eq!(spec.work_area(), Rect::new(1920, -120, 3840, 900));
        assert_eq!(spec.task_button_height, 36);

        let mut hidden = spec.clone();
        hidden.is_fullscreen_hidden = true;
        assert_eq!(hidden.work_area(), mon.bounds);
    }

    #[test]
    fn builds_secondary_specs_and_falls_back_to_primary() {
        let dual = dual_monitors();
        let sec = build_secondary_bar_specs(&dual, 48);
        assert_eq!(sec.len(), 1);
        assert_eq!(sec[0].monitor_id, 2);
        assert_eq!(sec[0].device_name, r"\\.\DISPLAY2");
        assert!(!sec[0].is_primary);

        let single = vec![MonitorInfo::new(
            1,
            r"\\.\DISPLAY1",
            Rect::new(0, 0, 2560, 1440),
            1.0,
            true,
        )];
        assert!(build_secondary_bar_specs(&single, 48).is_empty());

        let fallback = build_bar_specs_with_fallback(&single, 48);
        assert_eq!(fallback.len(), 1);
        assert_eq!(fallback[0].monitor_id, 1);
        assert!(fallback[0].is_primary);
        assert_eq!(fallback[0].bar_rect, Rect::new(0, 1392, 2560, 1440));
    }

    #[test]
    fn resolves_monitor_by_center_overlap_and_primary_fallback() {
        let mons = dual_monitors();
        // Clearly on primary.
        assert_eq!(
            resolve_monitor_for_rect(Rect::new(100, 100, 800, 600), &mons),
            Some(0)
        );
        // Clearly on secondary.
        assert_eq!(
            resolve_monitor_for_rect(Rect::new(2000, 100, 2800, 600), &mons),
            Some(1)
        );
        // Straddling boundary, larger area on secondary.
        assert_eq!(
            resolve_monitor_for_rect(Rect::new(1820, 100, 2400, 600), &mons),
            Some(1)
        );
        // Completely off-screen -> falls back to primary.
        assert_eq!(
            resolve_monitor_for_rect(Rect::new(-5000, -5000, -4000, -4000), &mons),
            Some(0)
        );
        // Empty monitor list -> None.
        assert_eq!(
            resolve_monitor_for_rect(Rect::new(0, 0, 100, 100), &[]),
            None
        );
    }

    #[test]
    fn filters_windows_by_eligibility_and_monitor() {
        let mons = dual_monitors();
        let mut on_primary = SecondaryWindow::new(10, 100, "Editor", Rect::new(100, 100, 900, 700));
        on_primary.is_active = true;

        let on_secondary =
            SecondaryWindow::new(20, 200, "Browser", Rect::new(2000, 50, 3200, 900));

        let mut self_win = SecondaryWindow::new(30, 999, "FerrisBar", Rect::new(2000, 0, 3840, 48));
        self_win.is_visible = true;

        let mut tool_win =
            SecondaryWindow::new(40, 201, "Tooltip", Rect::new(2100, 100, 2200, 140));
        tool_win.is_tool_window = true;

        let mut cloaked_win =
            SecondaryWindow::new(50, 202, "Hidden Desktop", Rect::new(2100, 100, 2800, 700));
        cloaked_win.is_cloaked = true;

        let mut shell_win =
            SecondaryWindow::new(60, 203, "Desktop", Rect::new(1920, 0, 3840, 1080));
        shell_win.class_name = "WorkerW".to_string();

        let offscreen =
            SecondaryWindow::new(70, 204, "Detached", Rect::new(-9000, -9000, -8500, -8500));

        let all = vec![
            on_primary,
            on_secondary,
            self_win,
            tool_win,
            cloaked_win,
            shell_win,
            offscreen,
        ];

        let sec_wins =
            filter_windows_for_monitor(&all, mons[1].bounds, &mons, 999, &[9999]);
        assert_eq!(sec_wins.len(), 1);
        assert_eq!(sec_wins[0].hwnd, 20);

        let pri_wins =
            filter_windows_for_monitor(&all, mons[0].bounds, &mons, 999, &[9999]);
        assert_eq!(pri_wins.len(), 2);
        assert_eq!(pri_wins[0].hwnd, 10);
        // Offscreen window falls back to primary.
        assert_eq!(pri_wins[1].hwnd, 70);
    }

    #[test]
    fn groups_windows_and_builds_signature() {
        let mons = dual_monitors();
        let specs = build_secondary_bar_specs(&mons, 48);
        let mut w1 = SecondaryWindow::new(101, 10, "  Terminal  ", Rect::new(2000, 100, 2600, 500));
        w1.is_active = true;
        let w2 = SecondaryWindow::new(102, 11, "Notes", Rect::new(2700, 100, 3300, 500));
        let w3 = SecondaryWindow::new(103, 12, "Primary App", Rect::new(100, 100, 700, 500));
        let list = vec![w1, w2, w3];

        let grouped = group_windows_by_monitor(&list, &specs, &mons, 999, &[]);
        assert_eq!(grouped.len(), 1);
        assert_eq!(grouped[0].0, 2);
        assert_eq!(grouped[0].1.len(), 2);

        let sig = build_window_signature(&grouped[0].1);
        assert_eq!(sig, "101|1|Terminal;102|0|Notes;");
    }

    #[test]
    fn computes_task_button_rects_and_top_border_color() {
        let bar = Rect::new(1920, 1032, 3840, 1080);
        let rects = compute_task_button_rects(bar, 3, 52, 96, 48);
        assert_eq!(rects.len(), 3);
        assert_eq!(rects[0].left, 1972);
        assert_eq!(rects[0].width(), TASK_BUTTON_MAX_WIDTH);
        assert_eq!(rects[0].height(), 36);
        assert_eq!(rects[1].left, 1972 + TASK_BUTTON_MAX_WIDTH + TASK_BUTTON_MARGIN_RIGHT);

        // Crowded bar shrinks buttons evenly within available strip.
        let crowded = compute_task_button_rects(Rect::new(0, 0, 500, 48), 5, 50, 50, 48);
        assert_eq!(crowded.len(), 5);
        for r in &crowded {
            assert!(r.right <= 450);
            assert_eq!(r.width(), 76);
        }

        assert_eq!(top_border_rgba(DEFAULT_ACCENT_RGB), (70, 235, 148, 117));
        assert_eq!(indicator_width(true), 22);
        assert_eq!(indicator_width(false), 8);
    }

    #[test]
    fn primary_fallback_when_no_monitor_flagged_primary() {
        let mons = vec![
            MonitorInfo::new(10, "A", Rect::new(0, 0, 1920, 1080), 1.0, false),
            MonitorInfo::new(20, "B", Rect::new(1920, 0, 3840, 1080), 1.0, false),
        ];
        assert_eq!(find_primary_monitor_index(&mons), Some(0));
        assert_eq!(find_primary_monitor(&mons).map(|m| m.id), Some(10));
        assert_eq!(
            resolve_monitor_for_rect(Rect::new(-900, -900, -800, -800), &mons),
            Some(0)
        );
    }
}
