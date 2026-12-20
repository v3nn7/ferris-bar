use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const FERRIS_ROOT: &str = r"C:\Users\v3nn7\.config\ferris-bar";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ToolSpec {
    alias: &'static str,
    exe: &'static str,
    detached: bool,
    usage: &'static str,
    desc: &'static str,
}

const TOOLS: &[ToolSpec] = &[
    ToolSpec {
        alias: "ffind",
        exe: "ferris-find.exe",
        detached: false,
        usage: "ffind <q>",
        desc: "Parallel DP fuzzy file/app finder",
    },
    ToolSpec {
        alias: "fdu",
        exe: "ferris-du.exe",
        detached: false,
        usage: "fdu [path]",
        desc: "Parallel disk usage bar chart",
    },
    ToolSpec {
        alias: "fsys",
        exe: "ferris-sys.exe",
        detached: false,
        usage: "fsys [--json]",
        desc: "Live CPU/RAM/drives/top-8 dashboard",
    },
    ToolSpec {
        alias: "fproc",
        exe: "ferris-proc.exe",
        detached: false,
        usage: "fproc",
        desc: "Fast process list/top/find/info/kill",
    },
    ToolSpec {
        alias: "fenv",
        exe: "ferris-env.exe",
        detached: false,
        usage: "fenv",
        desc: "Env vars & PATH validator (duplicates/missing)",
    },
    ToolSpec {
        alias: "fsvc",
        exe: "ferris-svc.exe",
        detached: false,
        usage: "fsvc",
        desc: "Fast Windows services inspector",
    },
    ToolSpec {
        alias: "fnet",
        exe: "ferris-net.exe",
        detached: false,
        usage: "fnet",
        desc: "Network info, live RX/TX speed, RTT status",
    },
    ToolSpec {
        alias: "fhash",
        exe: "ferris-hash.exe",
        detached: false,
        usage: "fhash",
        desc: "Streaming CRC32 / FNV-1a / SHA-256 checksums",
    },
    ToolSpec {
        alias: "fchk",
        exe: "ferris-checksum.exe",
        detached: false,
        usage: "fchk",
        desc: "File checksum verifier",
    },
    ToolSpec {
        alias: "fzip",
        exe: "ferris-zip.exe",
        detached: false,
        usage: "fzip",
        desc: "Fast ZIP extract/pack/list (tar.exe libarchive)",
    },
    ToolSpec {
        alias: "fclip",
        exe: "ferris-clip.exe",
        detached: false,
        usage: "fclip",
        desc: "Fast RAII clipboard get/set/hash/stats/clear",
    },
    ToolSpec {
        alias: "fwin",
        exe: "ferris-win.exe",
        detached: false,
        usage: "fwin",
        desc: "Window manager CLI (list/focus/minimize/close)",
    },
    ToolSpec {
        alias: "fwall",
        exe: "ferris-wall.exe",
        detached: false,
        usage: "fwall",
        desc: "Wallpaper get/set/clear",
    },
    ToolSpec {
        alias: "flaunch",
        exe: "ferris-launch.exe",
        detached: false,
        usage: "flaunch <app>",
        desc: "Direct ShellExecuteExW app launcher",
    },
    ToolSpec {
        alias: "ffiles",
        exe: "ferris-files.exe",
        detached: true,
        usage: "ffiles [dir]",
        desc: "Native Rust GUI Win11 File Explorer",
    },
    ToolSpec {
        alias: "fexp",
        exe: "ferris-explorer.exe",
        detached: false,
        usage: "fexp [dir]",
        desc: "Native Rust TUI File Explorer (yazi-style)",
    },
    ToolSpec {
        alias: "fcopy",
        exe: "ferris-copy.exe",
        detached: false,
        usage: "fcopy s d",
        desc: "Native Rust dark copy/move progress dialog",
    },
    ToolSpec {
        alias: "fprops",
        exe: "ferris-props.exe",
        detached: true,
        usage: "fprops <path>",
        desc: "Native Rust dark file/folder properties",
    },
    ToolSpec {
        alias: "fpick",
        exe: "ferris-picker.exe",
        detached: false,
        usage: "fpick",
        desc: "Native Rust dark folder/file picker",
    },
    ToolSpec {
        alias: "ftoast",
        exe: "ferris-toast.exe",
        detached: false,
        usage: "ftoast",
        desc: "Dark desktop toast notification",
    },
    ToolSpec {
        alias: "fbench",
        exe: "ferris-bench.exe",
        detached: false,
        usage: "fbench",
        desc: "ferris_core.dll live FFI benchmarks",
    },
    ToolSpec {
        alias: "fshell",
        exe: "ferris-shell-info.exe",
        detached: false,
        usage: "fshell",
        desc: "Explorer replacement readiness score",
    },
    ToolSpec {
        alias: "tokferris",
        exe: "tokferris.exe",
        detached: false,
        usage: "tokferris [p]",
        desc: "Fast native Rust code & file counter",
    },
    ToolSpec {
        alias: "tok",
        exe: "tokferris.exe",
        detached: false,
        usage: "tok [path]",
        desc: "Alias for tokferris code counter",
    },
    ToolSpec {
        alias: "fsettings",
        exe: "ferris-settings.exe",
        detached: true,
        usage: "fsettings",
        desc: "Native Rust dark Win11 Settings clone",
    },
    ToolSpec {
        alias: "ferrisfetch",
        exe: "ferrisfetch.exe",
        detached: false,
        usage: "ferrisfetch",
        desc: "Fast native Rust digit-Ferris sysinfo",
    },
    ToolSpec {
        alias: "fetch",
        exe: "ferrisfetch.exe",
        detached: false,
        usage: "fetch",
        desc: "Alias for ferrisfetch sysinfo banner",
    },
];

fn lookup_tool(cmd: &str) -> Option<&'static ToolSpec> {
    let lower = cmd.to_ascii_lowercase();
    TOOLS.iter().find(|t| t.alias == lower)
}

fn resolve_exe(root: &Path, cmd: &str) -> Option<(PathBuf, &'static ToolSpec)> {
    let spec = lookup_tool(cmd)?;
    let path = root.join(spec.exe);
    if path.is_file() {
        Some((path, spec))
    } else {
        None
    }
}

fn print_help() {
    let use_color = std::env::var_os("NO_COLOR").is_none();
    if use_color {
        println!("\n\x1b[38;2;247;118;46mFerrisShell Rust Turbo Commands:\x1b[0m");
    } else {
        println!("\nFerrisShell Rust Turbo Commands:");
    }
    for tool in TOOLS {
        println!("  {:<14} - {} ({})", tool.usage, tool.desc, tool.exe);
    }
    println!("  {:<14} - Show this Ferris command list\n", "fhelp");
}

fn try_run_with_root(root: &Path, cwd: &Path, argv: &[String]) -> Option<i32> {
    let cmd = argv.first()?.as_str();
    if cmd.eq_ignore_ascii_case("fhelp") {
        print_help();
        return Some(0);
    }

    let (exe_path, spec) = resolve_exe(root, cmd)?;
    let args = &argv[1..];

    let mut command = Command::new(&exe_path);
    command.args(args).current_dir(cwd);

    if spec.detached {
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        match command.spawn() {
            Ok(_) => Some(0),
            Err(e) => {
                eprintln!("ferris-sh: failed to launch {}: {e}", exe_path.display());
                Some(1)
            }
        }
    } else {
        match command.status() {
            Ok(status) => Some(status.code().unwrap_or(1)),
            Err(e) => {
                eprintln!("ferris-sh: failed to run {}: {e}", exe_path.display());
                Some(1)
            }
        }
    }
}

/// Dispatch a Ferris command alias to its corresponding `ferris-*.exe` tool
/// under `C:\Users\v3nn7\.config\ferris-bar\`.
///
/// Returns `None` if `argv` is empty, not a known Ferris command, or the
/// target executable does not exist.
pub fn try_run(cwd: &Path, argv: &[String]) -> Option<i32> {
    try_run_with_root(Path::new(FERRIS_ROOT), cwd, argv)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_argv_returns_none() {
        assert_eq!(try_run(Path::new("."), &[]), None);
    }

    #[test]
    fn unknown_command_returns_none() {
        let argv = vec!["git".to_string(), "status".to_string()];
        assert_eq!(try_run(Path::new("."), &argv), None);
        assert!(lookup_tool("ls").is_none());
        assert!(lookup_tool("ferris-find").is_none());
    }

    #[test]
    fn all_22_exe_aliases_registered_and_unique() {
        let expected = [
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
            ("fshell", "ferris-shell-info.exe"),
            ("tokferris", "tokferris.exe"),
            ("tok", "tokferris.exe"),
            ("fsettings", "ferris-settings.exe"),
            ("ferrisfetch", "ferrisfetch.exe"),
            ("fetch", "ferrisfetch.exe"),
        ];
        assert_eq!(TOOLS.len(), expected.len());
        for (alias, exe) in expected {
            let spec = lookup_tool(alias).expect("alias must exist");
            assert_eq!(spec.exe, exe);
            assert!(lookup_tool(&alias.to_ascii_uppercase()).is_some());
        }
    }

    #[test]
    fn gui_tools_are_detached_and_tui_cli_wait() {
        assert!(lookup_tool("ffiles").unwrap().detached);
        assert!(lookup_tool("fprops").unwrap().detached);
        assert!(lookup_tool("fsettings").unwrap().detached);
        assert!(!lookup_tool("fexp").unwrap().detached);
        assert!(!lookup_tool("fpick").unwrap().detached);
        assert!(!lookup_tool("ffind").unwrap().detached);
        assert!(!lookup_tool("fcopy").unwrap().detached);
    }

    #[test]
    fn missing_exe_returns_none() {
        let missing_root = Path::new(r"C:\__ferris_nonexistent_test_dir__");
        let argv = vec!["ffind".to_string(), "cargo".to_string()];
        assert_eq!(resolve_exe(missing_root, "ffind"), None);
        assert_eq!(try_run_with_root(missing_root, Path::new("."), &argv), None);
    }

    #[test]
    fn fhelp_succeeds_even_with_missing_root() {
        let missing_root = Path::new(r"C:\__ferris_nonexistent_test_dir__");
        let argv = vec!["fhelp".to_string()];
        assert_eq!(
            try_run_with_root(missing_root, Path::new("."), &argv),
            Some(0)
        );
        let upper = vec!["FHELP".to_string()];
        assert_eq!(
            try_run_with_root(missing_root, Path::new("."), &upper),
            Some(0)
        );
    }

    #[test]
    fn deployed_exes_resolve_when_present() {
        let root = Path::new(FERRIS_ROOT);
        if root.is_dir() {
            for tool in TOOLS {
                let resolved = resolve_exe(root, tool.alias);
                assert!(
                    resolved.is_some(),
                    "expected {} to exist at {}",
                    tool.alias,
                    root.join(tool.exe).display()
                );
            }
        }
    }
}
