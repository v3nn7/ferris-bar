use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use crate::builtins;
use crate::calc_cmd;
use crate::diff_cmd;
use crate::expand;
use crate::ferris_bridge;
use crate::fs_cmds;
use crate::git_info;
use crate::grep_cmd;
use crate::history::History;
use crate::json_cmd;
use crate::lexer::{self, Token};
use crate::net_cmd;
use crate::parser::{self, ListOp, Pipeline, Redirect, SimpleCmd};
use crate::ps_compat;
use crate::theme_sh;

/// Maximum depth for recursive alias expansion to prevent infinite loops.
const MAX_ALIAS_DEPTH: usize = 4;

/// Mutable shell session state shared across commands.
pub struct ShellState {
    pub cwd: PathBuf,
    pub last_exit: i32,
    pub should_exit: bool,
    pub aliases: HashMap<String, String>,
    pub history: History,
    pub env_overrides: HashMap<String, String>,
}

impl ShellState {
    /// Creates a new `ShellState` rooted at the current process directory.
    pub fn new() -> Self {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        Self {
            cwd,
            last_exit: 0,
            should_exit: false,
            aliases: HashMap::new(),
            history: History::load(),
            env_overrides: HashMap::new(),
        }
    }
}

impl Default for ShellState {
    fn default() -> Self {
        Self::new()
    }
}

/// Parses and executes a single command line, updating `state` and returning the exit code.
pub fn run_line(state: &mut ShellState, line: &str) -> i32 {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return state.last_exit;
    }

    if ps_compat::is_powershell_command(trimmed) {
        let code = ps_compat::run_powershell(&state.cwd, trimmed);
        state.last_exit = code;
        return code;
    }

    let tokens = match lexer::tokenize(trimmed) {
        Ok(toks) => toks,
        Err(err) => {
            eprintln!("ferris-sh: {}", err);
            state.last_exit = 2;
            return 2;
        }
    };

    if tokens.is_empty() {
        return state.last_exit;
    }

    let cmd_list = match parser::parse(&tokens) {
        Ok(list) => list,
        Err(err) => {
            eprintln!("ferris-sh: {}", err);
            state.last_exit = 2;
            return 2;
        }
    };

    let mut prev_op: Option<ListOp> = None;
    for (pipeline, next_op) in cmd_list.items {
        let should_run = match prev_op {
            None | Some(ListOp::Always) => true,
            Some(ListOp::And) => state.last_exit == 0,
            Some(ListOp::Or) => state.last_exit != 0,
        };

        if should_run {
            let code = exec_pipeline(state, &pipeline);
            state.last_exit = code;
            if state.should_exit {
                break;
            }
        }

        prev_op = next_op;
    }

    state.last_exit
}

fn exec_pipeline(state: &mut ShellState, pipeline: &Pipeline) -> i32 {
    if pipeline.cmds.is_empty() {
        return 0;
    }

    if pipeline.cmds.len() == 1 {
        return exec_single(state, &pipeline.cmds[0]);
    }

    exec_external_pipeline(state, &pipeline.cmds)
}

fn exec_single(state: &mut ShellState, cmd: &SimpleCmd) -> i32 {
    let expanded = expand::expand_argv(&state.cwd, &cmd.argv, &state.env_overrides);
    let argv = expand_aliases(&state.aliases, expanded);

    if argv.is_empty() {
        // Standalone `KEY=VALUE` assignments persist in env_overrides.
        for (k, v) in &cmd.env {
            let expanded_val = expand::expand_argv(
                &state.cwd,
                std::slice::from_ref(v),
                &state.env_overrides,
            )
            .into_iter()
            .next()
            .unwrap_or_default();
            state.env_overrides.insert(k.clone(), expanded_val);
        }
        return 0;
    }

    if cmd.redirects.is_empty() {
        if let Some(code) = ferris_bridge::try_run(&state.cwd, &argv) {
            return code;
        }
        if let Some(code) = builtins::try_run(state, &argv) {
            return code;
        }
        if let Some(code) = fs_cmds::try_run(state, &argv) {
            return code;
        }
        if let Some(code) = grep_cmd::try_run(&state.cwd, &argv) {
            return code;
        }
        if let Some(code) = json_cmd::try_run(&state.cwd, &argv) {
            return code;
        }
        if let Some(code) = git_info::try_run(&state.cwd, &argv) {
            return code;
        }
        if let Some(code) = calc_cmd::try_run(&argv) {
            return code;
        }
        if let Some(code) = net_cmd::try_run(&argv) {
            return code;
        }
        if let Some(code) = theme_sh::try_run(&argv) {
            return code;
        }
        if let Some(code) = diff_cmd::try_run(&state.cwd, &argv) {
            return code;
        }
    }

    spawn_external_single(state, &argv, &cmd.env, &cmd.redirects)
}

fn spawn_external_single(
    state: &ShellState,
    argv: &[String],
    cmd_env: &[(String, String)],
    redirects: &[Redirect],
) -> i32 {
    let mut command = build_command(state, argv, cmd_env);
    if let Err(err) = apply_redirects(&mut command, &state.cwd, &state.env_overrides, redirects) {
        eprintln!("ferris-sh: {}", err);
        return 1;
    }

    match command.status() {
        Ok(status) => status.code().unwrap_or(1),
        Err(err) => {
            eprintln!("ferris-sh: {}: {}", argv[0], err);
            if err.kind() == std::io::ErrorKind::NotFound {
                127
            } else {
                126
            }
        }
    }
}

fn exec_external_pipeline(state: &mut ShellState, cmds: &[SimpleCmd]) -> i32 {
    let count = cmds.len();
    let mut children: Vec<Child> = Vec::with_capacity(count);
    let mut prev_stdout: Option<std::process::ChildStdout> = None;

    for (idx, cmd) in cmds.iter().enumerate() {
        let expanded = expand::expand_argv(&state.cwd, &cmd.argv, &state.env_overrides);
        let argv = expand_aliases(&state.aliases, expanded);
        if argv.is_empty() {
            eprintln!("ferris-sh: empty command in pipeline");
            wait_all(&mut children);
            return 2;
        }

        let mut command = build_command(state, &argv, &cmd.env);

        // Wire previous stage's stdout into this stage's stdin.
        if let Some(out) = prev_stdout.take() {
            command.stdin(Stdio::from(out));
        }

        // Pipe stdout to the next stage unless this is the final stage.
        if idx + 1 < count {
            command.stdout(Stdio::piped());
        }

        // Explicit file redirections override pipeline defaults.
        if let Err(err) = apply_redirects(&mut command, &state.cwd, &state.env_overrides, &cmd.redirects) {
            eprintln!("ferris-sh: {}", err);
            wait_all(&mut children);
            return 1;
        }

        match command.spawn() {
            Ok(mut child) => {
                if idx + 1 < count {
                    prev_stdout = child.stdout.take();
                }
                children.push(child);
            }
            Err(err) => {
                eprintln!("ferris-sh: {}: {}", argv[0], err);
                wait_all(&mut children);
                return if err.kind() == std::io::ErrorKind::NotFound {
                    127
                } else {
                    126
                };
            }
        }
    }

    let mut last_code = 0;
    for mut child in children {
        match child.wait() {
            Ok(status) => last_code = status.code().unwrap_or(1),
            Err(err) => {
                eprintln!("ferris-sh: wait error: {}", err);
                last_code = 1;
            }
        }
    }
    last_code
}

fn wait_all(children: &mut Vec<Child>) {
    for child in children.iter_mut() {
        let _ = child.wait();
    }
    children.clear();
}

fn build_command(
    state: &ShellState,
    argv: &[String],
    cmd_env: &[(String, String)],
) -> Command {
    let mut command = Command::new(&argv[0]);
    if argv.len() > 1 {
        command.args(&argv[1..]);
    }
    command.current_dir(&state.cwd);
    for (k, v) in &state.env_overrides {
        command.env(k, v);
    }
    for (k, v) in cmd_env {
        command.env(k, v);
    }
    command
}

fn apply_redirects(
    command: &mut Command,
    cwd: &Path,
    env_overrides: &HashMap<String, String>,
    redirects: &[Redirect],
) -> Result<(), String> {
    for redir in redirects {
        let target = expand::expand_argv(cwd, std::slice::from_ref(&redir.target), env_overrides)
            .into_iter()
            .next()
            .unwrap_or_else(|| redir.target.clone());
        let path = resolve_path(cwd, &target);

        if redir.stdin {
            let file = File::open(&path)
                .map_err(|e| format!("{}: {}", path.display(), e))?;
            command.stdin(Stdio::from(file));
        } else if redir.stderr {
            let file = open_output(&path, redir.append)?;
            command.stderr(Stdio::from(file));
        } else {
            let file = open_output(&path, redir.append)?;
            command.stdout(Stdio::from(file));
        }
    }
    Ok(())
}

fn open_output(path: &Path, append: bool) -> Result<File, String> {
    let mut opts = OpenOptions::new();
    opts.create(true).write(true);
    if append {
        opts.append(true);
    } else {
        opts.truncate(true);
    }
    opts.open(path)
        .map_err(|e| format!("{}: {}", path.display(), e))
}

fn resolve_path(cwd: &Path, target: &str) -> PathBuf {
    let p = Path::new(target);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        cwd.join(p)
    }
}

fn expand_aliases(aliases: &HashMap<String, String>, mut argv: Vec<String>) -> Vec<String> {
    let mut seen_first: Vec<String> = Vec::new();
    for _ in 0..MAX_ALIAS_DEPTH {
        let first = match argv.first() {
            Some(s) => s.clone(),
            None => break,
        };
        if seen_first.contains(&first) {
            break;
        }
        let replacement = match aliases.get(&first) {
            Some(r) => r,
            None => break,
        };
        seen_first.push(first);
        let tokens = match lexer::tokenize(replacement) {
            Ok(t) => t,
            Err(_) => break,
        };
        let mut expanded_prefix: Vec<String> = Vec::new();
        for tok in tokens {
            if let Token::Word(w) = tok {
                expanded_prefix.push(w);
            } else {
                // Only expand simple word-list aliases in argv position.
                return argv;
            }
        }
        if expanded_prefix.is_empty() {
            break;
        }
        expanded_prefix.extend(argv.into_iter().skip(1));
        argv = expanded_prefix;
    }
    argv
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alias_expansion_handles_simple_and_recursive() {
        let mut aliases = HashMap::new();
        aliases.insert("ll".to_string(), "ls -l".to_string());
        aliases.insert("ls".to_string(), "ls --color".to_string());

        let out = expand_aliases(&aliases, vec!["ll".to_string(), "src".to_string()]);
        assert_eq!(out, vec!["ls", "--color", "-l", "src"]);
    }

    #[test]
    fn resolve_path_relative_and_absolute() {
        let cwd = Path::new("C:\\work");
        assert_eq!(resolve_path(cwd, "out.txt"), PathBuf::from("C:\\work\\out.txt"));
        assert_eq!(resolve_path(cwd, "C:\\abs\\out.txt"), PathBuf::from("C:\\abs\\out.txt"));
    }
}
