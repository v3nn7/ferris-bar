use std::collections::BTreeMap;
use std::env;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Instant;

// ---------------------------------------------------------------------------
// ANSI styling (Rust orange #F74C00 / Ferris peach #DEA584)
// ---------------------------------------------------------------------------

struct Palette {
    enabled: bool,
}

impl Palette {
    fn new() -> Self {
        let enabled = env::var_os("NO_COLOR").is_none();
        Self { enabled }
    }

    fn orange(&self, s: &str) -> String {
        if self.enabled {
            format!("\x1b[1;38;2;247;76;0m{s}\x1b[0m")
        } else {
            s.to_string()
        }
    }

    fn peach(&self, s: &str) -> String {
        if self.enabled {
            format!("\x1b[38;2;222;165;132m{s}\x1b[0m")
        } else {
            s.to_string()
        }
    }

    fn dim(&self, s: &str) -> String {
        if self.enabled {
            format!("\x1b[38;2;140;130;124m{s}\x1b[0m")
        } else {
            s.to_string()
        }
    }

    fn bold(&self, s: &str) -> String {
        if self.enabled {
            format!("\x1b[1;38;2;255;245;235m{s}\x1b[0m")
        } else {
            s.to_string()
        }
    }

    fn rule(&self, s: &str) -> String {
        if self.enabled {
            format!("\x1b[38;2;180;72;20m{s}\x1b[0m")
        } else {
            s.to_string()
        }
    }
}

// ---------------------------------------------------------------------------
// CLI options
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SortBy {
    Lines,
    Code,
    Files,
    Name,
}

#[derive(Debug, Clone)]
struct Cli {
    path: PathBuf,
    no_ignore: bool,
    json: bool,
    files: bool,
    sort: SortBy,
    help: bool,
}

fn parse_sort(val: &str) -> Result<SortBy, String> {
    match val.to_ascii_lowercase().as_str() {
        "lines" => Ok(SortBy::Lines),
        "code" => Ok(SortBy::Code),
        "files" => Ok(SortBy::Files),
        "name" => Ok(SortBy::Name),
        other => Err(format!(
            "invalid --sort value '{other}' (expected lines|code|files|name)"
        )),
    }
}

fn parse_args<I: IntoIterator<Item = String>>(args: I) -> Result<Cli, String> {
    let mut path: Option<PathBuf> = None;
    let mut no_ignore = false;
    let mut json = false;
    let mut files = false;
    let mut sort = SortBy::Code;
    let mut help = false;

    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        if arg == "-h" || arg == "--help" {
            help = true;
        } else if arg == "--no-ignore" || arg == "--no-respect" {
            no_ignore = true;
        } else if arg == "--json" {
            json = true;
        } else if arg == "--files" {
            files = true;
        } else if arg == "--sort" {
            let val = iter
                .next()
                .ok_or_else(|| "missing value for --sort (expected lines|code|files|name)".to_string())?;
            sort = parse_sort(&val)?;
        } else if let Some(val) = arg.strip_prefix("--sort=") {
            sort = parse_sort(val)?;
        } else if arg.starts_with('-') && arg != "-" {
            return Err(format!("unknown flag: {arg}"));
        } else if path.is_none() {
            path = Some(PathBuf::from(arg));
        } else {
            return Err(format!("unexpected positional argument: {arg}"));
        }
    }

    Ok(Cli {
        path: path.unwrap_or_else(|| PathBuf::from(".")),
        no_ignore,
        json,
        files,
        sort,
        help,
    })
}

fn print_help() {
    println!(
        "tokferris {} — blazing-fast native Rust code & file counter\n\
         \n\
         USAGE:\n\
             tokferris [path] [OPTIONS]\n\
         \n\
         OPTIONS:\n\
             --no-ignore          Do not respect .gitignore rules or skip .git\n\
             --no-respect         Alias for --no-ignore\n\
             --json               Output results as JSON\n\
             --files              Show per-file breakdown\n\
             --sort <KEY>         Sort by: lines | code | files | name (default: code)\n\
             -h, --help           Print help information",
        env!("CARGO_PKG_VERSION")
    );
}

// ---------------------------------------------------------------------------
// .gitignore parser & matcher
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct IgnoreRule {
    pattern: String,
    negated: bool,
    dir_only: bool,
    anchored: bool,
}

#[derive(Debug, Clone)]
struct IgnoreFile {
    base_dir: PathBuf,
    rules: Vec<IgnoreRule>,
}

impl IgnoreFile {
    fn from_dir(dir: &Path) -> Option<Self> {
        let gi_path = dir.join(".gitignore");
        let content = fs::read_to_string(&gi_path).ok()?;
        let rules = parse_gitignore(&content);
        if rules.is_empty() {
            None
        } else {
            Some(Self {
                base_dir: dir.to_path_buf(),
                rules,
            })
        }
    }

    fn matches(&self, path: &Path, is_dir: bool) -> Option<bool> {
        let rel = path.strip_prefix(&self.base_dir).ok()?;
        let rel_str = path_to_slash(rel);
        if rel_str.is_empty() {
            return None;
        }
        let base_name = rel_str
            .rsplit('/')
            .next()
            .unwrap_or(rel_str.as_str());

        let mut matched: Option<bool> = None;
        for rule in &self.rules {
            if rule.dir_only && !is_dir {
                continue;
            }
            let target = if rule.anchored {
                rel_str.as_str()
            } else {
                base_name
            };
            if glob_match(&rule.pattern, target) {
                // true => ignored, false => un-ignored (negated)
                matched = Some(!rule.negated);
            }
        }
        matched
    }
}

fn path_to_slash(p: &Path) -> String {
    let s = p.to_string_lossy();
    if cfg!(windows) {
        s.replace('\\', "/")
    } else {
        s.into_owned()
    }
}

fn parse_gitignore(content: &str) -> Vec<IgnoreRule> {
    let mut rules = Vec::new();
    for raw_line in content.lines() {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        // Strip trailing unescaped spaces
        let line = trim_trailing_unescaped_spaces(line);
        if line.is_empty() {
            continue;
        }
        // Comments start with unescaped '#'
        if line.starts_with('#') {
            continue;
        }
        let mut s = line;
        let mut negated = false;
        if let Some(rest) = s.strip_prefix('!') {
            negated = true;
            s = rest;
        }
        // Remove leading escape for \# or \!
        if s.starts_with("\\#") || s.starts_with("\\!") {
            s = &s[1..];
        }
        if s.is_empty() {
            continue;
        }

        let mut dir_only = false;
        if let Some(rest) = s.strip_suffix('/') {
            dir_only = true;
            s = rest;
        }
        if s.is_empty() {
            continue;
        }

        let mut anchored = false;
        if let Some(rest) = s.strip_prefix('/') {
            anchored = true;
            s = rest;
        } else if s.contains('/') {
            anchored = true;
        }
        if s.is_empty() {
            continue;
        }

        rules.push(IgnoreRule {
            pattern: s.to_string(),
            negated,
            dir_only,
            anchored,
        });
    }
    rules
}

fn trim_trailing_unescaped_spaces(s: &str) -> &str {
    let bytes = s.as_bytes();
    let mut end = bytes.len();
    while end > 0 && bytes[end - 1] == b' ' {
        // Count preceding backslashes
        let mut bs = 0;
        let mut i = end - 1;
        while i > 0 && bytes[i - 1] == b'\\' {
            bs += 1;
            i -= 1;
        }
        if bs % 2 == 1 {
            // Space is escaped
            break;
        }
        end -= 1;
    }
    &s[..end]
}

fn is_ignored(stack: &[IgnoreFile], path: &Path, is_dir: bool) -> bool {
    if is_dir {
        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            if name == ".git" {
                return true;
            }
        }
    }
    let mut ignored = false;
    for gi in stack {
        if let Some(m) = gi.matches(path, is_dir) {
            ignored = m;
        }
    }
    ignored
}

/// Glob matcher supporting `*`, `**` (including `**/` and `/**`), `?`, `[...]`, and `\x` escapes.
fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    glob_match_inner(&p, &t)
}

fn glob_match_inner(p: &[char], t: &[char]) -> bool {
    let mut pi = 0;
    let mut ti = 0;

    // Backtracking checkpoints for `*` and `**`
    let mut star_pi: Option<usize> = None;
    let mut star_ti: usize = 0;
    let mut star_is_double = false;

    while ti < t.len() {
        if pi < p.len() {
            // Check for `**`
            if p[pi] == '*' && pi + 1 < p.len() && p[pi + 1] == '*' {
                let mut next = pi + 2;
                while next < p.len() && p[next] == '*' {
                    next += 1;
                }
                // `**/` matches zero or more directories
                if next < p.len() && p[next] == '/' {
                    let after_slash = next + 1;
                    // Try matching `**/` against zero segments first
                    if glob_match_inner(&p[after_slash..], &t[ti..]) {
                        return true;
                    }
                    // Otherwise advance past next `/` in text and retry
                    let mut scan = ti;
                    while scan < t.len() {
                        if t[scan] == '/' && glob_match_inner(&p[after_slash..], &t[scan + 1..]) {
                            return true;
                        }
                        scan += 1;
                    }
                    return false;
                }
                star_pi = Some(next);
                star_ti = ti;
                star_is_double = true;
                pi = next;
                continue;
            }

            if p[pi] == '*' {
                star_pi = Some(pi + 1);
                star_ti = ti;
                star_is_double = false;
                pi += 1;
                continue;
            }

            if p[pi] == '?' && t[ti] != '/' {
                pi += 1;
                ti += 1;
                continue;
            }

            if p[pi] == '\\' && pi + 1 < p.len() {
                if p[pi + 1] == t[ti] {
                    pi += 2;
                    ti += 1;
                    continue;
                }
            } else if p[pi] == '[' {
                if let Some((matched, next_pi)) = match_char_class(&p[pi..], t[ti]) {
                    if matched {
                        pi += next_pi;
                        ti += 1;
                        continue;
                    }
                } else if p[pi] == t[ti] {
                    pi += 1;
                    ti += 1;
                    continue;
                }
            } else if p[pi] == t[ti] {
                pi += 1;
                ti += 1;
                continue;
            }
        }

        if let Some(sp) = star_pi {
            if !star_is_double && t[star_ti] == '/' {
                return false;
            }
            star_ti += 1;
            ti = star_ti;
            pi = sp;
        } else {
            return false;
        }
    }

    // Consume trailing wildcards (`*`, `**`, `/**`)
    while pi < p.len() {
        if p[pi] == '*' {
            pi += 1;
        } else if p[pi] == '/' && pi + 1 < p.len() && p[pi + 1] == '*' {
            // Trailing `/**` matches empty remainder
            let rest = &p[pi + 1..];
            if rest.iter().all(|&c| c == '*') {
                return true;
            }
            break;
        } else {
            break;
        }
    }

    pi == p.len()
}

fn match_char_class(p: &[char], ch: char) -> Option<(bool, usize)> {
    // p[0] == '['
    if ch == '/' {
        return Some((false, find_class_end(p)?));
    }
    let mut i = 1;
    if i >= p.len() {
        return None;
    }
    let negated = if p[i] == '!' || p[i] == '^' {
        i += 1;
        true
    } else {
        false
    };
    let mut matched = false;
    let mut first = true;
    while i < p.len() {
        if p[i] == ']' && !first {
            return Some((if negated { !matched } else { matched }, i + 1));
        }
        first = false;
        let c1 = if p[i] == '\\' && i + 1 < p.len() {
            i += 1;
            p[i]
        } else {
            p[i]
        };
        if i + 2 < p.len() && p[i + 1] == '-' && p[i + 2] != ']' {
            let c2 = if p[i + 2] == '\\' && i + 3 < p.len() {
                i += 1;
                p[i + 2]
            } else {
                p[i + 2]
            };
            if ch >= c1 && ch <= c2 {
                matched = true;
            }
            i += 3;
        } else {
            if ch == c1 {
                matched = true;
            }
            i += 1;
        }
    }
    None
}

fn find_class_end(p: &[char]) -> Option<usize> {
    let mut i = 1;
    if i < p.len() && (p[i] == '!' || p[i] == '^') {
        i += 1;
    }
    let mut first = true;
    while i < p.len() {
        if p[i] == ']' && !first {
            return Some(i + 1);
        }
        first = false;
        if p[i] == '\\' && i + 1 < p.len() {
            i += 2;
        } else {
            i += 1;
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Language definitions & detection
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
struct LangSpec {
    name: &'static str,
    line_comments: &'static [&'static str],
    block_comments: &'static [(&'static str, &'static str)],
    nested_blocks: bool,
    strings: bool,
    batch_rem: bool,
}

const LANG_RUST: LangSpec = LangSpec {
    name: "Rust",
    line_comments: &["//"],
    block_comments: &[("/*", "*/")],
    nested_blocks: true,
    strings: true,
    batch_rem: false,
};

const LANG_CSHARP: LangSpec = LangSpec {
    name: "C#",
    line_comments: &["//"],
    block_comments: &[("/*", "*/")],
    nested_blocks: false,
    strings: true,
    batch_rem: false,
};

const LANG_C: LangSpec = LangSpec {
    name: "C",
    line_comments: &["//"],
    block_comments: &[("/*", "*/")],
    nested_blocks: false,
    strings: true,
    batch_rem: false,
};

const LANG_CPP: LangSpec = LangSpec {
    name: "C++",
    line_comments: &["//"],
    block_comments: &[("/*", "*/")],
    nested_blocks: false,
    strings: true,
    batch_rem: false,
};

const LANG_HEADER: LangSpec = LangSpec {
    name: "Header",
    line_comments: &["//"],
    block_comments: &[("/*", "*/")],
    nested_blocks: false,
    strings: true,
    batch_rem: false,
};

const LANG_PYTHON: LangSpec = LangSpec {
    name: "Python",
    line_comments: &["#"],
    block_comments: &[],
    nested_blocks: false,
    strings: true,
    batch_rem: false,
};

const LANG_JS: LangSpec = LangSpec {
    name: "JavaScript",
    line_comments: &["//"],
    block_comments: &[("/*", "*/")],
    nested_blocks: false,
    strings: true,
    batch_rem: false,
};

const LANG_TS: LangSpec = LangSpec {
    name: "TypeScript",
    line_comments: &["//"],
    block_comments: &[("/*", "*/")],
    nested_blocks: false,
    strings: true,
    batch_rem: false,
};

const LANG_JSON: LangSpec = LangSpec {
    name: "JSON",
    line_comments: &[],
    block_comments: &[],
    nested_blocks: false,
    strings: true,
    batch_rem: false,
};

const LANG_JSONC: LangSpec = LangSpec {
    name: "JSONC",
    line_comments: &["//"],
    block_comments: &[("/*", "*/")],
    nested_blocks: false,
    strings: true,
    batch_rem: false,
};

const LANG_TOML: LangSpec = LangSpec {
    name: "TOML",
    line_comments: &["#"],
    block_comments: &[],
    nested_blocks: false,
    strings: true,
    batch_rem: false,
};

const LANG_YAML: LangSpec = LangSpec {
    name: "YAML",
    line_comments: &["#"],
    block_comments: &[],
    nested_blocks: false,
    strings: true,
    batch_rem: false,
};

const LANG_INI: LangSpec = LangSpec {
    name: "INI",
    line_comments: &[";", "#"],
    block_comments: &[],
    nested_blocks: false,
    strings: false,
    batch_rem: false,
};

const LANG_POWERSHELL: LangSpec = LangSpec {
    name: "PowerShell",
    line_comments: &["#"],
    block_comments: &[("<#", "#>")],
    nested_blocks: false,
    strings: true,
    batch_rem: false,
};

const LANG_BATCH: LangSpec = LangSpec {
    name: "Batch",
    line_comments: &["::"],
    block_comments: &[],
    nested_blocks: false,
    strings: false,
    batch_rem: true,
};

const LANG_SHELL: LangSpec = LangSpec {
    name: "Shell",
    line_comments: &["#"],
    block_comments: &[],
    nested_blocks: false,
    strings: true,
    batch_rem: false,
};

const LANG_HTML: LangSpec = LangSpec {
    name: "HTML",
    line_comments: &[],
    block_comments: &[("<!--", "-->")],
    nested_blocks: false,
    strings: false,
    batch_rem: false,
};

const LANG_CSS: LangSpec = LangSpec {
    name: "CSS",
    line_comments: &["//"],
    block_comments: &[("/*", "*/")],
    nested_blocks: false,
    strings: true,
    batch_rem: false,
};

const LANG_MARKDOWN: LangSpec = LangSpec {
    name: "Markdown",
    line_comments: &[],
    block_comments: &[],
    nested_blocks: false,
    strings: false,
    batch_rem: false,
};

const LANG_SQL: LangSpec = LangSpec {
    name: "SQL",
    line_comments: &["--"],
    block_comments: &[("/*", "*/")],
    nested_blocks: false,
    strings: true,
    batch_rem: false,
};

const LANG_XML: LangSpec = LangSpec {
    name: "XML",
    line_comments: &[],
    block_comments: &[("<!--", "-->")],
    nested_blocks: false,
    strings: false,
    batch_rem: false,
};

const LANG_GO: LangSpec = LangSpec {
    name: "Go",
    line_comments: &["//"],
    block_comments: &[("/*", "*/")],
    nested_blocks: false,
    strings: true,
    batch_rem: false,
};

const LANG_JAVA: LangSpec = LangSpec {
    name: "Java",
    line_comments: &["//"],
    block_comments: &[("/*", "*/")],
    nested_blocks: false,
    strings: true,
    batch_rem: false,
};

const LANG_KOTLIN: LangSpec = LangSpec {
    name: "Kotlin",
    line_comments: &["//"],
    block_comments: &[("/*", "*/")],
    nested_blocks: true,
    strings: true,
    batch_rem: false,
};

const LANG_LUA: LangSpec = LangSpec {
    name: "Lua",
    line_comments: &["--"],
    block_comments: &[("--[[", "]]")],
    nested_blocks: false,
    strings: true,
    batch_rem: false,
};

const LANG_ZIG: LangSpec = LangSpec {
    name: "Zig",
    line_comments: &["//"],
    block_comments: &[],
    nested_blocks: false,
    strings: true,
    batch_rem: false,
};

const LANG_RUBY: LangSpec = LangSpec {
    name: "Ruby",
    line_comments: &["#"],
    block_comments: &[("=begin", "=end")],
    nested_blocks: false,
    strings: true,
    batch_rem: false,
};

const LANG_PHP: LangSpec = LangSpec {
    name: "PHP",
    line_comments: &["//", "#"],
    block_comments: &[("/*", "*/")],
    nested_blocks: false,
    strings: true,
    batch_rem: false,
};

const LANG_SWIFT: LangSpec = LangSpec {
    name: "Swift",
    line_comments: &["//"],
    block_comments: &[("/*", "*/")],
    nested_blocks: true,
    strings: true,
    batch_rem: false,
};

const LANG_MAKEFILE: LangSpec = LangSpec {
    name: "Makefile",
    line_comments: &["#"],
    block_comments: &[],
    nested_blocks: false,
    strings: false,
    batch_rem: false,
};

const LANG_DOCKERFILE: LangSpec = LangSpec {
    name: "Dockerfile",
    line_comments: &["#"],
    block_comments: &[],
    nested_blocks: false,
    strings: false,
    batch_rem: false,
};

const LANG_CMAKE: LangSpec = LangSpec {
    name: "CMake",
    line_comments: &["#"],
    block_comments: &[("#[[", "]]")],
    nested_blocks: false,
    strings: true,
    batch_rem: false,
};

const LANG_NIX: LangSpec = LangSpec {
    name: "Nix",
    line_comments: &["#"],
    block_comments: &[("/*", "*/")],
    nested_blocks: false,
    strings: true,
    batch_rem: false,
};

const LANG_GLSL: LangSpec = LangSpec {
    name: "GLSL",
    line_comments: &["//"],
    block_comments: &[("/*", "*/")],
    nested_blocks: false,
    strings: false,
    batch_rem: false,
};

const LANG_TEXT: LangSpec = LangSpec {
    name: "Plain Text",
    line_comments: &[],
    block_comments: &[],
    nested_blocks: false,
    strings: false,
    batch_rem: false,
};

fn detect_language(path: &Path) -> Option<&'static LangSpec> {
    let file_name = path.file_name()?.to_str()?;
    let lower_name = file_name.to_ascii_lowercase();

    match lower_name.as_str() {
        "makefile" | "gnumakefile" | "justfile" => return Some(&LANG_MAKEFILE),
        "dockerfile" => return Some(&LANG_DOCKERFILE),
        "cmakelists.txt" => return Some(&LANG_CMAKE),
        ".editorconfig" => return Some(&LANG_INI),
        _ => {}
    }

    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    let spec = match ext.as_str() {
        "rs" => &LANG_RUST,
        "cs" | "csx" => &LANG_CSHARP,
        "c" => &LANG_C,
        "cpp" | "cc" | "cxx" | "c++" | "cppm" | "ixx" => &LANG_CPP,
        "h" | "hpp" | "hh" | "hxx" | "h++" => &LANG_HEADER,
        "py" | "pyi" | "pyw" => &LANG_PYTHON,
        "js" | "mjs" | "cjs" | "jsx" => &LANG_JS,
        "ts" | "mts" | "cts" | "tsx" => &LANG_TS,
        "json" => &LANG_JSON,
        "jsonc" | "json5" => &LANG_JSONC,
        "toml" => &LANG_TOML,
        "yaml" | "yml" => &LANG_YAML,
        "ini" | "cfg" | "conf" => &LANG_INI,
        "ps1" | "psm1" | "psd1" => &LANG_POWERSHELL,
        "bat" | "cmd" => &LANG_BATCH,
        "sh" | "bash" | "zsh" | "fish" => &LANG_SHELL,
        "html" | "htm" | "xhtml" => &LANG_HTML,
        "css" | "scss" | "sass" | "less" => &LANG_CSS,
        "md" | "markdown" | "mdx" => &LANG_MARKDOWN,
        "sql" => &LANG_SQL,
        "xml" | "xaml" | "csproj" | "vbproj" | "fsproj" | "props" | "targets" | "svg"
        | "plist" => &LANG_XML,
        "go" => &LANG_GO,
        "java" => &LANG_JAVA,
        "kt" | "kts" => &LANG_KOTLIN,
        "lua" => &LANG_LUA,
        "zig" => &LANG_ZIG,
        "rb" => &LANG_RUBY,
        "php" => &LANG_PHP,
        "swift" => &LANG_SWIFT,
        "mk" => &LANG_MAKEFILE,
        "cmake" => &LANG_CMAKE,
        "nix" => &LANG_NIX,
        "glsl" | "vert" | "frag" | "comp" | "hlsl" => &LANG_GLSL,
        "txt" => &LANG_TEXT,
        _ => return None,
    };
    Some(spec)
}

// ---------------------------------------------------------------------------
// Line classifier
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct LineStats {
    files: u64,
    lines: u64,
    code: u64,
    comments: u64,
    blanks: u64,
}

impl LineStats {
    fn add(&mut self, other: &LineStats) {
        self.files += other.files;
        self.lines += other.lines;
        self.code += other.code;
        self.comments += other.comments;
        self.blanks += other.blanks;
    }
}

#[derive(Debug, Clone)]
struct FileEntry {
    path: PathBuf,
    lang: &'static str,
    stats: LineStats,
}

fn is_binary(bytes: &[u8]) -> bool {
    let check_len = bytes.len().min(8192);
    bytes[..check_len].contains(&0)
}

fn trim_ascii_whitespace(mut s: &[u8]) -> &[u8] {
    while let Some(&b) = s.first() {
        if b.is_ascii_whitespace() {
            s = &s[1..];
        } else {
            break;
        }
    }
    while let Some(&b) = s.last() {
        if b.is_ascii_whitespace() {
            s = &s[..s.len() - 1];
        } else {
            break;
        }
    }
    s
}

fn is_batch_rem(slice: &[u8]) -> bool {
    if slice.len() < 3 {
        return false;
    }
    if !slice[..3].eq_ignore_ascii_case(b"rem") {
        return false;
    }
    slice.len() == 3 || slice[3].is_ascii_whitespace()
}

fn classify_bytes(bytes: &[u8], spec: &LangSpec) -> LineStats {
    let mut stats = LineStats {
        files: 1,
        ..Default::default()
    };

    if bytes.is_empty() {
        return stats;
    }

    let mut in_block: Option<usize> = None;
    let mut block_depth: usize = 0;

    let mut slice = bytes;
    while !slice.is_empty() {
        let (raw_line, rest) = match slice.iter().position(|&b| b == b'\n') {
            Some(pos) => (&slice[..pos], &slice[pos + 1..]),
            None => (slice, &slice[slice.len()..]),
        };
        slice = rest;

        stats.lines += 1;
        let line = trim_ascii_whitespace(raw_line);

        if in_block.is_none() && line.is_empty() {
            stats.blanks += 1;
            continue;
        }

        // Fast path for batch REM at line start
        if in_block.is_none() && spec.batch_rem && is_batch_rem(line) {
            stats.comments += 1;
            continue;
        }

        let mut has_code = false;
        let mut has_comment = in_block.is_some();
        let mut in_string: Option<u8> = None;
        let mut i = 0;

        while i < line.len() {
            if let Some(bi) = in_block {
                let (open, close) = spec.block_comments[bi];
                let open_b = open.as_bytes();
                let close_b = close.as_bytes();
                if spec.nested_blocks && line[i..].starts_with(open_b) {
                    block_depth += 1;
                    i += open_b.len();
                    continue;
                }
                if line[i..].starts_with(close_b) {
                    has_comment = true;
                    i += close_b.len();
                    if spec.nested_blocks && block_depth > 1 {
                        block_depth -= 1;
                    } else {
                        in_block = None;
                        block_depth = 0;
                    }
                    continue;
                }
                has_comment = true;
                i += 1;
                continue;
            }

            if let Some(quote) = in_string {
                has_code = true;
                if line[i] == b'\\' && i + 1 < line.len() {
                    i += 2;
                    continue;
                }
                if line[i] == quote {
                    in_string = None;
                }
                i += 1;
                continue;
            }

            // Skip whitespace between tokens
            if line[i].is_ascii_whitespace() {
                i += 1;
                continue;
            }

            // Check block comment openings first (so `--[[` wins over `--`)
            let mut matched_block = None;
            for (bi, &(open, _)) in spec.block_comments.iter().enumerate() {
                if line[i..].starts_with(open.as_bytes()) {
                    matched_block = Some((bi, open.len()));
                    break;
                }
            }
            if let Some((bi, len)) = matched_block {
                has_comment = true;
                in_block = Some(bi);
                block_depth = 1;
                i += len;
                continue;
            }

            // Check line comments
            let mut matched_line = false;
            for &lc in spec.line_comments {
                if line[i..].starts_with(lc.as_bytes()) {
                    has_comment = true;
                    matched_line = true;
                    break;
                }
            }
            if matched_line {
                break;
            }

            // Check strings
            if spec.strings && (line[i] == b'"' || line[i] == b'\'') {
                has_code = true;
                in_string = Some(line[i]);
                i += 1;
                continue;
            }

            has_code = true;
            i += 1;
        }

        if has_code {
            stats.code += 1;
        } else if has_comment {
            stats.comments += 1;
        } else {
            stats.blanks += 1;
        }
    }

    stats
}

fn count_file(path: &Path, spec: &LangSpec) -> Option<FileEntry> {
    let mut file = File::open(path).ok()?;
    let mut buf = Vec::new();
    file.read_to_end(&mut buf).ok()?;
    if is_binary(&buf) {
        return None;
    }
    let stats = classify_bytes(&buf, spec);
    Some(FileEntry {
        path: path.to_path_buf(),
        lang: spec.name,
        stats,
    })
}

// ---------------------------------------------------------------------------
// Parallel directory walker (std::thread::scope)
// ---------------------------------------------------------------------------

fn walk_dir(
    dir: &Path,
    respect_ignore: bool,
    ignore_stack: &mut Vec<IgnoreFile>,
    out: &mut Vec<FileEntry>,
) {
    let pushed = if respect_ignore {
        if let Some(gi) = IgnoreFile::from_dir(dir) {
            ignore_stack.push(gi);
            true
        } else {
            false
        }
    } else {
        false
    };

    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => {
            if pushed {
                ignore_stack.pop();
            }
            return;
        }
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let file_type = match entry.file_type() {
            Ok(ft) => ft,
            Err(_) => continue,
        };
        // Skip symlinks to avoid cycles
        if file_type.is_symlink() {
            continue;
        }
        let is_dir = file_type.is_dir();

        if respect_ignore && is_ignored(ignore_stack, &path, is_dir) {
            continue;
        }

        if is_dir {
            walk_dir(&path, respect_ignore, ignore_stack, out);
        } else if file_type.is_file() {
            if let Some(spec) = detect_language(&path) {
                if let Some(fe) = count_file(&path, spec) {
                    out.push(fe);
                }
            }
        }
    }

    if pushed {
        ignore_stack.pop();
    }
}

fn scan_path(root: &Path, respect_ignore: bool) -> Result<Vec<FileEntry>, String> {
    if !root.exists() {
        return Err(format!("path does not exist: {}", root.display()));
    }

    let root = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());

    if root.is_file() {
        let mut results = Vec::new();
        if let Some(spec) = detect_language(&root) {
            if let Some(fe) = count_file(&root, spec) {
                results.push(fe);
            }
        }
        return Ok(results);
    }

    let mut base_stack = Vec::new();
    if respect_ignore {
        if let Some(gi) = IgnoreFile::from_dir(&root) {
            base_stack.push(gi);
        }
    }

    let mut top_entries: Vec<(PathBuf, bool)> = Vec::new();
    let rd = fs::read_dir(&root).map_err(|e| format!("failed to read {}: {e}", root.display()))?;
    for entry in rd.flatten() {
        let path = entry.path();
        let ft = match entry.file_type() {
            Ok(ft) => ft,
            Err(_) => continue,
        };
        if ft.is_symlink() {
            continue;
        }
        let is_dir = ft.is_dir();
        if respect_ignore && is_ignored(&base_stack, &path, is_dir) {
            continue;
        }
        if is_dir || ft.is_file() {
            top_entries.push((path, is_dir));
        }
    }

    if top_entries.is_empty() {
        return Ok(Vec::new());
    }

    let num_threads = thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .min(top_entries.len())
        .max(1);

    let next_idx = AtomicUsize::new(0);
    let mut results = Vec::new();

    if num_threads == 1 {
        let mut local_stack = base_stack;
        for (path, is_dir) in &top_entries {
            if *is_dir {
                walk_dir(path, respect_ignore, &mut local_stack, &mut results);
            } else if let Some(spec) = detect_language(path) {
                if let Some(fe) = count_file(path, spec) {
                    results.push(fe);
                }
            }
        }
    } else {
        let shared_stack = &base_stack;
        let shared_entries = &top_entries;
        let shared_idx = &next_idx;

        let chunks: Vec<Vec<FileEntry>> = thread::scope(|s| {
            let handles: Vec<_> = (0..num_threads)
                .map(|_| {
                    s.spawn(move || {
                        let mut local_out = Vec::new();
                        let mut local_stack = shared_stack.clone();
                        loop {
                            let i = shared_idx.fetch_add(1, Ordering::Relaxed);
                            if i >= shared_entries.len() {
                                break;
                            }
                            let (ref path, is_dir) = shared_entries[i];
                            if is_dir {
                                walk_dir(path, respect_ignore, &mut local_stack, &mut local_out);
                            } else if let Some(spec) = detect_language(path) {
                                if let Some(fe) = count_file(path, spec) {
                                    local_out.push(fe);
                                }
                            }
                        }
                        local_out
                    })
                })
                .collect();

            handles
                .into_iter()
                .map(|h| h.join().unwrap_or_default())
                .collect()
        });

        for chunk in chunks {
            results.extend(chunk);
        }
    }

    Ok(results)
}

// ---------------------------------------------------------------------------
// Aggregation & output formatting
// ---------------------------------------------------------------------------

fn aggregate(files: &[FileEntry]) -> (Vec<(&'static str, LineStats)>, LineStats) {
    let mut map: BTreeMap<&'static str, LineStats> = BTreeMap::new();
    let mut total = LineStats::default();
    for f in files {
        map.entry(f.lang).or_default().add(&f.stats);
        total.add(&f.stats);
    }
    (map.into_iter().collect(), total)
}

fn sort_rows(rows: &mut [(&'static str, LineStats)], sort: SortBy) {
    rows.sort_by(|a, b| match sort {
        SortBy::Lines => b.1.lines.cmp(&a.1.lines).then_with(|| a.0.cmp(b.0)),
        SortBy::Code => b.1.code.cmp(&a.1.code).then_with(|| a.0.cmp(b.0)),
        SortBy::Files => b.1.files.cmp(&a.1.files).then_with(|| a.0.cmp(b.0)),
        SortBy::Name => a.0.cmp(b.0),
    });
}

fn sort_files(files: &mut [FileEntry], sort: SortBy) {
    files.sort_by(|a, b| match sort {
        SortBy::Lines => b.stats.lines.cmp(&a.stats.lines).then_with(|| a.path.cmp(&b.path)),
        SortBy::Code => b.stats.code.cmp(&a.stats.code).then_with(|| a.path.cmp(&b.path)),
        SortBy::Files | SortBy::Name => a.path.cmp(&b.path),
    });
}

fn fmt_num(n: u64) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(bytes.len() + bytes.len() / 3);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(b as char);
    }
    out
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn print_json(
    rows: &[(&'static str, LineStats)],
    total: &LineStats,
    files: &[FileEntry],
    include_files: bool,
    elapsed_ms: f64,
) {
    println!("{{");
    println!(
        "  \"total\": {{\"files\": {}, \"lines\": {}, \"code\": {}, \"comments\": {}, \"blanks\": {}}},",
        total.files, total.lines, total.code, total.comments, total.blanks
    );
    println!("  \"elapsed_ms\": {:.3},", elapsed_ms);
    println!("  \"languages\": [");
    for (idx, (lang, st)) in rows.iter().enumerate() {
        let comma = if idx + 1 < rows.len() { "," } else { "" };
        println!(
            "    {{\"language\": \"{}\", \"files\": {}, \"lines\": {}, \"code\": {}, \"comments\": {}, \"blanks\": {}}}{}",
            json_escape(lang),
            st.files,
            st.lines,
            st.code,
            st.comments,
            st.blanks,
            comma
        );
    }
    if include_files {
        println!("  ],");
        println!("  \"files\": [");
        for (idx, f) in files.iter().enumerate() {
            let comma = if idx + 1 < files.len() { "," } else { "" };
            let p = path_to_slash(&f.path);
            println!(
                "    {{\"path\": \"{}\", \"language\": \"{}\", \"lines\": {}, \"code\": {}, \"comments\": {}, \"blanks\": {}}}{}",
                json_escape(&p),
                json_escape(f.lang),
                f.stats.lines,
                f.stats.code,
                f.stats.comments,
                f.stats.blanks,
                comma
            );
        }
        println!("  ]");
    } else {
        println!("  ]");
    }
    println!("}}");
}

fn print_table(
    rows: &[(&'static str, LineStats)],
    total: &LineStats,
    files: &[FileEntry],
    root: &Path,
    include_files: bool,
    elapsed_ms: f64,
    pal: &Palette,
) {
    let lang_w = rows
        .iter()
        .map(|(name, _)| name.len())
        .max()
        .unwrap_or(8)
        .max(8)
        .max("Total".len());

    let col_w = |val: u64, min: usize| fmt_num(val).len().max(min);
    let files_w = col_w(total.files, 5);
    let lines_w = col_w(total.lines, 5);
    let code_w = col_w(total.code, 4);
    let comm_w = col_w(total.comments, 8);
    let blank_w = col_w(total.blanks, 6);

    // Total width: " {lang} │ {files} │ {lines} │ {code} │ {comments} │ {blanks} "
    let total_w = 1 + lang_w + 3 + files_w + 3 + lines_w + 3 + code_w + 3 + comm_w + 3 + blank_w + 1;
    let heavy_rule = "━".repeat(total_w);
    let light_rule = "─".repeat(total_w);

    println!("{}", pal.rule(&heavy_rule));
    println!(
        " {} {} {} {} {} {} {} {} {} {} {}",
        pal.orange(&format!("{:<lang_w$}", "Language")),
        pal.rule("│"),
        pal.orange(&format!("{:>files_w$}", "Files")),
        pal.rule("│"),
        pal.orange(&format!("{:>lines_w$}", "Lines")),
        pal.rule("│"),
        pal.orange(&format!("{:>code_w$}", "Code")),
        pal.rule("│"),
        pal.orange(&format!("{:>comm_w$}", "Comments")),
        pal.rule("│"),
        pal.orange(&format!("{:>blank_w$}", "Blanks")),
    );
    println!("{}", pal.rule(&light_rule));

    for (lang, st) in rows {
        println!(
            " {} {} {} {} {} {} {} {} {} {} {}",
            pal.peach(&format!("{:<lang_w$}", lang)),
            pal.dim("│"),
            format!("{:>files_w$}", fmt_num(st.files)),
            pal.dim("│"),
            format!("{:>lines_w$}", fmt_num(st.lines)),
            pal.dim("│"),
            pal.bold(&format!("{:>code_w$}", fmt_num(st.code))),
            pal.dim("│"),
            pal.dim(&format!("{:>comm_w$}", fmt_num(st.comments))),
            pal.dim("│"),
            pal.dim(&format!("{:>blank_w$}", fmt_num(st.blanks))),
        );
    }

    println!("{}", pal.rule(&light_rule));
    println!(
        " {} {} {} {} {} {} {} {} {} {} {}",
        pal.orange(&format!("{:<lang_w$}", "Total")),
        pal.rule("│"),
        pal.bold(&format!("{:>files_w$}", fmt_num(total.files))),
        pal.rule("│"),
        pal.bold(&format!("{:>lines_w$}", fmt_num(total.lines))),
        pal.rule("│"),
        pal.orange(&format!("{:>code_w$}", fmt_num(total.code))),
        pal.rule("│"),
        pal.bold(&format!("{:>comm_w$}", fmt_num(total.comments))),
        pal.rule("│"),
        pal.bold(&format!("{:>blank_w$}", fmt_num(total.blanks))),
    );
    println!("{}", pal.rule(&heavy_rule));

    if include_files && !files.is_empty() {
        let canon_root = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
        println!();
        println!(
            " {}",
            pal.orange("Files")
        );
        println!("{}", pal.rule(&light_rule));
        for f in files {
            let rel = f
                .path
                .strip_prefix(&canon_root)
                .unwrap_or(&f.path);
            let rel_s = path_to_slash(rel);
            println!(
                " {} {} {:>6} {} {:>6} {} {:>6} {} {:>6}",
                pal.peach(&format!("[{}]", f.lang)),
                pal.dim(&rel_s),
                f.stats.lines,
                pal.dim("code"),
                f.stats.code,
                pal.dim("cmt"),
                f.stats.comments,
                pal.dim("blk"),
                f.stats.blanks,
            );
        }
        println!("{}", pal.rule(&light_rule));
    }

    println!(
        " {} {}",
        pal.dim("tokferris scanned"),
        pal.peach(&format!(
            "{} files ({} lines) in {:.2} ms",
            fmt_num(total.files),
            fmt_num(total.lines),
            elapsed_ms
        ))
    );
}

fn main() {
    let cli = match parse_args(env::args().skip(1)) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {e}");
            eprintln!("run `tokferris --help` for usage");
            std::process::exit(2);
        }
    };

    if cli.help {
        print_help();
        return;
    }

    let start = Instant::now();
    let mut file_entries = match scan_path(&cli.path, !cli.no_ignore) {
        Ok(entries) => entries,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };
    let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;

    let (mut rows, total) = aggregate(&file_entries);
    sort_rows(&mut rows, cli.sort);
    if cli.files {
        sort_files(&mut file_entries, cli.sort);
    }

    if cli.json {
        print_json(&rows, &total, &file_entries, cli.files, elapsed_ms);
    } else {
        let pal = Palette::new();
        print_table(
            &rows,
            &total,
            &file_entries,
            &cli.path,
            cli.files,
            elapsed_ms,
            &pal,
        );
    }
}

// ---------------------------------------------------------------------------
// Unit & integration tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn test_cli_defaults_and_flags() {
        let cli = parse_args(vec![]).unwrap();
        assert_eq!(cli.path, PathBuf::from("."));
        assert!(!cli.no_ignore);
        assert!(!cli.json);
        assert!(!cli.files);
        assert_eq!(cli.sort, SortBy::Code);

        let cli = parse_args(vec![
            "src".into(),
            "--no-respect".into(),
            "--json".into(),
            "--files".into(),
            "--sort".into(),
            "lines".into(),
        ])
        .unwrap();
        assert_eq!(cli.path, PathBuf::from("src"));
        assert!(cli.no_ignore);
        assert!(cli.json);
        assert!(cli.files);
        assert_eq!(cli.sort, SortBy::Lines);

        let cli = parse_args(vec!["--sort=name".into()]).unwrap();
        assert_eq!(cli.sort, SortBy::Name);
        assert!(parse_args(vec!["--sort=bogus".into()]).is_err());
    }

    #[test]
    fn test_glob_match_basics() {
        assert!(glob_match("*.rs", "main.rs"));
        assert!(!glob_match("*.rs", "src/main.rs"));
        assert!(glob_match("**/target", "target"));
        assert!(glob_match("**/target", "a/b/target"));
        assert!(glob_match("a/**/z", "a/z"));
        assert!(glob_match("a/**/z", "a/b/c/z"));
        assert!(glob_match("foo/**", "foo/bar/baz.rs"));
        assert!(glob_match("file?.txt", "file1.txt"));
        assert!(!glob_match("file?.txt", "file12.txt"));
        assert!(glob_match("[ab]c.rs", "ac.rs"));
        assert!(!glob_match("[ab]c.rs", "cc.rs"));
        assert!(glob_match("[!a]c.rs", "bc.rs"));
    }

    #[test]
    fn test_gitignore_rules_and_negation() {
        let content = "\
# comment
   
*.log
!important.log
build/
/root_only.txt
src/gen/*.rs
\\#hashfile
";
        let rules = parse_gitignore(content);
        let gi = IgnoreFile {
            base_dir: PathBuf::from("C:/repo"),
            rules,
        };

        assert_eq!(gi.matches(Path::new("C:/repo/debug.log"), false), Some(true));
        assert_eq!(gi.matches(Path::new("C:/repo/sub/debug.log"), false), Some(true));
        assert_eq!(gi.matches(Path::new("C:/repo/important.log"), false), Some(false));
        assert_eq!(gi.matches(Path::new("C:/repo/build"), true), Some(true));
        assert_eq!(gi.matches(Path::new("C:/repo/build"), false), None);
        assert_eq!(gi.matches(Path::new("C:/repo/root_only.txt"), false), Some(true));
        assert_eq!(gi.matches(Path::new("C:/repo/sub/root_only.txt"), false), None);
        assert_eq!(gi.matches(Path::new("C:/repo/src/gen/out.rs"), false), Some(true));
        assert_eq!(gi.matches(Path::new("C:/repo/#hashfile"), false), Some(true));
    }

    #[test]
    fn test_language_detection() {
        assert_eq!(detect_language(Path::new("main.rs")).unwrap().name, "Rust");
        assert_eq!(detect_language(Path::new("Program.CS")).unwrap().name, "C#");
        assert_eq!(detect_language(Path::new("lib.c")).unwrap().name, "C");
        assert_eq!(detect_language(Path::new("app.cpp")).unwrap().name, "C++");
        assert_eq!(detect_language(Path::new("foo.h")).unwrap().name, "Header");
        assert_eq!(detect_language(Path::new("script.py")).unwrap().name, "Python");
        assert_eq!(detect_language(Path::new("app.js")).unwrap().name, "JavaScript");
        assert_eq!(detect_language(Path::new("app.tsx")).unwrap().name, "TypeScript");
        assert_eq!(detect_language(Path::new("data.json")).unwrap().name, "JSON");
        assert_eq!(detect_language(Path::new("Cargo.toml")).unwrap().name, "TOML");
        assert_eq!(detect_language(Path::new("ci.yml")).unwrap().name, "YAML");
        assert_eq!(detect_language(Path::new("config.ini")).unwrap().name, "INI");
        assert_eq!(detect_language(Path::new("run.ps1")).unwrap().name, "PowerShell");
        assert_eq!(detect_language(Path::new("build.bat")).unwrap().name, "Batch");
        assert_eq!(detect_language(Path::new("deploy.sh")).unwrap().name, "Shell");
        assert_eq!(detect_language(Path::new("index.html")).unwrap().name, "HTML");
        assert_eq!(detect_language(Path::new("style.css")).unwrap().name, "CSS");
        assert_eq!(detect_language(Path::new("README.md")).unwrap().name, "Markdown");
        assert_eq!(detect_language(Path::new("schema.sql")).unwrap().name, "SQL");
        assert_eq!(detect_language(Path::new("ui.xaml")).unwrap().name, "XML");
        assert_eq!(detect_language(Path::new("main.go")).unwrap().name, "Go");
        assert_eq!(detect_language(Path::new("Main.java")).unwrap().name, "Java");
        assert_eq!(detect_language(Path::new("init.lua")).unwrap().name, "Lua");
        assert_eq!(detect_language(Path::new("build.zig")).unwrap().name, "Zig");
        assert_eq!(detect_language(Path::new("Makefile")).unwrap().name, "Makefile");
        assert!(detect_language(Path::new("blob.bin")).is_none());
    }

    #[test]
    fn test_classify_rust_nested_comments_and_strings() {
        let src = b"// line comment\n\
\n\
/* outer\n\
   /* inner */\n\
   still outer */\n\
fn main() {\n\
    let s = \"// not a comment /*\";\n\
    let x = 1; // trailing comment\n\
}\n";
        let st = classify_bytes(src, &LANG_RUST);
        assert_eq!(st.lines, 9);
        assert_eq!(st.blanks, 1);
        assert_eq!(st.comments, 4);
        assert_eq!(st.code, 4);
        assert_eq!(st.lines, st.code + st.comments + st.blanks);
    }

    #[test]
    fn test_classify_powershell_and_batch_and_lua() {
        let ps = b"<#\nblock\n#>\n# line\nWrite-Host \"# not comment\"\n\n";
        let st = classify_bytes(ps, &LANG_POWERSHELL);
        assert_eq!(st.lines, 6);
        assert_eq!(st.comments, 4);
        assert_eq!(st.code, 1);
        assert_eq!(st.blanks, 1);

        let bat = b"@echo off\r\nREM a comment\r\nrem lower\r\n:: double colon\r\nREMAINING=1\r\n";
        let st = classify_bytes(bat, &LANG_BATCH);
        assert_eq!(st.lines, 5);
        assert_eq!(st.comments, 3);
        assert_eq!(st.code, 2);
        assert_eq!(st.blanks, 0);

        let lua = b"-- line\n--[[\nblock\n]]\nlocal x = 1\n";
        let st = classify_bytes(lua, &LANG_LUA);
        assert_eq!(st.lines, 5);
        assert_eq!(st.comments, 4);
        assert_eq!(st.code, 1);
        assert_eq!(st.blanks, 0);
    }

    #[test]
    fn test_binary_detection() {
        assert!(is_binary(b"hello\0world"));
        assert!(!is_binary(b"fn main() {}\n"));
    }

    #[test]
    fn test_nested_gitignore_and_git_skip_scan() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let tmp = env::temp_dir().join(format!("tokferris_test_{nanos}"));
        fs::create_dir_all(tmp.join(".git")).unwrap();
        fs::create_dir_all(tmp.join("sub/ignored_dir")).unwrap();
        fs::write(tmp.join(".gitignore"), "*.log\n").unwrap();
        fs::write(tmp.join("main.rs"), "fn main() {}\n").unwrap();
        fs::write(tmp.join(".git/hook.sh"), "echo hi\n").unwrap();
        fs::write(tmp.join("sub/.gitignore"), "ignored_dir/\n").unwrap();
        fs::write(tmp.join("sub/keep.py"), "print(1)\n").unwrap();
        fs::write(tmp.join("sub/ignored_dir/skip.rs"), "fn skip() {}\n").unwrap();

        let respected = scan_path(&tmp, true).unwrap();
        assert_eq!(respected.len(), 2);

        let ignored = scan_path(&tmp, false).unwrap();
        assert_eq!(ignored.len(), 4);

        let _ = fs::remove_dir_all(&tmp);
    }
}
