//! Right-side system tray cluster layout, hit-testing, and clock formatting
//! for native Rust FerrisBar.
//!
//! Zero external dependencies (`std` only, edition 2021).

/// Logical right-side system tray slots in left-to-right display order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TraySlot {
    /// Overflow / customization menu chevron (`^`).
    Chevron,
    /// Optional compact weather readout (`12°C`).
    Weather,
    /// Network status icon (Ethernet / Wi-Fi / offline).
    Network,
    /// Audio volume icon (click: slider, wheel: ±2%, middle: mute).
    Audio,
    /// Two-line clock & date cluster (`HH:mm:ss` / `dd.MM.yyyy`).
    Clock,
    /// Thin right-edge sliver to show/restore the desktop.
    ShowDesktop,
}

impl TraySlot {
    /// All tray slots in left-to-right order.
    pub const ALL: [TraySlot; 6] = [
        TraySlot::Chevron,
        TraySlot::Weather,
        TraySlot::Network,
        TraySlot::Audio,
        TraySlot::Clock,
        TraySlot::ShowDesktop,
    ];

    /// Human-readable Polish tooltip matching `FerrisBar.cs`.
    pub const fn tooltip(self) -> &'static str {
        match self {
            TraySlot::Chevron => "Menu i personalizacja",
            TraySlot::Weather => "Pogoda (LPM: prognoza, ŚPM: odśwież)",
            TraySlot::Network => "Sieć i Internet (LPM: statystyki, PPM: szybkie ustawienia)",
            TraySlot::Audio => "Dźwięk (LPM: suwak, kółko: głośność, ŚPM: wycisz, PPM: szybkie ustawienia)",
            TraySlot::Clock => "Kalendarz i timer (PPM: powiadomienia)",
            TraySlot::ShowDesktop => "Pokaż pulpit",
        }
    }

    /// Whether the slot is a pill button with hover background (false for ShowDesktop sliver).
    pub const fn has_pill_hover(self) -> bool {
        !matches!(self, TraySlot::ShowDesktop)
    }
}

/// Integer pixel rectangle in bar-local client coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TrayRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl TrayRect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    pub const fn right(&self) -> i32 {
        self.x + self.w
    }

    pub const fn bottom(&self) -> i32 {
        self.y + self.h
    }

    pub const fn is_empty(&self) -> bool {
        self.w <= 0 || self.h <= 0
    }

    /// Half-open point containment check: `x in [self.x, self.x + self.w)` and `y in [self.y, self.y + self.h)`.
    pub const fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
}

/// Configuration inputs for computing the right-side tray cluster layout.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrayConfig {
    /// Total bar width in physical pixels.
    pub bar_width: i32,
    /// Total bar height in physical pixels.
    pub bar_height: i32,
    /// DPI scale factor (`1.0` = 96 DPI, `1.25` = 120 DPI, etc.).
    pub dpi_scale: f32,
    /// Whether the weather slot is enabled.
    pub show_weather: bool,
    /// Whether the clock shows seconds (`HH:mm:ss` vs `HH:mm`).
    pub show_seconds: bool,
    /// Whether the right-edge ShowDesktop sliver is enabled.
    pub show_desktop_sliver: bool,
    /// Estimated logical width (at 1.0x DPI) of the weather text content (excluding padding).
    /// When `0`, a sensible default width is used if `show_weather` is true.
    pub weather_content_width: i32,
    /// Optional maximum width budget in physical pixels for the tray cluster.
    /// When `None`, the full `bar_width` is available.
    pub max_tray_width: Option<i32>,
}

impl Default for TrayConfig {
    fn default() -> Self {
        Self {
            bar_width: 1920,
            bar_height: 44,
            dpi_scale: 1.0,
            show_weather: true,
            show_seconds: true,
            show_desktop_sliver: true,
            weather_content_width: 38,
            max_tray_width: None,
        }
    }
}

/// Logical geometry constants (in DIPs at 96 DPI) aligned with `FerrisBar.cs`.
pub mod metrics {
    /// Horizontal padding inside each tray button (`Padding = (7, 5, 7, 5)`).
    pub const BTN_PAD_X: i32 = 7;
    /// Vertical padding inside each tray button.
    pub const BTN_PAD_Y: i32 = 5;
    /// Horizontal margin on each side of a tray button (`Margin = (1, 0, 1, 0)`).
    pub const BTN_MARGIN_X: i32 = 1;
    /// Vertical inset from top/bottom edges of the bar for tray buttons.
    pub const BTN_INSET_Y: i32 = 4;
    /// Corner radius for tray button hover pills (`CornerRadius = 5`).
    pub const BTN_CORNER_RADIUS: i32 = 5;
    /// Gap between adjacent tray buttons (`2 * BTN_MARGIN_X`).
    pub const ITEM_GAP: i32 = 2;

    pub const CHEVRON_CONTENT_W: i32 = 12;
    pub const NETWORK_CONTENT_W: i32 = 16;
    pub const AUDIO_CONTENT_W: i32 = 16;
    /// Default weather text width when no measurement is provided.
    pub const WEATHER_DEFAULT_CONTENT_W: i32 = 38;
    /// Clock width for `HH:mm:ss` / `dd.MM.yyyy` (at Segoe UI 12 / 11.5).
    pub const CLOCK_WITH_SECONDS_CONTENT_W: i32 = 64;
    /// Clock width for `HH:mm` / `dd.MM.yyyy`.
    pub const CLOCK_NO_SECONDS_CONTENT_W: i32 = 62;
    /// Thin desktop-peek sliver width at the far right edge.
    pub const SHOW_DESKTOP_W: i32 = 6;
    /// Right padding between the last pill button and the ShowDesktop sliver (or bar edge).
    pub const RIGHT_PAD: i32 = 4;
}

/// Computed placement for a single visible tray slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrayItemLayout {
    pub slot: TraySlot,
    pub rect: TrayRect,
    /// Horizontal corner radius in physical pixels (`0` for `ShowDesktop`).
    pub corner_radius: i32,
}

/// Complete layout for the right-side system tray cluster.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayLayout {
    /// Bounding rectangle covering all visible tray items.
    pub bounds: TrayRect,
    /// Visible items in left-to-right order.
    pub items: Vec<TrayItemLayout>,
    /// True if `Weather` was dropped due to insufficient horizontal space.
    pub weather_collapsed: bool,
    /// True if `Chevron` was dropped due to extremely narrow horizontal space.
    pub chevron_collapsed: bool,
}

impl TrayLayout {
    /// Returns the rectangle for `slot`, if it is visible in this layout.
    pub fn slot_rect(&self, slot: TraySlot) -> Option<TrayRect> {
        self.items.iter().find(|item| item.slot == slot).map(|item| item.rect)
    }

    /// Returns true if `slot` is currently visible.
    pub fn is_visible(&self, slot: TraySlot) -> bool {
        self.slot_rect(slot).is_some()
    }

    /// Hit-tests a bar-local point `(px, py)` against all visible tray slots.
    pub fn hit_test(&self, px: i32, py: i32) -> Option<TraySlot> {
        self.items
            .iter()
            .find(|item| item.rect.contains(px, py))
            .map(|item| item.slot)
    }

    /// Total width occupied by the tray cluster in physical pixels.
    pub fn total_width(&self) -> i32 {
        self.bounds.w
    }

    /// Leftmost X coordinate of the tray cluster (useful for constraining the dock/task list).
    pub fn left_edge(&self) -> i32 {
        self.bounds.x
    }

    /// Returns true if `(px, py)` falls inside the overall tray bounding box.
    pub fn contains(&self, px: i32, py: i32) -> bool {
        self.bounds.contains(px, py)
    }
}

#[inline]
fn scale_px(logical: i32, dpi_scale: f32) -> i32 {
    let s = if dpi_scale.is_finite() && dpi_scale > 0.0 {
        dpi_scale
    } else {
        1.0
    };
    ((logical as f32) * s).round().max(0.0) as i32
}

#[inline]
fn button_width(content_w: i32, pad_x: i32) -> i32 {
    content_w.max(0) + pad_x * 2
}

/// Computes the responsive right-side system tray cluster layout.
///
/// Items are laid out right-to-left anchored to `cfg.bar_width`, then returned
/// in left-to-right display order. If the required width exceeds the available
/// budget (`min(bar_width, max_tray_width)`), optional items collapse cleanly:
/// 1. `Weather` collapses first.
/// 2. `Chevron` collapses next if space is still tight.
/// 3. Remaining core items (`Network`, `Audio`, `Clock`, `ShowDesktop`) are kept.
pub fn compute_tray_layout(cfg: &TrayConfig) -> TrayLayout {
    let scale = if cfg.dpi_scale.is_finite() && cfg.dpi_scale > 0.0 {
        cfg.dpi_scale
    } else {
        1.0
    };
    let bar_w = cfg.bar_width.max(0);
    let bar_h = cfg.bar_height.max(0);
    let budget = cfg
        .max_tray_width
        .map(|m| m.max(0).min(bar_w))
        .unwrap_or(bar_w);

    let pad_x = scale_px(metrics::BTN_PAD_X, scale);
    let gap = scale_px(metrics::ITEM_GAP, scale);
    let inset_y = scale_px(metrics::BTN_INSET_Y, scale).min(bar_h / 2);
    let btn_h = (bar_h - inset_y * 2).max(1);
    let corner_radius = scale_px(metrics::BTN_CORNER_RADIUS, scale);
    let right_pad = scale_px(metrics::RIGHT_PAD, scale);

    let weather_content_logical = if cfg.weather_content_width > 0 {
        cfg.weather_content_width
    } else {
        metrics::WEATHER_DEFAULT_CONTENT_W
    };
    let clock_content_logical = if cfg.show_seconds {
        metrics::CLOCK_WITH_SECONDS_CONTENT_W
    } else {
        metrics::CLOCK_NO_SECONDS_CONTENT_W
    };

    let w_chevron = button_width(scale_px(metrics::CHEVRON_CONTENT_W, scale), pad_x);
    let w_weather = button_width(scale_px(weather_content_logical, scale), pad_x);
    let w_network = button_width(scale_px(metrics::NETWORK_CONTENT_W, scale), pad_x);
    let w_audio = button_width(scale_px(metrics::AUDIO_CONTENT_W, scale), pad_x);
    let w_clock = button_width(scale_px(clock_content_logical, scale), pad_x);
    let w_sliver = if cfg.show_desktop_sliver {
        scale_px(metrics::SHOW_DESKTOP_W, scale).max(1)
    } else {
        0
    };

    let calc_total = |include_chevron: bool, include_weather: bool| -> i32 {
        let mut total = w_sliver + right_pad;
        let mut pills: Vec<i32> = Vec::with_capacity(5);
        if include_chevron {
            pills.push(w_chevron);
        }
        if include_weather {
            pills.push(w_weather);
        }
        pills.push(w_network);
        pills.push(w_audio);
        pills.push(w_clock);
        for (idx, pw) in pills.iter().enumerate() {
            if idx > 0 {
                total += gap;
            }
            total += *pw;
        }
        total
    };

    let mut include_weather = cfg.show_weather;
    let mut include_chevron = true;
    let mut weather_collapsed = false;
    let mut chevron_collapsed = false;

    if include_weather && calc_total(include_chevron, include_weather) > budget {
        include_weather = false;
        weather_collapsed = true;
    }
    if include_chevron && calc_total(include_chevron, include_weather) > budget {
        include_chevron = false;
        chevron_collapsed = true;
    }

    // Build right-to-left anchored at `bar_w`.
    let mut cursor_x = bar_w;
    let mut items: Vec<TrayItemLayout> = Vec::with_capacity(6);

    if cfg.show_desktop_sliver {
        let x = (cursor_x - w_sliver).max(0);
        items.push(TrayItemLayout {
            slot: TraySlot::ShowDesktop,
            rect: TrayRect::new(x, 0, cursor_x - x, bar_h),
            corner_radius: 0,
        });
        cursor_x = x;
    }

    cursor_x -= right_pad;

    let mut push_pill = |slot: TraySlot, width: i32| {
        let x = (cursor_x - width).max(0);
        let w = (cursor_x - x).max(0);
        if w > 0 {
            items.push(TrayItemLayout {
                slot,
                rect: TrayRect::new(x, inset_y, w, btn_h),
                corner_radius,
            });
        }
        cursor_x = x - gap;
    };

    push_pill(TraySlot::Clock, w_clock);
    push_pill(TraySlot::Audio, w_audio);
    push_pill(TraySlot::Network, w_network);
    if include_weather {
        push_pill(TraySlot::Weather, w_weather);
    }
    if include_chevron {
        push_pill(TraySlot::Chevron, w_chevron);
    }

    items.reverse();

    let bounds = if items.is_empty() {
        TrayRect::new(bar_w, 0, 0, bar_h)
    } else {
        let left = items.first().map(|i| i.rect.x).unwrap_or(bar_w);
        let right = items.last().map(|i| i.rect.right()).unwrap_or(bar_w);
        TrayRect::new(left, 0, (right - left).max(0), bar_h)
    };

    TrayLayout {
        bounds,
        items,
        weather_collapsed,
        chevron_collapsed,
    }
}

/// Convenience helper for hit-testing a computed layout.
pub fn hit_test_tray(layout: &TrayLayout, px: i32, py: i32) -> Option<TraySlot> {
    layout.hit_test(px, py)
}

/// Formatted two-line clock text and tooltip for the tray clock slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockText {
    /// Time line: `HH:mm:ss` when `show_seconds` is true, otherwise `HH:mm`.
    pub time: String,
    /// Date line: `dd.MM.yyyy`.
    pub date: String,
}

/// Formats time components as `HH:mm:ss` (when `show_seconds` is true) or `HH:mm`.
/// Out-of-range values are safely clamped to valid clock bounds.
pub fn format_time(hour: u8, minute: u8, second: u8, show_seconds: bool) -> String {
    let h = hour.min(23);
    let m = minute.min(59);
    let s = second.min(59);
    if show_seconds {
        format!("{:02}:{:02}:{:02}", h, m, s)
    } else {
        format!("{:02}:{:02}", h, m)
    }
}

/// Formats date components as `dd.MM.yyyy`.
/// Day and month are safely clamped to `1..=31` and `1..=12`.
pub fn format_date(year: u16, month: u8, day: u8) -> String {
    let m = month.clamp(1, 12);
    let d = day.clamp(1, 31);
    format!("{:02}.{:02}.{:04}", d, m, year)
}

/// Formats both clock lines (`HH:mm:ss` / `HH:mm` and `dd.MM.yyyy`).
pub fn format_clock(
    year: u16,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
    second: u8,
    show_seconds: bool,
) -> ClockText {
    ClockText {
        time: format_time(hour, minute, second, show_seconds),
        date: format_date(year, month, day),
    }
}

/// Formats the Polish full-date tooltip matching `FerrisBar.cs`:
/// e.g. `"Sobota, 19 grudnia 2026\nPowiadomienia i kalendarz"`.
///
/// `weekday` uses `0 = Monday ..= 6 = Sunday`.
pub fn format_clock_tooltip_pl(weekday: u8, year: u16, month: u8, day: u8) -> String {
    const WEEKDAYS: [&str; 7] = [
        "Poniedziałek",
        "Wtorek",
        "Środa",
        "Czwartek",
        "Piątek",
        "Sobota",
        "Niedziela",
    ];
    const MONTHS_GENITIVE: [&str; 12] = [
        "stycznia",
        "lutego",
        "marca",
        "kwietnia",
        "maja",
        "czerwca",
        "lipca",
        "sierpnia",
        "września",
        "października",
        "listopada",
        "grudnia",
    ];
    let wd = WEEKDAYS[(weekday % 7) as usize];
    let m_idx = (month.clamp(1, 12) - 1) as usize;
    let d = day.clamp(1, 31);
    format!(
        "{}, {} {} {}\nPowiadomienia i kalendarz",
        wd, d, MONTHS_GENITIVE[m_idx], year
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_layout_orders_all_slots_left_to_right() {
        let cfg = TrayConfig::default();
        let layout = compute_tray_layout(&cfg);

        assert!(!layout.weather_collapsed);
        assert!(!layout.chevron_collapsed);
        assert_eq!(layout.items.len(), 6);

        let slots: Vec<TraySlot> = layout.items.iter().map(|i| i.slot).collect();
        assert_eq!(slots, TraySlot::ALL.to_vec());

        // Strictly non-overlapping, left-to-right monotonic.
        for pair in layout.items.windows(2) {
            assert!(
                pair[0].rect.right() <= pair[1].rect.x,
                "{:?} overlaps {:?}",
                pair[0],
                pair[1]
            );
        }

        // ShowDesktop sliver flush with right edge and full bar height.
        let sliver = layout.slot_rect(TraySlot::ShowDesktop).unwrap();
        assert_eq!(sliver.right(), cfg.bar_width);
        assert_eq!(sliver.y, 0);
        assert_eq!(sliver.h, cfg.bar_height);
        assert_eq!(layout.bounds.right(), cfg.bar_width);
    }

    #[test]
    fn hidden_weather_omits_slot_and_shrinks_total_width() {
        let with_weather = compute_tray_layout(&TrayConfig {
            show_weather: true,
            ..TrayConfig::default()
        });
        let without_weather = compute_tray_layout(&TrayConfig {
            show_weather: false,
            ..TrayConfig::default()
        });

        assert!(with_weather.is_visible(TraySlot::Weather));
        assert!(!without_weather.is_visible(TraySlot::Weather));
        assert!(!without_weather.weather_collapsed);
        assert!(without_weather.total_width() < with_weather.total_width());
        assert_eq!(without_weather.items.len(), 5);
    }

    #[test]
    fn dpi_scaling_scales_all_dimensions_proportionally() {
        let s1 = compute_tray_layout(&TrayConfig {
            bar_width: 1920,
            bar_height: 44,
            dpi_scale: 1.0,
            ..TrayConfig::default()
        });
        let s2 = compute_tray_layout(&TrayConfig {
            bar_width: 3840,
            bar_height: 88,
            dpi_scale: 2.0,
            ..TrayConfig::default()
        });

        assert_eq!(s2.total_width(), s1.total_width() * 2);
        let c1 = s1.slot_rect(TraySlot::Clock).unwrap();
        let c2 = s2.slot_rect(TraySlot::Clock).unwrap();
        assert_eq!(c2.w, c1.w * 2);
        assert_eq!(c2.h, c1.h * 2);
        assert_eq!(c2.right(), 3840 - (1920 - c1.right()) * 2);
    }

    #[test]
    fn responsive_collapse_drops_weather_then_chevron() {
        let full = compute_tray_layout(&TrayConfig::default());
        let no_weather_needed = full.total_width() - 1;
        let step1 = compute_tray_layout(&TrayConfig {
            max_tray_width: Some(no_weather_needed),
            ..TrayConfig::default()
        });
        assert!(step1.weather_collapsed);
        assert!(!step1.chevron_collapsed);
        assert!(!step1.is_visible(TraySlot::Weather));
        assert!(step1.is_visible(TraySlot::Chevron));
        assert!(step1.is_visible(TraySlot::Network));
        assert!(step1.is_visible(TraySlot::Audio));
        assert!(step1.is_visible(TraySlot::Clock));

        // Force chevron collapse as well.
        let step2 = compute_tray_layout(&TrayConfig {
            max_tray_width: Some(step1.total_width() - 1),
            ..TrayConfig::default()
        });
        assert!(step2.weather_collapsed);
        assert!(step2.chevron_collapsed);
        assert!(!step2.is_visible(TraySlot::Weather));
        assert!(!step2.is_visible(TraySlot::Chevron));
        assert!(step2.is_visible(TraySlot::Network));
        assert!(step2.is_visible(TraySlot::Audio));
        assert!(step2.is_visible(TraySlot::Clock));
        assert!(step2.is_visible(TraySlot::ShowDesktop));
    }

    #[test]
    fn hit_testing_matches_slots_and_respects_boundaries() {
        let layout = compute_tray_layout(&TrayConfig::default());

        for item in &layout.items {
            let cx = item.rect.x + item.rect.w / 2;
            let cy = item.rect.y + item.rect.h / 2;
            assert_eq!(hit_test_tray(&layout, cx, cy), Some(item.slot));
            assert_eq!(
                layout.hit_test(item.rect.x, item.rect.y),
                Some(item.slot)
            );
            // Right edge is exclusive.
            assert_ne!(
                layout.hit_test(item.rect.right(), cy),
                Some(item.slot)
            );
        }

        // Far left of the bar misses the tray.
        assert_eq!(layout.hit_test(10, 22), None);
        assert!(!layout.contains(10, 22));
    }

    #[test]
    fn clock_formatting_seconds_and_no_seconds() {
        let with_s = format_clock(2026, 12, 19, 9, 5, 3, true);
        assert_eq!(with_s.time, "09:05:03");
        assert_eq!(with_s.date, "19.12.2026");

        let no_s = format_clock(2026, 1, 7, 23, 59, 58, false);
        assert_eq!(no_s.time, "23:59");
        assert_eq!(no_s.date, "07.01.2026");

        // Clamping out-of-range values.
        assert_eq!(format_time(99, 99, 99, true), "23:59:59");
        assert_eq!(format_date(2026, 0, 0), "01.01.2026");
        assert_eq!(format_date(2026, 15, 42), "31.12.2026");
    }

    #[test]
    fn clock_tooltip_polish_format() {
        let tip = format_clock_tooltip_pl(5, 2026, 12, 19);
        assert_eq!(tip, "Sobota, 19 grudnia 2026\nPowiadomienia i kalendarz");
    }

    #[test]
    fn without_show_desktop_sliver_clock_sits_near_right_edge() {
        let cfg = TrayConfig {
            bar_width: 1280,
            bar_height: 40,
            show_desktop_sliver: false,
            show_seconds: false,
            ..TrayConfig::default()
        };
        let layout = compute_tray_layout(&cfg);
        assert!(!layout.is_visible(TraySlot::ShowDesktop));
        let clock = layout.slot_rect(TraySlot::Clock).unwrap();
        assert_eq!(clock.right(), 1280 - metrics::RIGHT_PAD);
    }

    #[test]
    fn tooltips_and_hover_flags_are_well_defined() {
        for slot in TraySlot::ALL {
            assert!(!slot.tooltip().is_empty());
        }
        assert!(TraySlot::Clock.has_pill_hover());
        assert!(!TraySlot::ShowDesktop.has_pill_hover());
    }
}
