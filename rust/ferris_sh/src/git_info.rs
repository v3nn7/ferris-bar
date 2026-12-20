//! Zero-spawn git metadata reader and built-in `gitinfo` command.
//!
//! Reads repository metadata directly from `.git` files without spawning `git.exe`.

use std::fs;
use std::path::{Path, PathBuf};

use crate::color;

/// Walk upward from `cwd` looking for a `.git` directory or gitdir file.
///
/// Returns the repository root directory containing `.git`, if found.
pub fn find_repo_root(cwd: &Path) -> Option<PathBuf> {
    let mut dir = cwd;
    loop {
        if dir.join(".git").exists() {
            return Some(dir.to_path_buf());
        }
        dir = dir.parent()?;
    }
}

/// Return the current branch name for the repository containing `cwd`.
///
/// For a detached `HEAD`, returns the 7-character short commit SHA.
/// For symbolic refs outside `refs/heads/`, returns the ref target without `ref: `.
pub fn current_branch(cwd: &Path) -> Option<String> {
    let root = find_repo_root(cwd)?;
    let git_dir = resolve_git_dir(&root)?;
    let head = read_trimmed(&git_dir.join("HEAD"))?;
    parse_branch(&head)
}

/// Return the active repository operation state, if any:
/// `"REBASE"`, `"MERGE"`, or `"CHERRY-PICK"`.
pub fn repo_state(cwd: &Path) -> Option<&'static str> {
    let root = find_repo_root(cwd)?;
    let git_dir = resolve_git_dir(&root)?;
    repo_state_in(&git_dir)
}

/// Execute the built-in `gitinfo` command if `argv[0]` matches.
///
/// Returns `None` when the command is not `gitinfo`, or `Some(exit_code)` after running it.
pub fn try_run(cwd: &Path, argv: &[String]) -> Option<i32> {
    let cmd = argv.first()?.as_str();
    if !cmd.eq_ignore_ascii_case("gitinfo") {
        return None;
    }

    let target = match argv.get(1) {
        Some(arg) => {
            let p = Path::new(arg);
            if p.is_absolute() {
                p.to_path_buf()
            } else {
                cwd.join(p)
            }
        }
        None => cwd.to_path_buf(),
    };

    let root = match find_repo_root(&target) {
        Some(r) => r,
        None => {
            eprintln!("gitinfo: not a git repository: {}", target.display());
            return Some(1);
        }
    };

    let git_dir = match resolve_git_dir(&root) {
        Some(d) => d,
        None => {
            eprintln!("gitinfo: unreadable .git metadata in {}", root.display());
            return Some(1);
        }
    };

    let head = read_trimmed(&git_dir.join("HEAD"));
    let branch = head.as_deref().and_then(parse_branch);
    let sha = head.as_deref().and_then(|h| resolve_head_sha(&git_dir, h));
    let state = repo_state_in(&git_dir);

    println!("{}   {}", color::dim("root:"), root.display());
    match branch.as_deref() {
        Some(b) => println!("{} {}", color::dim("branch:"), color::cyan(b)),
        None => println!("{} {}", color::dim("branch:"), color::dim("(unknown)")),
    }
    match sha.as_deref() {
        Some(s) => println!("{}   {}", color::dim("head:"), color::rust(s)),
        None => println!("{}   {}", color::dim("head:"), color::dim("(unborn)")),
    }
    if let Some(st) = state {
        println!("{}  {}", color::dim("state:"), color::yellow(st));
    }

    Some(0)
}

/// Resolve the actual `.git` directory path, handling both directories and `gitdir:` files
/// (used by worktrees and submodules).
fn resolve_git_dir(root: &Path) -> Option<PathBuf> {
    let dot_git = root.join(".git");
    if dot_git.is_dir() {
        return Some(dot_git);
    }
    if dot_git.is_file() {
        let content = read_trimmed(&dot_git)?;
        let raw_dir = content.strip_prefix("gitdir:")?.trim();
        if raw_dir.is_empty() {
            return None;
        }
        return Some(root.join(raw_dir));
    }
    None
}

/// Resolve the shared common directory (for worktrees with a `commondir` file).
fn resolve_common_dir(git_dir: &Path) -> PathBuf {
    if let Some(raw) = read_trimmed(&git_dir.join("commondir")) {
        if !raw.is_empty() {
            return git_dir.join(raw);
        }
    }
    git_dir.to_path_buf()
}

fn repo_state_in(git_dir: &Path) -> Option<&'static str> {
    if git_dir.join("rebase-merge").exists() || git_dir.join("rebase-apply").exists() {
        Some("REBASE")
    } else if git_dir.join("MERGE_HEAD").exists() {
        Some("MERGE")
    } else if git_dir.join("CHERRY_PICK_HEAD").exists() {
        Some("CHERRY-PICK")
    } else {
        None
    }
}

fn parse_branch(head: &str) -> Option<String> {
    if let Some(rest) = head.strip_prefix("ref:") {
        let ref_name = rest.trim();
        if let Some(branch) = ref_name.strip_prefix("refs/heads/") {
            return (!branch.is_empty()).then(|| branch.to_string());
        }
        return (!ref_name.is_empty()).then(|| ref_name.to_string());
    }
    if is_hex_sha(head) {
        return Some(short_sha(head).to_string());
    }
    None
}

fn resolve_head_sha(git_dir: &Path, head: &str) -> Option<String> {
    if let Some(rest) = head.strip_prefix("ref:") {
        let ref_name = rest.trim();
        if ref_name.is_empty() {
            return None;
        }
        if let Some(sha) = read_ref_sha(git_dir, ref_name) {
            return Some(short_sha(&sha).to_string());
        }
        let common_dir = resolve_common_dir(git_dir);
        if common_dir != git_dir {
            if let Some(sha) = read_ref_sha(&common_dir, ref_name) {
                return Some(short_sha(&sha).to_string());
            }
        }
        if let Some(sha) = read_packed_ref(&common_dir.join("packed-refs"), ref_name) {
            return Some(short_sha(&sha).to_string());
        }
        return None;
    }
    if is_hex_sha(head) {
        return Some(short_sha(head).to_string());
    }
    None
}

fn read_ref_sha(base_dir: &Path, ref_name: &str) -> Option<String> {
    let mut path = base_dir.to_path_buf();
    for part in ref_name.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return None;
        }
        path.push(part);
    }
    let val = read_trimmed(&path)?;
    is_hex_sha(&val).then_some(val)
}

fn read_packed_ref(packed_path: &Path, target_ref: &str) -> Option<String> {
    let content = fs::read_to_string(packed_path).ok()?;
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('^') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let sha = parts.next()?;
        let name = parts.next()?;
        if name == target_ref && is_hex_sha(sha) {
            return Some(sha.to_string());
        }
    }
    None
}

fn read_trimmed(path: &Path) -> Option<String> {
    let raw = fs::read_to_string(path).ok()?;
    let trimmed = raw.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

fn is_hex_sha(s: &str) -> bool {
    s.len() >= 7 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn short_sha(sha: &str) -> &str {
    &sha[..sha.len().min(7)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            static COUNTER: AtomicU64 = AtomicU64::new(0);
            let id = COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "ferris_sh_git_info_{label}_{}_{id}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("create temp dir");
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn init_fake_repo(root: &Path, head: &str) -> PathBuf {
        let git_dir = root.join(".git");
        fs::create_dir_all(git_dir.join("refs/heads")).expect("create refs/heads");
        fs::write(git_dir.join("HEAD"), head).expect("write HEAD");
        git_dir
    }

    #[test]
    fn find_repo_root_walks_up_ancestors() {
        let tmp = TempDir::new("root");
        init_fake_repo(tmp.path(), "ref: refs/heads/main\n");
        let nested = tmp.path().join("a/b/c");
        fs::create_dir_all(&nested).expect("create nested dir");

        assert_eq!(find_repo_root(&nested), Some(tmp.path().to_path_buf()));
        assert_eq!(find_repo_root(tmp.path()), Some(tmp.path().to_path_buf()));
    }

    #[test]
    fn find_repo_root_returns_none_outside_repo() {
        let tmp = TempDir::new("norepo");
        // temp_dir itself is not a git repo; verify relative to isolated dir if none above.
        if find_repo_root(tmp.path()).is_none() {
            assert_eq!(current_branch(tmp.path()), None);
            assert_eq!(repo_state(tmp.path()), None);
        }
    }

    #[test]
    fn current_branch_reads_symbolic_and_nested_refs() {
        let tmp = TempDir::new("branch");
        let git_dir = init_fake_repo(tmp.path(), "ref: refs/heads/feat/zero-spawn\n");
        fs::create_dir_all(git_dir.join("refs/heads/feat")).expect("create nested ref dir");
        fs::write(
            git_dir.join("refs/heads/feat/zero-spawn"),
            "0123456789abcdef0123456789abcdef01234567\n",
        )
        .expect("write ref sha");

        assert_eq!(
            current_branch(tmp.path()).as_deref(),
            Some("feat/zero-spawn")
        );
        let head = read_trimmed(&git_dir.join("HEAD")).unwrap();
        assert_eq!(resolve_head_sha(&git_dir, &head).as_deref(), Some("0123456"));
    }

    #[test]
    fn current_branch_handles_detached_head() {
        let tmp = TempDir::new("detached");
        let git_dir = init_fake_repo(tmp.path(), "abcdef1234567890abcdef1234567890abcdef12\n");

        assert_eq!(current_branch(tmp.path()).as_deref(), Some("abcdef1"));
        let head = read_trimmed(&git_dir.join("HEAD")).unwrap();
        assert_eq!(resolve_head_sha(&git_dir, &head).as_deref(), Some("abcdef1"));
    }

    #[test]
    fn resolve_head_sha_falls_back_to_packed_refs() {
        let tmp = TempDir::new("packed");
        let git_dir = init_fake_repo(tmp.path(), "ref: refs/heads/main\n");
        fs::write(
            git_dir.join("packed-refs"),
            "# pack-refs with: peeled fully-peeled sorted\n\
             deadbeef0123456789abcdef0123456789abcdef refs/heads/main\n\
             ^1111111111111111111111111111111111111111\n",
        )
        .expect("write packed-refs");

        let head = read_trimmed(&git_dir.join("HEAD")).unwrap();
        assert_eq!(resolve_head_sha(&git_dir, &head).as_deref(), Some("deadbee"));
    }

    #[test]
    fn repo_state_detects_merge_rebase_and_cherry_pick() {
        let tmp = TempDir::new("state");
        let git_dir = init_fake_repo(tmp.path(), "ref: refs/heads/main\n");
        assert_eq!(repo_state(tmp.path()), None);

        fs::write(git_dir.join("CHERRY_PICK_HEAD"), "0123456789abcdef\n").unwrap();
        assert_eq!(repo_state(tmp.path()), Some("CHERRY-PICK"));

        fs::write(git_dir.join("MERGE_HEAD"), "0123456789abcdef\n").unwrap();
        assert_eq!(repo_state(tmp.path()), Some("MERGE"));

        fs::create_dir_all(git_dir.join("rebase-merge")).unwrap();
        assert_eq!(repo_state(tmp.path()), Some("REBASE"));
        fs::remove_dir_all(git_dir.join("rebase-merge")).unwrap();

        fs::create_dir_all(git_dir.join("rebase-apply")).unwrap();
        assert_eq!(repo_state(tmp.path()), Some("REBASE"));
    }

    #[test]
    fn supports_worktree_gitdir_file_and_commondir() {
        let tmp = TempDir::new("worktree");
        let common = tmp.path().join("main-repo/.git");
        fs::create_dir_all(common.join("refs/heads")).unwrap();
        fs::write(
            common.join("refs/heads/wt-branch"),
            "cafebabe1234567890cafebabe1234567890cafe\n",
        )
        .unwrap();

        let wt_gitdir = common.join("worktrees/wt1");
        fs::create_dir_all(&wt_gitdir).unwrap();
        fs::write(wt_gitdir.join("HEAD"), "ref: refs/heads/wt-branch\n").unwrap();
        fs::write(wt_gitdir.join("commondir"), "../..\n").unwrap();

        let wt_root = tmp.path().join("wt1");
        fs::create_dir_all(&wt_root).unwrap();
        fs::write(
            wt_root.join(".git"),
            format!("gitdir: {}\n", wt_gitdir.display()),
        )
        .unwrap();

        assert_eq!(find_repo_root(&wt_root), Some(wt_root.clone()));
        assert_eq!(current_branch(&wt_root).as_deref(), Some("wt-branch"));
        let resolved = resolve_git_dir(&wt_root).unwrap();
        assert_eq!(
            resolve_head_sha(&resolved, "ref: refs/heads/wt-branch").as_deref(),
            Some("cafebab")
        );
    }

    #[test]
    fn try_run_dispatches_only_gitinfo() {
        let tmp = TempDir::new("cmd");
        let git_dir = init_fake_repo(tmp.path(), "ref: refs/heads/main\n");
        fs::write(
            git_dir.join("refs/heads/main"),
            "1234567890abcdef1234567890abcdef12345678\n",
        )
        .unwrap();

        assert_eq!(try_run(tmp.path(), &[]), None);
        assert_eq!(try_run(tmp.path(), &["echo".to_string()]), None);
        assert_eq!(try_run(tmp.path(), &["gitinfo".to_string()]), Some(0));
        assert_eq!(try_run(tmp.path(), &["GITINFO".to_string()]), Some(0));
    }

    #[test]
    fn try_run_returns_error_when_not_a_repo() {
        let tmp = TempDir::new("cmd_norepo");
        if find_repo_root(tmp.path()).is_none() {
            assert_eq!(try_run(tmp.path(), &["gitinfo".to_string()]), Some(1));
        }
    }
}
