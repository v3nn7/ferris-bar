//! Argument expansion: tilde (`~`), environment variables (`$VAR`, `$env:VAR`,
//! `${VAR}`, `%VAR%`), and simple single-segment globbing against `cwd`.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

/// Expands each element of `argv` in order:
/// 1. Leading `~` to the user's home directory (`HOME` or `USERPROFILE`).
/// 2. Environment variables: `$env:VAR`, `${VAR}`, `$VAR`, and `%VAR%`.
///    Unset `$`-style variables expand to `""`; unset `%VAR%` stays literal.
/// 3. Simple single-segment globbing (`*` and `?`) against `cwd`.
///    Matches are sorted; unmatched patterns remain literal.
pub fn expand_argv(
    cwd: &Path,
    argv: &[String],
    env_overrides: &HashMap<String, String>,
) -> Vec<String> {
    let mut out = Vec::with_capacity(argv.len());

    for arg in argv {
        let tilde_expanded = expand_tilde(arg, env_overrides);
        let env_expanded = expand_env(&tilde_expanded, env_overrides);

        if is_single_segment_glob(&env_expanded) {
            let matches = glob_dir(cwd, &env_expanded);
            if !matches.is_empty() {
                out.extend(matches);
                continue;
            }
        }

        out.push(env_expanded);
    }

    out
}

fn lookup_env(name: &str, env_overrides: &HashMap<String, String>) -> Option<String> {
    if let Some(val) = env_overrides.get(name) {
        return Some(val.clone());
    }

    if cfg!(windows) {
        if let Some((_, val)) = env_overrides
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
        {
            return Some(val.clone());
        }
    }

    std::env::var(name).ok()
}

fn home_dir(env_overrides: &HashMap<String, String>) -> Option<String> {
    lookup_env("HOME", env_overrides).or_else(|| lookup_env("USERPROFILE", env_overrides))
}

fn expand_tilde(arg: &str, env_overrides: &HashMap<String, String>) -> String {
    if arg == "~" {
        return home_dir(env_overrides).unwrap_or_else(|| arg.to_string());
    }

    if let Some(rest) = arg.strip_prefix("~/").or_else(|| arg.strip_prefix("~\\")) {
        if let Some(home) = home_dir(env_overrides) {
            let sep = if arg.starts_with("~\\") { '\\' } else { '/' };
            let trimmed_home = home.trim_end_matches(['/', '\\']);
            return format!("{trimmed_home}{sep}{rest}");
        }
    }

    arg.to_string()
}

fn is_ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

fn is_ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn expand_env(input: &str, env_overrides: &HashMap<String, String>) -> String {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        match chars[i] {
            '$' => {
                // ${VAR}
                if i + 1 < chars.len() && chars[i + 1] == '{' {
                    if let Some(close_rel) = chars[i + 2..].iter().position(|&c| c == '}') {
                        let name: String = chars[i + 2..i + 2 + close_rel].iter().collect();
                        if !name.is_empty() && name.chars().all(|c| is_ident_char(c) || c == ':') {
                            let lookup_name = strip_env_prefix(&name).unwrap_or(&name);
                            if !lookup_name.is_empty() {
                                if let Some(val) = lookup_env(lookup_name, env_overrides) {
                                    out.push_str(&val);
                                }
                                i += 2 + close_rel + 1;
                                continue;
                            }
                        }
                    }
                    out.push('$');
                    i += 1;
                    continue;
                }

                // $env:VAR (case-insensitive prefix)
                if has_env_prefix(&chars[i + 1..]) {
                    let start = i + 1 + 4; // skip "env:"
                    let mut end = start;
                    while end < chars.len() && is_ident_char(chars[end]) {
                        end += 1;
                    }
                    if end > start {
                        let name: String = chars[start..end].iter().collect();
                        if let Some(val) = lookup_env(&name, env_overrides) {
                            out.push_str(&val);
                        }
                        i = end;
                        continue;
                    }
                    out.push('$');
                    i += 1;
                    continue;
                }

                // $VAR
                if i + 1 < chars.len() && is_ident_start(chars[i + 1]) {
                    let start = i + 1;
                    let mut end = start + 1;
                    while end < chars.len() && is_ident_char(chars[end]) {
                        end += 1;
                    }
                    let name: String = chars[start..end].iter().collect();
                    if let Some(val) = lookup_env(&name, env_overrides) {
                        out.push_str(&val);
                    }
                    i = end;
                    continue;
                }

                out.push('$');
                i += 1;
            }
            '%' => {
                if let Some(close_rel) = chars[i + 1..].iter().position(|&c| c == '%') {
                    if close_rel > 0 {
                        let name: String = chars[i + 1..i + 1 + close_rel].iter().collect();
                        if !name.chars().any(char::is_whitespace) {
                            if let Some(val) = lookup_env(&name, env_overrides) {
                                out.push_str(&val);
                            } else {
                                out.push('%');
                                out.push_str(&name);
                                out.push('%');
                            }
                            i += close_rel + 2;
                            continue;
                        }
                    }
                }
                out.push('%');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }

    out
}

fn has_env_prefix(rest: &[char]) -> bool {
    rest.len() >= 4
        && rest[0].eq_ignore_ascii_case(&'e')
        && rest[1].eq_ignore_ascii_case(&'n')
        && rest[2].eq_ignore_ascii_case(&'v')
        && rest[3] == ':'
}

fn strip_env_prefix(name: &str) -> Option<&str> {
    if name.len() >= 4 && name[..4].eq_ignore_ascii_case("env:") {
        Some(&name[4..])
    } else {
        None
    }
}

fn is_single_segment_glob(s: &str) -> bool {
    (s.contains('*') || s.contains('?')) && !s.contains('/') && !s.contains('\\')
}

fn glob_dir(cwd: &Path, pattern: &str) -> Vec<String> {
    let entries = match fs::read_dir(cwd) {
        Ok(e) => e,
        Err(_) => return Vec::new(),
    };

    let match_hidden = pattern.starts_with('.');
    let mut matches = Vec::new();

    for entry in entries.flatten() {
        let name = match entry.file_name().into_string() {
            Ok(n) => n,
            Err(_) => continue,
        };
        if !match_hidden && name.starts_with('.') {
            continue;
        }
        if glob_match(pattern, &name) {
            matches.push(name);
        }
    }

    matches.sort();
    matches
}

fn glob_match(pattern: &str, text: &str) -> bool {
    let pat: Vec<char> = if cfg!(windows) {
        pattern.chars().flat_map(char::to_lowercase).collect()
    } else {
        pattern.chars().collect()
    };
    let txt: Vec<char> = if cfg!(windows) {
        text.chars().flat_map(char::to_lowercase).collect()
    } else {
        text.chars().collect()
    };

    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star_idx: Option<usize> = None;
    let mut match_ti = 0usize;

    while ti < txt.len() {
        if pi < pat.len() && (pat[pi] == '?' || pat[pi] == txt[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < pat.len() && pat[pi] == '*' {
            star_idx = Some(pi);
            match_ti = ti;
            pi += 1;
        } else if let Some(si) = star_idx {
            pi = si + 1;
            match_ti += 1;
            ti = match_ti;
        } else {
            return false;
        }
    }

    while pi < pat.len() && pat[pi] == '*' {
        pi += 1;
    }

    pi == pat.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn s(val: &str) -> String {
        val.to_string()
    }

    fn make_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "ferris_sh_expand_{}_{}_{}",
            label,
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn expands_tilde_forms() {
        let mut env = HashMap::new();
        env.insert(s("HOME"), s("C:\\Users\\ferris"));
        let cwd = Path::new(".");

        let argv = vec![
            s("~"),
            s("~/src/main.rs"),
            s("~\\docs\\note.txt"),
            s("not~home"),
        ];
        let got = expand_argv(cwd, &argv, &env);
        assert_eq!(
            got,
            vec![
                "C:\\Users\\ferris",
                "C:\\Users\\ferris/src/main.rs",
                "C:\\Users\\ferris\\docs\\note.txt",
                "not~home",
            ]
        );
    }

    #[test]
    fn expands_tilde_using_userprofile_fallback() {
        let mut env = HashMap::new();
        env.insert(s("USERPROFILE"), s("C:\\Users\\crab\\"));
        let cwd = Path::new(".");

        // Only run if HOME is not overriding in the process env
        if std::env::var_os("HOME").is_none() {
            let got = expand_argv(cwd, &[s("~/bin")], &env);
            assert_eq!(got, vec!["C:\\Users\\crab/bin"]);
        } else {
            let got = expand_argv(cwd, &[s("~")], &env);
            assert!(!got[0].is_empty());
        }
    }

    #[test]
    fn expands_dollar_env_and_percent_vars() {
        let mut env = HashMap::new();
        env.insert(s("FOO"), s("bar"));
        env.insert(s("NUM"), s("42"));
        env.insert(s("EMPTY_TEST"), s(""));
        let cwd = Path::new(".");

        let argv = vec![
            s("$FOO"),
            s("pre-$FOO-post"),
            s("$env:NUM"),
            s("$ENV:FOO"),
            s("${FOO}_ok"),
            s("${env:NUM}"),
            s("%FOO%"),
            s("x%NUM%y"),
            s("$UNSET_FERRIS_XYZ"),
            s("%UNSET_FERRIS_XYZ%"),
            s("$"),
            s("$env:"),
            s("100%"),
        ];

        let got = expand_argv(cwd, &argv, &env);
        assert_eq!(
            got,
            vec![
                "bar",
                "pre-bar-post",
                "42",
                "bar",
                "bar_ok",
                "42",
                "bar",
                "x42y",
                "",
                "%UNSET_FERRIS_XYZ%",
                "$",
                "$env:",
                "100%",
            ]
        );
    }

    #[test]
    fn env_override_takes_precedence_over_process_env() {
        let mut env = HashMap::new();
        env.insert(s("PATH"), s("/custom/bin"));
        let cwd = Path::new(".");

        let got = expand_argv(cwd, &[s("$PATH"), s("$env:PATH"), s("%PATH%")], &env);
        assert_eq!(got, vec!["/custom/bin", "/custom/bin", "/custom/bin"]);
    }

    #[test]
    fn globs_single_segment_patterns_in_cwd() {
        let dir = make_temp_dir("glob");
        for name in ["alpha.rs", "beta.rs", "foo1.txt", "foo2.exe", ".hidden.rs"] {
            fs::write(dir.join(name), "").expect("create file");
        }

        let env = HashMap::new();
        let got_rs = expand_argv(&dir, &[s("*.rs")], &env);
        assert_eq!(got_rs, vec!["alpha.rs", "beta.rs"]);

        let got_exe = expand_argv(&dir, &[s("*.exe")], &env);
        assert_eq!(got_exe, vec!["foo2.exe"]);

        let got_foo = expand_argv(&dir, &[s("foo*")], &env);
        assert_eq!(got_foo, vec!["foo1.txt", "foo2.exe"]);

        let got_hidden = expand_argv(&dir, &[s(".*.rs")], &env);
        assert_eq!(got_hidden, vec![".hidden.rs"]);

        let got_q = expand_argv(&dir, &[s("foo?.txt")], &env);
        assert_eq!(got_q, vec!["foo1.txt"]);

        let got_nomatch = expand_argv(&dir, &[s("*.nomatch")], &env);
        assert_eq!(got_nomatch, vec!["*.nomatch"]);

        // Multi-segment pattern should not be globbed
        let got_multi = expand_argv(&dir, &[s("src/*.rs")], &env);
        assert_eq!(got_multi, vec!["src/*.rs"]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn expands_env_then_globs() {
        let dir = make_temp_dir("env_glob");
        fs::write(dir.join("main.rs"), "").expect("create file");
        fs::write(dir.join("lib.rs"), "").expect("create file");

        let mut env = HashMap::new();
        env.insert(s("EXT"), s("rs"));

        let got = expand_argv(&dir, &[s("*.$EXT")], &env);
        assert_eq!(got, vec!["lib.rs", "main.rs"]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn glob_match_edge_cases() {
        assert!(glob_match("*", ""));
        assert!(glob_match("*", "anything"));
        assert!(glob_match("a*b*c", "abc"));
        assert!(glob_match("a*b*c", "aXXbYYc"));
        assert!(!glob_match("a*b*c", "aXXbYYd"));
        assert!(glob_match("a?c", "abc"));
        assert!(!glob_match("a?c", "ac"));
        assert!(glob_match("foo", "foo"));
        if cfg!(windows) {
            assert!(glob_match("*.RS", "main.rs"));
        }
    }

    #[test]
    fn empty_argv_returns_empty_vec() {
        let got = expand_argv(Path::new("."), &[], &HashMap::new());
        assert!(got.is_empty());
    }
}
