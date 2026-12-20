//! Rotating file logger for FerrisBar (std-only, zero external crates).
//!
//! Features:
//! - Active log file `ferris.log`, rotated backup `ferris.log.old`
//! - 512 KB default max size cap (`DEFAULT_MAX_LOG_BYTES`)
//! - Pure-std UTC timestamp formatter (`YYYY-MM-DD HH:MM:SS.mmm`)
//! - `LogLevel::{Info, Warn, Error}` tags
//! - Safe single-line append with CRLF sanitization and mutex serialization

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// Default active log filename.
pub const LOG_FILE_NAME: &str = "ferris.log";

/// Default rotated backup log filename.
pub const OLD_LOG_FILE_NAME: &str = "ferris.log.old";

/// Default maximum size of `ferris.log` before rotation (512 KiB).
pub const DEFAULT_MAX_LOG_BYTES: u64 = 512 * 1024;

/// Severity level tag for a log entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LogLevel {
    Info,
    Warn,
    Error,
}

impl LogLevel {
    /// Returns the uppercase fixed tag string for this level.
    pub const fn as_str(self) -> &'static str {
        match self {
            LogLevel::Info => "INFO",
            LogLevel::Warn => "WARN",
            LogLevel::Error => "ERROR",
        }
    }
}

impl fmt::Display for LogLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Computes the rotated backup path for a log file (e.g. `ferris.log` -> `ferris.log.old`).
pub fn rotated_path(log_path: &Path) -> PathBuf {
    let mut name = log_path
        .file_name()
        .map(|s| s.to_os_string())
        .unwrap_or_else(|| LOG_FILE_NAME.into());
    name.push(".old");
    log_path.with_file_name(name)
}

/// Returns the default log file path (`%USERPROFILE%\.config\ferris-bar\ferris.log`,
/// falling back to `.\ferris.log` if no home directory environment variable is set).
pub fn default_log_path() -> PathBuf {
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        let mut path = PathBuf::from(home);
        path.push(".config");
        path.push("ferris-bar");
        path.push(LOG_FILE_NAME);
        return path;
    }
    PathBuf::from(LOG_FILE_NAME)
}

/// Converts days since Unix epoch (1970-01-01) to proleptic Gregorian `(year, month, day)`.
///
/// Based on Howard Hinnant's `civil_from_days` algorithm.
fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
    let y = y + if m <= 2 { 1 } else { 0 };
    (y as i32, m as u32, d as u32)
}

/// Formats a `SystemTime` as UTC `YYYY-MM-DD HH:MM:SS.mmm`.
pub fn format_timestamp_utc(time: SystemTime) -> String {
    let (secs_total, millis) = match time.duration_since(UNIX_EPOCH) {
        Ok(dur) => (dur.as_secs() as i64, dur.subsec_millis()),
        Err(err) => {
            let dur = err.duration();
            let mut s = -(dur.as_secs() as i64);
            let mut ns = dur.subsec_nanos();
            if ns > 0 {
                s -= 1;
                ns = 1_000_000_000 - ns;
            }
            (s, ns / 1_000_000)
        }
    };

    let days = secs_total.div_euclid(86_400);
    let secs_of_day = secs_total.rem_euclid(86_400) as u32;
    let (year, month, day) = civil_from_days(days);
    let hour = secs_of_day / 3600;
    let minute = (secs_of_day % 3600) / 60;
    let second = secs_of_day % 60;

    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}",
        year, month, day, hour, minute, second, millis
    )
}

/// Returns the current UTC timestamp formatted as `YYYY-MM-DD HH:MM:SS.mmm`.
pub fn now_timestamp_utc() -> String {
    format_timestamp_utc(SystemTime::now())
}

/// Sanitizes a log message so it is guaranteed to occupy a single line.
///
/// Replaces `\r\n`, `\n`, and `\r` with escaped sequences (`\n`, `\r`) and
/// strips any embedded NUL bytes.
pub fn sanitize_line(message: &str) -> String {
    let mut out = String::with_capacity(message.len());
    let mut chars = message.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                    out.push_str("\\n");
                } else {
                    out.push_str("\\r");
                }
            }
            '\n' => out.push_str("\\n"),
            '\0' => {}
            _ => out.push(ch),
        }
    }
    out
}

/// Formats a complete single-line log entry terminated by `\n`.
pub fn format_entry(timestamp: &str, level: LogLevel, message: &str) -> String {
    let safe = sanitize_line(message);
    format!("[{timestamp}] [{level}] {safe}\n")
}

/// Thread-safe rotating file logger (`ferris.log` / `ferris.log.old`).
pub struct RotatingLogger {
    path: PathBuf,
    backup_path: PathBuf,
    max_bytes: u64,
    lock: Mutex<()>,
}

impl RotatingLogger {
    /// Creates a new rotating logger targeting `path` with the given max size in bytes.
    pub fn new(path: impl Into<PathBuf>, max_bytes: u64) -> Self {
        let path = path.into();
        let backup_path = rotated_path(&path);
        Self {
            path,
            backup_path,
            max_bytes: max_bytes.max(1),
            lock: Mutex::new(()),
        }
    }

    /// Creates a rotating logger in `dir` using `ferris.log` / `ferris.log.old` and the 512 KB cap.
    pub fn in_dir(dir: impl AsRef<Path>) -> Self {
        Self::new(dir.as_ref().join(LOG_FILE_NAME), DEFAULT_MAX_LOG_BYTES)
    }

    /// Creates a rotating logger using `default_log_path()` and `DEFAULT_MAX_LOG_BYTES`.
    pub fn with_defaults() -> Self {
        Self::new(default_log_path(), DEFAULT_MAX_LOG_BYTES)
    }

    /// Active log file path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Rotated backup log file path (`.old`).
    pub fn backup_path(&self) -> &Path {
        &self.backup_path
    }

    /// Maximum active log file size in bytes before rotation.
    pub fn max_bytes(&self) -> u64 {
        self.max_bytes
    }

    /// Appends a formatted entry at `level` to the log file, rotating if needed.
    pub fn log(&self, level: LogLevel, message: &str) -> io::Result<()> {
        let entry = format_entry(&now_timestamp_utc(), level, message);
        self.append_raw_line(&entry)
    }

    /// Appends an `INFO` entry.
    pub fn info(&self, message: &str) -> io::Result<()> {
        self.log(LogLevel::Info, message)
    }

    /// Appends a `WARN` entry.
    pub fn warn(&self, message: &str) -> io::Result<()> {
        self.log(LogLevel::Warn, message)
    }

    /// Appends an `ERROR` entry.
    pub fn error(&self, message: &str) -> io::Result<()> {
        self.log(LogLevel::Error, message)
    }

    /// Forces immediate rotation of the active log file to the backup path.
    ///
    /// Returns `Ok(true)` if a file was rotated, or `Ok(false)` if the active log did not exist.
    pub fn rotate(&self) -> io::Result<bool> {
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        self.rotate_locked()
    }

    fn rotate_locked(&self) -> io::Result<bool> {
        if !self.path.exists() {
            return Ok(false);
        }
        if self.backup_path.exists() {
            fs::remove_file(&self.backup_path)?;
        }
        fs::rename(&self.path, &self.backup_path)?;
        Ok(true)
    }

    fn append_raw_line(&self, line: &str) -> io::Result<()> {
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }

        let current_len = match fs::metadata(&self.path) {
            Ok(meta) => meta.len(),
            Err(err) if err.kind() == io::ErrorKind::NotFound => 0,
            Err(err) => return Err(err),
        };

        let incoming = line.len() as u64;
        if current_len > 0 && current_len.saturating_add(incoming) > self.max_bytes {
            let _ = self.rotate_locked()?;
        }

        let mut file: File = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        file.write_all(line.as_bytes())?;
        file.flush()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;
    use std::time::{Duration, SystemTime};

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(label: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let pid = std::process::id();
            let path = std::env::temp_dir().join(format!("ferris_bar_log_{label}_{pid}_{nanos}"));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("create temp dir");
            Self { path }
        }

        fn path(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn constants_match_spec() {
        assert_eq!(LOG_FILE_NAME, "ferris.log");
        assert_eq!(OLD_LOG_FILE_NAME, "ferris.log.old");
        assert_eq!(DEFAULT_MAX_LOG_BYTES, 512 * 1024);
    }

    #[test]
    fn level_tags_and_display() {
        assert_eq!(LogLevel::Info.as_str(), "INFO");
        assert_eq!(LogLevel::Warn.as_str(), "WARN");
        assert_eq!(LogLevel::Error.as_str(), "ERROR");
        assert_eq!(format!("{}", LogLevel::Info), "INFO");
        assert_eq!(format!("{}", LogLevel::Warn), "WARN");
        assert_eq!(format!("{}", LogLevel::Error), "ERROR");
    }

    #[test]
    fn rotated_path_appends_old_suffix() {
        let p = Path::new(r"C:\logs\ferris.log");
        assert_eq!(rotated_path(p), Path::new(r"C:\logs\ferris.log.old"));
    }

    #[test]
    fn timestamp_formatter_epoch_and_known_dates() {
        assert_eq!(format_timestamp_utc(UNIX_EPOCH), "1970-01-01 00:00:00.000");

        // 2024-02-29 12:34:56.789 UTC (leap day)
        let leap = UNIX_EPOCH + Duration::new(1_709_210_096, 789_000_000);
        assert_eq!(format_timestamp_utc(leap), "2024-02-29 12:34:56.789");

        // 2026-12-31 23:59:59.042 UTC
        let eoy = UNIX_EPOCH + Duration::new(1_798_761_599, 42_000_000);
        assert_eq!(format_timestamp_utc(eoy), "2026-12-31 23:59:59.042");
    }

    #[test]
    fn sanitize_and_format_entry_stay_single_line() {
        let dirty = "line1\r\nline2\nline3\rline4\0end";
        let clean = sanitize_line(dirty);
        assert_eq!(clean, r"line1\nline2\nline3\rline4end");
        assert!(!clean.contains('\n'));
        assert!(!clean.contains('\r'));
        assert!(!clean.contains('\0'));

        let entry = format_entry("2026-12-20 00:00:00.001", LogLevel::Warn, "a\nb");
        assert_eq!(entry, "[2026-12-20 00:00:00.001] [WARN] a\\nb\n");
    }

    #[test]
    fn append_creates_parent_dirs_and_writes_levels() {
        let tmp = TempDir::new("append");
        let nested = tmp.path().join("sub").join("dir");
        let logger = RotatingLogger::in_dir(&nested);

        assert_eq!(logger.path(), nested.join("ferris.log"));
        assert_eq!(logger.backup_path(), nested.join("ferris.log.old"));
        assert_eq!(logger.max_bytes(), DEFAULT_MAX_LOG_BYTES);

        logger.info("started").expect("log info");
        logger.warn("slow frame").expect("log warn");
        logger.error("boom\nstack").expect("log error");

        let content = fs::read_to_string(logger.path()).expect("read log");
        let lines: Vec<&str> = content.lines().collect();
        assert_eq!(lines.len(), 3);
        assert!(lines[0].contains("] [INFO] started"));
        assert!(lines[1].contains("] [WARN] slow frame"));
        assert!(lines[2].contains(r"] [ERROR] boom\nstack"));
    }

    #[test]
    fn rotates_when_exceeding_cap_and_overwrites_old() {
        let tmp = TempDir::new("rotate");
        let log_path = tmp.path().join(LOG_FILE_NAME);
        let logger = RotatingLogger::new(&log_path, 120);

        logger
            .info("first entry with some padding text")
            .expect("write 1");
        assert!(logger.path().exists());
        assert!(!logger.backup_path().exists());

        logger
            .warn("second entry that forces rotation away")
            .expect("write 2");
        assert!(logger.backup_path().exists());
        let old1 = fs::read_to_string(logger.backup_path()).expect("read old 1");
        let cur1 = fs::read_to_string(logger.path()).expect("read cur 1");
        assert!(old1.contains("first entry"));
        assert!(cur1.contains("second entry"));

        logger
            .error("third entry triggers second rotation cleanly")
            .expect("write 3");
        let old2 = fs::read_to_string(logger.backup_path()).expect("read old 2");
        let cur2 = fs::read_to_string(logger.path()).expect("read cur 2");
        assert!(old2.contains("second entry"));
        assert!(!old2.contains("first entry"));
        assert!(cur2.contains("third entry"));
    }

    #[test]
    fn manual_rotate_handles_missing_and_existing_file() {
        let tmp = TempDir::new("manual_rotate");
        let logger = RotatingLogger::in_dir(tmp.path());

        assert!(!logger.rotate().expect("rotate empty"));
        logger.info("hello").expect("write");
        assert!(logger.rotate().expect("rotate active"));
        assert!(!logger.path().exists());
        assert!(logger.backup_path().exists());
    }

    #[test]
    fn concurrent_appends_preserve_line_integrity() {
        let tmp = TempDir::new("concurrent");
        let logger = Arc::new(RotatingLogger::in_dir(tmp.path()));

        let mut handles = Vec::new();
        for t in 0..4 {
            let lg = Arc::clone(&logger);
            handles.push(thread::spawn(move || {
                for i in 0..25 {
                    lg.info(&format!("worker={t} seq={i}")).expect("thread log");
                }
            }));
        }
        for h in handles {
            h.join().expect("join");
        }

        let content = fs::read_to_string(logger.path()).expect("read log");
        let lines: Vec<&str> = content.lines().collect();
        assert_eq!(lines.len(), 100);
        for line in lines {
            assert!(line.starts_with('['));
            assert!(line.contains("] [INFO] worker="));
            assert!(line.contains(" seq="));
        }
    }
}
