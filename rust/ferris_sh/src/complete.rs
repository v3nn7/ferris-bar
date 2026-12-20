//! Fast shell Tab-completion engine for `ferris-sh`.
//!
//! Zero external dependencies (std only, edition 2021).
//! Completes built-in names, `f*` Ferris commands, and aliases in command
//! position, and file/directory paths in argument position (or when a command
//! token starts with a path prefix).

use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// Core shell builtins, built-in filesystem commands, and v2 built-ins.
const BUILTIN_NAMES: &[&str] = &[
    // Core builtins (builtins.rs)
    "cd", "pwd", "echo", "exit", "cls", "clear", "env", "export", "set", "unset", "which", "type",
    "true", "false", "alias", "unalias", "history", "help", "time",
    // Built-in filesystem commands (fs_cmds.rs)
    "ls", "dir", "cat", "mkdir", "rm", "cp", "mv", "touch", "head", "tail", "wc", "stat",
    // Wave-2 built-ins
    "grep", "json", "gitinfo", "calc", "tcpping", "resolve", "banner", "ver", "about", "diff",
];

/// Ferris suite `f*` tool commands (builtins.rs / ferris_bridge.rs).
const FERRIS_COMMANDS: &[&str] = &[
    "ffind", "fdu", "fsys", "fproc", "fenv", "fsvc", "fnet", "fhash", "fchk", "fzip", "fclip",
    "fwin", "fwall", "flaunch", "ffiles", "fexp", "fcopy", "fprops", "fpick", "ftoast", "fbench",
    "fshell", "fhelp",
];

/// Compute sorted, deduplicated Tab-completion candidates for the current `input`.
///
/// - In command position (first word of input or right after `;`, `|`, `&&`, `||`),
///   completes built-in command names, `f*` Ferris commands, and alias keys.
///   If the token looks like a path (contains `/`, `\`, `:` or starts with `.`/`~`),
///   falls back to path completion.
/// - In argument position, completes files and directories relative to `cwd`
///   (supporting absolute paths, drive-letter paths, and `~` home expansion).
///   Directories include a trailing path separator matching the user's slash style.
pub fn complete(cwd: &Path, input: &str, aliases: &HashMap<String, String>) -> Vec<String> {
    let (is_first_word, raw_token) = split_active_token(input);
    let token = strip_leading_quote(raw_token);

    let mut results = if is_first_word && !looks_like_path(token) {
        complete_commands(token, aliases)
    } else {
        complete_paths(cwd, token)
    };

    sort_and_dedup(&mut results);
    results
}

/// Complete command names (builtins, `f*` Ferris commands, and aliases) by
/// case-insensitive prefix match.
fn complete_commands(prefix: &str, aliases: &HashMap<String, String>) -> Vec<String> {
    let prefix_lower = prefix.to_ascii_lowercase();
    let mut out = Vec::new();

    for &name in BUILTIN_NAMES {
        if matches_prefix_ci(name, &prefix_lower) {
            out.push(name.to_string());
        }
    }
    for &name in FERRIS_COMMANDS {
        if matches_prefix_ci(name, &prefix_lower) {
            out.push(name.to_string());
        }
    }
    for name in aliases.keys() {
        if matches_prefix_ci(name, &prefix_lower) {
            out.push(name.clone());
        }
    }

    out
}

/// Complete file and directory paths relative to `cwd`.
fn complete_paths(cwd: &Path, prefix: &str) -> Vec<String> {
    let sep = preferred_separator(prefix);
    let (dir_part, name_prefix) = split_dir_and_name(prefix);
    let search_dir = resolve_search_dir(cwd, dir_part);

    let entries = match fs::read_dir(&search_dir) {
        Ok(rd) => rd,
        Err(_) => return Vec::new(),
    };

    let name_prefix_lower = name_prefix.to_ascii_lowercase();
    let mut out = Vec::new();

    for entry in entries.flatten() {
        let os_name = entry.file_name();
        let Some(name) = os_name.to_str() else {
            continue;
        };

        if !matches_prefix_ci(name, &name_prefix_lower) {
            continue;
        }

        let is_dir = entry.file_type().map(|ft| ft.is_dir()).unwrap_or(false);
        let mut candidate = String::with_capacity(dir_part.len() + name.len() + usize::from(is_dir));
        candidate.push_str(dir_part);
        candidate.push_str(name);
        if is_dir {
            candidate.push(sep);
        }
        out.push(candidate);
    }

    out
}

/// Determine whether the active token at the end of `input` is in command
/// position and return `(is_first_word, active_token)`.
///
/// Tracks quote state (`'` / `"`) and resets command position after unquoted
/// command separators (`;`, `|`, `&`).
fn split_active_token(input: &str) -> (bool, &str) {
    let mut in_quote: Option<char> = None;
    let mut seg_start = 0usize;
    let mut tok_start = 0usize;
    let mut in_token = false;
    let mut has_cmd_token = false;
    let mut chars = input.char_indices().peekable();

    while let Some((i, ch)) = chars.next() {
        if let Some(q) = in_quote {
            if ch == q {
                in_quote = None;
            }
            continue;
        }

        match ch {
            '\'' | '"' => {
                if !in_token {
                    tok_start = i;
                    in_token = true;
                }
                in_quote = Some(ch);
            }
            ';' | '|' | '&' => {
                // Treat any run of `|`, `&`, or `;` as starting a new command segment.
                let next_start = i + ch.len_utf8();
                seg_start = next_start;
                tok_start = next_start;
                in_token = false;
                has_cmd_token = false;
            }
            c if c.is_whitespace() => {
                if in_token {
                    has_cmd_token = true;
                    in_token = false;
                }
                tok_start = i + c.len_utf8();
            }
            _ => {
                if !in_token {
                    tok_start = i;
                    in_token = true;
                }
            }
        }
    }

    let active_token = if in_token { &input[tok_start..] } else { "" };
    let is_first_word = !has_cmd_token && (in_token || input[seg_start..].trim().is_empty());
    (is_first_word, active_token)
}

fn strip_leading_quote(s: &str) -> &str {
    s.strip_prefix('"')
        .or_else(|| s.strip_prefix('\''))
        .unwrap_or(s)
}

fn looks_like_path(token: &str) -> bool {
    if token.is_empty() {
        return false;
    }
    if token.starts_with('.') || token.starts_with('~') {
        return true;
    }
    if token.contains('/') || token.contains('\\') {
        return true;
    }
    // Windows drive prefix such as `C:`
    let bytes = token.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn preferred_separator(prefix: &str) -> char {
    if prefix.contains('/') && !prefix.contains('\\') {
        '/'
    } else if cfg!(windows) {
        '\\'
    } else {
        '/'
    }
}

/// Split a path prefix into `(dir_part_with_sep, name_prefix)`.
fn split_dir_and_name(prefix: &str) -> (&str, &str) {
    match prefix.rfind(['/', '\\']) {
        Some(idx) => {
            let split_at = idx + 1; // '/' and '\\' are both 1-byte ASCII
            (&prefix[..split_at], &prefix[split_at..])
        }
        None => ("", prefix),
    }
}

/// Resolve `dir_part` to a filesystem directory to read.
fn resolve_search_dir(cwd: &Path, dir_part: &str) -> PathBuf {
    if dir_part.is_empty() {
        return cwd.to_path_buf();
    }

    if let Some(expanded) = expand_tilde(dir_part) {
        return expanded;
    }

    let p = Path::new(dir_part);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        cwd.join(p)
    }
}

fn expand_tilde(dir_part: &str) -> Option<PathBuf> {
    if dir_part == "~/" || dir_part == "~\\" {
        return home_dir();
    }
    if let Some(rest) = dir_part.strip_prefix("~/").or_else(|| dir_part.strip_prefix("~\\")) {
        return home_dir().map(|h| h.join(rest));
    }
    None
}

fn home_dir() -> Option<PathBuf> {
    env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .map(PathBuf::from)
}

fn matches_prefix_ci(candidate: &str, prefix_lower: &str) -> bool {
    if prefix_lower.is_empty() {
        return true;
    }
    if candidate.len() < prefix_lower.len() {
        return false;
    }
    if candidate.is_ascii() && prefix_lower.is_ascii() {
        candidate.as_bytes()[..prefix_lower.len()].eq_ignore_ascii_case(prefix_lower.as_bytes())
    } else {
        candidate.to_lowercase().starts_with(prefix_lower)
    }
}

fn sort_and_dedup(items: &mut Vec<String>) {
    items.sort_unstable_by(|a, b| {
        a.to_ascii_lowercase()
            .cmp(&b.to_ascii_lowercase())
            .then_with(|| a.cmp(b))
    });
    items.dedup();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static TEST_SEQ: AtomicUsize = AtomicUsize::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
            let dir = env::temp_dir().join(format!(
                "ferris_sh_complete_{}_{}_{}",
                label,
                std::process::id(),
                seq
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("create temp dir");
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }

        fn write_file(&self, rel: &str) {
            let p = self.0.join(rel);
            if let Some(parent) = p.parent() {
                fs::create_dir_all(parent).expect("create parent");
            }
            fs::write(p, b"").expect("write file");
        }

        fn mkdir(&self, rel: &str) {
            fs::create_dir_all(self.0.join(rel)).expect("mkdir");
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn no_aliases() -> HashMap<String, String> {
        HashMap::new()
    }

    #[test]
    fn empty_input_returns_builtins_ferris_and_aliases() {
        let mut aliases = HashMap::new();
        aliases.insert("ll".to_string(), "ls -la".to_string());
        let res = complete(Path::new("."), "", &aliases);
        assert!(res.contains(&"cd".to_string()));
        assert!(res.contains(&"ls".to_string()));
        assert!(res.contains(&"ffind".to_string()));
        assert!(res.contains(&"fhelp".to_string()));
        assert!(res.contains(&"ll".to_string()));
        assert!(res.contains(&"grep".to_string()));
    }

    #[test]
    fn completes_f_commands_and_false() {
        let res = complete(Path::new("."), "f", &no_aliases());
        assert!(res.contains(&"false".to_string()));
        assert!(res.contains(&"ffind".to_string()));
        assert!(res.contains(&"fsys".to_string()));
        assert!(res.contains(&"fzip".to_string()));
        assert!(!res.contains(&"cd".to_string()));
    }

    #[test]
    fn completes_commands_case_insensitively() {
        let mut aliases = HashMap::new();
        aliases.insert("gs".to_string(), "git status".to_string());
        let res = complete(Path::new("."), "G", &aliases);
        assert!(res.contains(&"gitinfo".to_string()));
        assert!(res.contains(&"grep".to_string()));
        assert!(res.contains(&"gs".to_string()));
    }

    #[test]
    fn deduplicates_alias_matching_builtin() {
        let mut aliases = HashMap::new();
        aliases.insert("ls".to_string(), "ls -la".to_string());
        let res = complete(Path::new("."), "ls", &aliases);
        assert_eq!(res, vec!["ls".to_string()]);
    }

    #[test]
    fn completes_command_after_pipe_and_semicolon() {
        let aliases = no_aliases();
        let after_pipe = complete(Path::new("."), "ls | gr", &aliases);
        assert_eq!(after_pipe, vec!["grep".to_string()]);

        let after_semi = complete(Path::new("."), "cd src; pw", &aliases);
        assert_eq!(after_semi, vec!["pwd".to_string()]);

        let after_and = complete(Path::new("."), "true && ff", &aliases);
        assert_eq!(after_and, vec!["ffiles".to_string(), "ffind".to_string()]);
    }

    #[test]
    fn completes_args_with_files_and_dirs() {
        let tmp = TempDir::new("args");
        tmp.write_file("alpha.txt");
        tmp.write_file("Alpha2.rs");
        tmp.write_file("beta.txt");
        tmp.mkdir("assets");

        let res = complete(tmp.path(), "cat a", &no_aliases());
        let sep = if cfg!(windows) { "\\" } else { "/" };
        assert_eq!(
            res,
            vec![
                "alpha.txt".to_string(),
                "Alpha2.rs".to_string(),
                format!("assets{}", sep),
            ]
        );
    }

    #[test]
    fn completes_all_cwd_entries_after_trailing_space() {
        let tmp = TempDir::new("space");
        tmp.write_file("one.txt");
        tmp.mkdir("two");

        let res = complete(tmp.path(), "ls ", &no_aliases());
        let sep = if cfg!(windows) { "\\" } else { "/" };
        assert_eq!(res, vec!["one.txt".to_string(), format!("two{}", sep)]);
    }

    #[test]
    fn completes_nested_path_preserving_forward_slash() {
        let tmp = TempDir::new("nested_fwd");
        tmp.write_file("src/main.rs");
        tmp.write_file("src/mod.rs");
        tmp.mkdir("src/models");

        let res = complete(tmp.path(), "cat src/m", &no_aliases());
        assert_eq!(
            res,
            vec![
                "src/main.rs".to_string(),
                "src/mod.rs".to_string(),
                "src/models/".to_string(),
            ]
        );
    }

    #[test]
    fn completes_nested_path_preserving_backslash() {
        let tmp = TempDir::new("nested_back");
        tmp.write_file("src/lib.rs");
        tmp.mkdir("src/linux");

        let res = complete(tmp.path(), r"cd src\l", &no_aliases());
        let sep = if cfg!(windows) { "\\" } else { "/" };
        assert_eq!(
            res,
            vec![r"src\lib.rs".to_string(), format!(r"src\linux{}", sep)]
        );
    }

    #[test]
    fn first_word_with_path_prefix_completes_paths() {
        let tmp = TempDir::new("first_path");
        tmp.write_file("run.exe");
        tmp.write_file("readme.md");

        let res = complete(tmp.path(), "./r", &no_aliases());
        assert_eq!(res, vec!["./readme.md".to_string(), "./run.exe".to_string()]);
    }

    #[test]
    fn quoted_argument_completes_inner_path() {
        let tmp = TempDir::new("quoted");
        tmp.write_file("my file.txt");
        tmp.write_file("other.txt");

        let res = complete(tmp.path(), r#"cat "my"#, &no_aliases());
        assert_eq!(res, vec!["my file.txt".to_string()]);
    }

    #[test]
    fn nonexistent_directory_returns_empty_vec() {
        let tmp = TempDir::new("missing");
        let res = complete(tmp.path(), "ls does_not_exist/", &no_aliases());
        assert!(res.is_empty());
    }

    #[test]
    fn no_matches_returns_empty_vec() {
        let res = complete(Path::new("."), "zzzz_nonexistent_cmd", &no_aliases());
        assert!(res.is_empty());
    }

    #[test]
    fn looks_like_path_detects_dot_tilde_slash_and_drive() {
        assert!(looks_like_path("./foo"));
        assert!(looks_like_path(".."));
        assert!(looks_like_path("~/docs"));
        assert!(looks_like_path(r"a\b"));
        assert!(looks_like_path("C:"));
        assert!(looks_like_path(r"C:\Users"));
        assert!(!looks_like_path("ffind"));
        assert!(!looks_like_path(""));
    }
}
