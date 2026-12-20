use std::fs;
use std::path::{Path, PathBuf};

use crate::color;

const ELAPSED_THRESHOLD_MS: u128 = 20;
const MAX_DISPLAY_SEGMENTS: usize = 4;

/// Render the interactive shell prompt.
///
/// Format: `ferris <cwd> [<branch>] [<elapsed>ms] > `
pub fn render(cwd: &Path, last_exit: i32, elapsed_ms: u128) -> String {
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from);
    render_with_home(cwd, home.as_deref(), last_exit, elapsed_ms)
}

fn render_with_home(cwd: &Path, home: Option<&Path>, last_exit: i32, elapsed_ms: u128) -> String {
    let brand = color::rust("ferris");
    let dir = color::cyan(&shorten_cwd(cwd, home));

    let branch_part = git_branch(cwd)
        .map(|b| format!(" {}", color::yellow(&format!("({b})"))))
        .unwrap_or_default();

    let elapsed_part = if elapsed_ms >= ELAPSED_THRESHOLD_MS {
        format!(" {}", color::dim(&format!("{elapsed_ms}ms")))
    } else {
        String::new()
    };

    let arrow = if last_exit == 0 {
        color::green(">")
    } else {
        color::red(">")
    };

    format!("{brand} {dir}{branch_part}{elapsed_part} {arrow} ")
}

/// Shorten `cwd` by replacing `home` (`%USERPROFILE%`) with `~` and collapsing
/// deeply nested middle segments when there are more than `MAX_DISPLAY_SEGMENTS`.
fn shorten_cwd(cwd: &Path, home: Option<&Path>) -> String {
    let raw = cwd.to_string_lossy();
    let sep = if cfg!(windows) { '\\' } else { '/' };

    let (prefix, rest) = if let Some(h) = home {
        let h_str = h.to_string_lossy();
        if let Some(stripped) = strip_path_prefix(&raw, &h_str) {
            ("~".to_string(), stripped)
        } else {
            split_root(&raw)
        }
    } else {
        split_root(&raw)
    };

    let segments: Vec<&str> = rest
        .split(['\\', '/'])
        .filter(|s| !s.is_empty())
        .collect();

    if segments.is_empty() {
        return prefix;
    }

    let display_tail = if segments.len() > MAX_DISPLAY_SEGMENTS {
        format!(
            "...{sep}{}{sep}{}",
            segments[segments.len() - 2],
            segments[segments.len() - 1]
        )
    } else {
        segments.join(&sep.to_string())
    };

    if prefix.ends_with(sep) || prefix.is_empty() {
        format!("{prefix}{display_tail}")
    } else {
        format!("{prefix}{sep}{display_tail}")
    }
}

fn split_root(path: &str) -> (String, String) {
    let bytes = path.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let rest = path[2..].trim_start_matches(['\\', '/']);
        if path.len() >= 3 && (bytes[2] == b'\\' || bytes[2] == b'/') {
            return (format!("{}\\", &path[..2]), rest.to_string());
        }
        return (path[..2].to_string(), rest.to_string());
    }
    if path.starts_with('/') {
        return ("/".to_string(), path[1..].to_string());
    }
    (String::new(), path.to_string())
}

fn strip_path_prefix(path: &str, prefix: &str) -> Option<String> {
    let p_norm = path.trim_end_matches(['\\', '/']).replace('/', "\\");
    let h_norm = prefix.trim_end_matches(['\\', '/']).replace('/', "\\");
    if h_norm.is_empty() {
        return None;
    }

    let matches = if cfg!(windows) {
        p_norm.len() >= h_norm.len()
            && p_norm[..h_norm.len()].eq_ignore_ascii_case(&h_norm)
    } else {
        p_norm.starts_with(&h_norm)
    };

    if !matches {
        return None;
    }

    let rest = &p_norm[h_norm.len()..];
    if rest.is_empty() {
        return Some(String::new());
    }
    if rest.starts_with('\\') {
        return Some(rest[1..].to_string());
    }
    None
}

/// Zero-spawn git branch reader: walks upward from `cwd` and reads `.git/HEAD`
/// directly (also supporting `.git` files used by worktrees/submodules).
fn git_branch(cwd: &Path) -> Option<String> {
    for dir in cwd.ancestors() {
        let dot_git = dir.join(".git");
        let head_path = if dot_git.is_dir() {
            dot_git.join("HEAD")
        } else if dot_git.is_file() {
            let content = fs::read_to_string(&dot_git).ok()?;
            let gitdir = parse_gitdir_file(&content, dir)?;
            gitdir.join("HEAD")
        } else {
            continue;
        };

        let head = fs::read_to_string(head_path).ok()?;
        return parse_head(&head);
    }
    None
}

fn parse_gitdir_file(content: &str, base_dir: &Path) -> Option<PathBuf> {
    let line = content.lines().next()?.trim();
    let raw = line.strip_prefix("gitdir:")?.trim();
    if raw.is_empty() {
        return None;
    }
    let path = PathBuf::from(raw);
    if path.is_absolute() {
        Some(path)
    } else {
        Some(base_dir.join(path))
    }
}

fn parse_head(content: &str) -> Option<String> {
    let trimmed = content.trim();
    if let Some(branch) = trimmed.strip_prefix("ref: refs/heads/") {
        if !branch.is_empty() {
            return Some(branch.to_string());
        }
    }
    if let Some(r) = trimmed.strip_prefix("ref: ") {
        let r = r.trim();
        if !r.is_empty() {
            return Some(r.strip_prefix("refs/").unwrap_or(r).to_string());
        }
    }
    if trimmed.len() >= 7 && trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        return Some(trimmed[..7].to_string());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("ferris_prompt_test_{name}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn shorten_cwd_home_exact_and_subpath() {
        let home = Path::new(r"C:\Users\alice");
        assert_eq!(shorten_cwd(home, Some(home)), "~");
        assert_eq!(
            shorten_cwd(Path::new(r"C:\Users\alice\projects\ferris"), Some(home)),
            r"~\projects\ferris"
        );
    }

    #[test]
    fn shorten_cwd_case_insensitive_on_windows() {
        let home = Path::new(r"C:\Users\Alice");
        let cwd = Path::new(r"c:\users\alice\docs");
        if cfg!(windows) {
            assert_eq!(shorten_cwd(cwd, Some(home)), r"~\docs");
        }
    }

    #[test]
    fn shorten_cwd_does_not_match_partial_username() {
        let home = Path::new(r"C:\Users\al");
        let cwd = Path::new(r"C:\Users\alice\docs");
        assert_eq!(shorten_cwd(cwd, Some(home)), r"C:\Users\alice\docs");
    }

    #[test]
    fn shorten_cwd_collapses_deep_paths() {
        let home = Path::new(r"C:\Users\alice");
        let cwd = Path::new(r"C:\Users\alice\a\b\c\d\e");
        let expected = if cfg!(windows) { r"~\...\d\e" } else { "~/.../d/e" };
        assert_eq!(shorten_cwd(cwd, Some(home)), expected);
    }

    #[test]
    fn parse_head_branch_and_detached() {
        assert_eq!(
            parse_head("ref: refs/heads/main\n"),
            Some("main".to_string())
        );
        assert_eq!(
            parse_head("ref: refs/heads/feat/prompt\r\n"),
            Some("feat/prompt".to_string())
        );
        assert_eq!(
            parse_head("ref: refs/tags/v1.0.0\n"),
            Some("tags/v1.0.0".to_string())
        );
        assert_eq!(
            parse_head("0123456789abcdef0123456789abcdef01234567\n"),
            Some("0123456".to_string())
        );
        assert_eq!(parse_head(""), None);
    }

    #[test]
    fn git_branch_walks_upward() {
        let root = make_temp_dir("walk");
        let git_dir = root.join(".git");
        let nested = root.join("src").join("deep");
        fs::create_dir_all(&git_dir).unwrap();
        fs::create_dir_all(&nested).unwrap();
        fs::write(git_dir.join("HEAD"), "ref: refs/heads/develop\n").unwrap();

        assert_eq!(git_branch(&nested), Some("develop".to_string()));
        assert_eq!(git_branch(&root), Some("develop".to_string()));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn git_branch_supports_gitdir_file() {
        let root = make_temp_dir("worktree");
        let actual_git = root.join("actual_git");
        let work = root.join("wt");
        fs::create_dir_all(&actual_git).unwrap();
        fs::create_dir_all(&work).unwrap();
        fs::write(actual_git.join("HEAD"), "ref: refs/heads/wt-branch\n").unwrap();
        fs::write(work.join(".git"), "gitdir: ../actual_git\n").unwrap();

        assert_eq!(git_branch(&work), Some("wt-branch".to_string()));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn render_includes_elapsed_only_at_or_above_threshold() {
        let dir = make_temp_dir("render");
        let fast = render_with_home(&dir, None, 0, 19);
        assert!(fast.contains("ferris"));
        assert!(!fast.contains("19ms"));
        assert!(fast.contains('>'));

        let slow = render_with_home(&dir, None, 0, 20);
        assert!(slow.contains("20ms"));

        let err = render_with_home(&dir, None, 1, 150);
        assert!(err.contains("150ms"));
        assert!(err.contains('>'));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn render_public_api_works() {
        let s = render(Path::new("."), 0, 0);
        assert!(s.contains("ferris"));
        assert!(s.contains('>'));
    }
}
