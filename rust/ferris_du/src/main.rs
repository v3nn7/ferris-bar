use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Instant;

const DEFAULT_TOP: usize = 12;
const BAR_WIDTH: usize = 24;

#[cfg(windows)]
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;

#[derive(Debug, PartialEq, Eq)]
struct Config {
    path: PathBuf,
    top: usize,
    json: bool,
}

#[derive(Debug, Clone)]
struct EntryStats {
    name: String,
    is_dir: bool,
    bytes: u64,
    files: u64,
    dirs: u64,
    skipped: u64,
}

#[derive(Debug)]
struct ScanResult {
    root: PathBuf,
    entries: Vec<EntryStats>,
    total_bytes: u64,
    total_files: u64,
    total_dirs: u64,
    skipped: u64,
    elapsed_ms: f64,
}

fn parse_args<I>(args: I) -> Result<Option<Config>, String>
where
    I: IntoIterator<Item = String>,
{
    let mut path: Option<PathBuf> = None;
    let mut top = DEFAULT_TOP;
    let mut json = false;
    let mut iter = args.into_iter();

    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-h" | "--help" => return Ok(None),
            "--json" => json = true,
            "--top" => {
                let val = iter
                    .next()
                    .ok_or_else(|| "Missing value for --top".to_string())?;
                top = val
                    .parse::<usize>()
                    .map_err(|_| format!("Invalid value for --top: {val}"))?;
            }
            s if s.starts_with("--top=") => {
                let val = &s["--top=".len()..];
                top = val
                    .parse::<usize>()
                    .map_err(|_| format!("Invalid value for --top: {val}"))?;
            }
            s if s.starts_with('-') && s != "-" => {
                return Err(format!("Unknown option: {s}"));
            }
            other => {
                if path.is_some() {
                    return Err(format!("Unexpected extra argument: {other}"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }

    Ok(Some(Config {
        path: path.unwrap_or_else(|| PathBuf::from(".")),
        top,
        json,
    }))
}

#[inline]
fn is_reparse_or_symlink(meta: &fs::Metadata) -> bool {
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    false
}

fn walk_dir(root: &Path) -> (u64, u64, u64, u64) {
    let mut bytes = 0u64;
    let mut files = 0u64;
    let mut dirs = 0u64;
    let mut skipped = 0u64;
    let mut stack = vec![root.to_path_buf()];

    while let Some(dir) = stack.pop() {
        let rd = match fs::read_dir(&dir) {
            Ok(rd) => rd,
            Err(_) => {
                skipped += 1;
                continue;
            }
        };

        for item in rd {
            let entry = match item {
                Ok(e) => e,
                Err(_) => {
                    skipped += 1;
                    continue;
                }
            };

            let meta = match entry.metadata() {
                Ok(m) => m,
                Err(_) => {
                    skipped += 1;
                    continue;
                }
            };

            if is_reparse_or_symlink(&meta) {
                skipped += 1;
                continue;
            }

            if meta.is_dir() {
                dirs += 1;
                stack.push(entry.path());
            } else if meta.is_file() {
                files += 1;
                bytes = bytes.saturating_add(meta.len());
            }
        }
    }

    (bytes, files, dirs, skipped)
}

fn scan_path(root: &Path) -> Result<ScanResult, String> {
    let start = Instant::now();
    let root_meta =
        fs::symlink_metadata(root).map_err(|e| format!("Cannot access {}: {e}", root.display()))?;

    let mut entries = Vec::new();
    let mut skipped = 0u64;

    if !root_meta.is_dir() {
        let name = root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| root.display().to_string());
        let bytes = root_meta.len();
        return Ok(ScanResult {
            root: root.to_path_buf(),
            entries: vec![EntryStats {
                name,
                is_dir: false,
                bytes,
                files: 1,
                dirs: 0,
                skipped: 0,
            }],
            total_bytes: bytes,
            total_files: 1,
            total_dirs: 0,
            skipped: 0,
            elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
        });
    }

    let mut top_items: Vec<(String, PathBuf, bool, u64)> = Vec::new();
    let rd = fs::read_dir(root).map_err(|e| format!("Cannot read {}: {e}", root.display()))?;

    for item in rd {
        let entry = match item {
            Ok(e) => e,
            Err(_) => {
                skipped += 1;
                continue;
            }
        };
        let meta = match entry.metadata() {
            Ok(m) => m,
            Err(_) => {
                skipped += 1;
                continue;
            }
        };
        if is_reparse_or_symlink(&meta) {
            skipped += 1;
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if meta.is_dir() {
            top_items.push((name, entry.path(), true, 0));
        } else if meta.is_file() {
            top_items.push((name, entry.path(), false, meta.len()));
        }
    }

    let workers = thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .min(top_items.len().max(1));

    let next_idx = AtomicUsize::new(0);
    let results: Vec<EntryStats> = thread::scope(|scope| {
        let mut handles = Vec::with_capacity(workers);
        for _ in 0..workers {
            let items = &top_items;
            let idx_ref = &next_idx;
            handles.push(scope.spawn(move || {
                let mut local = Vec::new();
                loop {
                    let i = idx_ref.fetch_add(1, Ordering::Relaxed);
                    if i >= items.len() {
                        break;
                    }
                    let (ref name, ref path, is_dir, file_bytes) = items[i];
                    if is_dir {
                        let (bytes, files, dirs, item_skipped) = walk_dir(path);
                        local.push(EntryStats {
                            name: name.clone(),
                            is_dir: true,
                            bytes,
                            files,
                            dirs: dirs + 1,
                            skipped: item_skipped,
                        });
                    } else {
                        local.push(EntryStats {
                            name: name.clone(),
                            is_dir: false,
                            bytes: file_bytes,
                            files: 1,
                            dirs: 0,
                            skipped: 0,
                        });
                    }
                }
                local
            }));
        }

        let mut merged = Vec::with_capacity(top_items.len());
        for handle in handles {
            if let Ok(mut chunk) = handle.join() {
                merged.append(&mut chunk);
            }
        }
        merged
    });

    entries.extend(results);
    entries.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));

    let mut total_bytes = 0u64;
    let mut total_files = 0u64;
    let mut total_dirs = 0u64;
    for e in &entries {
        total_bytes = total_bytes.saturating_add(e.bytes);
        total_files = total_files.saturating_add(e.files);
        total_dirs = total_dirs.saturating_add(e.dirs);
        skipped = skipped.saturating_add(e.skipped);
    }

    Ok(ScanResult {
        root: root.to_path_buf(),
        entries,
        total_bytes,
        total_files,
        total_dirs,
        skipped,
        elapsed_ms: start.elapsed().as_secs_f64() * 1000.0,
    })
}

fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut val = bytes as f64;
    let mut unit = 0;
    while val >= 1024.0 && unit < UNITS.len() - 1 {
        val /= 1024.0;
        unit += 1;
    }
    if val >= 100.0 {
        format!("{val:.0} {}", UNITS[unit])
    } else if val >= 10.0 {
        format!("{val:.1} {}", UNITS[unit])
    } else {
        format!("{val:.2} {}", UNITS[unit])
    }
}

fn format_count(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    let bytes = s.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(b as char);
    }
    out
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn print_json(res: &ScanResult, top: usize) {
    let limit = res.entries.len().min(top);
    println!("{{");
    println!("  \"root\": \"{}\",", json_escape(&res.root.display().to_string()));
    println!("  \"total_bytes\": {},", res.total_bytes);
    println!("  \"total_files\": {},", res.total_files);
    println!("  \"total_dirs\": {},", res.total_dirs);
    println!("  \"skipped\": {},", res.skipped);
    println!("  \"elapsed_ms\": {:.2},", res.elapsed_ms);
    println!("  \"entries\": [");
    for (i, e) in res.entries.iter().take(limit).enumerate() {
        let pct = if res.total_bytes > 0 {
            (e.bytes as f64 / res.total_bytes as f64) * 100.0
        } else {
            0.0
        };
        let kind = if e.is_dir { "dir" } else { "file" };
        let comma = if i + 1 < limit { "," } else { "" };
        println!(
            "    {{\"name\": \"{}\", \"kind\": \"{kind}\", \"bytes\": {}, \"files\": {}, \"percent\": {pct:.2}}}{comma}",
            json_escape(&e.name),
            e.bytes,
            e.files
        );
    }
    println!("  ]");
    println!("}}");
}

fn print_chart(res: &ScanResult, top: usize) {
    let use_color = env::var_os("NO_COLOR").map(|v| v.is_empty()).unwrap_or(true);
    let (rust, rust_bold, dim, reset) = if use_color {
        ("\x1b[38;5;208m", "\x1b[1;38;5;208m", "\x1b[90m", "\x1b[0m")
    } else {
        ("", "", "", "")
    };

    println!(
        "{rust_bold}ferris-du{reset} {dim}│{reset} {}",
        res.root.display()
    );
    println!("{dim}{}{reset}", "─".repeat(72));

    let shown = res.entries.len().min(top);
    let max_bytes = res.entries.first().map(|e| e.bytes).unwrap_or(0).max(1);

    for e in res.entries.iter().take(shown) {
        let ratio = e.bytes as f64 / max_bytes as f64;
        let filled = (ratio * BAR_WIDTH as f64).round() as usize;
        let filled = filled.min(BAR_WIDTH);
        let empty = BAR_WIDTH - filled;
        let pct = if res.total_bytes > 0 {
            (e.bytes as f64 / res.total_bytes as f64) * 100.0
        } else {
            0.0
        };
        let kind = if e.is_dir { "d" } else { "f" };
        let suffix = if e.is_dir { "/" } else { "" };
        let bar_fill = "█".repeat(filled);
        let bar_empty = "░".repeat(empty);

        println!(
            "{dim}{kind}{reset} {rust}{bar_fill}{dim}{bar_empty}{reset} {:>9} {dim}{pct:>5.1}%{reset}  {:>7}  {}{suffix}",
            format_bytes(e.bytes),
            format_count(e.files),
            e.name
        );
    }

    if res.entries.len() > shown {
        let rest_count = res.entries.len() - shown;
        let rest_bytes: u64 = res.entries[shown..].iter().map(|e| e.bytes).sum();
        println!(
            "{dim}... +{rest_count} more ({}) not shown{reset}",
            format_bytes(rest_bytes)
        );
    }

    println!("{dim}{}{reset}", "─".repeat(72));
    if res.skipped > 0 {
        println!(
            "Total: {rust_bold}{}{reset}  Files: {}  Dirs: {}  Skipped: {}  Elapsed: {:.2} ms",
            format_bytes(res.total_bytes),
            format_count(res.total_files),
            format_count(res.total_dirs),
            format_count(res.skipped),
            res.elapsed_ms
        );
    } else {
        println!(
            "Total: {rust_bold}{}{reset}  Files: {}  Dirs: {}  Elapsed: {:.2} ms",
            format_bytes(res.total_bytes),
            format_count(res.total_files),
            format_count(res.total_dirs),
            res.elapsed_ms
        );
    }
}

fn main() {
    let config = match parse_args(env::args().skip(1)) {
        Ok(Some(c)) => c,
        Ok(None) => {
            println!("Usage: ferris-du [path] [--top N] [--json]");
            return;
        }
        Err(msg) => {
            eprintln!("error: {msg}");
            eprintln!("Usage: ferris-du [path] [--top N] [--json]");
            std::process::exit(2);
        }
    };

    let result = match scan_path(&config.path) {
        Ok(r) => r,
        Err(msg) => {
            eprintln!("error: {msg}");
            std::process::exit(1);
        }
    };

    if config.json {
        print_json(&result, config.top);
    } else {
        print_chart(&result, config.top);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn test_format_bytes() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.00 KB");
        assert_eq!(format_bytes(15 * 1024 * 1024), "15.0 MB");
        assert_eq!(format_bytes(250 * 1024 * 1024), "250 MB");
    }

    #[test]
    fn test_json_escape() {
        assert_eq!(json_escape("a\"b\\c\nd"), "a\\\"b\\\\c\\nd");
    }

    #[test]
    fn test_parse_args() {
        let cfg = parse_args(Vec::<String>::new()).unwrap().unwrap();
        assert_eq!(cfg.path, PathBuf::from("."));
        assert_eq!(cfg.top, DEFAULT_TOP);
        assert!(!cfg.json);

        let cfg = parse_args(vec![
            "C:\\tmp".to_string(),
            "--top".to_string(),
            "5".to_string(),
            "--json".to_string(),
        ])
        .unwrap()
        .unwrap();
        assert_eq!(cfg.path, PathBuf::from("C:\\tmp"));
        assert_eq!(cfg.top, 5);
        assert!(cfg.json);

        let cfg = parse_args(vec!["--top=3".to_string()]).unwrap().unwrap();
        assert_eq!(cfg.top, 3);

        assert!(parse_args(vec!["--bogus".to_string()]).is_err());
        assert!(parse_args(vec!["--top".to_string(), "abc".to_string()]).is_err());
    }

    #[test]
    fn test_scan_temp_dir() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = env::temp_dir().join(format!("ferris_du_test_{unique}"));
        let sub_a = root.join("alpha");
        let sub_b = root.join("beta");
        fs::create_dir_all(&sub_a).unwrap();
        fs::create_dir_all(&sub_b).unwrap();
        fs::write(sub_a.join("one.bin"), vec![0u8; 1000]).unwrap();
        fs::write(sub_b.join("two.bin"), vec![0u8; 250]).unwrap();
        fs::write(root.join("root.txt"), vec![0u8; 50]).unwrap();

        let res = scan_path(&root).unwrap();
        assert_eq!(res.total_bytes, 1300);
        assert_eq!(res.total_files, 3);
        assert_eq!(res.total_dirs, 2);
        assert_eq!(res.entries[0].name, "alpha");
        assert_eq!(res.entries[0].bytes, 1000);
        assert_eq!(res.entries[1].name, "beta");
        assert_eq!(res.entries[2].name, "root.txt");

        let _ = fs::remove_dir_all(&root);
    }
}
