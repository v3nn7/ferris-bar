//! Pure-std filesystem change event model and burst debouncer.
//!
//! Coalesces noisy filesystem notification bursts within a configurable debounce
//! window, deduplicates/merges per-path transitions (e.g. `Created` + `Removed`
//! cancels out, repeated `Modified` collapses to one), and upgrades the batch
//! to [`ChangeEvent::FullReload`] whenever a burst exceeds the configured event
//! threshold.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Default debounce quiet period in milliseconds.
pub const DEFAULT_DEBOUNCE_MS: u64 = 150;

/// Default raw-event count threshold above which a burst upgrades to a full reload.
pub const DEFAULT_FULL_RELOAD_THRESHOLD: usize = 64;

/// A normalized filesystem change event.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ChangeEvent {
    /// A new file or directory was created.
    Created(PathBuf),
    /// An existing file or directory was modified.
    Modified(PathBuf),
    /// A file or directory was removed.
    Removed(PathBuf),
    /// A file or directory was renamed or moved.
    Renamed { from: PathBuf, to: PathBuf },
    /// Too many or indeterminate changes occurred; reload the directory fully.
    FullReload,
}

impl ChangeEvent {
    /// Returns the primary path associated with this event, or `None` for
    /// [`ChangeEvent::FullReload`].
    pub fn path(&self) -> Option<&Path> {
        match self {
            Self::Created(p) | Self::Modified(p) | Self::Removed(p) => Some(p.as_path()),
            Self::Renamed { to, .. } => Some(to.as_path()),
            Self::FullReload => None,
        }
    }

    /// Returns `true` if this event requests a full reload.
    pub fn is_full_reload(&self) -> bool {
        matches!(self, Self::FullReload)
    }

    /// Returns `true` if this event affects `dir` directly (is `dir`, is a
    /// direct child of `dir`, or is a [`ChangeEvent::FullReload`]).
    pub fn affects_dir(&self, dir: &Path) -> bool {
        match self {
            Self::Created(p) | Self::Modified(p) | Self::Removed(p) => {
                p == dir || p.parent() == Some(dir)
            }
            Self::Renamed { from, to } => {
                from == dir || from.parent() == Some(dir) || to == dir || to.parent() == Some(dir)
            }
            Self::FullReload => true,
        }
    }
}

/// A ready-to-apply batch of coalesced filesystem change events.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeBatch {
    /// Coalesced events in deterministic insertion order.
    ///
    /// When `full_reload` is `true`, this contains a single
    /// [`ChangeEvent::FullReload`].
    pub events: Vec<ChangeEvent>,
    /// `true` if the burst was upgraded to a full directory reload.
    pub full_reload: bool,
    /// Total number of raw events folded into this batch.
    pub total_raw_events: usize,
}

/// Internal per-path coalescing entry.
#[derive(Debug, Clone, PartialEq, Eq)]
enum PendingEntry {
    Active(ChangeEvent),
    Cancelled,
}

/// Coalesces filesystem [`ChangeEvent`] bursts using explicit millisecond
/// timestamps so callers and tests can drive it deterministically.
#[derive(Debug, Clone)]
pub struct ChangeDebouncer {
    debounce_ms: u64,
    full_reload_threshold: usize,
    max_wait_ms: Option<u64>,
    first_event_ms: Option<u64>,
    last_event_ms: Option<u64>,
    raw_event_count: usize,
    full_reload: bool,
    entries: Vec<PendingEntry>,
    path_index: HashMap<PathBuf, usize>,
}

impl Default for ChangeDebouncer {
    fn default() -> Self {
        Self::new(DEFAULT_DEBOUNCE_MS, DEFAULT_FULL_RELOAD_THRESHOLD)
    }
}

impl ChangeDebouncer {
    /// Creates a new debouncer with the given quiet period (`debounce_ms`) and
    /// full-reload upgrade threshold (`full_reload_threshold`).
    pub fn new(debounce_ms: u64, full_reload_threshold: usize) -> Self {
        Self {
            debounce_ms,
            full_reload_threshold,
            max_wait_ms: None,
            first_event_ms: None,
            last_event_ms: None,
            raw_event_count: 0,
            full_reload: false,
            entries: Vec::new(),
            path_index: HashMap::new(),
        }
    }

    /// Sets an optional maximum wait time in milliseconds from the first event
    /// in a burst, guaranteeing progress even under continuous event streams.
    pub fn with_max_wait(mut self, max_wait_ms: u64) -> Self {
        self.max_wait_ms = Some(max_wait_ms);
        self
    }

    /// Returns the configured debounce quiet period in milliseconds.
    pub fn debounce_ms(&self) -> u64 {
        self.debounce_ms
    }

    /// Returns the configured raw-event threshold for upgrading to full reload.
    pub fn full_reload_threshold(&self) -> usize {
        self.full_reload_threshold
    }

    /// Returns the optional maximum burst wait time in milliseconds.
    pub fn max_wait_ms(&self) -> Option<u64> {
        self.max_wait_ms
    }

    /// Returns `true` if a burst is currently buffered waiting to fire.
    pub fn is_pending(&self) -> bool {
        self.last_event_ms.is_some()
    }

    /// Returns `true` if the current burst has already upgraded to a full reload.
    pub fn is_full_reload(&self) -> bool {
        self.full_reload
    }

    /// Returns the number of raw events recorded in the current burst.
    pub fn raw_event_count(&self) -> usize {
        self.raw_event_count
    }

    /// Returns the number of active coalesced events currently buffered.
    pub fn pending_count(&self) -> usize {
        if self.full_reload {
            1
        } else {
            self.entries
                .iter()
                .filter(|e| matches!(e, PendingEntry::Active(_)))
                .count()
        }
    }

    /// Returns the timestamp (ms) when the current burst will become ready, or
    /// `None` if no burst is pending.
    pub fn deadline_ms(&self) -> Option<u64> {
        let last = self.last_event_ms?;
        let quiet_deadline = last.saturating_add(self.debounce_ms);
        match (self.first_event_ms, self.max_wait_ms) {
            (Some(first), Some(max_wait)) => Some(quiet_deadline.min(first.saturating_add(max_wait))),
            _ => Some(quiet_deadline),
        }
    }

    /// Returns how many milliseconds remain until the current burst is ready,
    /// or `None` if no burst is pending.
    pub fn remaining_ms(&self, now_ms: u64) -> Option<u64> {
        self.deadline_ms().map(|d| d.saturating_sub(now_ms))
    }

    /// Records a new filesystem event at timestamp `now_ms`.
    pub fn push(&mut self, event: ChangeEvent, now_ms: u64) {
        if self.first_event_ms.is_none() {
            self.first_event_ms = Some(now_ms);
        }
        self.last_event_ms = Some(match self.last_event_ms {
            Some(prev) => prev.max(now_ms),
            None => now_ms,
        });
        self.raw_event_count = self.raw_event_count.saturating_add(1);

        if self.full_reload {
            return;
        }

        if event.is_full_reload() || self.raw_event_count > self.full_reload_threshold {
            self.upgrade_to_full_reload();
            return;
        }

        self.coalesce(event);
    }

    /// Returns the ready batch if the debounce window (or optional `max_wait`)
    /// has elapsed at `now_ms`. Returns `None` if still waiting or if nothing is
    /// pending.
    ///
    /// If all events in the burst cancelled out (e.g. a temp file was created
    /// and immediately deleted), the internal buffer is reset and `None` is
    /// returned.
    pub fn take_ready(&mut self, now_ms: u64) -> Option<ChangeBatch> {
        let deadline = self.deadline_ms()?;
        if now_ms < deadline {
            return None;
        }
        self.flush()
    }

    /// Immediately drains and returns the currently buffered batch regardless of
    /// the debounce deadline, or `None` if no events remain.
    pub fn flush(&mut self) -> Option<ChangeBatch> {
        if self.last_event_ms.is_none() {
            return None;
        }

        let total_raw_events = self.raw_event_count;
        let full_reload = self.full_reload;
        let events = if full_reload {
            vec![ChangeEvent::FullReload]
        } else {
            self.entries
                .drain(..)
                .filter_map(|e| match e {
                    PendingEntry::Active(ev) => Some(ev),
                    PendingEntry::Cancelled => None,
                })
                .collect()
        };

        self.reset_state();

        if events.is_empty() {
            None
        } else {
            Some(ChangeBatch {
                events,
                full_reload,
                total_raw_events,
            })
        }
    }

    /// Discards all buffered events and resets timers.
    pub fn clear(&mut self) {
        self.reset_state();
    }

    fn upgrade_to_full_reload(&mut self) {
        self.full_reload = true;
        self.entries.clear();
        self.path_index.clear();
    }

    fn reset_state(&mut self) {
        self.first_event_ms = None;
        self.last_event_ms = None;
        self.raw_event_count = 0;
        self.full_reload = false;
        self.entries.clear();
        self.path_index.clear();
    }

    fn coalesce(&mut self, event: ChangeEvent) {
        match event {
            ChangeEvent::FullReload => self.upgrade_to_full_reload(),
            ChangeEvent::Created(path) => {
                if let Some(&idx) = self.path_index.get(&path) {
                    let merged = match &self.entries[idx] {
                        PendingEntry::Active(ChangeEvent::Removed(_)) => {
                            PendingEntry::Active(ChangeEvent::Modified(path))
                        }
                        PendingEntry::Active(ChangeEvent::Created(_)) => {
                            PendingEntry::Active(ChangeEvent::Created(path))
                        }
                        PendingEntry::Active(ChangeEvent::Modified(_)) => {
                            PendingEntry::Active(ChangeEvent::Modified(path))
                        }
                        PendingEntry::Active(ChangeEvent::Renamed { from, to }) => {
                            PendingEntry::Active(ChangeEvent::Renamed {
                                from: from.clone(),
                                to: to.clone(),
                            })
                        }
                        PendingEntry::Active(ChangeEvent::FullReload) => {
                            PendingEntry::Active(ChangeEvent::FullReload)
                        }
                        PendingEntry::Cancelled => PendingEntry::Active(ChangeEvent::Created(path)),
                    };
                    self.entries[idx] = merged;
                } else {
                    self.push_entry(path.clone(), ChangeEvent::Created(path));
                }
            }
            ChangeEvent::Modified(path) => {
                if let Some(&idx) = self.path_index.get(&path) {
                    let merged = match &self.entries[idx] {
                        PendingEntry::Active(ChangeEvent::Created(_)) => {
                            PendingEntry::Active(ChangeEvent::Created(path))
                        }
                        PendingEntry::Active(ChangeEvent::Modified(_))
                        | PendingEntry::Active(ChangeEvent::Removed(_))
                        | PendingEntry::Cancelled => {
                            PendingEntry::Active(ChangeEvent::Modified(path))
                        }
                        PendingEntry::Active(ChangeEvent::Renamed { from, to }) => {
                            PendingEntry::Active(ChangeEvent::Renamed {
                                from: from.clone(),
                                to: to.clone(),
                            })
                        }
                        PendingEntry::Active(ChangeEvent::FullReload) => {
                            PendingEntry::Active(ChangeEvent::FullReload)
                        }
                    };
                    self.entries[idx] = merged;
                } else {
                    self.push_entry(path.clone(), ChangeEvent::Modified(path));
                }
            }
            ChangeEvent::Removed(path) => {
                if let Some(&idx) = self.path_index.get(&path) {
                    let merged = match &self.entries[idx] {
                        PendingEntry::Active(ChangeEvent::Created(_)) => {
                            self.path_index.remove(&path);
                            PendingEntry::Cancelled
                        }
                        PendingEntry::Active(ChangeEvent::Renamed { from, .. }) => {
                            let orig_from = from.clone();
                            self.path_index.remove(&path);
                            if let Some(&from_idx) = self.path_index.get(&orig_from) {
                                self.entries[from_idx] =
                                    PendingEntry::Active(ChangeEvent::Removed(orig_from));
                                PendingEntry::Cancelled
                            } else {
                                self.path_index.insert(orig_from.clone(), idx);
                                PendingEntry::Active(ChangeEvent::Removed(orig_from))
                            }
                        }
                        PendingEntry::Active(ChangeEvent::Modified(_))
                        | PendingEntry::Active(ChangeEvent::Removed(_))
                        | PendingEntry::Cancelled => {
                            PendingEntry::Active(ChangeEvent::Removed(path))
                        }
                        PendingEntry::Active(ChangeEvent::FullReload) => {
                            PendingEntry::Active(ChangeEvent::FullReload)
                        }
                    };
                    self.entries[idx] = merged;
                } else {
                    self.push_entry(path.clone(), ChangeEvent::Removed(path));
                }
            }
            ChangeEvent::Renamed { from, to } => {
                if from == to {
                    return;
                }
                let mut effective = ChangeEvent::Renamed {
                    from: from.clone(),
                    to: to.clone(),
                };
                if let Some(idx) = self.path_index.remove(&from) {
                    match &self.entries[idx] {
                        PendingEntry::Active(ChangeEvent::Created(_)) => {
                            effective = ChangeEvent::Created(to.clone());
                        }
                        PendingEntry::Active(ChangeEvent::Renamed {
                            from: orig_from, ..
                        }) => {
                            if orig_from == &to {
                                self.entries[idx] = PendingEntry::Cancelled;
                                return;
                            }
                            effective = ChangeEvent::Renamed {
                                from: orig_from.clone(),
                                to: to.clone(),
                            };
                        }
                        _ => {}
                    }
                    self.entries[idx] = PendingEntry::Cancelled;
                }
                if let Some(&to_idx) = self.path_index.get(&to) {
                    self.entries[to_idx] = PendingEntry::Active(effective);
                } else {
                    self.push_entry(to, effective);
                }
            }
        }
    }

    fn push_entry(&mut self, key: PathBuf, event: ChangeEvent) {
        let idx = self.entries.len();
        self.entries.push(PendingEntry::Active(event));
        self.path_index.insert(key, idx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> PathBuf {
        PathBuf::from(s)
    }

    #[test]
    fn empty_debouncer_returns_none() {
        let mut d = ChangeDebouncer::default();
        assert!(!d.is_pending());
        assert_eq!(d.pending_count(), 0);
        assert_eq!(d.raw_event_count(), 0);
        assert_eq!(d.deadline_ms(), None);
        assert_eq!(d.remaining_ms(100), None);
        assert_eq!(d.take_ready(1_000), None);
        assert_eq!(d.flush(), None);
    }

    #[test]
    fn waits_until_debounce_window_elapses() {
        let mut d = ChangeDebouncer::new(150, 10);
        d.push(ChangeEvent::Modified(p("a.txt")), 1_000);

        assert!(d.is_pending());
        assert_eq!(d.deadline_ms(), Some(1_150));
        assert_eq!(d.remaining_ms(1_050), Some(100));
        assert_eq!(d.take_ready(1_149), None);

        let batch = d.take_ready(1_150).expect("batch should be ready");
        assert!(!batch.full_reload);
        assert_eq!(batch.total_raw_events, 1);
        assert_eq!(batch.events, vec![ChangeEvent::Modified(p("a.txt"))]);
        assert!(!d.is_pending());
    }

    #[test]
    fn subsequent_event_extends_debounce_deadline() {
        let mut d = ChangeDebouncer::new(100, 10);
        d.push(ChangeEvent::Created(p("a.txt")), 0);
        d.push(ChangeEvent::Created(p("b.txt")), 60);

        assert_eq!(d.deadline_ms(), Some(160));
        assert_eq!(d.take_ready(100), None);
        assert_eq!(d.take_ready(159), None);

        let batch = d.take_ready(160).unwrap();
        assert_eq!(
            batch.events,
            vec![
                ChangeEvent::Created(p("a.txt")),
                ChangeEvent::Created(p("b.txt")),
            ]
        );
        assert_eq!(batch.total_raw_events, 2);
    }

    #[test]
    fn coalesces_per_path_transitions() {
        let mut d = ChangeDebouncer::new(100, 20);
        // Repeated modify collapses to one.
        d.push(ChangeEvent::Modified(p("m.txt")), 0);
        d.push(ChangeEvent::Modified(p("m.txt")), 10);
        // Create then modify stays Created.
        d.push(ChangeEvent::Created(p("c.txt")), 15);
        d.push(ChangeEvent::Modified(p("c.txt")), 20);
        // Modify then remove becomes Removed.
        d.push(ChangeEvent::Modified(p("r.txt")), 25);
        d.push(ChangeEvent::Removed(p("r.txt")), 30);
        // Remove then create becomes Modified.
        d.push(ChangeEvent::Removed(p("x.txt")), 35);
        d.push(ChangeEvent::Created(p("x.txt")), 40);

        let batch = d.take_ready(200).unwrap();
        assert!(!batch.full_reload);
        assert_eq!(batch.total_raw_events, 8);
        assert_eq!(
            batch.events,
            vec![
                ChangeEvent::Modified(p("m.txt")),
                ChangeEvent::Created(p("c.txt")),
                ChangeEvent::Removed(p("r.txt")),
                ChangeEvent::Modified(p("x.txt")),
            ]
        );
    }

    #[test]
    fn create_then_remove_cancels_out() {
        let mut d = ChangeDebouncer::new(50, 10);
        d.push(ChangeEvent::Created(p("temp.tmp")), 0);
        d.push(ChangeEvent::Removed(p("temp.tmp")), 10);

        assert!(d.is_pending());
        assert_eq!(d.pending_count(), 0);
        assert_eq!(d.raw_event_count(), 2);
        assert_eq!(d.take_ready(100), None);
        assert!(!d.is_pending());
    }

    #[test]
    fn rename_coalescing_handles_chains_and_roundtrip() {
        let mut d = ChangeDebouncer::new(50, 20);
        // Created then renamed -> Created(new)
        d.push(ChangeEvent::Created(p("a.txt")), 0);
        d.push(
            ChangeEvent::Renamed {
                from: p("a.txt"),
                to: p("b.txt"),
            },
            5,
        );
        // Chain rename b -> c -> d stays Created(d)
        d.push(
            ChangeEvent::Renamed {
                from: p("b.txt"),
                to: p("c.txt"),
            },
            10,
        );
        // Roundtrip rename p -> q -> p cancels out
        d.push(
            ChangeEvent::Renamed {
                from: p("p.txt"),
                to: p("q.txt"),
            },
            15,
        );
        d.push(
            ChangeEvent::Renamed {
                from: p("q.txt"),
                to: p("p.txt"),
            },
            20,
        );
        // Renamed then removed -> Removed(orig_from)
        d.push(
            ChangeEvent::Renamed {
                from: p("old.txt"),
                to: p("new.txt"),
            },
            25,
        );
        d.push(ChangeEvent::Removed(p("new.txt")), 30);

        let batch = d.take_ready(100).unwrap();
        assert_eq!(
            batch.events,
            vec![
                ChangeEvent::Created(p("c.txt")),
                ChangeEvent::Removed(p("old.txt")),
            ]
        );
    }

    #[test]
    fn upgrades_to_full_reload_above_threshold() {
        let mut d = ChangeDebouncer::new(100, 3);
        d.push(ChangeEvent::Modified(p("1.txt")), 0);
        d.push(ChangeEvent::Modified(p("2.txt")), 10);
        d.push(ChangeEvent::Modified(p("3.txt")), 20);
        assert!(!d.is_full_reload());

        // 4th event exceeds threshold (3).
        d.push(ChangeEvent::Modified(p("4.txt")), 30);
        assert!(d.is_full_reload());
        assert_eq!(d.pending_count(), 1);

        // Additional events keep full_reload and still increment raw count.
        d.push(ChangeEvent::Modified(p("5.txt")), 40);

        let batch = d.take_ready(200).unwrap();
        assert!(batch.full_reload);
        assert_eq!(batch.events, vec![ChangeEvent::FullReload]);
        assert_eq!(batch.total_raw_events, 5);
        assert!(!d.is_full_reload());
    }

    #[test]
    fn explicit_full_reload_event_upgrades_immediately() {
        let mut d = ChangeDebouncer::new(100, 100);
        d.push(ChangeEvent::Created(p("a.txt")), 0);
        d.push(ChangeEvent::FullReload, 10);

        assert!(d.is_full_reload());
        let batch = d.flush().unwrap();
        assert!(batch.full_reload);
        assert_eq!(batch.events, vec![ChangeEvent::FullReload]);
        assert_eq!(batch.total_raw_events, 2);
    }

    #[test]
    fn max_wait_caps_continuous_burst() {
        let mut d = ChangeDebouncer::new(100, 50).with_max_wait(200);
        d.push(ChangeEvent::Modified(p("a.txt")), 0);
        d.push(ChangeEvent::Modified(p("b.txt")), 80);
        d.push(ChangeEvent::Modified(p("c.txt")), 150);

        // Quiet deadline would be 250, but max_wait caps it at 200.
        assert_eq!(d.deadline_ms(), Some(200));
        assert_eq!(d.take_ready(199), None);
        let batch = d.take_ready(200).unwrap();
        assert_eq!(batch.events.len(), 3);
    }

    #[test]
    fn zero_debounce_is_immediately_ready() {
        let mut d = ChangeDebouncer::new(0, 10);
        d.push(ChangeEvent::Created(p("instant.txt")), 42);
        let batch = d.take_ready(42).unwrap();
        assert_eq!(batch.events, vec![ChangeEvent::Created(p("instant.txt"))]);
    }

    #[test]
    fn event_helpers_work_as_expected() {
        let dir = Path::new("C:\\docs");
        let created = ChangeEvent::Created(p("C:\\docs\\a.txt"));
        let nested = ChangeEvent::Modified(p("C:\\docs\\sub\\b.txt"));
        let renamed = ChangeEvent::Renamed {
            from: p("C:\\other\\x.txt"),
            to: p("C:\\docs\\y.txt"),
        };

        assert_eq!(created.path(), Some(Path::new("C:\\docs\\a.txt")));
        assert!(created.affects_dir(dir));
        assert!(!nested.affects_dir(dir));
        assert!(renamed.affects_dir(dir));
        assert_eq!(ChangeEvent::FullReload.path(), None);
        assert!(ChangeEvent::FullReload.affects_dir(dir));
    }

    #[test]
    fn clear_resets_state() {
        let mut d = ChangeDebouncer::new(100, 10);
        d.push(ChangeEvent::Created(p("a.txt")), 0);
        d.clear();
        assert!(!d.is_pending());
        assert_eq!(d.pending_count(), 0);
        assert_eq!(d.raw_event_count(), 0);
        assert_eq!(d.flush(), None);
    }
}
