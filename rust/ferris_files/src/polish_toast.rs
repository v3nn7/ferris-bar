//! In-app transient toast banner state manager for Ferris Files.
//!
//! Zero external dependencies; edition 2021 pure `std`.
//! Provides a bounded queue (max 3 visible by default) with smooth
//! fade-in / hold / fade-out alpha curves and Fluent 2 dark severity accents.

use std::collections::VecDeque;

/// Default maximum number of simultaneously visible toast banners.
pub const MAX_VISIBLE_TOASTS: usize = 3;

/// Default fade-in duration in milliseconds.
pub const DEFAULT_FADE_IN_MS: u32 = 160;

/// Default hold (fully opaque) duration in milliseconds.
pub const DEFAULT_HOLD_MS: u32 = 2_800;

/// Default fade-out duration in milliseconds.
pub const DEFAULT_FADE_OUT_MS: u32 = 240;

/// Packs 8-bit RGB components into a Win32 `COLORREF` (`0x00BBGGRR`).
#[inline]
const fn rgb_to_colorref(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

/// Converts a `0xRRGGBB` literal into a Win32 `COLORREF` (`0x00BBGGRR`).
#[inline]
const fn hex_colorref(rgb: u32) -> u32 {
    rgb_to_colorref(
        ((rgb >> 16) & 0xFF) as u8,
        ((rgb >> 8) & 0xFF) as u8,
        (rgb & 0xFF) as u8,
    )
}

/// Visual severity level for a toast banner, matching Fluent 2 dark accents.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToastSeverity {
    Info,
    Success,
    Warning,
    Error,
}

impl ToastSeverity {
    /// Accent color as a Win32 `COLORREF` (`0x00BBGGRR`).
    #[inline]
    pub const fn accent_colorref(self) -> u32 {
        match self {
            Self::Info => hex_colorref(0x60CDFF),
            Self::Success => hex_colorref(0x6CCB5F),
            Self::Warning => hex_colorref(0xFCE100),
            Self::Error => hex_colorref(0xFF99A4),
        }
    }

    /// Subtle dark surface tint as a Win32 `COLORREF` (`0x00BBGGRR`).
    #[inline]
    pub const fn surface_colorref(self) -> u32 {
        match self {
            Self::Info => hex_colorref(0x232B30),
            Self::Success => hex_colorref(0x232D23),
            Self::Warning => hex_colorref(0x312D1E),
            Self::Error => hex_colorref(0x332426),
        }
    }

    /// Accent color as `(r, g, b)`.
    #[inline]
    pub const fn accent_rgb(self) -> (u8, u8, u8) {
        let c = self.accent_colorref();
        (
            (c & 0xFF) as u8,
            ((c >> 8) & 0xFF) as u8,
            ((c >> 16) & 0xFF) as u8,
        )
    }

    /// Short accessible severity label.
    #[inline]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Info => "Info",
            Self::Success => "Success",
            Self::Warning => "Warning",
            Self::Error => "Error",
        }
    }

    /// Compact glyph suitable for GDI rendering inside the accent badge.
    #[inline]
    pub const fn glyph(self) -> &'static str {
        match self {
            Self::Info => "i",
            Self::Success => "\u{2713}",
            Self::Warning => "!",
            Self::Error => "\u{00D7}",
        }
    }
}

/// Lifecycle phase of a toast banner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastPhase {
    FadeIn,
    Hold,
    FadeOut,
    Done,
}

/// A single transient toast notification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Toast {
    pub id: u64,
    pub message: String,
    pub severity: ToastSeverity,
    pub elapsed_ms: u32,
    pub fade_in_ms: u32,
    pub hold_ms: u32,
    pub fade_out_ms: u32,
}

impl Toast {
    /// Total lifetime in milliseconds (saturating).
    #[inline]
    pub const fn total_ms(&self) -> u32 {
        self.fade_in_ms
            .saturating_add(self.hold_ms)
            .saturating_add(self.fade_out_ms)
    }

    /// Current lifecycle phase based on `elapsed_ms`.
    #[inline]
    pub const fn phase(&self) -> ToastPhase {
        let fade_in_end = self.fade_in_ms;
        let hold_end = fade_in_end.saturating_add(self.hold_ms);
        let total = hold_end.saturating_add(self.fade_out_ms);

        if self.elapsed_ms >= total {
            ToastPhase::Done
        } else if self.elapsed_ms < fade_in_end {
            ToastPhase::FadeIn
        } else if self.elapsed_ms < hold_end {
            ToastPhase::Hold
        } else {
            ToastPhase::FadeOut
        }
    }

    /// Normalized opacity in `0.0..=1.0` with smooth easing on entrance/exit.
    pub fn alpha(&self) -> f32 {
        match self.phase() {
            ToastPhase::FadeIn => {
                if self.fade_in_ms == 0 {
                    return 1.0;
                }
                let t = (self.elapsed_ms as f32 / self.fade_in_ms as f32).clamp(0.0, 1.0);
                // Ease-out cubic: snappy arrival.
                let inv = 1.0 - t;
                (1.0 - inv * inv * inv).clamp(0.0, 1.0)
            }
            ToastPhase::Hold => 1.0,
            ToastPhase::FadeOut => {
                if self.fade_out_ms == 0 {
                    return 0.0;
                }
                let start = self.fade_in_ms.saturating_add(self.hold_ms);
                let local = self.elapsed_ms.saturating_sub(start) as f32;
                let t = (local / self.fade_out_ms as f32).clamp(0.0, 1.0);
                // Ease-in quadratic: clean departure.
                (1.0 - t * t).clamp(0.0, 1.0)
            }
            ToastPhase::Done => 0.0,
        }
    }

    /// Normalized vertical slide offset hint (`1.0` = slightly offscreen, `0.0` = settled).
    pub fn slide_offset(&self) -> f32 {
        match self.phase() {
            ToastPhase::FadeIn => 1.0 - self.alpha(),
            ToastPhase::Hold => 0.0,
            ToastPhase::FadeOut => (1.0 - self.alpha()) * 0.5,
            ToastPhase::Done => 0.5,
        }
    }

    /// Remaining lifetime in milliseconds.
    #[inline]
    pub const fn remaining_ms(&self) -> u32 {
        self.total_ms().saturating_sub(self.elapsed_ms)
    }

    /// Returns `true` once the toast has completed its fade-out.
    #[inline]
    pub const fn is_expired(&self) -> bool {
        self.elapsed_ms >= self.total_ms()
    }
}

/// Bounded queue managing active transient toast banners.
#[derive(Clone, Debug)]
pub struct ToastQueue {
    items: VecDeque<Toast>,
    max_visible: usize,
    next_id: u64,
}

impl Default for ToastQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl ToastQueue {
    /// Creates an empty toast queue with [`MAX_VISIBLE_TOASTS`] (3) visible slots.
    #[inline]
    pub fn new() -> Self {
        Self::with_max_visible(MAX_VISIBLE_TOASTS)
    }

    /// Creates an empty toast queue with a custom maximum visible count (minimum 1).
    #[inline]
    pub fn with_max_visible(max_visible: usize) -> Self {
        Self {
            items: VecDeque::new(),
            max_visible: max_visible.max(1),
            next_id: 1,
        }
    }

    /// Maximum number of simultaneously visible toasts.
    #[inline]
    pub fn max_visible(&self) -> usize {
        self.max_visible
    }

    /// Pushes a toast with default fade-in/hold/fade-out timings.
    ///
    /// Evicts the oldest toast when the queue is already at capacity.
    #[inline]
    pub fn push(&mut self, severity: ToastSeverity, message: impl Into<String>) -> u64 {
        self.push_with_duration(
            severity,
            message,
            DEFAULT_FADE_IN_MS,
            DEFAULT_HOLD_MS,
            DEFAULT_FADE_OUT_MS,
        )
    }

    /// Pushes a toast with explicit phase durations (in milliseconds).
    pub fn push_with_duration(
        &mut self,
        severity: ToastSeverity,
        message: impl Into<String>,
        fade_in_ms: u32,
        hold_ms: u32,
        fade_out_ms: u32,
    ) -> u64 {
        while self.items.len() >= self.max_visible {
            self.items.pop_front();
        }
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        self.items.push_back(Toast {
            id,
            message: message.into(),
            severity,
            elapsed_ms: 0,
            fade_in_ms,
            hold_ms,
            fade_out_ms,
        });
        id
    }

    /// Convenience helper for an [`ToastSeverity::Info`] toast.
    #[inline]
    pub fn info(&mut self, message: impl Into<String>) -> u64 {
        self.push(ToastSeverity::Info, message)
    }

    /// Convenience helper for a [`ToastSeverity::Success`] toast.
    #[inline]
    pub fn success(&mut self, message: impl Into<String>) -> u64 {
        self.push(ToastSeverity::Success, message)
    }

    /// Convenience helper for a [`ToastSeverity::Warning`] toast.
    #[inline]
    pub fn warning(&mut self, message: impl Into<String>) -> u64 {
        self.push(ToastSeverity::Warning, message)
    }

    /// Convenience helper for an [`ToastSeverity::Error`] toast.
    #[inline]
    pub fn error(&mut self, message: impl Into<String>) -> u64 {
        self.push(ToastSeverity::Error, message)
    }

    /// Advances all active toasts by `dt_ms` and prunes expired entries.
    ///
    /// Returns `true` if a repaint is needed (toasts are still visible or one expired this tick).
    pub fn tick(&mut self, dt_ms: u32) -> bool {
        if self.items.is_empty() {
            return false;
        }
        for toast in &mut self.items {
            toast.elapsed_ms = toast.elapsed_ms.saturating_add(dt_ms);
        }
        let before = self.items.len();
        self.items.retain(|t| !t.is_expired());
        !self.items.is_empty() || self.items.len() != before
    }

    /// Immediately transitions the toast with `id` into its fade-out phase.
    ///
    /// Returns `true` if a matching active toast was found and updated.
    pub fn dismiss(&mut self, id: u64) -> bool {
        if let Some(toast) = self.items.iter_mut().find(|t| t.id == id) {
            let fade_out_start = toast.fade_in_ms.saturating_add(toast.hold_ms);
            if toast.elapsed_ms < fade_out_start {
                toast.elapsed_ms = fade_out_start;
                return true;
            }
        }
        false
    }

    /// Removes all toasts immediately.
    #[inline]
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Number of currently queued/visible toasts.
    #[inline]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` when there are no active toasts.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Iterates over visible toasts from oldest to newest.
    #[inline]
    pub fn iter(&self) -> impl Iterator<Item = &Toast> {
        self.items.iter().take(self.max_visible)
    }

    /// Looks up a toast by its id.
    #[inline]
    pub fn get(&self, id: u64) -> Option<&Toast> {
        self.items.iter().find(|t| t.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn severity_accents_match_colorref_layout() {
        assert_eq!(ToastSeverity::Info.accent_colorref(), hex_colorref(0x60CDFF));
        assert_eq!(
            ToastSeverity::Success.accent_colorref(),
            hex_colorref(0x6CCB5F)
        );
        assert_eq!(
            ToastSeverity::Warning.accent_colorref(),
            hex_colorref(0xFCE100)
        );
        assert_eq!(
            ToastSeverity::Error.accent_colorref(),
            hex_colorref(0xFF99A4)
        );
        assert_eq!(ToastSeverity::Info.accent_rgb(), (0x60, 0xCD, 0xFF));
        assert_eq!(ToastSeverity::Error.label(), "Error");
        assert_eq!(ToastSeverity::Success.glyph(), "\u{2713}");
    }

    #[test]
    fn max_visible_evicts_oldest() {
        let mut q = ToastQueue::new();
        assert_eq!(q.max_visible(), 3);
        let id1 = q.info("one");
        let id2 = q.success("two");
        let id3 = q.warning("three");
        let id4 = q.error("four");

        assert_eq!(q.len(), 3);
        assert!(q.get(id1).is_none());
        let ids: Vec<u64> = q.iter().map(|t| t.id).collect();
        assert_eq!(ids, vec![id2, id3, id4]);
    }

    #[test]
    fn fade_in_hold_fade_out_alpha_bounds() {
        let mut q = ToastQueue::new();
        let id = q.push_with_duration(ToastSeverity::Info, "Copied path", 100, 500, 200);

        let t0 = q.get(id).unwrap();
        assert_eq!(t0.phase(), ToastPhase::FadeIn);
        assert!((t0.alpha() - 0.0).abs() < 1e-6);
        assert!((t0.slide_offset() - 1.0).abs() < 1e-6);

        assert!(q.tick(50));
        let t1 = q.get(id).unwrap();
        assert_eq!(t1.phase(), ToastPhase::FadeIn);
        assert!(t1.alpha() > 0.0 && t1.alpha() < 1.0);

        assert!(q.tick(50));
        let t2 = q.get(id).unwrap();
        assert_eq!(t2.phase(), ToastPhase::Hold);
        assert!((t2.alpha() - 1.0).abs() < 1e-6);
        assert!((t2.slide_offset() - 0.0).abs() < 1e-6);

        assert!(q.tick(500));
        let t3 = q.get(id).unwrap();
        assert_eq!(t3.phase(), ToastPhase::FadeOut);
        assert!((t3.alpha() - 1.0).abs() < 1e-6);

        assert!(q.tick(100));
        let t4 = q.get(id).unwrap();
        assert_eq!(t4.phase(), ToastPhase::FadeOut);
        assert!(t4.alpha() > 0.0 && t4.alpha() < 1.0);

        // Final tick expires and requests one last repaint.
        assert!(q.tick(100));
        assert!(q.is_empty());
        // Idle queue returns false.
        assert!(!q.tick(16));
    }

    #[test]
    fn dismiss_jumps_to_fade_out() {
        let mut q = ToastQueue::new();
        let id = q.push_with_duration(ToastSeverity::Warning, "Disk almost full", 100, 3000, 200);
        q.tick(150);
        assert_eq!(q.get(id).unwrap().phase(), ToastPhase::Hold);

        assert!(q.dismiss(id));
        assert_eq!(q.get(id).unwrap().phase(), ToastPhase::FadeOut);
        assert!(!q.dismiss(id));

        q.tick(200);
        assert!(q.is_empty());
    }

    #[test]
    fn zero_duration_phases_do_not_nan() {
        let mut q = ToastQueue::new();
        let id = q.push_with_duration(ToastSeverity::Success, "Saved", 0, 100, 0);
        let t = q.get(id).unwrap();
        assert_eq!(t.phase(), ToastPhase::Hold);
        assert!((t.alpha() - 1.0).abs() < 1e-6);
        assert!(t.alpha().is_finite());

        q.tick(100);
        assert!(q.is_empty());
    }

    #[test]
    fn clear_and_saturation() {
        let mut q = ToastQueue::with_max_visible(0);
        assert_eq!(q.max_visible(), 1);
        q.info("first");
        q.error("second");
        assert_eq!(q.len(), 1);
        assert_eq!(q.iter().next().unwrap().message, "second");

        q.tick(u32::MAX);
        assert!(q.is_empty());

        q.info("third");
        q.clear();
        assert!(q.is_empty());
    }

    #[test]
    fn remaining_ms_tracks_elapsed() {
        let mut q = ToastQueue::new();
        let id = q.push_with_duration(ToastSeverity::Info, "Hello", 100, 200, 100);
        assert_eq!(q.get(id).unwrap().remaining_ms(), 400);
        q.tick(125);
        assert_eq!(q.get(id).unwrap().remaining_ms(), 275);
    }
}
