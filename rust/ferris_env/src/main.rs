use std::collections::HashMap;
use std::env;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::process;

const USAGE: &str = "\
ferris-env - inspect environment variables and PATH

USAGE:
    ferris-env list [--json]
    ferris-env get <NAME>
    ferris-env path
    ferris-env check-path
    ferris-env --help";

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

fn sorted_vars(vars: &[(String, String)]) -> Vec<(&str, &str)> {
    let mut pairs: Vec<(&str, &str)> = vars.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    pairs.sort_by(|a, b| a.0.to_ascii_lowercase().cmp(&b.0.to_ascii_lowercase()).then_with(|| a.0.cmp(b.0)));
    pairs
}

fn format_list(vars: &[(String, String)], as_json: bool) -> String {
    let pairs = sorted_vars(vars);
    let mut out = String::new();
    if as_json {
        out.push('{');
        if !pairs.is_empty() {
            out.push('\n');
            for (i, (k, v)) in pairs.iter().enumerate() {
                let comma = if i + 1 < pairs.len() { "," } else { "" };
                let _ = writeln!(out, "  \"{}\": \"{}\"{comma}", json_escape(k), json_escape(v));
            }
        }
        out.push('}');
    } else {
        for (k, v) in pairs {
            let _ = writeln!(out, "{k}={v}");
        }
    }
    out
}

fn get_var<'a>(vars: &'a [(String, String)], name: &str) -> Option<&'a str> {
    if let Some((_, v)) = vars.iter().find(|(k, _)| k == name) {
        return Some(v.as_str());
    }
    if cfg!(windows) {
        vars.iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    } else {
        None
    }
}

fn split_path_entries(raw: &std::ffi::OsStr) -> Vec<PathBuf> {
    env::split_paths(raw)
        .filter(|p| !p.as_os_str().is_empty())
        .collect()
}

fn normalize_path_key(p: &Path) -> String {
    let s = p.to_string_lossy();
    let trimmed = s.trim_end_matches(['\\', '/']);
    let key = if trimmed.is_empty() { s.as_ref() } else { trimmed };
    if cfg!(windows) {
        key.to_ascii_lowercase()
    } else {
        key.to_string()
    }
}

fn format_path_list(entries: &[PathBuf]) -> String {
    let width = entries.len().to_string().len().max(1);
    let mut out = String::new();
    for (idx, entry) in entries.iter().enumerate() {
        let status = if entry.is_dir() { "OK" } else { "MISSING" };
        let _ = writeln!(
            out,
            "{:>width$}. [{:<7}] {}",
            idx + 1,
            status,
            entry.display(),
            width = width
        );
    }
    out
}

#[derive(Debug, Default, PartialEq, Eq)]
struct PathReport {
    total: usize,
    duplicates: Vec<(usize, String, usize)>,
    missing: Vec<(usize, String)>,
}

impl PathReport {
    fn has_issues(&self) -> bool {
        !self.duplicates.is_empty() || !self.missing.is_empty()
    }
}

fn analyze_path(entries: &[PathBuf]) -> PathReport {
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut report = PathReport {
        total: entries.len(),
        ..Default::default()
    };

    for (idx, entry) in entries.iter().enumerate() {
        let num = idx + 1;
        let display = entry.display().to_string();
        let key = normalize_path_key(entry);

        if let Some(&first_num) = seen.get(&key) {
            report.duplicates.push((num, display.clone(), first_num));
        } else {
            seen.insert(key, num);
        }

        if !entry.is_dir() {
            report.missing.push((num, display));
        }
    }

    report
}

fn format_path_report(report: &PathReport) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "Checked {} PATH entries.", report.total);

    if !report.has_issues() {
        out.push_str("OK: no duplicates or missing directories found.\n");
        return out;
    }

    if report.duplicates.is_empty() {
        out.push_str("Duplicates: none\n");
    } else {
        let _ = writeln!(out, "Duplicates ({}):", report.duplicates.len());
        for (num, path, first) in &report.duplicates {
            let _ = writeln!(out, "  #{num} duplicates #{first}: {path}");
        }
    }

    if report.missing.is_empty() {
        out.push_str("Missing directories: none\n");
    } else {
        let _ = writeln!(out, "Missing directories ({}):", report.missing.len());
        for (num, path) in &report.missing {
            let _ = writeln!(out, "  #{num}: {path}");
        }
    }

    out
}

fn current_vars() -> Vec<(String, String)> {
    env::vars().collect()
}

fn current_path_entries() -> Vec<PathBuf> {
    match env::var_os("PATH") {
        Some(raw) => split_path_entries(&raw),
        None => Vec::new(),
    }
}

fn run(args: &[String]) -> Result<i32, String> {
    let Some(cmd) = args.first().map(String::as_str) else {
        println!("{USAGE}");
        return Ok(0);
    };

    match cmd {
        "-h" | "--help" | "help" => {
            println!("{USAGE}");
            Ok(0)
        }
        "list" => {
            let as_json = match args.get(1).map(String::as_str) {
                None => false,
                Some("--json") if args.len() == 2 => true,
                Some(other) => return Err(format!("unknown flag for `list`: {other}\n\n{USAGE}")),
            };
            let vars = current_vars();
            let output = format_list(&vars, as_json);
            if as_json {
                println!("{output}");
            } else {
                print!("{output}");
            }
            Ok(0)
        }
        "get" => {
            let Some(name) = args.get(1) else {
                return Err(format!("missing <NAME> argument for `get`\n\n{USAGE}"));
            };
            if args.len() > 2 {
                return Err(format!("unexpected extra arguments for `get`\n\n{USAGE}"));
            }
            let vars = current_vars();
            match get_var(&vars, name) {
                Some(val) => {
                    println!("{val}");
                    Ok(0)
                }
                None => Err(format!("environment variable not found: {name}")),
            }
        }
        "path" => {
            if args.len() > 1 {
                return Err(format!("unexpected extra arguments for `path`\n\n{USAGE}"));
            }
            let entries = current_path_entries();
            print!("{}", format_path_list(&entries));
            Ok(0)
        }
        "check-path" => {
            if args.len() > 1 {
                return Err(format!("unexpected extra arguments for `check-path`\n\n{USAGE}"));
            }
            let entries = current_path_entries();
            let report = analyze_path(&entries);
            print!("{}", format_path_report(&report));
            Ok(if report.has_issues() { 1 } else { 0 })
        }
        other => Err(format!("unknown subcommand: {other}\n\n{USAGE}")),
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    match run(&args) {
        Ok(code) => process::exit(code),
        Err(msg) => {
            eprintln!("error: {msg}");
            process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = env::temp_dir().join(format!("ferris_env_{label}_{}_{nanos}", process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn json_escape_handles_special_chars() {
        assert_eq!(json_escape("a\"b\\c\nd\te\r\x01"), "a\\\"b\\\\c\\nd\\te\\r\\u0001");
    }

    #[test]
    fn format_list_plain_and_json_sorted() {
        let vars = vec![
            ("ZEBRA".to_string(), "1".to_string()),
            ("alpha".to_string(), "quote \"here\"".to_string()),
        ];

        assert_eq!(format_list(&vars, false), "alpha=quote \"here\"\nZEBRA=1\n");
        assert_eq!(
            format_list(&vars, true),
            "{\n  \"alpha\": \"quote \\\"here\\\"\",\n  \"ZEBRA\": \"1\"\n}"
        );
    }

    #[test]
    fn get_var_lookup() {
        let vars = vec![("MY_KEY".to_string(), "val".to_string())];
        assert_eq!(get_var(&vars, "MY_KEY"), Some("val"));
        assert_eq!(get_var(&vars, "MISSING"), None);
        if cfg!(windows) {
            assert_eq!(get_var(&vars, "my_key"), Some("val"));
        }
    }

    #[test]
    fn split_path_skips_empty_entries() {
        let sep = if cfg!(windows) { ";" } else { ":" };
        let raw = format!("foo{sep}{sep}bar{sep}");
        let entries = split_path_entries(std::ffi::OsStr::new(&raw));
        assert_eq!(entries, vec![PathBuf::from("foo"), PathBuf::from("bar")]);
    }

    #[test]
    fn format_path_list_marks_ok_and_missing() {
        let dir = make_temp_dir("path_list");
        let missing = dir.join("does_not_exist");
        let out = format_path_list(&[dir.clone(), missing.clone()]);
        assert!(out.contains(&format!("1. [OK     ] {}", dir.display())));
        assert!(out.contains(&format!("2. [MISSING] {}", missing.display())));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn analyze_path_detects_duplicates_and_missing() {
        let dir = make_temp_dir("check_path");
        let missing = dir.join("nope");
        let with_slash = PathBuf::from(format!("{}\\", dir.display()));
        let entries = vec![dir.clone(), with_slash, missing.clone()];

        let report = analyze_path(&entries);
        assert_eq!(report.total, 3);
        assert_eq!(report.duplicates.len(), 1);
        assert_eq!(report.duplicates[0].0, 2);
        assert_eq!(report.duplicates[0].2, 1);
        assert_eq!(report.missing, vec![(3, missing.display().to_string())]);
        assert!(report.has_issues());

        let formatted = format_path_report(&report);
        assert!(formatted.contains("Duplicates (1):"));
        assert!(formatted.contains("#2 duplicates #1:"));
        assert!(formatted.contains("Missing directories (1):"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn analyze_path_clean_report() {
        let dir1 = make_temp_dir("clean_1");
        let dir2 = make_temp_dir("clean_2");
        let report = analyze_path(&[dir1.clone(), dir2.clone()]);
        assert!(!report.has_issues());
        let formatted = format_path_report(&report);
        assert!(formatted.contains("OK: no duplicates or missing directories found."));
        let _ = fs::remove_dir_all(&dir1);
        let _ = fs::remove_dir_all(&dir2);
    }
}
