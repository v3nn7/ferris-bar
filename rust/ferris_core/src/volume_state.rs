//! Pure volume math and OSD visibility/fade state machine.
//!
//! Ported from `modules/FerrisAudioPopup.cs` and `modules/FerrisVolumeOSD.cs`.
//! Zero external crates (`std` only), edition 2021.

/// Segoe Fluent Icons / MDL2 Assets glyph for muted audio.
pub const GLYPH_MUTE: &str = "\u{E74F}";
/// Segoe Fluent Icons / MDL2 Assets glyph for 0% (unmuted) volume.
pub const GLYPH_VOL_0: &str = "\u{E992}";
/// Segoe Fluent Icons / MDL2 Assets glyph for low volume (1–33%).
pub const GLYPH_VOL_1: &str = "\u{E993}";
/// Segoe Fluent Icons / MDL2 Assets glyph for medium volume (34–66%).
pub const GLYPH_VOL_2: &str = "\u{E994}";
/// Segoe Fluent Icons / MDL2 Assets glyph for high volume (67–100%).
pub const GLYPH_VOL_3: &str = "\u{E995}";

/// Quick volume preset percentages matching `FerrisAudioPopup.Presets`.
pub const PRESETS: [u8; 4] = [25, 50, 75, 100];

/// Auto-hide hold duration in milliseconds matching `FerrisVolumeOSD.AutoHideMilliseconds`.
pub const OSD_AUTO_HIDE_MS: u64 = 1300;
/// Fade-in duration in milliseconds when opening the OSD from hidden.
pub const OSD_FADE_IN_MS: u64 = 120;
/// Fade-in duration in milliseconds when refreshing an already-visible OSD.
pub const OSD_FADE_IN_UPDATE_MS: u64 = 80;
/// Fade-out duration in milliseconds after the auto-hide hold expires.
pub const OSD_FADE_OUT_MS: u64 = 180;

/// Clamps an arbitrary signed volume percentage into `0..=100`.
pub fn clamp_pct(pct: i32) -> u8 {
    pct.clamp(0, 100) as u8
}

/// Steps `current` by `delta` and clamps the result to `0..=100`.
///
/// Uses saturating addition so extreme inputs cannot overflow.
pub fn step_volume(current: i32, delta: i32) -> u8 {
    clamp_pct(current.saturating_add(delta))
}

/// Converts a volume percentage (`0..=100`, clamped) into a WinMM stereo DWORD
/// (`waveOutSetVolume` format: low 16 bits = left, high 16 bits = right).
pub fn pct_to_winmm_dword(pct: i32) -> u32 {
    let p = u32::from(clamp_pct(pct));
    let channel = (p * 0xFFFF + 50) / 100;
    (channel << 16) | channel
}

/// Converts a WinMM stereo DWORD (`waveOutGetVolume` format) into a rounded
/// volume percentage in `0..=100`.
///
/// Averages the left (low 16 bits) and right (high 16 bits) channels.
pub fn winmm_dword_to_pct(dword: u32) -> u8 {
    let left = dword & 0xFFFF;
    let right = (dword >> 16) & 0xFFFF;
    let avg = (left + right + 1) / 2;
    ((avg * 100 + 32_767) / 0xFFFF).min(100) as u8
}

/// Returns the Segoe Fluent Icons glyph for a volume percentage and mute state.
///
/// Thresholds match `FerrisAudioPopup.UpdateMuteVisual` and `FerrisVolumeOSD`:
/// - `muted` -> [`GLYPH_MUTE`]
/// - `0%` -> [`GLYPH_VOL_0`]
/// - `1..=33%` -> [`GLYPH_VOL_1`]
/// - `34..=66%` -> [`GLYPH_VOL_2`]
/// - `67..=100%` -> [`GLYPH_VOL_3`]
pub fn volume_glyph(percent: i32, muted: bool) -> &'static str {
    if muted {
        return GLYPH_MUTE;
    }
    let p = clamp_pct(percent);
    if p == 0 {
        GLYPH_VOL_0
    } else if p < 34 {
        GLYPH_VOL_1
    } else if p < 67 {
        GLYPH_VOL_2
    } else {
        GLYPH_VOL_3
    }
}

/// Cubic ease-out matching WPF `CubicEase { EasingMode = EaseOut }`.
fn ease_out_cubic(t: f32) -> f32 {
    let inv = 1.0 - t.clamp(0.0, 1.0);
    1.0 - inv * inv * inv
}

/// Cubic ease-in matching WPF `CubicEase { EasingMode = EaseIn }`.
fn ease_in_cubic(t: f32) -> f32 {
    let c = t.clamp(0.0, 1.0);
    c * c * c
}

/// State machine for the floating Volume OSD pill (`FerrisVolumeOSD`).
#[derive(Debug, Clone, PartialEq)]
pub struct OsdState {
    percent: u8,
    muted: bool,
    visible: bool,
    fading_out: bool,
    alpha: f32,
    elapsed_ms: u64,
    fade_in_start_alpha: f32,
    fade_in_duration_ms: u64,
}

impl Default for OsdState {
    fn default() -> Self {
        Self::new()
    }
}

impl OsdState {
    /// Creates a hidden OSD state at 0% volume.
    pub fn new() -> Self {
        Self {
            percent: 0,
            muted: false,
            visible: false,
            fading_out: false,
            alpha: 0.0,
            elapsed_ms: 0,
            fade_in_start_alpha: 0.0,
            fade_in_duration_ms: OSD_FADE_IN_MS,
        }
    }

    /// Shows or refreshes the OSD with the given volume percentage and mute state.
    ///
    /// Resets the auto-hide timer and initiates a fade-in (120ms from hidden,
    /// 80ms when already visible).
    pub fn show(&mut self, percent: i32, muted: bool) {
        let was_open = self.visible;
        self.percent = clamp_pct(percent);
        self.muted = muted;
        self.fading_out = false;
        self.elapsed_ms = 0;

        if !was_open {
            self.alpha = 0.0;
            self.fade_in_start_alpha = 0.0;
            self.fade_in_duration_ms = OSD_FADE_IN_MS;
            self.visible = true;
        } else {
            self.fade_in_start_alpha = self.alpha;
            self.fade_in_duration_ms = OSD_FADE_IN_UPDATE_MS;
        }
    }

    /// Immediately hides the OSD and cancels any active fade.
    pub fn hide(&mut self) {
        self.visible = false;
        self.fading_out = false;
        self.alpha = 0.0;
        self.elapsed_ms = 0;
        self.fade_in_start_alpha = 0.0;
        self.fade_in_duration_ms = OSD_FADE_IN_MS;
    }

    /// Advances the OSD animation and auto-hide timers by `dt_ms` milliseconds.
    pub fn tick(&mut self, dt_ms: u64) {
        if !self.visible {
            return;
        }

        self.elapsed_ms = self.elapsed_ms.saturating_add(dt_ms);
        let hide_end_ms = OSD_AUTO_HIDE_MS.saturating_add(OSD_FADE_OUT_MS);

        if self.elapsed_ms >= hide_end_ms {
            self.visible = false;
            self.fading_out = false;
            self.alpha = 0.0;
        } else if self.elapsed_ms >= OSD_AUTO_HIDE_MS {
            self.fading_out = true;
            let t = (self.elapsed_ms - OSD_AUTO_HIDE_MS) as f32 / OSD_FADE_OUT_MS as f32;
            self.alpha = (1.0 - ease_in_cubic(t)).clamp(0.0, 1.0);
        } else if self.elapsed_ms < self.fade_in_duration_ms {
            self.fading_out = false;
            let t = self.elapsed_ms as f32 / self.fade_in_duration_ms as f32;
            let eased = ease_out_cubic(t);
            self.alpha =
                (self.fade_in_start_alpha + (1.0 - self.fade_in_start_alpha) * eased).clamp(0.0, 1.0);
        } else {
            self.fading_out = false;
            self.alpha = 1.0;
        }
    }

    /// Returns whether the OSD pill is currently visible (including during fade).
    pub fn visible(&self) -> bool {
        self.visible
    }

    /// Returns the current opacity in `0.0..=1.0`.
    pub fn alpha(&self) -> f32 {
        self.alpha
    }

    /// Returns the clamped volume percentage shown by the OSD.
    pub fn percent(&self) -> u8 {
        self.percent
    }

    /// Returns whether the OSD is showing the muted state.
    pub fn muted(&self) -> bool {
        self.muted
    }

    /// Returns whether the OSD is currently in its fade-out phase.
    pub fn fading_out(&self) -> bool {
        self.fading_out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamp_pct_bounds() {
        assert_eq!(clamp_pct(i32::MIN), 0);
        assert_eq!(clamp_pct(-1), 0);
        assert_eq!(clamp_pct(0), 0);
        assert_eq!(clamp_pct(42), 42);
        assert_eq!(clamp_pct(100), 100);
        assert_eq!(clamp_pct(101), 100);
        assert_eq!(clamp_pct(i32::MAX), 100);
    }

    #[test]
    fn step_volume_clamps_and_saturates() {
        assert_eq!(step_volume(50, 2), 52);
        assert_eq!(step_volume(50, -2), 48);
        assert_eq!(step_volume(99, 5), 100);
        assert_eq!(step_volume(1, -5), 0);
        assert_eq!(step_volume(i32::MAX, 10), 100);
        assert_eq!(step_volume(i32::MIN, -10), 0);
        assert_eq!(step_volume(0, 0), 0);
    }

    #[test]
    fn winmm_dword_round_trip_all_percentages() {
        assert_eq!(pct_to_winmm_dword(-10), 0x0000_0000);
        assert_eq!(pct_to_winmm_dword(0), 0x0000_0000);
        assert_eq!(pct_to_winmm_dword(100), 0xFFFF_FFFF);
        assert_eq!(pct_to_winmm_dword(150), 0xFFFF_FFFF);

        for p in 0..=100_i32 {
            let dword = pct_to_winmm_dword(p);
            assert_eq!(dword & 0xFFFF, (dword >> 16) & 0xFFFF);
            assert_eq!(winmm_dword_to_pct(dword), p as u8);
        }
    }

    #[test]
    fn winmm_dword_to_pct_averages_stereo() {
        assert_eq!(winmm_dword_to_pct(0xFFFF_0000), 50);
        assert_eq!(winmm_dword_to_pct(0x0000_FFFF), 50);
        assert_eq!(winmm_dword_to_pct(0xFFFF_FFFF), 100);
        assert_eq!(winmm_dword_to_pct(0x0000_0000), 0);
    }

    #[test]
    fn volume_glyph_thresholds() {
        assert_eq!(volume_glyph(0, true), GLYPH_MUTE);
        assert_eq!(volume_glyph(50, true), GLYPH_MUTE);
        assert_eq!(volume_glyph(100, true), GLYPH_MUTE);
        assert_eq!(volume_glyph(-5, false), GLYPH_VOL_0);
        assert_eq!(volume_glyph(0, false), GLYPH_VOL_0);
        assert_eq!(volume_glyph(1, false), GLYPH_VOL_1);
        assert_eq!(volume_glyph(33, false), GLYPH_VOL_1);
        assert_eq!(volume_glyph(34, false), GLYPH_VOL_2);
        assert_eq!(volume_glyph(66, false), GLYPH_VOL_2);
        assert_eq!(volume_glyph(67, false), GLYPH_VOL_3);
        assert_eq!(volume_glyph(100, false), GLYPH_VOL_3);
        assert_eq!(volume_glyph(150, false), GLYPH_VOL_3);
    }

    #[test]
    fn osd_lifecycle_show_fade_and_autohide() {
        let mut osd = OsdState::new();
        assert!(!osd.visible());
        assert_eq!(osd.alpha(), 0.0);

        osd.show(120, false);
        assert!(osd.visible());
        assert_eq!(osd.percent(), 100);
        assert!(!osd.muted());
        assert_eq!(osd.alpha(), 0.0);

        osd.tick(60);
        assert!(osd.visible());
        assert!(osd.alpha() > 0.0 && osd.alpha() < 1.0);
        assert!(!osd.fading_out());

        osd.tick(60);
        assert!(osd.visible());
        assert_eq!(osd.alpha(), 1.0);

        // Still steady right before auto-hide deadline.
        osd.tick(OSD_AUTO_HIDE_MS - 120 - 1);
        assert!(osd.visible());
        assert_eq!(osd.alpha(), 1.0);
        assert!(!osd.fading_out());

        // Enter fade-out phase.
        osd.tick(1);
        assert!(osd.visible());
        assert!(osd.fading_out());
        assert_eq!(osd.alpha(), 1.0);

        osd.tick(OSD_FADE_OUT_MS / 2);
        assert!(osd.visible());
        assert!(osd.fading_out());
        assert!(osd.alpha() > 0.0 && osd.alpha() < 1.0);

        // Complete fade-out and hide.
        osd.tick(OSD_FADE_OUT_MS / 2);
        assert!(!osd.visible());
        assert!(!osd.fading_out());
        assert_eq!(osd.alpha(), 0.0);
    }

    #[test]
    fn osd_refresh_resets_timer_and_preserves_alpha() {
        let mut osd = OsdState::new();
        osd.show(40, false);
        osd.tick(60);
        let mid_alpha = osd.alpha();
        assert!(mid_alpha > 0.0 && mid_alpha < 1.0);

        osd.show(60, true);
        assert!(osd.visible());
        assert_eq!(osd.percent(), 60);
        assert!(osd.muted());
        assert_eq!(osd.alpha(), mid_alpha);

        osd.tick(OSD_FADE_IN_UPDATE_MS);
        assert_eq!(osd.alpha(), 1.0);

        // Full auto-hide window starts fresh from the refresh.
        osd.tick(OSD_AUTO_HIDE_MS - OSD_FADE_IN_UPDATE_MS - 10);
        assert!(osd.visible());
        assert!(!osd.fading_out());
        assert_eq!(osd.alpha(), 1.0);

        // Single large tick hides immediately without overflowing.
        osd.tick(u64::MAX);
        assert!(!osd.visible());
        assert_eq!(osd.alpha(), 0.0);
    }

    #[test]
    fn osd_hide_and_tick_when_hidden() {
        let mut osd = OsdState::default();
        osd.tick(500);
        assert!(!osd.visible());
        assert_eq!(osd.alpha(), 0.0);

        osd.show(50, false);
        osd.tick(120);
        osd.hide();
        assert!(!osd.visible());
        assert!(!osd.fading_out());
        assert_eq!(osd.alpha(), 0.0);
    }
}
