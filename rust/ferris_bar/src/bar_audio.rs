//! Audio control backend for FerrisBar.
//!
//! Uses only `std` and Win32 `winmm.dll` (`waveOutGetVolume` / `waveOutSetVolume`)
//! with zero external crates. Supports:
//! - Stereo/mono volume packing and unpacking (`0..=100` <-> `0..=0xFFFF`).
//! - Mute state tracking with restore-to-previous-level on unmute.
//! - Mouse-wheel stepping at `±2%` per notch.
//! - Segoe Fluent Icons glyph selection (`volume_glyph`).
//! - A mockable [`AudioBackend`] trait for deterministic unit tests.

/// Volume percentage change per mouse-wheel notch (`±2%`).
pub const WHEEL_STEP_PERCENT: i32 = 2;

/// Standard Windows `WHEEL_DELTA` value for a single notch.
pub const WHEEL_DELTA: i32 = 120;

/// WinMM `WAVE_MAPPER` device ID (`(UINT)-1`).
pub const WAVE_MAPPER: u32 = u32::MAX;

/// WinMM `MMSYSERR_NOERROR`.
pub const MMSYSERR_NOERROR: u32 = 0;

/// Segoe Fluent Icons glyph: muted speaker.
pub const GLYPH_MUTE: &str = "\u{E74F}";
/// Segoe Fluent Icons glyph: speaker at 0%.
pub const GLYPH_VOL_0: &str = "\u{E992}";
/// Segoe Fluent Icons glyph: speaker low (1..=33%).
pub const GLYPH_VOL_1: &str = "\u{E993}";
/// Segoe Fluent Icons glyph: speaker medium (34..=66%).
pub const GLYPH_VOL_2: &str = "\u{E994}";
/// Segoe Fluent Icons glyph: speaker high (67..=100%).
pub const GLYPH_VOL_3: &str = "\u{E995}";

#[cfg(windows)]
#[link(name = "winmm")]
extern "system" {
    fn waveOutGetVolume(hwo: usize, pdw_volume: *mut u32) -> u32;
    fn waveOutSetVolume(hwo: usize, dw_volume: u32) -> u32;
}

/// Clamps a signed percentage into `0..=100`.
#[inline]
pub fn clamp_percent(percent: i32) -> u8 {
    percent.clamp(0, 100) as u8
}

/// Converts a volume percentage (`0..=100`) to a WinMM 16-bit channel level (`0..=0xFFFF`).
#[inline]
pub fn percent_to_word(percent: u8) -> u16 {
    let p = u32::from(percent.min(100));
    ((p * u32::from(u16::MAX) + 50) / 100) as u16
}

/// Converts a WinMM 16-bit channel level (`0..=0xFFFF`) to a rounded percentage (`0..=100`).
#[inline]
pub fn word_to_percent(word: u16) -> u8 {
    let w = u32::from(word);
    ((w * 100 + (u32::from(u16::MAX) / 2)) / u32::from(u16::MAX)) as u8
}

/// Packs left and right channel percentages into a WinMM `DWORD` (`low = left, high = right`).
#[inline]
pub fn pack_stereo_volume(left: u8, right: u8) -> u32 {
    let l = u32::from(percent_to_word(left));
    let r = u32::from(percent_to_word(right));
    (r << 16) | l
}

/// Unpacks a WinMM `DWORD` volume into `(left, right)` percentages (`0..=100`).
#[inline]
pub fn unpack_stereo_volume(raw: u32) -> (u8, u8) {
    let left = word_to_percent((raw & 0xFFFF) as u16);
    let right = word_to_percent(((raw >> 16) & 0xFFFF) as u16);
    (left, right)
}

/// Packs a single percentage equally into both left and right channels.
#[inline]
pub fn pack_mono_percent(percent: u8) -> u32 {
    pack_stereo_volume(percent, percent)
}

/// Unpacks a WinMM `DWORD` volume into a single rounded percentage across both channels.
#[inline]
pub fn unpack_mono_percent(raw: u32) -> u8 {
    let (left, right) = unpack_stereo_volume(raw);
    ((u16::from(left) + u16::from(right) + 1) / 2) as u8
}

/// Returns the Segoe Fluent Icons glyph matching the given volume and mute state.
#[inline]
pub fn volume_glyph(percent: u8, muted: bool) -> &'static str {
    if muted {
        GLYPH_MUTE
    } else {
        match percent {
            0 => GLYPH_VOL_0,
            1..=33 => GLYPH_VOL_1,
            34..=66 => GLYPH_VOL_2,
            _ => GLYPH_VOL_3,
        }
    }
}

/// Formats a numeric percentage label (e.g. `"42%"`).
#[inline]
pub fn format_volume_percent(percent: u8) -> String {
    format!("{}%", percent.min(100))
}

/// Applies `notches` of `WHEEL_STEP_PERCENT` (`±2%` each) to `current`, clamped to `0..=100`.
#[inline]
pub fn step_volume(current: u8, notches: i32) -> u8 {
    let delta = notches.saturating_mul(WHEEL_STEP_PERCENT);
    clamp_percent(i32::from(current.min(100)).saturating_add(delta))
}

/// Converts a raw Win32 mouse-wheel `delta` into whole notches.
///
/// Full multiples of [`WHEEL_DELTA`] (`120`) divide evenly. Non-zero sub-notch
/// deltas (e.g. from precision touchpads/wheels) map to `±1` notch so scrolling
/// always responds smoothly.
#[inline]
pub fn wheel_delta_to_notches(delta: i32) -> i32 {
    if delta == 0 {
        0
    } else {
        let notches = delta / WHEEL_DELTA;
        if notches != 0 {
            notches
        } else if delta > 0 {
            1
        } else {
            -1
        }
    }
}

/// Low-level audio volume backend abstraction.
pub trait AudioBackend {
    /// Reads the raw WinMM `DWORD` volume (`low = left, high = right`).
    fn get_raw_volume(&self) -> Result<u32, u32>;
    /// Writes the raw WinMM `DWORD` volume (`low = left, high = right`).
    fn set_raw_volume(&mut self, raw: u32) -> Result<(), u32>;
}

/// Win32 `winmm.dll` backend calling `waveOutGetVolume` / `waveOutSetVolume`.
#[derive(Debug, Default, Clone, Copy)]
pub struct WinmmBackend;

impl AudioBackend for WinmmBackend {
    fn get_raw_volume(&self) -> Result<u32, u32> {
        #[cfg(windows)]
        {
            let mut raw: u32 = 0;
            // SAFETY: `WAVE_MAPPER` is the documented WinMM pseudo-handle and `raw`
            // is a valid, properly aligned writable `u32`.
            let rc = unsafe { waveOutGetVolume(WAVE_MAPPER as usize, &mut raw) };
            if rc == MMSYSERR_NOERROR {
                Ok(raw)
            } else {
                Err(rc)
            }
        }
        #[cfg(not(windows))]
        {
            Err(1)
        }
    }

    fn set_raw_volume(&mut self, raw: u32) -> Result<(), u32> {
        #[cfg(windows)]
        {
            // SAFETY: `WAVE_MAPPER` is the documented WinMM pseudo-handle.
            let rc = unsafe { waveOutSetVolume(WAVE_MAPPER as usize, raw) };
            if rc == MMSYSERR_NOERROR {
                Ok(())
            } else {
                Err(rc)
            }
        }
        #[cfg(not(windows))]
        {
            let _ = raw;
            Err(1)
        }
    }
}

/// Reads the current system wave-out volume as a percentage (`0..=100`).
pub fn get_system_volume() -> Result<u8, u32> {
    let raw = WinmmBackend.get_raw_volume()?;
    Ok(unpack_mono_percent(raw))
}

/// Sets the system wave-out volume equally on both channels (`0..=100`).
pub fn set_system_volume(percent: u8) -> Result<(), u32> {
    let mut backend = WinmmBackend;
    backend.set_raw_volume(pack_mono_percent(percent))
}

/// Snapshot of the audio controller's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioState {
    /// Stored logical volume (`0..=100`). Preserved across mute/unmute.
    pub volume: u8,
    /// Whether output is currently muted.
    pub muted: bool,
    /// Last non-zero volume seen (`1..=100`), used when unmuting from `0`.
    pub last_nonzero: u8,
}

impl Default for AudioState {
    fn default() -> Self {
        Self {
            volume: 50,
            muted: false,
            last_nonzero: 50,
        }
    }
}

/// Stateful audio controller managing volume, mute memory, and wheel stepping.
#[derive(Debug, Clone)]
pub struct AudioController<B = WinmmBackend> {
    backend: B,
    state: AudioState,
}

impl AudioController<WinmmBackend> {
    /// Creates a controller bound to [`WinmmBackend`] and syncs its initial state
    /// from the system (falling back to defaults if reading fails).
    pub fn winmm() -> Self {
        let mut ctrl = Self::new(WinmmBackend);
        let _ = ctrl.refresh();
        ctrl
    }
}

impl<B: AudioBackend> AudioController<B> {
    /// Creates a controller with default state (`50%`, unmuted).
    pub fn new(backend: B) -> Self {
        Self {
            backend,
            state: AudioState::default(),
        }
    }

    /// Creates a controller with an explicit initial volume and mute flag.
    pub fn with_initial_state(backend: B, volume: u8, muted: bool) -> Self {
        let v = volume.min(100);
        let last_nonzero = if v > 0 { v } else { 50 };
        Self {
            backend,
            state: AudioState {
                volume: v,
                muted,
                last_nonzero,
            },
        }
    }

    /// Returns a reference to the underlying backend.
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Returns a mutable reference to the underlying backend.
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Returns the current [`AudioState`] snapshot.
    #[inline]
    pub fn state(&self) -> AudioState {
        self.state
    }

    /// Returns the stored logical volume (`0..=100`).
    #[inline]
    pub fn volume(&self) -> u8 {
        self.state.volume
    }

    /// Returns whether audio is currently muted.
    #[inline]
    pub fn is_muted(&self) -> bool {
        self.state.muted
    }

    /// Returns the effective output volume (`0` when muted, otherwise `volume`).
    #[inline]
    pub fn effective_volume(&self) -> u8 {
        if self.state.muted {
            0
        } else {
            self.state.volume
        }
    }

    /// Returns the Segoe Fluent Icons glyph for the current state.
    #[inline]
    pub fn glyph(&self) -> &'static str {
        volume_glyph(self.state.volume, self.state.muted)
    }

    /// Refreshes state from the backend.
    ///
    /// If the backend reports `0%` while we are already muted, the stored
    /// logical volume and `last_nonzero` are preserved so unmute can restore them.
    pub fn refresh(&mut self) -> Result<AudioState, u32> {
        let raw = self.backend.get_raw_volume()?;
        let pct = unpack_mono_percent(raw);
        if pct == 0 {
            if !self.state.muted {
                self.state.volume = 0;
            }
        } else {
            self.state.volume = pct;
            self.state.last_nonzero = pct;
            self.state.muted = false;
        }
        Ok(self.state)
    }

    /// Sets the volume percentage (`0..=100`).
    ///
    /// Any non-zero level automatically clears `muted` and updates `last_nonzero`.
    pub fn set_volume(&mut self, percent: u8) -> Result<AudioState, u32> {
        let clamped = percent.min(100);
        self.backend.set_raw_volume(pack_mono_percent(clamped))?;
        self.state.volume = clamped;
        if clamped > 0 {
            self.state.last_nonzero = clamped;
            self.state.muted = false;
        }
        Ok(self.state)
    }

    /// Explicitly sets the mute state.
    ///
    /// Muting writes `0` to the backend while preserving `volume` and `last_nonzero`.
    /// Unmuting restores `volume` (or `last_nonzero` if `volume == 0`).
    pub fn set_muted(&mut self, muted: bool) -> Result<AudioState, u32> {
        if muted {
            self.backend.set_raw_volume(0)?;
            self.state.muted = true;
        } else {
            let restore = if self.state.volume > 0 {
                self.state.volume
            } else {
                self.state.last_nonzero.max(WHEEL_STEP_PERCENT as u8)
            };
            self.backend.set_raw_volume(pack_mono_percent(restore))?;
            self.state.volume = restore;
            self.state.last_nonzero = restore;
            self.state.muted = false;
        }
        Ok(self.state)
    }

    /// Toggles the mute state.
    pub fn toggle_mute(&mut self) -> Result<AudioState, u32> {
        self.set_muted(!self.state.muted)
    }

    /// Adjusts volume by `notches` × `±2%`.
    ///
    /// - `notches == 0` is a no-op.
    /// - Positive notches while muted unmute and step up from `volume` (or `0` if none).
    /// - Negative notches while muted remain muted and clamp the stored level down.
    pub fn step_by_notches(&mut self, notches: i32) -> Result<AudioState, u32> {
        if notches == 0 {
            return Ok(self.state);
        }
        let next = step_volume(self.state.volume, notches);
        if self.state.muted && notches < 0 {
            self.state.volume = next;
            if next > 0 {
                self.state.last_nonzero = next;
            }
            return Ok(self.state);
        }
        self.set_volume(next)
    }

    /// Handles a raw Win32 `WM_MOUSEWHEEL` delta (positive = volume up, negative = down).
    pub fn handle_wheel_delta(&mut self, delta: i32) -> Result<AudioState, u32> {
        self.step_by_notches(wheel_delta_to_notches(delta))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone)]
    struct MockBackend {
        raw: u32,
        fail_get: Option<u32>,
        fail_set: Option<u32>,
        set_calls: usize,
    }

    impl MockBackend {
        fn new(initial_percent: u8) -> Self {
            Self {
                raw: pack_mono_percent(initial_percent),
                fail_get: None,
                fail_set: None,
                set_calls: 0,
            }
        }
    }

    impl AudioBackend for MockBackend {
        fn get_raw_volume(&self) -> Result<u32, u32> {
            match self.fail_get {
                Some(err) => Err(err),
                None => Ok(self.raw),
            }
        }

        fn set_raw_volume(&mut self, raw: u32) -> Result<(), u32> {
            if let Some(err) = self.fail_set {
                return Err(err);
            }
            self.raw = raw;
            self.set_calls += 1;
            Ok(())
        }
    }

    #[test]
    fn percent_word_round_trip_full_range() {
        for p in 0u8..=100 {
            assert_eq!(word_to_percent(percent_to_word(p)), p, "round-trip failed for {p}");
        }
        assert_eq!(percent_to_word(0), 0);
        assert_eq!(percent_to_word(100), u16::MAX);
        assert_eq!(percent_to_word(250), u16::MAX);
    }

    #[test]
    fn stereo_pack_and_unpack() {
        let raw = pack_stereo_volume(20, 80);
        assert_eq!(unpack_stereo_volume(raw), (20, 80));
        assert_eq!(unpack_mono_percent(raw), 50);
    }

    #[test]
    fn clamp_and_format_helpers() {
        assert_eq!(clamp_percent(-15), 0);
        assert_eq!(clamp_percent(42), 42);
        assert_eq!(clamp_percent(180), 100);
        assert_eq!(format_volume_percent(0), "0%");
        assert_eq!(format_volume_percent(73), "73%");
        assert_eq!(format_volume_percent(120), "100%");
    }

    #[test]
    fn volume_glyph_thresholds() {
        assert_eq!(volume_glyph(0, true), GLYPH_MUTE);
        assert_eq!(volume_glyph(85, true), GLYPH_MUTE);
        assert_eq!(volume_glyph(0, false), GLYPH_VOL_0);
        assert_eq!(volume_glyph(1, false), GLYPH_VOL_1);
        assert_eq!(volume_glyph(33, false), GLYPH_VOL_1);
        assert_eq!(volume_glyph(34, false), GLYPH_VOL_2);
        assert_eq!(volume_glyph(66, false), GLYPH_VOL_2);
        assert_eq!(volume_glyph(67, false), GLYPH_VOL_3);
        assert_eq!(volume_glyph(100, false), GLYPH_VOL_3);
    }

    #[test]
    fn wheel_delta_and_step_math() {
        assert_eq!(wheel_delta_to_notches(0), 0);
        assert_eq!(wheel_delta_to_notches(120), 1);
        assert_eq!(wheel_delta_to_notches(-120), -1);
        assert_eq!(wheel_delta_to_notches(360), 3);
        assert_eq!(wheel_delta_to_notches(-240), -2);
        // Sub-notch precision wheel ticks still step ±1.
        assert_eq!(wheel_delta_to_notches(30), 1);
        assert_eq!(wheel_delta_to_notches(-30), -1);

        assert_eq!(step_volume(50, 1), 52);
        assert_eq!(step_volume(50, -1), 48);
        assert_eq!(step_volume(99, 5), 100);
        assert_eq!(step_volume(1, -5), 0);
    }

    #[test]
    fn controller_mute_and_unmute_restore_previous_level() {
        let mut ctrl = AudioController::with_initial_state(MockBackend::new(64), 64, false);
        assert_eq!(ctrl.effective_volume(), 64);
        assert_eq!(ctrl.glyph(), GLYPH_VOL_2);

        let st = ctrl.toggle_mute().unwrap();
        assert!(st.muted);
        assert_eq!(st.volume, 64);
        assert_eq!(st.last_nonzero, 64);
        assert_eq!(ctrl.effective_volume(), 0);
        assert_eq!(ctrl.glyph(), GLYPH_MUTE);
        assert_eq!(ctrl.backend().raw, 0);

        let st = ctrl.toggle_mute().unwrap();
        assert!(!st.muted);
        assert_eq!(st.volume, 64);
        assert_eq!(ctrl.effective_volume(), 64);
        assert_eq!(unpack_mono_percent(ctrl.backend().raw), 64);
    }

    #[test]
    fn controller_wheel_step_and_unmute_on_scroll_up() {
        let mut ctrl = AudioController::with_initial_state(MockBackend::new(40), 40, false);

        ctrl.handle_wheel_delta(WHEEL_DELTA).unwrap();
        assert_eq!(ctrl.volume(), 42);

        ctrl.handle_wheel_delta(-WHEEL_DELTA * 3).unwrap();
        assert_eq!(ctrl.volume(), 36);

        // Zero delta does not issue a backend write.
        let calls = ctrl.backend().set_calls;
        ctrl.handle_wheel_delta(0).unwrap();
        assert_eq!(ctrl.backend().set_calls, calls);

        // Mute then scroll up unmutes and steps up by +2%.
        ctrl.set_muted(true).unwrap();
        assert!(ctrl.is_muted());
        ctrl.handle_wheel_delta(WHEEL_DELTA).unwrap();
        assert!(!ctrl.is_muted());
        assert_eq!(ctrl.volume(), 38);
    }

    #[test]
    fn controller_refresh_preserves_volume_when_muted() {
        let mut ctrl = AudioController::with_initial_state(MockBackend::new(55), 55, false);
        ctrl.set_muted(true).unwrap();

        let st = ctrl.refresh().unwrap();
        assert!(st.muted);
        assert_eq!(st.volume, 55);
        assert_eq!(st.last_nonzero, 55);

        // External change to non-zero clears mute on refresh.
        ctrl.backend_mut().raw = pack_mono_percent(80);
        let st = ctrl.refresh().unwrap();
        assert!(!st.muted);
        assert_eq!(st.volume, 80);
        assert_eq!(st.last_nonzero, 80);
    }

    #[test]
    fn controller_unmute_from_zero_uses_last_nonzero() {
        let mut ctrl = AudioController::with_initial_state(MockBackend::new(72), 72, false);
        ctrl.set_volume(0).unwrap();
        assert_eq!(ctrl.volume(), 0);
        assert_eq!(ctrl.state().last_nonzero, 72);

        ctrl.set_muted(true).unwrap();
        ctrl.set_muted(false).unwrap();
        assert!(!ctrl.is_muted());
        assert_eq!(ctrl.volume(), 72);
    }

    #[test]
    fn controller_propagates_backend_errors() {
        let mut backend = MockBackend::new(30);
        backend.fail_get = Some(7);
        backend.fail_set = Some(9);
        let mut ctrl = AudioController::with_initial_state(backend, 30, false);

        assert_eq!(ctrl.refresh(), Err(7));
        assert_eq!(ctrl.set_volume(50), Err(9));
        assert_eq!(ctrl.volume(), 30);
        assert_eq!(ctrl.set_muted(true), Err(9));
        assert!(!ctrl.is_muted());
    }
}
