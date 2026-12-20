//! Built-in commands for `ferris-sh`.
//!
//! Zero external dependencies (std only, edition 2021).

use std::collections::BTreeMap;
use std::env;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::color;
use crate::exec::ShellState;

const FERRIS_DIR: &str = r"C:\Users\v3nn7\.config\ferris-bar";

const BUILTIN_NAMES: &[&str] = &[
    "cd", "pwd", "echo", "exit", "cls", "clear", "env", "export", "set", "unset", "which", "type",
    "true", "false", "alias", "unalias", "history", "help", "time",
];

const FS_CMD_NAMES: &[&str] = &[
    "ls", "dir", "cat", "mkdir", "rm", "cp", "mv", "touch", "head", "tail", "wc", "stat",
];

const FERRIS_TOOLS: &[(&str, &str)] = &[
    ("ffind", "ferris-find.exe"),
    ("fdu", "ferris-du.exe"),
    ("fsys", "ferris-sys.exe"),
    ("fproc", "ferris-proc.exe"),
    ("fenv", "ferris-env.exe"),
    ("fsvc", "ferris-svc.exe"),
    ("fnet", "ferris-net.exe"),
    ("fhash", "ferris-hash.exe"),
    ("fchk", "ferris-checksum.exe"),
    ("fzip", "ferris-zip.exe"),
    ("fclip", "ferris-clip.exe"),
    ("fwin", "ferris-win.exe"),
    ("fwall", "ferris-wall.exe"),
    ("flaunch", "ferris-launch.exe"),
    ("ffiles", "ferris-files.exe"),
    ("fexp", "ferris-explorer.exe"),
    ("fcopy", "ferris-copy.exe"),
    ("fprops", "ferris-props.exe"),
    ("fpick", "ferris-picker.exe"),
    ("ftoast", "ferris-toast.exe"),
    ("fbench", "ferris-bench.exe"),
    ("fshell", "ferris-shell.exe"),
    ("fhelp", "ferris-help.exe"),
];

/// Attempt to execute a shell builtin command.
///
/// Returns `Some(exit_code)` if `argv[0]` matches a builtin, or `None` otherwise.
pub fn try_run(state: &mut ShellState, argv: &[String]) -> Option<i32> {
    let cmd = argv.first()?.as_str();
    let args = &argv[1..];

    let code = match cmd {
        "cd" => cmd_cd(state, args),
        "pwd" => cmd_pwd(state),
        "echo" => cmd_echo(args),
        "exit" => cmd_exit(state, args),
        "cls" | "clear" => cmd_clear(),
        "env" => cmd_env(state),
        "export" => cmd_export(state, args),
        "set" => cmd_set(state, args),
        "unset" => cmd_unset(state, args),
        "which" => cmd_which(state, args),
        "type" => cmd_type(state, args),
        "true" => 0,
        "false" => 1,
        "alias" => cmd_alias(state, args),
        "unalias" => cmd_unalias(state, args),
        "history" => cmd_history(state, args),
        "help" => cmd_help(),
        "time" => cmd_time(state, args),
        _ => return None,
    };

    Some(code)
}

pub fn is_builtin(name: &str) -> bool {
    BUILTIN_NAMES.contains(&name)
}

fn cmd_cd(state: &mut ShellState, args: &[String]) -> i32 {
    let target = match args.first().map(String::as_str) {
        None | Some("~") => match home_dir(state) {
            Some(h) => h,
            None => {
                eprintln!("{} cd: home directory not set", color::red("error:"));
                return 1;
            }
        },
        Some("-") => match state.env_overrides.get("OLDPWD").cloned().or_else(|| env::var("OLDPWD").ok()) {
            Some(prev) => {
                let p = PathBuf::from(&prev);
                println!("{}", p.display());
                p
            }
            None => {
                eprintln!("{} cd: OLDPWD not set", color::red("error:"));
                return 1;
            }
        },
        Some(raw) => resolve_cd_target(state, raw),
    };

    if !target.exists() {
        eprintln!(
            "{} cd: {}: No such file or directory",
            color::red("error:"),
            target.display()
        );
        return 1;
    }
    if !target.is_dir() {
        eprintln!(
            "{} cd: {}: Not a directory",
            color::red("error:"),
            target.display()
        );
        return 1;
    }

    let resolved = strip_verbatim_prefix(target.canonicalize().unwrap_or(target));
    let old_cwd = state.cwd.to_string_lossy().to_string();
    state.env_overrides.insert("OLDPWD".to_string(), old_cwd);
    state.cwd = resolved.clone();

    if let Err(e) = env::set_current_dir(&resolved) {
        eprintln!(
            "{} cd: {}: {}",
            color::red("error:"),
            resolved.display(),
            e
        );
        return 1;
    }
    0
}

fn cmd_pwd(state: &ShellState) -> i32 {
    println!("{}", state.cwd.display());
    0
}

fn cmd_echo(args: &[String]) -> i32 {
    let (no_newline, rest) = if args.first().map(String::as_str) == Some("-n") {
        (true, &args[1..])
    } else {
        (false, args)
    };

    let out = rest.join(" ");
    if no_newline {
        print!("{}", out);
        let _ = io::stdout().flush();
    } else {
        println!("{}", out);
    }
    0
}

fn cmd_exit(state: &mut ShellState, args: &[String]) -> i32 {
    let code = match args.first() {
        None => state.last_exit,
        Some(s) => match s.parse::<i32>() {
            Ok(n) => n,
            Err(_) => {
                eprintln!(
                    "{} exit: {}: numeric argument required",
                    color::red("error:"),
                    s
                );
                state.should_exit = true;
                return 2;
            }
        },
    };
    state.should_exit = true;
    code
}

fn cmd_clear() -> i32 {
    print!("\x1b[2J\x1b[H");
    let _ = io::stdout().flush();
    0
}

fn collect_env(state: &ShellState) -> BTreeMap<String, String> {
    let mut map: BTreeMap<String, String> = env::vars().collect();
    for (k, v) in &state.env_overrides {
        map.insert(k.clone(), v.clone());
    }
    map
}

fn print_env(state: &ShellState) -> i32 {
    for (k, v) in collect_env(state) {
        println!("{}={}", color::cyan(&k), v);
    }
    0
}

fn cmd_env(state: &ShellState) -> i32 {
    print_env(state)
}

fn cmd_export(state: &mut ShellState, args: &[String]) -> i32 {
    if args.is_empty() {
        return print_env(state);
    }
    let mut status = 0;
    for arg in args {
        if let Some((key, val)) = parse_assignment(arg) {
            if !is_valid_var_name(key) {
                eprintln!(
                    "{} export: '{}': not a valid identifier",
                    color::red("error:"),
                    key
                );
                status = 1;
                continue;
            }
            let unquoted = strip_matching_quotes(val);
            state
                .env_overrides
                .insert(key.to_string(), unquoted.to_string());
            env::set_var(key, unquoted);
        } else if is_valid_var_name(arg) {
            if let Some(existing) = state
                .env_overrides
                .get(arg)
                .cloned()
                .or_else(|| env::var(arg).ok())
            {
                state.env_overrides.insert(arg.clone(), existing.clone());
                env::set_var(arg, existing);
            }
        } else {
            eprintln!(
                "{} export: '{}': not a valid identifier",
                color::red("error:"),
                arg
            );
            status = 1;
        }
    }
    status
}

fn cmd_set(state: &mut ShellState, args: &[String]) -> i32 {
    if args.is_empty() {
        return print_env(state);
    }
    let mut status = 0;
    for arg in args {
        match parse_assignment(arg) {
            Some((key, val)) if is_valid_var_name(key) => {
                let unquoted = strip_matching_quotes(val);
                state
                    .env_overrides
                    .insert(key.to_string(), unquoted.to_string());
                env::set_var(key, unquoted);
            }
            _ => {
                eprintln!("{} set: expected NAME=VALUE, got '{}'", color::red("error:"), arg);
                status = 1;
            }
        }
    }
    status
}

fn cmd_unset(state: &mut ShellState, args: &[String]) -> i32 {
    let mut status = 0;
    for key in args {
        if !is_valid_var_name(key) {
            eprintln!(
                "{} unset: '{}': not a valid identifier",
                color::red("error:"),
                key
            );
            status = 1;
            continue;
        }
        state.env_overrides.remove(key);
        env::remove_var(key);
    }
    status
}

fn cmd_which(state: &ShellState, args: &[String]) -> i32 {
    if args.is_empty() {
        eprintln!("{} which <command> [...]", color::yellow("usage:"));
        return 1;
    }

    let mut status = 0;
    for name in args {
        if let Some(target) = state.aliases.get(name) {
            println!("{} {}", color::rust(name), color::dim(&format!("-> alias '{}'", target)));
        } else if is_builtin(name) {
            println!("{} {}", color::cyan(name), color::dim("(shell builtin)"));
        } else if FS_CMD_NAMES.contains(&name.as_str()) {
            println!("{} {}", color::rust(name), color::dim("(native fs command)"));
        } else if let Some(path) = find_ferris_tool(name) {
            println!("{}", path.display());
        } else if let Some(path) = find_in_path(name) {
            println!("{}", path.display());
        } else {
            eprintln!("{} which: {} not found", color::red("error:"), name);
            status = 1;
        }
    }
    status
}

fn cmd_type(state: &ShellState, args: &[String]) -> i32 {
    if args.is_empty() {
        eprintln!("{} type <command> [...]", color::yellow("usage:"));
        return 1;
    }

    let mut status = 0;
    for name in args {
        if let Some(target) = state.aliases.get(name) {
            println!("{} is aliased to `{}`", color::rust(name), target);
        } else if is_builtin(name) {
            println!("{} is a shell builtin", color::cyan(name));
        } else if FS_CMD_NAMES.contains(&name.as_str()) {
            println!("{} is a native ferris-sh filesystem command", color::rust(name));
        } else if let Some(path) = find_ferris_tool(name) {
            println!("{} is a Ferris tool ({})", color::rust(name), path.display());
        } else if let Some(path) = find_in_path(name) {
            println!("{} is {}", name, path.display());
        } else {
            eprintln!("type: {}: not found", name);
            status = 1;
        }
    }
    status
}

fn cmd_alias(state: &mut ShellState, args: &[String]) -> i32 {
    if args.is_empty() {
        let mut sorted: BTreeMap<&str, &str> = BTreeMap::new();
        for (k, v) in &state.aliases {
            sorted.insert(k.as_str(), v.as_str());
        }
        for (k, v) in sorted {
            println!("{} {}='{}'", color::dim("alias"), color::rust(k), v);
        }
        return 0;
    }

    let mut status = 0;
    for arg in args {
        if let Some((name, val)) = parse_assignment(arg) {
            if name.is_empty() {
                eprintln!("{} alias: invalid name in '{}'", color::red("error:"), arg);
                status = 1;
                continue;
            }
            let unquoted = strip_matching_quotes(val);
            state
                .aliases
                .insert(name.to_string(), unquoted.to_string());
        } else if let Some(val) = state.aliases.get(arg) {
            println!("{} {}='{}'", color::dim("alias"), color::rust(arg), val);
        } else {
            eprintln!("{} alias: {}: not found", color::red("error:"), arg);
            status = 1;
        }
    }
    status
}

fn cmd_unalias(state: &mut ShellState, args: &[String]) -> i32 {
    if args.is_empty() {
        eprintln!("{} unalias [-a] <name> [...]", color::yellow("usage:"));
        return 1;
    }
    if args.len() == 1 && args[0] == "-a" {
        state.aliases.clear();
        return 0;
    }

    let mut status = 0;
    for name in args {
        if state.aliases.remove(name).is_none() {
            eprintln!("{} unalias: {}: not found", color::red("error:"), name);
            status = 1;
        }
    }
    status
}

fn cmd_history(state: &ShellState, args: &[String]) -> i32 {
    let entries = state.history.entries();
    match args.first().map(String::as_str) {
        None => {
            for (i, line) in entries.iter().enumerate() {
                println!("{}  {}", color::dim(&format!("{:>4}", i + 1)), line);
            }
        }
        Some(arg) => {
            if let Ok(n) = arg.parse::<usize>() {
                let start = entries.len().saturating_sub(n);
                for (i, line) in entries[start..].iter().enumerate() {
                    println!("{}  {}", color::dim(&format!("{:>4}", start + i + 1)), line);
                }
            } else {
                for line in state.history.search(arg) {
                    println!("{}", line);
                }
            }
        }
    }
    0
}

fn cmd_help() -> i32 {
    println!("{}", color::rust("ferris-sh — built-in commands"));
    let rows: &[(&str, &str)] = &[
        ("cd [dir|-|~]", "Change working directory"),
        ("pwd", "Print current working directory"),
        ("echo [-n] ...", "Print arguments to stdout"),
        ("exit [code]", "Exit the shell"),
        ("cls | clear", "Clear terminal screen"),
        ("env", "List environment variables"),
        ("export K=V", "Set and export environment variable"),
        ("set [K=V]", "Show env or set variable"),
        ("unset K ...", "Remove environment variable"),
        ("which cmd ...", "Locate a command"),
        ("type cmd ...", "Describe how a command is resolved"),
        ("true | false", "Return exit code 0 or 1"),
        ("alias [k=v]", "List or define command aliases"),
        ("unalias [-a] k", "Remove alias(es)"),
        ("history [N|q]", "Show or search command history"),
        ("time <cmd...>", "Measure command execution time"),
        ("help", "Show this help message"),
    ];

    for (name, desc) in rows {
        println!("  {}  {}", color::cyan(&format!("{:<16}", name)), desc);
    }

    println!();
    println!(
        "{} {}",
        color::dim("native fs:"),
        FS_CMD_NAMES.join(", ")
    );
    println!(
        "{} run {} for Ferris CLI tools",
        color::dim("ferris:"),
        color::rust("fhelp")
    );
    0
}

fn cmd_time(state: &mut ShellState, args: &[String]) -> i32 {
    if args.is_empty() {
        eprintln!("{} time <command> [args...]", color::yellow("usage:"));
        return 1;
    }

    let line = args.join(" ");
    let start = Instant::now();
    let code = crate::exec::run_line(state, &line);
    let elapsed = start.elapsed();

    let formatted = format_elapsed(elapsed.as_secs_f64());
    eprintln!("{} {}", color::dim("elapsed:"), color::rust(&formatted));
    code
}

// --- Helpers ---

fn home_dir(state: &ShellState) -> Option<PathBuf> {
    state
        .env_overrides
        .get("USERPROFILE")
        .or_else(|| state.env_overrides.get("HOME"))
        .cloned()
        .or_else(|| env::var("USERPROFILE").ok())
        .or_else(|| env::var("HOME").ok())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
}

fn resolve_cd_target(state: &ShellState, raw: &str) -> PathBuf {
    if let Some(rest) = raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\")) {
        if let Some(home) = home_dir(state) {
            return home.join(rest);
        }
    }
    let p = Path::new(raw);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        state.cwd.join(p)
    }
}

fn strip_verbatim_prefix(path: PathBuf) -> PathBuf {
    let s = path.to_string_lossy();
    if let Some(stripped) = s.strip_prefix(r"\\?\") {
        // Leave UNC verbatim paths alone (\\?\UNC\server\share).
        if stripped.starts_with(r"UNC\") {
            return path;
        }
        PathBuf::from(stripped)
    } else {
        path
    }
}

fn parse_assignment(s: &str) -> Option<(&str, &str)> {
    s.split_once('=')
}

fn is_valid_var_name(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn strip_matching_quotes(s: &str) -> &str {
    if s.len() >= 2 {
        let bytes = s.as_bytes();
        let first = bytes[0];
        let last = bytes[bytes.len() - 1];
        if (first == b'\'' && last == b'\'') || (first == b'"' && last == b'"') {
            return &s[1..s.len() - 1];
        }
    }
    s
}

fn find_ferris_tool(name: &str) -> Option<PathBuf> {
    let (_, exe) = FERRIS_TOOLS.iter().find(|(n, _)| *n == name)?;
    let path = Path::new(FERRIS_DIR).join(exe);
    if path.is_file() {
        Some(path)
    } else {
        None
    }
}

fn find_in_path(name: &str) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    let pathext = env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".to_string());
    let exts: Vec<&str> = pathext.split(';').filter(|e| !e.is_empty()).collect();
    let has_ext = Path::new(name).extension().is_some();

    for dir in env::split_paths(&path_var) {
        if has_ext {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        } else {
            for ext in &exts {
                let candidate = dir.join(format!("{}{}", name, ext));
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
            let raw = dir.join(name);
            if raw.is_file() {
                return Some(raw);
            }
        }
    }
    None
}

fn format_elapsed(secs: f64) -> String {
    if secs < 1.0 {
        format!("{:.2} ms", secs * 1000.0)
    } else {
        format!("{:.3} s", secs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_state() -> ShellState {
        ShellState::new()
    }

    fn argv(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn test_unknown_returns_none() {
        let mut st = test_state();
        assert_eq!(try_run(&mut st, &argv(&["definitely_not_a_builtin"])), None);
    }

    #[test]
    fn test_true_and_false() {
        let mut st = test_state();
        assert_eq!(try_run(&mut st, &argv(&["true"])), Some(0));
        assert_eq!(try_run(&mut st, &argv(&["false"])), Some(1));
    }

    #[test]
    fn test_exit_sets_flag_and_code() {
        let mut st = test_state();
        assert!(!st.should_exit);
        assert_eq!(try_run(&mut st, &argv(&["exit", "42"])), Some(42));
        assert!(st.should_exit);
    }

    #[test]
    fn test_exit_defaults_to_last_exit() {
        let mut st = test_state();
        st.last_exit = 7;
        assert_eq!(try_run(&mut st, &argv(&["exit"])), Some(7));
        assert!(st.should_exit);
    }

    #[test]
    fn test_exit_invalid_number() {
        let mut st = test_state();
        assert_eq!(try_run(&mut st, &argv(&["exit", "abc"])), Some(2));
        assert!(st.should_exit);
    }

    #[test]
    fn test_alias_and_unalias() {
        let mut st = test_state();
        assert_eq!(try_run(&mut st, &argv(&["alias", "ll=ls -l"])), Some(0));
        assert_eq!(st.aliases.get("ll").map(String::as_str), Some("ls -l"));

        assert_eq!(try_run(&mut st, &argv(&["alias", "gs='git status'"])), Some(0));
        assert_eq!(st.aliases.get("gs").map(String::as_str), Some("git status"));

        assert_eq!(try_run(&mut st, &argv(&["unalias", "ll"])), Some(0));
        assert!(!st.aliases.contains_key("ll"));
        assert_eq!(try_run(&mut st, &argv(&["unalias", "missing"])), Some(1));

        assert_eq!(try_run(&mut st, &argv(&["unalias", "-a"])), Some(0));
        assert!(st.aliases.is_empty());
    }

    #[test]
    fn test_export_set_unset_unique_var() {
        let mut st = test_state();
        let key = "FERRIS_SH_BUILTINS_TEST_VAR_9876";

        assert_eq!(
            try_run(&mut st, &argv(&["export", &format!("{}=hello", key)])),
            Some(0)
        );
        assert_eq!(
            st.env_overrides.get(key).map(String::as_str),
            Some("hello")
        );

        assert_eq!(
            try_run(&mut st, &argv(&["set", &format!("{}=\"world\"", key)])),
            Some(0)
        );
        assert_eq!(
            st.env_overrides.get(key).map(String::as_str),
            Some("world")
        );

        assert_eq!(try_run(&mut st, &argv(&["unset", key])), Some(0));
        assert!(!st.env_overrides.contains_key(key));
    }

    #[test]
    fn test_cd_and_pwd_and_oldpwd() {
        let mut st = test_state();
        let orig = st.cwd.clone();
        let temp = env::temp_dir();

        assert_eq!(
            try_run(&mut st, &argv(&["cd", &temp.to_string_lossy()])),
            Some(0)
        );
        assert_eq!(try_run(&mut st, &argv(&["pwd"])), Some(0));
        assert!(st.env_overrides.contains_key("OLDPWD"));

        // Restore original directory so other tests aren't affected.
        let _ = try_run(&mut st, &argv(&["cd", &orig.to_string_lossy()]));
    }

    #[test]
    fn test_which_and_type_builtin() {
        let mut st = test_state();
        assert_eq!(try_run(&mut st, &argv(&["which", "cd"])), Some(0));
        assert_eq!(try_run(&mut st, &argv(&["type", "pwd"])), Some(0));
        assert_eq!(
            try_run(&mut st, &argv(&["which", "no_such_cmd_xyz_12345"])),
            Some(1)
        );
    }

    #[test]
    fn test_echo_and_history_and_help() {
        let mut st = test_state();
        st.history.push("echo first");
        st.history.push("pwd");
        assert_eq!(try_run(&mut st, &argv(&["echo", "hello", "world"])), Some(0));
        assert_eq!(try_run(&mut st, &argv(&["echo", "-n", "hi"])), Some(0));
        assert_eq!(try_run(&mut st, &argv(&["history"])), Some(0));
        assert_eq!(try_run(&mut st, &argv(&["history", "1"])), Some(0));
        assert_eq!(try_run(&mut st, &argv(&["history", "echo"])), Some(0));
        assert_eq!(try_run(&mut st, &argv(&["help"])), Some(0));
    }

    #[test]
    fn test_helpers() {
        assert!(is_valid_var_name("FOO_BAR_1"));
        assert!(!is_valid_var_name("1FOO"));
        assert!(!is_valid_var_name(""));
        assert!(!is_valid_var_name("A-B"));

        assert_eq!(strip_matching_quotes("'abc'"), "abc");
        assert_eq!(strip_matching_quotes("\"abc\""), "abc");
        assert_eq!(strip_matching_quotes("'abc\""), "'abc\"");

        assert_eq!(
            strip_verbatim_prefix(PathBuf::from(r"\\?\C:\Users\test")),
            PathBuf::from(r"C:\Users\test")
        );
        assert_eq!(format_elapsed(0.01234), "12.34 ms");
        assert_eq!(format_elapsed(1.5), "1.500 s");
    }
}
