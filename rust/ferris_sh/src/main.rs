mod lexer;
mod parser;
mod exec;
mod builtins;
mod fs_cmds;
mod ps_compat;
mod ferris_bridge;
mod prompt;
mod history;
mod expand;
mod config;
mod line_edit;
mod color;
mod complete;
mod grep_cmd;
mod json_cmd;
mod git_info;
mod calc_cmd;
mod net_cmd;
mod theme_sh;
mod diff_cmd;

use std::fs;
use std::path::Path;
use std::process;
use std::time::Instant;

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, PartialEq, Eq)]
enum CliMode {
    Repl,
    Command(String),
    Script(String),
    Help,
    Version,
}

fn parse_args(args: &[String]) -> Result<CliMode, String> {
    if args.is_empty() {
        return Ok(CliMode::Repl);
    }

    match args[0].as_str() {
        "-h" | "--help" => Ok(CliMode::Help),
        "--version" => Ok(CliMode::Version),
        "-c" => {
            if args.len() < 2 {
                Err("missing command after -c".to_string())
            } else {
                Ok(CliMode::Command(args[1..].join(" ")))
            }
        }
        flag if flag.starts_with('-') => Err(format!("unknown option: {}", flag)),
        path => Ok(CliMode::Script(path.to_string())),
    }
}

fn print_help() {
    let title = color::rust("ferris-sh");
    println!("{} {} - lightweight Rust shell for FerrisShell", title, VERSION);
    println!();
    println!("Usage:");
    println!("  ferris-sh                 Start interactive REPL");
    println!("  ferris-sh -c <command>    Execute command string and exit");
    println!("  ferris-sh <script.fsh>    Execute script file line by line");
    println!("  ferris-sh -h, --help      Show this help message");
    println!("  ferris-sh --version       Show version information");
}

fn init_state() -> (exec::ShellState, Vec<String>) {
    let cfg = config::load();
    let mut state = exec::ShellState::new();
    for (k, v) in cfg.aliases {
        state.aliases.insert(k, v);
    }
    state.history = history::History::load();
    (state, cfg.startup_cmds)
}

fn run_script(state: &mut exec::ShellState, path: &str) -> i32 {
    let content = match fs::read_to_string(Path::new(path)) {
        Ok(text) => text,
        Err(err) => {
            eprintln!("{}: {}: {}", color::red("ferris-sh"), path, err);
            return 1;
        }
    };

    let mut exit_code = 0;
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        exit_code = exec::run_line(state, line);
        state.last_exit = exit_code;
        if state.should_exit {
            break;
        }
    }
    exit_code
}

fn run_repl(state: &mut exec::ShellState, startup_cmds: &[String]) -> i32 {
    let fetch_exe = Path::new(r"C:\Users\v3nn7\.config\ferris-bar\ferrisfetch.exe");
    if fetch_exe.is_file() {
        let _ = process::Command::new(fetch_exe)
            .current_dir(&state.cwd)
            .status();
    }

    for cmd in startup_cmds {
        let trimmed = cmd.trim();
        if !trimmed.is_empty() {
            let code = exec::run_line(state, trimmed);
            state.last_exit = code;
            if state.should_exit {
                state.history.save();
                return state.last_exit;
            }
        }
    }

    let mut last_elapsed_ms: u128 = 0;
    loop {
        if state.should_exit {
            break;
        }
        let prompt_str = prompt::render(&state.cwd, state.last_exit, last_elapsed_ms);
        let Some(line) = line_edit::read_line(&prompt_str, state.history.entries()) else {
            break;
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            last_elapsed_ms = 0;
            continue;
        }
        state.history.push_and_append(trimmed);
        let start = Instant::now();
        let code = exec::run_line(state, trimmed);
        last_elapsed_ms = start.elapsed().as_millis();
        state.last_exit = code;
    }

    state.history.save();
    state.last_exit
}

fn main() {
    color::enable_vt();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = match parse_args(&args) {
        Ok(m) => m,
        Err(msg) => {
            eprintln!("{}: {}", color::red("ferris-sh"), msg);
            eprintln!("Try 'ferris-sh --help' for usage.");
            process::exit(2);
        }
    };

    match mode {
        CliMode::Help => {
            print_help();
            process::exit(0);
        }
        CliMode::Version => {
            println!("ferris-sh {}", VERSION);
            process::exit(0);
        }
        CliMode::Command(cmd) => {
            let (mut state, _) = init_state();
            let code = exec::run_line(&mut state, &cmd);
            process::exit(code);
        }
        CliMode::Script(path) => {
            let (mut state, _) = init_state();
            let code = run_script(&mut state, &path);
            process::exit(code);
        }
        CliMode::Repl => {
            let (mut state, startup_cmds) = init_state();
            let code = run_repl(&mut state, &startup_cmds);
            process::exit(code);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vec_s(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parse_empty_args_starts_repl() {
        assert_eq!(parse_args(&[]), Ok(CliMode::Repl));
    }

    #[test]
    fn parse_help_flags() {
        assert_eq!(parse_args(&vec_s(&["-h"])), Ok(CliMode::Help));
        assert_eq!(parse_args(&vec_s(&["--help"])), Ok(CliMode::Help));
    }

    #[test]
    fn parse_version_flag() {
        assert_eq!(parse_args(&vec_s(&["--version"])), Ok(CliMode::Version));
    }

    #[test]
    fn parse_command_flag() {
        assert_eq!(
            parse_args(&vec_s(&["-c", "pwd; echo ok"])),
            Ok(CliMode::Command("pwd; echo ok".to_string()))
        );
        assert_eq!(
            parse_args(&vec_s(&["-c", "echo", "hello"])),
            Ok(CliMode::Command("echo hello".to_string()))
        );
        assert!(parse_args(&vec_s(&["-c"])).is_err());
    }

    #[test]
    fn parse_script_and_unknown_flag() {
        assert_eq!(
            parse_args(&vec_s(&["demo.fsh"])),
            Ok(CliMode::Script("demo.fsh".to_string()))
        );
        assert!(parse_args(&vec_s(&["--nope"])).is_err());
    }
}
