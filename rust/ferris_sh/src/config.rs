use std::collections::HashMap;
use std::fs;
use std::path::Path;

const CONFIG_PATH: &str = r"C:\Users\v3nn7\.config\ferris-bar\ferris-sh.ini";

#[derive(Debug, Clone)]
pub struct ShellConfig {
    pub aliases: HashMap<String, String>,
    pub startup_cmds: Vec<String>,
}

impl Default for ShellConfig {
    fn default() -> Self {
        Self {
            aliases: default_aliases(),
            startup_cmds: Vec::new(),
        }
    }
}

pub fn load() -> ShellConfig {
    load_from(Path::new(CONFIG_PATH))
}

fn load_from(path: &Path) -> ShellConfig {
    match fs::read_to_string(path) {
        Ok(content) => parse_config(&content),
        Err(_) => ShellConfig::default(),
    }
}

fn default_aliases() -> HashMap<String, String> {
    let mut map = HashMap::new();
    let defaults = [
        ("ll", "ls -l"),
        ("la", "ls -a"),
        ("..", "cd .."),
        ("...", "cd ../.."),
        ("cls", "clear"),
        ("h", "history"),
    ];
    for (name, cmd) in defaults {
        map.insert(name.to_string(), cmd.to_string());
    }
    map
}

fn parse_config(content: &str) -> ShellConfig {
    let mut cfg = ShellConfig::default();
    let mut section = String::new();

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }

        if let Some(rest) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            section = rest.trim().to_ascii_lowercase();
            continue;
        }

        if let Some(alias_body) = strip_keyword(line, "alias") {
            if let Some((name, cmd)) = parse_alias_kv(alias_body) {
                cfg.aliases.insert(name, cmd);
            }
            continue;
        }

        if let Some(startup_body) = strip_startup(line) {
            if !startup_body.is_empty() {
                cfg.startup_cmds.push(startup_body.to_string());
            }
            continue;
        }

        match section.as_str() {
            "aliases" => {
                if let Some((name, cmd)) = parse_alias_kv(line) {
                    cfg.aliases.insert(name, cmd);
                }
            }
            "startup" => {
                cfg.startup_cmds.push(line.to_string());
            }
            _ => {}
        }
    }

    cfg
}

fn strip_keyword<'a>(line: &'a str, kw: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(kw)?;
    if rest.starts_with(char::is_whitespace) {
        Some(rest.trim_start())
    } else {
        None
    }
}

fn strip_startup(line: &str) -> Option<&str> {
    if let Some(rest) = strip_keyword(line, "startup") {
        return Some(rest.trim());
    }
    if let Some(rest) = line.strip_prefix("startup") {
        let rest = rest.trim_start();
        if let Some(val) = rest.strip_prefix('=') {
            return Some(val.trim());
        }
    }
    None
}

fn parse_alias_kv(s: &str) -> Option<(String, String)> {
    let (raw_name, raw_cmd) = s.split_once('=')?;
    let name = raw_name.trim();
    let cmd = strip_outer_quotes(raw_cmd.trim());
    if name.is_empty() || cmd.is_empty() {
        return None;
    }
    Some((name.to_string(), cmd.to_string()))
}

fn strip_outer_quotes(s: &str) -> &str {
    if s.len() >= 2 {
        let bytes = s.as_bytes();
        let first = bytes[0];
        let last = bytes[bytes.len() - 1];
        if (first == b'"' && last == b'"') || (first == b'\'' && last == b'\'') {
            return &s[1..s.len() - 1];
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn default_contains_helpful_aliases() {
        let cfg = ShellConfig::default();
        assert_eq!(cfg.aliases.get("ll").map(String::as_str), Some("ls -l"));
        assert_eq!(cfg.aliases.get("la").map(String::as_str), Some("ls -a"));
        assert_eq!(cfg.aliases.get("..").map(String::as_str), Some("cd .."));
        assert!(cfg.startup_cmds.is_empty());
    }

    #[test]
    fn parses_alias_lines_and_ignores_comments() {
        let ini = r#"
# Comment line
; Another comment

alias gs=git status
alias gp="git pull --rebase"
alias hi='echo hello'
alias ll=ls -la
"#;
        let cfg = parse_config(ini);
        assert_eq!(cfg.aliases.get("gs").map(String::as_str), Some("git status"));
        assert_eq!(
            cfg.aliases.get("gp").map(String::as_str),
            Some("git pull --rebase")
        );
        assert_eq!(cfg.aliases.get("hi").map(String::as_str), Some("echo hello"));
        // Overrides default
        assert_eq!(cfg.aliases.get("ll").map(String::as_str), Some("ls -la"));
        // Keeps untouched defaults
        assert_eq!(cfg.aliases.get("la").map(String::as_str), Some("ls -a"));
    }

    #[test]
    fn parses_sections_and_startup_cmds() {
        let ini = r#"
startup echo top

[aliases]
d = dir /w

[startup]
echo first
# skip comment
echo second

[general]
startup=echo third
"#;
        let cfg = parse_config(ini);
        assert_eq!(cfg.aliases.get("d").map(String::as_str), Some("dir /w"));
        assert_eq!(
            cfg.startup_cmds,
            vec!["echo top", "echo first", "echo second", "echo third"]
        );
    }

    #[test]
    fn skips_malformed_alias_lines() {
        let ini = r#"
alias broken
alias =cmd
alias empty=
alias ok=echo ok
"#;
        let cfg = parse_config(ini);
        assert!(!cfg.aliases.contains_key("broken"));
        assert!(!cfg.aliases.contains_key(""));
        assert!(!cfg.aliases.contains_key("empty"));
        assert_eq!(cfg.aliases.get("ok").map(String::as_str), Some("echo ok"));
    }

    #[test]
    fn load_from_missing_file_returns_defaults() {
        let missing = PathBuf::from(r"C:\__ferris_sh_nonexistent_test_dir__\missing.ini");
        let cfg = load_from(&missing);
        assert_eq!(cfg.aliases.get("ll").map(String::as_str), Some("ls -l"));
        assert!(cfg.startup_cmds.is_empty());
    }

    #[test]
    fn load_does_not_panic() {
        let cfg = load();
        assert!(!cfg.aliases.is_empty());
    }
}
