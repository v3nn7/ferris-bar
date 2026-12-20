use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{Duration, Instant};

const TAR_EXE: &str = r"C:\Windows\System32\tar.exe";

const ORANGE: &str = "\x1b[38;5;208m";
const BOLD: &str = "\x1b[1m";
const DIM: &str = "\x1b[2m";
const GREEN: &str = "\x1b[32m";
const RED: &str = "\x1b[31m";
const RESET: &str = "\x1b[0m";

struct Palette {
    color: bool,
}

impl Palette {
    fn detect() -> Self {
        Self {
            color: env::var_os("NO_COLOR").is_none(),
        }
    }

    fn c<'a>(&self, code: &'a str) -> &'a str {
        if self.color {
            code
        } else {
            ""
        }
    }

    fn orange(&self, s: &str) -> String {
        format!("{}{}{}", self.c(ORANGE), s, self.c(RESET))
    }

    fn header(&self, s: &str) -> String {
        format!("{}{}{}{}", self.c(BOLD), self.c(ORANGE), s, self.c(RESET))
    }

    fn dim(&self, s: &str) -> String {
        format!("{}{}{}", self.c(DIM), s, self.c(RESET))
    }

    fn ok(&self, s: &str) -> String {
        format!("{}{}{}", self.c(GREEN), s, self.c(RESET))
    }

    fn err(&self, s: &str) -> String {
        format!("{}{}{}", self.c(RED), s, self.c(RESET))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Stats {
    files: u64,
    dirs: u64,
    bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ListEntry {
    is_dir: bool,
    size: u64,
    name: String,
}

fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut val = bytes as f64;
    let mut idx = 0;
    while val >= 1024.0 && idx < UNITS.len() - 1 {
        val /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        format!("{bytes} B")
    } else if val >= 100.0 {
        format!("{val:.0} {}", UNITS[idx])
    } else if val >= 10.0 {
        format!("{val:.1} {}", UNITS[idx])
    } else {
        format!("{val:.2} {}", UNITS[idx])
    }
}

fn format_elapsed(d: Duration) -> String {
    let ms = d.as_secs_f64() * 1000.0;
    if ms < 1000.0 {
        format!("{ms:.1} ms")
    } else {
        format!("{:.2} s", d.as_secs_f64())
    }
}

fn unique_path(path: &Path, preserve_ext: bool) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let parent = path.parent().unwrap_or_else(|| Path::new(""));
    let (stem, ext) = if preserve_ext {
        let s = path
            .file_stem()
            .map(|x| x.to_string_lossy().into_owned())
            .unwrap_or_else(|| "archive".to_string());
        let e = path
            .extension()
            .map(|x| format!(".{}", x.to_string_lossy()))
            .unwrap_or_default();
        (s, e)
    } else {
        let s = path
            .file_name()
            .map(|x| x.to_string_lossy().into_owned())
            .unwrap_or_else(|| "extracted".to_string());
        (s, String::new())
    };

    let mut i: u64 = 1;
    loop {
        let candidate = parent.join(format!("{stem} ({i}){ext}"));
        if !candidate.exists() {
            return candidate;
        }
        i += 1;
    }
}

fn default_extract_dest(zip_path: &Path) -> PathBuf {
    let parent = zip_path.parent().unwrap_or_else(|| Path::new("."));
    let stem = zip_path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "extracted".to_string());
    parent.join(stem)
}

fn default_pack_out(src_path: &Path) -> PathBuf {
    let parent = src_path.parent().unwrap_or_else(|| Path::new("."));
    let base = if src_path.is_dir() {
        src_path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "archive".to_string())
    } else {
        src_path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "archive".to_string())
    };
    parent.join(format!("{base}.zip"))
}

fn walk_stats(root: &Path) -> io::Result<Stats> {
    let mut stats = Stats::default();
    let meta = fs::symlink_metadata(root)?;
    if meta.is_file() {
        stats.files = 1;
        stats.bytes = meta.len();
        return Ok(stats);
    }
    if !meta.is_dir() {
        return Ok(stats);
    }

    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let path = entry.path();
            let ft = entry.file_type()?;
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                stats.dirs += 1;
                stack.push(path);
            } else if ft.is_file() {
                stats.files += 1;
                stats.bytes += entry.metadata()?.len();
            }
        }
    }
    Ok(stats)
}

fn parse_tar_list_line(line: &str) -> Option<ListEntry> {
    let line = line.trim_end_matches('\r');
    if line.is_empty() {
        return None;
    }
    // Typical bsdtar -tvf output:
    // -rw-rw-rw-  0 0      0        1234 Dec 19 21:00 path/with spaces.txt
    // drwxrwxrwx  0 0      0           0 Dec 19 21:00 path/to/dir/
    let is_dir = line.starts_with('d');
    let mut tokens = Vec::with_capacity(8);
    let mut bytes_seen = 0usize;
    let mut in_ws = true;
    for (idx, ch) in line.char_indices() {
        if ch.is_whitespace() {
            if !in_ws {
                tokens.push((bytes_seen, idx));
                in_ws = true;
                if tokens.len() == 8 {
                    break;
                }
            }
        } else if in_ws {
            bytes_seen = idx;
            in_ws = false;
        }
    }
    if !in_ws && tokens.len() < 8 {
        tokens.push((bytes_seen, line.len()));
    }
    if tokens.len() < 5 {
        return Some(ListEntry {
            is_dir: line.ends_with('/'),
            size: 0,
            name: line.to_string(),
        });
    }
    let size = line[tokens[4].0..tokens[4].1].parse::<u64>().unwrap_or(0);
    let name = if tokens.len() >= 8 {
        let start = tokens[7].1;
        line[start..].trim_start().to_string()
    } else {
        let last = tokens[tokens.len() - 1];
        line[last.0..].trim().to_string()
    };
    Some(ListEntry {
        is_dir: is_dir || name.ends_with('/'),
        size,
        name,
    })
}

fn run_tar(args: &[&std::ffi::OsStr]) -> io::Result<std::process::Output> {
    Command::new(TAR_EXE).args(args).output()
}

fn ensure_tar_exists() -> Result<(), String> {
    if Path::new(TAR_EXE).is_file() {
        Ok(())
    } else {
        Err(format!("missing required system binary: {TAR_EXE}"))
    }
}

fn absolute_clean(path: &Path) -> io::Result<PathBuf> {
    if path.is_absolute() {
        Ok(path.to_path_buf())
    } else {
        Ok(env::current_dir()?.join(path))
    }
}

fn cmd_extract(zip_arg: &Path, dest_arg: Option<&Path>, pal: &Palette) -> Result<(), String> {
    ensure_tar_exists()?;
    if !zip_arg.is_file() {
        return Err(format!("archive not found: {}", zip_arg.display()));
    }
    let zip_abs = absolute_clean(zip_arg).map_err(|e| format!("path error: {e}"))?;
    let zip_size = fs::metadata(&zip_abs).map(|m| m.len()).unwrap_or(0);

    let requested_dest = match dest_arg {
        Some(d) => absolute_clean(d).map_err(|e| format!("path error: {e}"))?,
        None => default_extract_dest(&zip_abs),
    };
    let dest = unique_path(&requested_dest, false);
    let renamed = dest != requested_dest;

    let start = Instant::now();
    fs::create_dir_all(&dest)
        .map_err(|e| format!("failed to create destination {}: {e}", dest.display()))?;

    let out = run_tar(&[
        "-xf".as_ref(),
        zip_abs.as_os_str(),
        "-C".as_ref(),
        dest.as_os_str(),
    ])
    .map_err(|e| format!("failed to execute tar.exe: {e}"))?;

    if !out.status.success() {
        let _ = fs::remove_dir(&dest);
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(format!(
            "extract failed (exit {:?}){}",
            out.status.code(),
            if stderr.is_empty() {
                String::new()
            } else {
                format!(": {stderr}")
            }
        ));
    }

    let stats = walk_stats(&dest).unwrap_or_default();
    let elapsed = start.elapsed();

    println!(
        "{} {} {}",
        pal.header("[ferris-zip]"),
        pal.ok("extracted"),
        zip_abs.file_name().unwrap_or_default().to_string_lossy()
    );
    if renamed {
        println!(
            "  {} {} {}",
            pal.dim("dest:"),
            dest.display(),
            pal.orange("(unique name, avoided overwrite)")
        );
    } else {
        println!("  {} {}", pal.dim("dest:"), dest.display());
    }
    println!(
        "  {} {} file(s), {} dir(s) | {} -> {} | {}",
        pal.dim("info:"),
        pal.orange(&stats.files.to_string()),
        stats.dirs,
        format_bytes(zip_size),
        pal.orange(&format_bytes(stats.bytes)),
        pal.orange(&format_elapsed(elapsed))
    );
    Ok(())
}

fn cmd_pack(src_arg: &Path, out_arg: Option<&Path>, pal: &Palette) -> Result<(), String> {
    ensure_tar_exists()?;
    if !src_arg.exists() {
        return Err(format!("source not found: {}", src_arg.display()));
    }
    let src_abs = absolute_clean(src_arg).map_err(|e| format!("path error: {e}"))?;
    let src_parent = src_abs
        .parent()
        .ok_or_else(|| format!("cannot determine parent directory of {}", src_abs.display()))?;
    let src_name = src_abs
        .file_name()
        .ok_or_else(|| format!("cannot determine name of {}", src_abs.display()))?;

    let requested_out = match out_arg {
        Some(o) => absolute_clean(o).map_err(|e| format!("path error: {e}"))?,
        None => default_pack_out(&src_abs),
    };
    let out_zip = unique_path(&requested_out, true);
    let renamed = out_zip != requested_out;

    if let Some(parent) = out_zip.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create output dir {}: {e}", parent.display()))?;
        }
    }

    let start = Instant::now();
    let src_stats = walk_stats(&src_abs).unwrap_or_default();

    let out = run_tar(&[
        "--format".as_ref(),
        "zip".as_ref(),
        "-cf".as_ref(),
        out_zip.as_os_str(),
        "-C".as_ref(),
        src_parent.as_os_str(),
        src_name,
    ])
    .map_err(|e| format!("failed to execute tar.exe: {e}"))?;

    if !out.status.success() {
        let _ = fs::remove_file(&out_zip);
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(format!(
            "pack failed (exit {:?}){}",
            out.status.code(),
            if stderr.is_empty() {
                String::new()
            } else {
                format!(": {stderr}")
            }
        ));
    }

    let zip_size = fs::metadata(&out_zip).map(|m| m.len()).unwrap_or(0);
    let elapsed = start.elapsed();
    let ratio = if src_stats.bytes > 0 {
        format!("{:.1}%", (zip_size as f64 / src_stats.bytes as f64) * 100.0)
    } else {
        "n/a".to_string()
    };

    println!(
        "{} {} {}",
        pal.header("[ferris-zip]"),
        pal.ok("packed"),
        src_name.to_string_lossy()
    );
    if renamed {
        println!(
            "  {} {} {}",
            pal.dim("out: "),
            out_zip.display(),
            pal.orange("(unique name, avoided overwrite)")
        );
    } else {
        println!("  {} {}", pal.dim("out: "), out_zip.display());
    }
    println!(
        "  {} {} file(s), {} dir(s) | {} -> {} ({}) | {}",
        pal.dim("info:"),
        pal.orange(&src_stats.files.to_string()),
        src_stats.dirs,
        format_bytes(src_stats.bytes),
        pal.orange(&format_bytes(zip_size)),
        ratio,
        pal.orange(&format_elapsed(elapsed))
    );
    Ok(())
}

fn cmd_list(zip_arg: &Path, pal: &Palette) -> Result<(), String> {
    ensure_tar_exists()?;
    if !zip_arg.is_file() {
        return Err(format!("archive not found: {}", zip_arg.display()));
    }
    let zip_abs = absolute_clean(zip_arg).map_err(|e| format!("path error: {e}"))?;
    let zip_size = fs::metadata(&zip_abs).map(|m| m.len()).unwrap_or(0);

    let start = Instant::now();
    let out = run_tar(&["-tvf".as_ref(), zip_abs.as_os_str()])
        .map_err(|e| format!("failed to execute tar.exe: {e}"))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(format!(
            "list failed (exit {:?}){}",
            out.status.code(),
            if stderr.is_empty() {
                String::new()
            } else {
                format!(": {stderr}")
            }
        ));
    }

    let stdout = String::from_utf8_lossy(&out.stdout);
    let mut files = 0u64;
    let mut dirs = 0u64;
    let mut total_bytes = 0u64;

    println!(
        "{} {}",
        pal.header("[ferris-zip]"),
        zip_abs.file_name().unwrap_or_default().to_string_lossy()
    );
    for line in stdout.lines() {
        if let Some(entry) = parse_tar_list_line(line) {
            if entry.is_dir {
                dirs += 1;
                println!("  {:>9}  {}", pal.dim("<DIR>"), pal.dim(&entry.name));
            } else {
                files += 1;
                total_bytes += entry.size;
                println!(
                    "  {:>9}  {}",
                    pal.orange(&format_bytes(entry.size)),
                    entry.name
                );
            }
        }
    }

    let elapsed = start.elapsed();
    println!(
        "  {} {} file(s), {} dir(s) | {} -> {} | {}",
        pal.dim("info:"),
        pal.orange(&files.to_string()),
        dirs,
        format_bytes(zip_size),
        pal.orange(&format_bytes(total_bytes)),
        pal.orange(&format_elapsed(elapsed))
    );
    Ok(())
}

fn print_usage(pal: &Palette) {
    println!(
        "{} {}",
        pal.header("ferris-zip"),
        pal.dim("fast native ZIP CLI (libarchive)")
    );
    println!();
    println!("{}", pal.orange("USAGE:"));
    println!("  ferris-zip extract <zip> [dest]");
    println!("  ferris-zip pack <src> [out.zip]");
    println!("  ferris-zip list <zip>");
}

fn run(args: &[String], pal: &Palette) -> Result<(), String> {
    let sub = args.first().map(String::as_str).unwrap_or("help");
    match sub {
        "extract" | "x" => {
            let zip = args
                .get(1)
                .ok_or_else(|| "missing <zip> argument for extract".to_string())?;
            let dest = args.get(2).map(Path::new);
            cmd_extract(Path::new(zip), dest, pal)
        }
        "pack" | "p" | "compress" => {
            let src = args
                .get(1)
                .ok_or_else(|| "missing <src> argument for pack".to_string())?;
            let out = args.get(2).map(Path::new);
            cmd_pack(Path::new(src), out, pal)
        }
        "list" | "l" | "ls" => {
            let zip = args
                .get(1)
                .ok_or_else(|| "missing <zip> argument for list".to_string())?;
            cmd_list(Path::new(zip), pal)
        }
        "-h" | "--help" | "help" => {
            print_usage(pal);
            Ok(())
        }
        other => Err(format!("unknown subcommand '{other}' (try --help)")),
    }
}

fn main() -> ExitCode {
    let pal = Palette::detect();
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        print_usage(&pal);
        return ExitCode::SUCCESS;
    }
    match run(&args, &pal) {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("{} {}", pal.err("[ferris-zip error]"), msg);
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(label: &str) -> PathBuf {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = env::temp_dir().join(format!(
            "ferris_zip_test_{label}_{}_{}",
            std::process::id(),
            id
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn format_bytes_units() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.00 KB");
        assert_eq!(format_bytes(15 * 1024), "15.0 KB");
        assert_eq!(format_bytes(250 * 1024 * 1024), "250 MB");
    }

    #[test]
    fn format_elapsed_scales() {
        assert_eq!(format_elapsed(Duration::from_millis(12)), "12.0 ms");
        assert_eq!(format_elapsed(Duration::from_millis(1500)), "1.50 s");
    }

    #[test]
    fn unique_path_avoids_overwrites() {
        let root = temp_dir("unique");
        let file = root.join("sample.zip");
        assert_eq!(unique_path(&file, true), file);
        fs::write(&file, b"a").unwrap();
        let next = unique_path(&file, true);
        assert_eq!(next, root.join("sample (1).zip"));
        fs::write(&next, b"b").unwrap();
        assert_eq!(unique_path(&file, true), root.join("sample (2).zip"));

        let dir = root.join("v1.0");
        fs::create_dir(&dir).unwrap();
        assert_eq!(unique_path(&dir, false), root.join("v1.0 (1)"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn parse_bsdtar_verbose_lines() {
        let f = parse_tar_list_line(
            "-rw-rw-rw-  0 0      0        1234 Dec 19 21:00 folder/my file.txt",
        )
        .unwrap();
        assert!(!f.is_dir);
        assert_eq!(f.size, 1234);
        assert_eq!(f.name, "folder/my file.txt");

        let d = parse_tar_list_line(
            "drwxrwxrwx  0 0      0           0 Dec 19 21:00 folder/",
        )
        .unwrap();
        assert!(d.is_dir);
        assert_eq!(d.size, 0);
        assert_eq!(d.name, "folder/");
    }

    #[test]
    fn roundtrip_pack_list_extract_and_no_overwrite() {
        let root = temp_dir("roundtrip");
        let src = root.join("payload");
        let nested = src.join("sub");
        fs::create_dir_all(&nested).unwrap();
        fs::write(src.join("hello.txt"), b"hello ferris!").unwrap();
        fs::write(nested.join("data.bin"), vec![42u8; 4096]).unwrap();

        let pal = Palette { color: false };
        let zip_path = root.join("out.zip");

        // Pack
        cmd_pack(&src, Some(&zip_path), &pal).expect("pack failed");
        assert!(zip_path.is_file());

        // Pack again to same path must create out (1).zip without overwriting out.zip
        let orig_bytes = fs::read(&zip_path).unwrap();
        cmd_pack(&src, Some(&zip_path), &pal).expect("second pack failed");
        let zip_copy = root.join("out (1).zip");
        assert!(zip_copy.is_file());
        assert_eq!(fs::read(&zip_path).unwrap(), orig_bytes);

        // List
        cmd_list(&zip_path, &pal).expect("list failed");

        // Extract
        let dest = root.join("extracted");
        cmd_extract(&zip_path, Some(&dest), &pal).expect("extract failed");
        assert_eq!(
            fs::read(dest.join("payload").join("hello.txt")).unwrap(),
            b"hello ferris!"
        );
        assert_eq!(
            fs::read(dest.join("payload").join("sub").join("data.bin")).unwrap(),
            vec![42u8; 4096]
        );

        // Extract again to same dest must create extracted (1) without overwriting
        fs::write(dest.join("sentinel.txt"), b"keep-me").unwrap();
        cmd_extract(&zip_path, Some(&dest), &pal).expect("second extract failed");
        let dest_copy = root.join("extracted (1)");
        assert!(dest_copy.is_dir());
        assert_eq!(
            fs::read(dest.join("sentinel.txt")).unwrap(),
            b"keep-me"
        );
        assert_eq!(
            fs::read(dest_copy.join("payload").join("hello.txt")).unwrap(),
            b"hello ferris!"
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn pack_and_extract_single_file() {
        let root = temp_dir("single");
        let file = root.join("note.txt");
        fs::write(&file, b"rust std only").unwrap();

        let pal = Palette { color: false };
        cmd_pack(&file, None, &pal).expect("single-file pack failed");
        let zip_path = root.join("note.zip");
        assert!(zip_path.is_file());

        cmd_extract(&zip_path, None, &pal).expect("single-file extract failed");
        let dest = root.join("note");
        assert_eq!(fs::read(dest.join("note.txt")).unwrap(), b"rust std only");

        let _ = fs::remove_dir_all(&root);
    }
}
