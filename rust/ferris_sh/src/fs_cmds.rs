use std::collections::VecDeque;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::color;
use crate::exec::ShellState;

/// Attempt to execute a native Rust filesystem command.
/// Returns `Some(exit_code)` if `argv[0]` matches a supported command,
/// or `None` if it should be handled elsewhere.
pub fn try_run(state: &mut ShellState, argv: &[String]) -> Option<i32> {
    let cmd = argv.first()?.as_str();
    let args = &argv[1..];
    let code = match cmd {
        "ls" => cmd_ls(&state.cwd, args, false),
        "dir" => cmd_ls(&state.cwd, args, true),
        "cat" => cmd_cat(&state.cwd, args),
        "mkdir" => cmd_mkdir(&state.cwd, args),
        "rm" => cmd_rm(&state.cwd, args),
        "cp" => cmd_cp(&state.cwd, args),
        "mv" => cmd_mv(&state.cwd, args),
        "touch" => cmd_touch(&state.cwd, args),
        "head" => cmd_head(&state.cwd, args),
        "tail" => cmd_tail(&state.cwd, args),
        "wc" => cmd_wc(&state.cwd, args),
        "stat" => cmd_stat(&state.cwd, args),
        _ => return None,
    };
    Some(code)
}

fn resolve_path(cwd: &Path, raw: &str) -> PathBuf {
    let p = Path::new(raw);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        cwd.join(p)
    }
}

fn format_size(bytes: u64, human: bool) -> String {
    if !human {
        return bytes.to_string();
    }
    const UNITS: [&str; 5] = ["B", "K", "M", "G", "T"];
    let mut size = bytes as f64;
    let mut idx = 0;
    while size >= 1024.0 && idx < UNITS.len() - 1 {
        size /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        format!("{bytes}B")
    } else {
        format!("{size:.1}{}", UNITS[idx])
    }
}

/// Convert `SystemTime` to UTC `YYYY-MM-DD HH:MM` using pure std arithmetic.
fn format_time(time: io::Result<SystemTime>) -> String {
    let Ok(t) = time else {
        return "---- -- -- --:--".to_string();
    };
    let secs = match t.duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(_) => return "1970-01-01 00:00".to_string(),
    };
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let hour = rem / 3_600;
    let min = (rem % 3_600) / 60;

    // Howard Hinnant's civil_from_days algorithm.
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };

    format!("{y:04}-{m:02}-{d:02} {hour:02}:{min:02}")
}

fn colorize_name(name: &str, is_dir: bool) -> String {
    if is_dir {
        color::rust(&format!("{name}/"))
    } else {
        name.to_string()
    }
}

fn cmd_ls(cwd: &Path, args: &[String], is_dir_alias: bool) -> i32 {
    let mut show_all = false;
    let mut long = is_dir_alias;
    let mut human = false;
    let mut one_per_line = false;
    let mut targets: Vec<String> = Vec::new();
    let mut end_opts = false;

    for arg in args {
        if !end_opts && arg == "--" {
            end_opts = true;
            continue;
        }
        if !end_opts && arg.starts_with('-') && arg.len() > 1 {
            if arg.starts_with("--") {
                match arg.as_str() {
                    "--all" => show_all = true,
                    "--long" => long = true,
                    "--human-readable" => human = true,
                    _ => {
                        eprintln!("ls: unknown option '{arg}'");
                        return 1;
                    }
                }
            } else {
                for ch in arg[1..].chars() {
                    match ch {
                        'a' | 'A' => show_all = true,
                        'l' => long = true,
                        'h' => human = true,
                        '1' => one_per_line = true,
                        _ => {
                            eprintln!("ls: unknown option '-{ch}'");
                            return 1;
                        }
                    }
                }
            }
        } else {
            targets.push(arg.clone());
        }
    }

    if targets.is_empty() {
        targets.push(".".to_string());
    }

    let mut stdout = io::stdout().lock();
    let mut exit_code = 0;
    let multi = targets.len() > 1;

    for (idx, target) in targets.iter().enumerate() {
        let path = resolve_path(cwd, target);
        let meta = match fs::metadata(&path) {
            Ok(m) => m,
            Err(e) => {
                eprintln!("ls: cannot access '{target}': {e}");
                exit_code = 1;
                continue;
            }
        };

        if !meta.is_dir() {
            if long {
                let sz = format_size(meta.len(), human);
                let mt = format_time(meta.modified());
                let _ = writeln!(stdout, "f  {:>10}  {}  {}", sz, color::dim(&mt), target);
            } else {
                let _ = writeln!(stdout, "{target}");
            }
            continue;
        }

        if multi {
            if idx > 0 {
                let _ = writeln!(stdout);
            }
            let _ = writeln!(stdout, "{}:", target);
        }

        let entries = match fs::read_dir(&path) {
            Ok(e) => e,
            Err(e) => {
                eprintln!("ls: cannot open directory '{target}': {e}");
                exit_code = 1;
                continue;
            }
        };

        let mut items: Vec<(String, bool, Option<fs::Metadata>)> = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !show_all && name.starts_with('.') {
                continue;
            }
            let meta = entry.metadata().ok();
            let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
            items.push((name, is_dir, meta));
        }

        items.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| a.0.to_ascii_lowercase().cmp(&b.0.to_ascii_lowercase()))
        });

        for (name, is_dir, meta) in items {
            let display = colorize_name(&name, is_dir);
            if long {
                let (kind, sz, mt) = if let Some(m) = meta {
                    let k = if m.is_dir() { "d" } else { "-" };
                    let s = if m.is_dir() {
                        "<DIR>".to_string()
                    } else {
                        format_size(m.len(), human)
                    };
                    (k, s, format_time(m.modified()))
                } else {
                    ("?", "?".to_string(), "---- -- -- --:--".to_string())
                };
                let _ = writeln!(
                    stdout,
                    "{}  {:>10}  {}  {}",
                    if is_dir { color::rust(kind) } else { kind.to_string() },
                    sz,
                    color::dim(&mt),
                    display
                );
            } else if one_per_line {
                let _ = writeln!(stdout, "{display}");
            } else {
                let _ = write!(stdout, "{display}  ");
            }
        }
        if !long && !one_per_line {
            let _ = writeln!(stdout);
        }
    }

    let _ = stdout.flush();
    exit_code
}

fn cmd_cat(cwd: &Path, args: &[String]) -> i32 {
    let mut number_lines = false;
    let mut files: Vec<String> = Vec::new();
    let mut end_opts = false;

    for arg in args {
        if !end_opts && arg == "--" {
            end_opts = true;
        } else if !end_opts && (arg == "-n" || arg == "--number") {
            number_lines = true;
        } else {
            files.push(arg.clone());
        }
    }

    let mut stdout = io::stdout().lock();
    if files.is_empty() {
        let stdin = io::stdin().lock();
        if number_lines {
            let mut lineno = 1usize;
            for line in stdin.lines() {
                match line {
                    Ok(l) => {
                        let _ = writeln!(stdout, "{:>6}\t{}", lineno, l);
                        lineno += 1;
                    }
                    Err(e) => {
                        eprintln!("cat: stdin: {e}");
                        return 1;
                    }
                }
            }
        } else if let Err(e) = io::copy(&mut io::stdin().lock(), &mut stdout) {
            eprintln!("cat: stdin: {e}");
            return 1;
        }
        let _ = stdout.flush();
        return 0;
    }

    let mut exit_code = 0;
    let mut lineno = 1usize;
    for f in &files {
        let path = resolve_path(cwd, f);
        let file = match File::open(&path) {
            Ok(file) => file,
            Err(e) => {
                eprintln!("cat: {f}: {e}");
                exit_code = 1;
                continue;
            }
        };
        if number_lines {
            for line in BufReader::new(file).lines() {
                match line {
                    Ok(l) => {
                        let _ = writeln!(stdout, "{:>6}\t{}", lineno, l);
                        lineno += 1;
                    }
                    Err(e) => {
                        eprintln!("cat: {f}: {e}");
                        exit_code = 1;
                        break;
                    }
                }
            }
        } else {
            let mut reader = BufReader::new(file);
            if let Err(e) = io::copy(&mut reader, &mut stdout) {
                eprintln!("cat: {f}: {e}");
                exit_code = 1;
            }
        }
    }
    let _ = stdout.flush();
    exit_code
}

fn cmd_mkdir(cwd: &Path, args: &[String]) -> i32 {
    let mut parents = false;
    let mut dirs: Vec<String> = Vec::new();
    let mut end_opts = false;

    for arg in args {
        if !end_opts && arg == "--" {
            end_opts = true;
        } else if !end_opts && (arg == "-p" || arg == "--parents") {
            parents = true;
        } else {
            dirs.push(arg.clone());
        }
    }

    if dirs.is_empty() {
        eprintln!("mkdir: missing operand");
        return 1;
    }

    let mut exit_code = 0;
    for d in &dirs {
        let path = resolve_path(cwd, d);
        let res = if parents {
            fs::create_dir_all(&path)
        } else {
            fs::create_dir(&path)
        };
        if let Err(e) = res {
            eprintln!("mkdir: cannot create directory '{d}': {e}");
            exit_code = 1;
        }
    }
    exit_code
}

fn is_dangerous_root(path: &Path) -> bool {
    path.parent().is_none()
}

fn cmd_rm(cwd: &Path, args: &[String]) -> i32 {
    let mut recursive = false;
    let mut force = false;
    let mut targets: Vec<String> = Vec::new();
    let mut end_opts = false;

    for arg in args {
        if !end_opts && arg == "--" {
            end_opts = true;
            continue;
        }
        if !end_opts && arg.starts_with('-') && arg.len() > 1 {
            if arg.starts_with("--") {
                match arg.as_str() {
                    "--recursive" => recursive = true,
                    "--force" => force = true,
                    _ => {
                        eprintln!("rm: unknown option '{arg}'");
                        return 1;
                    }
                }
            } else {
                for ch in arg[1..].chars() {
                    match ch {
                        'r' | 'R' => recursive = true,
                        'f' => force = true,
                        _ => {
                            eprintln!("rm: unknown option '-{ch}'");
                            return 1;
                        }
                    }
                }
            }
        } else {
            targets.push(arg.clone());
        }
    }

    if targets.is_empty() {
        if force {
            return 0;
        }
        eprintln!("rm: missing operand");
        return 1;
    }

    let mut exit_code = 0;
    for t in &targets {
        let path = resolve_path(cwd, t);
        if is_dangerous_root(&path) {
            eprintln!("rm: refusing to remove root path '{t}'");
            exit_code = 1;
            continue;
        }
        let meta = match fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(e) => {
                if force && e.kind() == io::ErrorKind::NotFound {
                    continue;
                }
                eprintln!("rm: cannot remove '{t}': {e}");
                exit_code = 1;
                continue;
            }
        };

        let res = if meta.is_dir() && !meta.file_type().is_symlink() {
            if !recursive {
                eprintln!("rm: cannot remove '{t}': is a directory (use -r)");
                exit_code = 1;
                continue;
            }
            fs::remove_dir_all(&path)
        } else {
            fs::remove_file(&path)
        };

        if let Err(e) = res {
            eprintln!("rm: cannot remove '{t}': {e}");
            exit_code = 1;
        }
    }
    exit_code
}

fn copy_dir_all(src: &Path, dst: &Path) -> io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let dst_path = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_all(&entry.path(), &dst_path)?;
        } else {
            fs::copy(entry.path(), &dst_path)?;
        }
    }
    Ok(())
}

fn cmd_cp(cwd: &Path, args: &[String]) -> i32 {
    let mut recursive = false;
    let mut operands: Vec<String> = Vec::new();
    let mut end_opts = false;

    for arg in args {
        if !end_opts && arg == "--" {
            end_opts = true;
            continue;
        }
        if !end_opts && arg.starts_with('-') && arg.len() > 1 {
            if arg.starts_with("--") {
                match arg.as_str() {
                    "--recursive" => recursive = true,
                    _ => {
                        eprintln!("cp: unknown option '{arg}'");
                        return 1;
                    }
                }
            } else {
                for ch in arg[1..].chars() {
                    match ch {
                        'r' | 'R' => recursive = true,
                        _ => {
                            eprintln!("cp: unknown option '-{ch}'");
                            return 1;
                        }
                    }
                }
            }
        } else {
            operands.push(arg.clone());
        }
    }

    if operands.len() < 2 {
        eprintln!("cp: missing file operand");
        return 1;
    }

    let dst_raw = operands.pop().unwrap();
    let dst_base = resolve_path(cwd, &dst_raw);
    let dst_is_dir = dst_base.is_dir();

    if operands.len() > 1 && !dst_is_dir {
        eprintln!("cp: target '{dst_raw}' is not a directory");
        return 1;
    }

    let mut exit_code = 0;
    for src_raw in &operands {
        let src = resolve_path(cwd, src_raw);
        let meta = match fs::metadata(&src) {
            Ok(m) => m,
            Err(e) => {
                eprintln!("cp: cannot stat '{src_raw}': {e}");
                exit_code = 1;
                continue;
            }
        };

        let dst = if dst_is_dir {
            match src.file_name() {
                Some(name) => dst_base.join(name),
                None => {
                    eprintln!("cp: invalid source '{src_raw}'");
                    exit_code = 1;
                    continue;
                }
            }
        } else {
            dst_base.clone()
        };

        let res = if meta.is_dir() {
            if !recursive {
                eprintln!("cp: -r not specified; omitting directory '{src_raw}'");
                exit_code = 1;
                continue;
            }
            copy_dir_all(&src, &dst)
        } else {
            fs::copy(&src, &dst).map(|_| ())
        };

        if let Err(e) = res {
            eprintln!("cp: cannot copy '{src_raw}' to '{}': {e}", dst.display());
            exit_code = 1;
        }
    }
    exit_code
}

fn cmd_mv(cwd: &Path, args: &[String]) -> i32 {
    let mut operands: Vec<String> = Vec::new();
    let mut end_opts = false;

    for arg in args {
        if !end_opts && arg == "--" {
            end_opts = true;
        } else {
            operands.push(arg.clone());
        }
    }

    if operands.len() < 2 {
        eprintln!("mv: missing file operand");
        return 1;
    }

    let dst_raw = operands.pop().unwrap();
    let dst_base = resolve_path(cwd, &dst_raw);
    let dst_is_dir = dst_base.is_dir();

    if operands.len() > 1 && !dst_is_dir {
        eprintln!("mv: target '{dst_raw}' is not a directory");
        return 1;
    }

    let mut exit_code = 0;
    for src_raw in &operands {
        let src = resolve_path(cwd, src_raw);
        let dst = if dst_is_dir {
            match src.file_name() {
                Some(name) => dst_base.join(name),
                None => {
                    eprintln!("mv: invalid source '{src_raw}'");
                    exit_code = 1;
                    continue;
                }
            }
        } else {
            dst_base.clone()
        };

        if fs::rename(&src, &dst).is_err() {
            // Fallback for cross-volume moves.
            let res = if src.is_dir() {
                copy_dir_all(&src, &dst).and_then(|_| fs::remove_dir_all(&src))
            } else {
                fs::copy(&src, &dst).and_then(|_| fs::remove_file(&src))
            };
            if let Err(e) = res {
                eprintln!("mv: cannot move '{src_raw}' to '{}': {e}", dst.display());
                exit_code = 1;
            }
        }
    }
    exit_code
}

fn cmd_touch(cwd: &Path, args: &[String]) -> i32 {
    if args.is_empty() {
        eprintln!("touch: missing file operand");
        return 1;
    }

    let mut exit_code = 0;
    for f in args {
        let path = resolve_path(cwd, f);
        if let Err(e) = OpenOptions::new().create(true).append(true).open(&path) {
            eprintln!("touch: cannot touch '{f}': {e}");
            exit_code = 1;
        }
    }
    exit_code
}

fn parse_line_count_args(cmd: &str, args: &[String]) -> Result<(usize, Vec<String>), i32> {
    let mut count: usize = 10;
    let mut files: Vec<String> = Vec::new();
    let mut i = 0;
    let mut end_opts = false;

    while i < args.len() {
        let arg = &args[i];
        if !end_opts && arg == "--" {
            end_opts = true;
            i += 1;
            continue;
        }
        if !end_opts && arg == "-n" {
            i += 1;
            if i >= args.len() {
                eprintln!("{cmd}: option requires an argument -- 'n'");
                return Err(1);
            }
            match args[i].parse::<usize>() {
                Ok(n) => count = n,
                Err(_) => {
                    eprintln!("{cmd}: invalid number of lines: '{}'", args[i]);
                    return Err(1);
                }
            }
        } else if !end_opts && arg.starts_with("-n") && arg.len() > 2 {
            match arg[2..].parse::<usize>() {
                Ok(n) => count = n,
                Err(_) => {
                    eprintln!("{cmd}: invalid number of lines: '{}'", &arg[2..]);
                    return Err(1);
                }
            }
        } else if !end_opts
            && arg.starts_with('-')
            && arg.len() > 1
            && arg[1..].chars().all(|c| c.is_ascii_digit())
        {
            match arg[1..].parse::<usize>() {
                Ok(n) => count = n,
                Err(_) => {
                    eprintln!("{cmd}: invalid number of lines: '{}'", &arg[1..]);
                    return Err(1);
                }
            }
        } else {
            files.push(arg.clone());
        }
        i += 1;
    }

    Ok((count, files))
}

fn write_head<R: BufRead, W: Write>(reader: R, n: usize, out: &mut W) -> io::Result<()> {
    for (idx, line) in reader.lines().enumerate() {
        if idx >= n {
            break;
        }
        writeln!(out, "{}", line?)?;
    }
    Ok(())
}

fn write_tail<R: BufRead, W: Write>(reader: R, n: usize, out: &mut W) -> io::Result<()> {
    if n == 0 {
        return Ok(());
    }
    let mut ring: VecDeque<String> = VecDeque::with_capacity(n.min(1024));
    for line in reader.lines() {
        let l = line?;
        if ring.len() == n {
            ring.pop_front();
        }
        ring.push_back(l);
    }
    for l in ring {
        writeln!(out, "{l}")?;
    }
    Ok(())
}

fn cmd_head(cwd: &Path, args: &[String]) -> i32 {
    let (count, files) = match parse_line_count_args("head", args) {
        Ok(v) => v,
        Err(c) => return c,
    };

    let mut stdout = io::stdout().lock();
    if files.is_empty() {
        let stdin = io::stdin().lock();
        if let Err(e) = write_head(stdin, count, &mut stdout) {
            eprintln!("head: stdin: {e}");
            return 1;
        }
        let _ = stdout.flush();
        return 0;
    }

    let multi = files.len() > 1;
    let mut exit_code = 0;
    for (idx, f) in files.iter().enumerate() {
        let path = resolve_path(cwd, f);
        let file = match File::open(&path) {
            Ok(file) => file,
            Err(e) => {
                eprintln!("head: cannot open '{f}': {e}");
                exit_code = 1;
                continue;
            }
        };
        if multi {
            if idx > 0 {
                let _ = writeln!(stdout);
            }
            let _ = writeln!(stdout, "==> {f} <==");
        }
        if let Err(e) = write_head(BufReader::new(file), count, &mut stdout) {
            eprintln!("head: {f}: {e}");
            exit_code = 1;
        }
    }
    let _ = stdout.flush();
    exit_code
}

fn cmd_tail(cwd: &Path, args: &[String]) -> i32 {
    let (count, files) = match parse_line_count_args("tail", args) {
        Ok(v) => v,
        Err(c) => return c,
    };

    let mut stdout = io::stdout().lock();
    if files.is_empty() {
        let stdin = io::stdin().lock();
        if let Err(e) = write_tail(stdin, count, &mut stdout) {
            eprintln!("tail: stdin: {e}");
            return 1;
        }
        let _ = stdout.flush();
        return 0;
    }

    let multi = files.len() > 1;
    let mut exit_code = 0;
    for (idx, f) in files.iter().enumerate() {
        let path = resolve_path(cwd, f);
        let file = match File::open(&path) {
            Ok(file) => file,
            Err(e) => {
                eprintln!("tail: cannot open '{f}': {e}");
                exit_code = 1;
                continue;
            }
        };
        if multi {
            if idx > 0 {
                let _ = writeln!(stdout);
            }
            let _ = writeln!(stdout, "==> {f} <==");
        }
        if let Err(e) = write_tail(BufReader::new(file), count, &mut stdout) {
            eprintln!("tail: {f}: {e}");
            exit_code = 1;
        }
    }
    let _ = stdout.flush();
    exit_code
}

fn count_reader<R: BufRead>(mut reader: R) -> io::Result<(usize, usize, usize)> {
    let mut lines = 0usize;
    let mut words = 0usize;
    let mut bytes = 0usize;
    let mut buf = Vec::with_capacity(8192);
    let mut in_word = false;

    loop {
        buf.clear();
        let n = reader.read_until(b'\n', &mut buf)?;
        if n == 0 {
            break;
        }
        bytes += n;
        for &b in &buf {
            if b == b'\n' {
                lines += 1;
            }
            if b.is_ascii_whitespace() {
                in_word = false;
            } else if !in_word {
                in_word = true;
                words += 1;
            }
        }
    }
    Ok((lines, words, bytes))
}

fn print_wc(
    out: &mut impl Write,
    lines: usize,
    words: usize,
    bytes: usize,
    show_l: bool,
    show_w: bool,
    show_c: bool,
    label: Option<&str>,
) {
    let mut parts: Vec<String> = Vec::with_capacity(3);
    if show_l {
        parts.push(format!("{lines:>7}"));
    }
    if show_w {
        parts.push(format!("{words:>7}"));
    }
    if show_c {
        parts.push(format!("{bytes:>7}"));
    }
    if let Some(name) = label {
        let _ = writeln!(out, "{} {name}", parts.join(" "));
    } else {
        let _ = writeln!(out, "{}", parts.join(" "));
    }
}

fn cmd_wc(cwd: &Path, args: &[String]) -> i32 {
    let mut show_l = false;
    let mut show_w = false;
    let mut show_c = false;
    let mut files: Vec<String> = Vec::new();
    let mut end_opts = false;

    for arg in args {
        if !end_opts && arg == "--" {
            end_opts = true;
            continue;
        }
        if !end_opts && arg.starts_with('-') && arg.len() > 1 {
            for ch in arg[1..].chars() {
                match ch {
                    'l' => show_l = true,
                    'w' => show_w = true,
                    'c' => show_c = true,
                    _ => {
                        eprintln!("wc: unknown option '-{ch}'");
                        return 1;
                    }
                }
            }
        } else {
            files.push(arg.clone());
        }
    }

    if !show_l && !show_w && !show_c {
        show_l = true;
        show_w = true;
        show_c = true;
    }

    let mut stdout = io::stdout().lock();
    if files.is_empty() {
        let stdin = io::stdin().lock();
        match count_reader(stdin) {
            Ok((l, w, c)) => {
                print_wc(&mut stdout, l, w, c, show_l, show_w, show_c, None);
                let _ = stdout.flush();
                return 0;
            }
            Err(e) => {
                eprintln!("wc: stdin: {e}");
                return 1;
            }
        }
    }

    let mut exit_code = 0;
    let (mut tot_l, mut tot_w, mut tot_c) = (0usize, 0usize, 0usize);
    for f in &files {
        let path = resolve_path(cwd, f);
        let file = match File::open(&path) {
            Ok(file) => file,
            Err(e) => {
                eprintln!("wc: {f}: {e}");
                exit_code = 1;
                continue;
            }
        };
        match count_reader(BufReader::new(file)) {
            Ok((l, w, c)) => {
                tot_l += l;
                tot_w += w;
                tot_c += c;
                print_wc(&mut stdout, l, w, c, show_l, show_w, show_c, Some(f));
            }
            Err(e) => {
                eprintln!("wc: {f}: {e}");
                exit_code = 1;
            }
        }
    }

    if files.len() > 1 {
        print_wc(
            &mut stdout,
            tot_l,
            tot_w,
            tot_c,
            show_l,
            show_w,
            show_c,
            Some("total"),
        );
    }
    let _ = stdout.flush();
    exit_code
}

fn cmd_stat(cwd: &Path, args: &[String]) -> i32 {
    if args.is_empty() {
        eprintln!("stat: missing operand");
        return 1;
    }

    let mut stdout = io::stdout().lock();
    let mut exit_code = 0;
    for f in args {
        let path = resolve_path(cwd, f);
        let meta = match fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(e) => {
                eprintln!("stat: cannot stat '{f}': {e}");
                exit_code = 1;
                continue;
            }
        };

        let kind = if meta.file_type().is_symlink() {
            "symlink"
        } else if meta.is_dir() {
            "directory"
        } else {
            "file"
        };
        let display_name = colorize_name(f, meta.is_dir());
        let _ = writeln!(stdout, "  File: {display_name}");
        let _ = writeln!(stdout, "  Type: {kind}");
        let _ = writeln!(
            stdout,
            "  Size: {} bytes ({})",
            meta.len(),
            format_size(meta.len(), true)
        );
        let _ = writeln!(stdout, "Access: {}", format_time(meta.accessed()));
        let _ = writeln!(stdout, "Modify: {}", format_time(meta.modified()));
        let _ = writeln!(stdout, "Create: {}", format_time(meta.created()));
        let _ = writeln!(stdout, "Readonly: {}", meta.permissions().readonly());
    }
    let _ = stdout.flush();
    exit_code
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn make_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("ferris_sh_fs_{label}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_format_size() {
        assert_eq!(format_size(512, false), "512");
        assert_eq!(format_size(512, true), "512B");
        assert_eq!(format_size(2048, true), "2.0K");
        assert_eq!(format_size(1024 * 1024 * 3, true), "3.0M");
    }

    #[test]
    fn test_format_time_epoch() {
        assert_eq!(format_time(Ok(UNIX_EPOCH)), "1970-01-01 00:00");
    }

    #[test]
    fn test_mkdir_touch_cp_mv_rm() {
        let tmp = make_temp_dir("crud");
        assert_eq!(cmd_mkdir(&tmp, &["-p".into(), "a/b".into()]), 0);
        assert!(tmp.join("a/b").is_dir());

        assert_eq!(cmd_touch(&tmp, &["a/b/file.txt".into()]), 0);
        let file = tmp.join("a/b/file.txt");
        assert!(file.is_file());
        fs::write(&file, "hello world\n").unwrap();

        assert_eq!(cmd_cp(&tmp, &["a/b/file.txt".into(), "copy.txt".into()]), 0);
        assert_eq!(fs::read_to_string(tmp.join("copy.txt")).unwrap(), "hello world\n");

        assert_eq!(cmd_cp(&tmp, &["-r".into(), "a".into(), "a_copy".into()]), 0);
        assert!(tmp.join("a_copy/b/file.txt").is_file());

        assert_eq!(cmd_mv(&tmp, &["copy.txt".into(), "moved.txt".into()]), 0);
        assert!(!tmp.join("copy.txt").exists());
        assert!(tmp.join("moved.txt").is_file());

        // rm without -r on directory must fail.
        assert_ne!(cmd_rm(&tmp, &["a_copy".into()]), 0);
        // rm -rf removes directory cleanly and ignores missing files.
        assert_eq!(
            cmd_rm(&tmp, &["-rf".into(), "a_copy".into(), "nonexistent".into()]),
            0
        );
        assert!(!tmp.join("a_copy").exists());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_head_tail_wc_helpers() {
        let data = "one\ntwo\nthree\nfour\nfive\n";
        let mut head_out = Vec::new();
        write_head(Cursor::new(data), 2, &mut head_out).unwrap();
        assert_eq!(String::from_utf8(head_out).unwrap(), "one\ntwo\n");

        let mut tail_out = Vec::new();
        write_tail(Cursor::new(data), 2, &mut tail_out).unwrap();
        assert_eq!(String::from_utf8(tail_out).unwrap(), "four\nfive\n");

        let (l, w, c) = count_reader(Cursor::new(data)).unwrap();
        assert_eq!((l, w, c), (5, 5, data.len()));
    }

    #[test]
    fn test_parse_line_count_args() {
        let (n, files) = parse_line_count_args("head", &["-n".into(), "5".into(), "a.txt".into()]).unwrap();
        assert_eq!(n, 5);
        assert_eq!(files, vec!["a.txt"]);

        let (n2, files2) = parse_line_count_args("tail", &["-20".into(), "b.txt".into()]).unwrap();
        assert_eq!(n2, 20);
        assert_eq!(files2, vec!["b.txt"]);
    }

    #[test]
    fn test_stat_and_ls_exit_codes() {
        let tmp = make_temp_dir("stat_ls");
        fs::write(tmp.join("hello.txt"), "abc").unwrap();
        assert_eq!(cmd_ls(&tmp, &["-la".into()], false), 0);
        assert_eq!(cmd_ls(&tmp, &[], true), 0);
        assert_eq!(cmd_stat(&tmp, &["hello.txt".into()]), 0);
        assert_ne!(cmd_stat(&tmp, &["missing.txt".into()]), 0);
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_rm_refuses_root() {
        let root = if cfg!(windows) {
            PathBuf::from(r"C:\")
        } else {
            PathBuf::from("/")
        };
        assert!(is_dangerous_root(&root));
    }
}
