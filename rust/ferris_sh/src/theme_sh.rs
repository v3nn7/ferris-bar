//! Shell theme definitions, ASCII Ferris banner, and `banner`/`ver`/`about` commands.
//!
//! Zero external crates — `std` only. Respects `NO_COLOR` via [`crate::color::enabled`].

use crate::color;

const VERSION: &str = env!("CARGO_PKG_VERSION");

const CODE_RUST: &str = "38;5;208";
const CODE_GREEN: &str = "32";
const CODE_RED: &str = "31";
const CODE_DIM: &str = "2";
const CODE_CYAN: &str = "36";

/// Available interactive prompt themes for `ferris-sh`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PromptTheme {
    /// Branded prompt: `ferris <cwd> > ` with Rust orange branding.
    #[default]
    Ferris,
    /// Compact prompt: `<cwd> > ` with exit-status arrow.
    Minimal,
    /// Classic uncolored prompt: `<cwd>> `.
    Classic,
}

impl PromptTheme {
    /// All supported prompt themes in display order.
    pub const fn all() -> &'static [PromptTheme] {
        &[Self::Ferris, Self::Minimal, Self::Classic]
    }

    /// Parse a theme name (ASCII case-insensitive, trimmed).
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "ferris" => Some(Self::Ferris),
            "minimal" => Some(Self::Minimal),
            "classic" => Some(Self::Classic),
            _ => None,
        }
    }

    /// Canonical lowercase name of this theme.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ferris => "ferris",
            Self::Minimal => "minimal",
            Self::Classic => "classic",
        }
    }

    /// Render a prompt string for `cwd` and `last_exit`, respecting `NO_COLOR`.
    pub fn format_prompt(self, cwd: &str, last_exit: i32) -> String {
        self.format_prompt_with_color(cwd, last_exit, color::enabled())
    }

    fn format_prompt_with_color(self, cwd: &str, last_exit: i32, use_color: bool) -> String {
        let arrow_code = if last_exit == 0 { CODE_GREEN } else { CODE_RED };
        match self {
            Self::Ferris => format!(
                "{} {} {} ",
                paint(use_color, CODE_RUST, "ferris"),
                paint(use_color, CODE_CYAN, cwd),
                paint(use_color, arrow_code, ">"),
            ),
            Self::Minimal => format!(
                "{} {} ",
                paint(use_color, CODE_CYAN, cwd),
                paint(use_color, arrow_code, ">"),
            ),
            Self::Classic => format!("{cwd}> "),
        }
    }
}

fn paint(use_color: bool, code: &str, text: &str) -> String {
    if !use_color || text.is_empty() {
        return text.to_owned();
    }
    format!("\x1b[{code}m{text}\x1b[0m")
}

/// Build the compact ASCII Ferris startup banner with version info.
///
/// Automatically strips ANSI escape sequences when `NO_COLOR` is set or VT output is disabled.
pub fn banner() -> String {
    banner_with_color(color::enabled())
}

fn banner_with_color(use_color: bool) -> String {
    let crab_1 = paint(use_color, CODE_RUST, "    _~^~^~_");
    let crab_2 = paint(use_color, CODE_RUST, r"\) /  o o  \ (/");
    let crab_3 = paint(use_color, CODE_RUST, "  '_   -   _'");
    let crab_4 = paint(use_color, CODE_RUST, r"  / '-----' \");

    let title = paint(use_color, CODE_RUST, "ferris-sh");
    let ver = paint(use_color, CODE_CYAN, &format!("v{VERSION}"));
    let tagline = paint(use_color, CODE_DIM, "lightweight Rust shell");
    let hint = paint(use_color, CODE_DIM, "type 'help' to get started");

    format!(
        "{crab_1}\n\
         {crab_2}   {title} {ver}\n\
         {crab_3}     {tagline}\n\
         {crab_4}     {hint}\n"
    )
}

fn version_text(use_color: bool) -> String {
    format!(
        "{} {}",
        paint(use_color, CODE_RUST, "ferris-sh"),
        paint(use_color, CODE_CYAN, &format!("v{VERSION}")),
    )
}

fn about_text(use_color: bool) -> String {
    let themes = PromptTheme::all()
        .iter()
        .map(|t| t.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let label = |s: &str| paint(use_color, CODE_CYAN, s);
    let detail = paint(
        use_color,
        CODE_DIM,
        "Zero external crates (std only, Rust 2021 edition).",
    );

    format!(
        "{}\n  {}  {} / {}\n  {}  {}\n  {}\n",
        banner_with_color(use_color),
        label("platform:"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        label("themes:  "),
        themes,
        detail,
    )
}

/// Dispatch built-in theme/info commands: `banner`, `ver`, and `about`.
///
/// Returns `Some(exit_code)` if handled, or `None` if `argv` is not one of these commands.
pub fn try_run(argv: &[String]) -> Option<i32> {
    let cmd = argv.first()?.to_ascii_lowercase();
    let use_color = color::enabled();
    match cmd.as_str() {
        "banner" => {
            print!("{}", banner_with_color(use_color));
            Some(0)
        }
        "ver" => {
            println!("{}", version_text(use_color));
            Some(0)
        }
        "about" => {
            print!("{}", about_text(use_color));
            Some(0)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn prompt_theme_parse_and_display() {
        assert_eq!(PromptTheme::default(), PromptTheme::Ferris);
        assert_eq!(PromptTheme::parse("ferris"), Some(PromptTheme::Ferris));
        assert_eq!(PromptTheme::parse("  MINIMAL "), Some(PromptTheme::Minimal));
        assert_eq!(PromptTheme::parse("Classic"), Some(PromptTheme::Classic));
        assert_eq!(PromptTheme::parse("unknown"), None);
        assert_eq!(PromptTheme::parse(""), None);

        assert_eq!(PromptTheme::Ferris.as_str(), "ferris");
        assert_eq!(PromptTheme::Minimal.as_str(), "minimal");
        assert_eq!(PromptTheme::Classic.as_str(), "classic");
        assert_eq!(PromptTheme::all().len(), 3);
    }

    #[test]
    fn prompt_theme_formats_plain_and_colored() {
        assert_eq!(
            PromptTheme::Ferris.format_prompt_with_color("~/src", 0, false),
            "ferris ~/src > "
        );
        assert_eq!(
            PromptTheme::Minimal.format_prompt_with_color("~/src", 1, false),
            "~/src > "
        );
        assert_eq!(
            PromptTheme::Classic.format_prompt_with_color("~/src", 0, false),
            "~/src> "
        );
        assert_eq!(
            PromptTheme::Classic.format_prompt_with_color("~/src", 2, true),
            "~/src> "
        );

        let ok = PromptTheme::Ferris.format_prompt_with_color("~", 0, true);
        let err = PromptTheme::Ferris.format_prompt_with_color("~", 1, true);
        assert!(ok.contains("\x1b[38;5;208mferris\x1b[0m"));
        assert!(ok.contains("\x1b[32m>\x1b[0m"));
        assert!(err.contains("\x1b[31m>\x1b[0m"));
    }

    #[test]
    fn banner_contains_ferris_and_version_and_respects_color_flag() {
        let plain = banner_with_color(false);
        assert!(!plain.contains('\x1b'));
        assert!(plain.contains("o o"));
        assert!(plain.contains("ferris-sh"));
        assert!(plain.contains(&format!("v{VERSION}")));
        assert_eq!(plain.lines().count(), 4);

        let colored = banner_with_color(true);
        assert!(colored.contains("\x1b[38;5;208m"));
        assert!(colored.contains("\x1b[36m"));
        assert!(colored.contains("\x1b[2m"));
        assert!(colored.contains("ferris-sh"));
        assert!(colored.contains(&format!("v{VERSION}")));
    }

    #[test]
    fn version_and_about_text_format_cleanly() {
        let v_plain = version_text(false);
        assert_eq!(v_plain, format!("ferris-sh v{VERSION}"));
        assert!(!v_plain.contains('\x1b'));

        let about_plain = about_text(false);
        assert!(!about_plain.contains('\x1b'));
        assert!(about_plain.contains("ferris-sh"));
        assert!(about_plain.contains(std::env::consts::OS));
        assert!(about_plain.contains("ferris, minimal, classic"));
    }

    #[test]
    fn banner_respects_no_color_env() {
        let _guard = ENV_LOCK.lock().unwrap();
        let prev = std::env::var_os("NO_COLOR");

        std::env::set_var("NO_COLOR", "1");
        let b = banner();
        assert!(!b.contains('\x1b'), "banner must omit ANSI codes when NO_COLOR=1");
        assert!(b.contains("ferris-sh"));

        match prev {
            Some(v) => std::env::set_var("NO_COLOR", v),
            None => std::env::remove_var("NO_COLOR"),
        }
    }

    #[test]
    fn try_run_dispatches_expected_commands() {
        let args = |xs: &[&str]| xs.iter().map(|s| s.to_string()).collect::<Vec<_>>();

        assert_eq!(try_run(&args(&[])), None);
        assert_eq!(try_run(&args(&["ls"])), None);
        assert_eq!(try_run(&args(&["version"])), None);
        assert_eq!(try_run(&args(&["banner"])), Some(0));
        assert_eq!(try_run(&args(&["BANNER"])), Some(0));
        assert_eq!(try_run(&args(&["ver"])), Some(0));
        assert_eq!(try_run(&args(&["about"])), Some(0));
    }
}
