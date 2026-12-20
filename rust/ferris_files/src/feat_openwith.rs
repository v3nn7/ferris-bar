//! "Otwórz za pomocą" recommendation model for `ferris_files`.
//!
//! Zero external dependencies; edition 2021. Maps file extensions, dotfiles,
//! and well-known extensionless filenames to ordered Polish application
//! recommendations (VS Code, RustRover, Notatnik, Przeglądarka, Odtwarzacz
//! multimediów, Terminal, and related desktop handlers).

use std::fmt;

/// Logical application target shown in the "Otwórz za pomocą" menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppKind {
    VsCode,
    RustRover,
    Notepad,
    Browser,
    MediaPlayer,
    ImageViewer,
    Terminal,
    PdfReader,
    ArchiveManager,
    SystemDefault,
}

impl AppKind {
    /// Stable ASCII identifier suitable for config keys or IPC commands.
    pub const fn id(self) -> &'static str {
        match self {
            Self::VsCode => "vscode",
            Self::RustRover => "rustrover",
            Self::Notepad => "notepad",
            Self::Browser => "browser",
            Self::MediaPlayer => "media_player",
            Self::ImageViewer => "image_viewer",
            Self::Terminal => "terminal",
            Self::PdfReader => "pdf_reader",
            Self::ArchiveManager => "archive_manager",
            Self::SystemDefault => "system_default",
        }
    }

    /// Full Polish display label for menu rows.
    pub const fn label_pl(self) -> &'static str {
        match self {
            Self::VsCode => "Visual Studio Code",
            Self::RustRover => "RustRover",
            Self::Notepad => "Notatnik",
            Self::Browser => "Przeglądarka internetowa",
            Self::MediaPlayer => "Odtwarzacz multimediów",
            Self::ImageViewer => "Przeglądarka zdjęć",
            Self::Terminal => "Terminal",
            Self::PdfReader => "Czytnik PDF",
            Self::ArchiveManager => "Archiwizator plików",
            Self::SystemDefault => "Domyślna aplikacja systemowa",
        }
    }

    /// Compact Polish label for narrow buttons or badges.
    pub const fn short_label_pl(self) -> &'static str {
        match self {
            Self::VsCode => "VS Code",
            Self::RustRover => "RustRover",
            Self::Notepad => "Notatnik",
            Self::Browser => "Przeglądarka",
            Self::MediaPlayer => "Odtwarzacz",
            Self::ImageViewer => "Zdjęcia",
            Self::Terminal => "Terminal",
            Self::PdfReader => "Czytnik PDF",
            Self::ArchiveManager => "Archiwizator",
            Self::SystemDefault => "System",
        }
    }

    /// Short Polish explanation of the application role.
    pub const fn description_pl(self) -> &'static str {
        match self {
            Self::VsCode => "Edytor kodu i plików konfiguracyjnych",
            Self::RustRover => "Środowisko IDE do projektów Rust",
            Self::Notepad => "Lekki edytor zwykłego tekstu",
            Self::Browser => "Podgląd stron internetowych i dokumentów web",
            Self::MediaPlayer => "Odtwarzanie plików wideo i audio",
            Self::ImageViewer => "Podgląd obrazów i grafik",
            Self::Terminal => "Uruchamianie skryptów w powłoce systemowej",
            Self::PdfReader => "Przeglądanie dokumentów PDF",
            Self::ArchiveManager => "Przeglądanie i rozpakowywanie archiwów",
            Self::SystemDefault => "Otwarcie przy użyciu skojarzenia systemu",
        }
    }

    /// Optional executable hint that a shell launcher may probe on `PATH`.
    pub const fn command_hint(self) -> Option<&'static str> {
        match self {
            Self::VsCode => Some("code"),
            Self::RustRover => Some("rustrover"),
            Self::Notepad => Some("notepad"),
            Self::Browser => None,
            Self::MediaPlayer => None,
            Self::ImageViewer => None,
            Self::Terminal => Some("wt"),
            Self::PdfReader => None,
            Self::ArchiveManager => None,
            Self::SystemDefault => None,
        }
    }
}

impl fmt::Display for AppKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_pl())
    }
}

/// A single row inside the "Otwórz za pomocą" submenu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenWithOption {
    pub app: AppKind,
    pub label_pl: &'static str,
    pub reason_pl: &'static str,
    pub is_default: bool,
    pub is_recommended: bool,
}

impl OpenWithOption {
    const fn primary(app: AppKind, reason_pl: &'static str) -> Self {
        Self {
            app,
            label_pl: app.label_pl(),
            reason_pl,
            is_default: true,
            is_recommended: true,
        }
    }

    const fn recommended(app: AppKind, reason_pl: &'static str) -> Self {
        Self {
            app,
            label_pl: app.label_pl(),
            reason_pl,
            is_default: false,
            is_recommended: true,
        }
    }

    const fn alternative(app: AppKind, reason_pl: &'static str) -> Self {
        Self {
            app,
            label_pl: app.label_pl(),
            reason_pl,
            is_default: false,
            is_recommended: false,
        }
    }
}

/// Complete menu model for the "Otwórz za pomocą" context submenu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenWithMenu {
    pub title_pl: &'static str,
    pub extension: Option<String>,
    pub options: Vec<OpenWithOption>,
    pub fallback_label_pl: &'static str,
}

impl OpenWithMenu {
    /// Returns the default option for this file, if any.
    pub fn default_app(&self) -> Option<&OpenWithOption> {
        self.options.iter().find(|opt| opt.is_default)
    }

    /// Returns all recommended options in display order.
    pub fn recommended(&self) -> Vec<&OpenWithOption> {
        self.options.iter().filter(|opt| opt.is_recommended).collect()
    }

    /// Returns secondary (non-recommended) alternatives in display order.
    pub fn others(&self) -> Vec<&OpenWithOption> {
        self.options.iter().filter(|opt| !opt.is_recommended).collect()
    }
}

/// Menu header used across `ferris_files`.
pub const OPEN_WITH_TITLE_PL: &str = "Otwórz za pomocą";

/// Footer entry for picking an arbitrary executable.
pub const OPEN_WITH_CHOOSE_OTHER_PL: &str = "Wybierz inną aplikację…";

/// Extracts a normalized lowercase file extension without leading dots.
///
/// Accepts bare extensions (`"rs"`, `".RS"`), filenames (`"main.rs"`), or
/// full paths (`"src/lib.rs"`, `"C:\\work\\app.tar.gz"`).
pub fn normalize_ext(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }

    let base = file_basename(trimmed);
    if base.is_empty() {
        return None;
    }

    // Bare extension like "rs" or ".rs"
    if !base.contains('.') {
        return Some(base.to_ascii_lowercase());
    }

    let after_dot = base.rsplit_once('.')?.1;
    if after_dot.is_empty() {
        return None;
    }

    Some(after_dot.to_ascii_lowercase())
}

/// Returns ordered Polish "Otwórz za pomocą" recommendations for an extension.
pub fn recommend_for_ext(ext: &str) -> Vec<OpenWithOption> {
    let normalized = ext.trim().trim_start_matches('.').to_ascii_lowercase();
    match normalized.as_str() {
        // Rust ecosystem
        "rs" | "toml" | "lock" => vec![
            OpenWithOption::primary(AppKind::RustRover, "Projekt i kod Rust"),
            OpenWithOption::recommended(AppKind::VsCode, "Lekkie IDE z rust-analyzer"),
            OpenWithOption::alternative(AppKind::Notepad, "Szybki podgląd tekstu"),
        ],

        // General programming languages
        "py" | "pyw" | "pyi" | "js" | "jsx" | "mjs" | "cjs" | "ts" | "tsx" | "c" | "h"
        | "cpp" | "cc" | "cxx" | "hpp" | "hh" | "cs" | "go" | "java" | "kt" | "kts" | "swift"
        | "rb" | "php" | "lua" | "zig" | "sql" | "css" | "scss" | "sass" | "less" | "vue"
        | "svelte" | "graphql" | "proto" | "r" | "dart" | "scala" => vec![
            OpenWithOption::primary(AppKind::VsCode, "Edycja kodu źródłowego"),
            OpenWithOption::alternative(AppKind::Notepad, "Szybki podgląd tekstu"),
        ],

        // Shell scripts and command files
        "ps1" | "psm1" | "psd1" | "bat" | "cmd" | "sh" | "bash" | "zsh" | "fish" | "nu" => vec![
            OpenWithOption::primary(AppKind::Terminal, "Uruchomienie skryptu"),
            OpenWithOption::recommended(AppKind::VsCode, "Edycja i debugowanie skryptu"),
            OpenWithOption::alternative(AppKind::Notepad, "Szybki podgląd tekstu"),
        ],

        // Structured config and data files
        "json" | "jsonc" | "json5" | "yaml" | "yml" | "xml" | "ini" | "cfg" | "conf" | "env"
        | "properties" | "csv" | "tsv" | "ron" => vec![
            OpenWithOption::primary(AppKind::VsCode, "Edycja danych i konfiguracji"),
            OpenWithOption::recommended(AppKind::Notepad, "Szybki podgląd tekstu"),
        ],

        // Plain text and logs
        "txt" | "log" | "nfo" => vec![
            OpenWithOption::primary(AppKind::Notepad, "Szybki odczyt i edycja tekstu"),
            OpenWithOption::recommended(AppKind::VsCode, "Wyszukiwanie i duże pliki"),
        ],

        // Markdown and lightweight docs
        "md" | "markdown" | "mdx" | "rst" | "adoc" => vec![
            OpenWithOption::primary(AppKind::VsCode, "Edycja i podgląd Markdown"),
            OpenWithOption::recommended(AppKind::Notepad, "Szybka edycja tekstu"),
            OpenWithOption::alternative(AppKind::Browser, "Podgląd w przeglądarce"),
        ],

        // Web markup and vector graphics
        "html" | "htm" | "xhtml" | "mhtml" => vec![
            OpenWithOption::primary(AppKind::Browser, "Otwarcie strony internetowej"),
            OpenWithOption::recommended(AppKind::VsCode, "Edycja kodu HTML"),
            OpenWithOption::alternative(AppKind::Notepad, "Podgląd źródła"),
        ],

        "svg" => vec![
            OpenWithOption::primary(AppKind::Browser, "Podgląd grafiki wektorowej"),
            OpenWithOption::recommended(AppKind::VsCode, "Edycja źródła XML/SVG"),
            OpenWithOption::alternative(AppKind::ImageViewer, "Podgląd obrazu"),
        ],

        // PDF documents
        "pdf" => vec![
            OpenWithOption::primary(AppKind::PdfReader, "Przeglądanie dokumentu PDF"),
            OpenWithOption::recommended(AppKind::Browser, "Otwarcie PDF w przeglądarce"),
        ],

        // Raster images
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" | "tif" | "tiff" | "avif"
        | "heic" => vec![
            OpenWithOption::primary(AppKind::ImageViewer, "Podgląd obrazu"),
            OpenWithOption::recommended(AppKind::Browser, "Szybki podgląd w przeglądarce"),
        ],

        // Video and audio media
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "webm" | "flv" | "m4v" | "mp3" | "wav" | "flac"
        | "ogg" | "oga" | "ogv" | "m4a" | "aac" | "wma" | "opus" => vec![
            OpenWithOption::primary(AppKind::MediaPlayer, "Odtwarzanie multimediów"),
            OpenWithOption::alternative(AppKind::Browser, "Podgląd w przeglądarce"),
        ],

        // Archives
        "zip" | "7z" | "rar" | "tar" | "gz" | "bz2" | "xz" | "zst" | "tgz" | "tbz2" => vec![
            OpenWithOption::primary(AppKind::ArchiveManager, "Otwarcie archiwum"),
            OpenWithOption::alternative(AppKind::SystemDefault, "Otwarcie domyślne systemu"),
        ],

        // Fallback for unrecognized extensions
        _ => vec![
            OpenWithOption::primary(AppKind::SystemDefault, "Skojarzenie systemowe"),
            OpenWithOption::recommended(AppKind::Notepad, "Podgląd jako tekst"),
            OpenWithOption::alternative(AppKind::VsCode, "Otwarcie w edytorze kodu"),
        ],
    }
}

/// Returns ordered Polish "Otwórz za pomocą" recommendations for a filename or path.
///
/// Handles dotfiles (e.g. `.gitignore`, `.env`, `.bashrc`) and common
/// extensionless filenames (e.g. `Makefile`, `Dockerfile`, `LICENSE`, `README`)
/// before falling back to extension-based matching.
pub fn recommend_for_name(file_name: &str) -> Vec<OpenWithOption> {
    let base = file_basename(file_name.trim());
    if base.is_empty() {
        return recommend_for_ext("");
    }

    let lower = base.to_ascii_lowercase();

    // Well-known dotfiles and extensionless project files
    match lower.as_str() {
        ".bashrc" | ".bash_profile" | ".zshrc" | ".profile" | ".shinit" => {
            return recommend_for_ext("sh");
        }
        ".gitignore" | ".gitattributes" | ".gitmodules" | ".editorconfig" | ".env"
        | ".env.local" | ".env.example" | ".npmrc" | ".dockerignore" | ".prettierrc"
        | ".eslintrc" | "dockerfile" | "makefile" | "cmakelists.txt" | "justfile"
        | "jenkinsfile" | "vagrantfile" => {
            return vec![
                OpenWithOption::primary(AppKind::VsCode, "Edycja pliku projektowego"),
                OpenWithOption::recommended(AppKind::Notepad, "Szybki podgląd tekstu"),
            ];
        }
        "readme" | "license" | "licence" | "changelog" | "contributing" | "authors"
        | "notice" | "todo" => {
            return recommend_for_ext("txt");
        }
        _ => {}
    }

    // Compound archive suffix such as `.tar.gz` or `.tar.xz`
    if lower.ends_with(".tar.gz")
        || lower.ends_with(".tar.bz2")
        || lower.ends_with(".tar.xz")
        || lower.ends_with(".tar.zst")
    {
        return recommend_for_ext("tar");
    }

    if let Some((_, ext)) = lower.rsplit_once('.') {
        if !ext.is_empty() && !lower.starts_with('.') {
            return recommend_for_ext(ext);
        }
        // Hidden file with a real extension like `.foo.json`
        if lower.matches('.').count() >= 2 && !ext.is_empty() {
            return recommend_for_ext(ext);
        }
    }

    recommend_for_ext("")
}

/// Builds a complete [`OpenWithMenu`] model for a filename or path.
pub fn build_menu(file_name: &str) -> OpenWithMenu {
    let base = file_basename(file_name.trim());
    let extension = extract_display_ext(base);
    let options = recommend_for_name(file_name);

    OpenWithMenu {
        title_pl: OPEN_WITH_TITLE_PL,
        extension,
        options,
        fallback_label_pl: OPEN_WITH_CHOOSE_OTHER_PL,
    }
}

/// Returns the default recommended [`AppKind`] for a filename or path.
pub fn default_app_for_name(file_name: &str) -> AppKind {
    recommend_for_name(file_name)
        .into_iter()
        .find(|opt| opt.is_default)
        .map(|opt| opt.app)
        .unwrap_or(AppKind::SystemDefault)
}

/// Returns the Polish label of the default recommended app for a filename or path.
pub fn default_label_pl(file_name: &str) -> &'static str {
    default_app_for_name(file_name).label_pl()
}

fn file_basename(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

fn extract_display_ext(base: &str) -> Option<String> {
    if base.is_empty() {
        return None;
    }
    let lower = base.to_ascii_lowercase();
    for suffix in [".tar.gz", ".tar.bz2", ".tar.xz", ".tar.zst"] {
        if lower.ends_with(suffix) {
            return Some(suffix.trim_start_matches('.').to_string());
        }
    }
    if lower.starts_with('.') && lower.matches('.').count() == 1 {
        return None;
    }
    lower
        .rsplit_once('.')
        .filter(|(_, ext)| !ext.is_empty())
        .map(|(_, ext)| ext.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn normalize_ext_handles_variants() {
        assert_eq!(normalize_ext("rs").as_deref(), Some("rs"));
        assert_eq!(normalize_ext(".RS").as_deref(), Some("rs"));
        assert_eq!(normalize_ext("  main.rs  ").as_deref(), Some("rs"));
        assert_eq!(normalize_ext("C:\\repo\\src\\lib.rs").as_deref(), Some("rs"));
        assert_eq!(normalize_ext("README."), None);
        assert_eq!(normalize_ext("   "), None);
    }

    #[test]
    fn rust_files_prefer_rustrover_then_vscode() {
        let menu = build_menu("src/main.rs");
        assert_eq!(menu.title_pl, "Otwórz za pomocą");
        assert_eq!(menu.extension.as_deref(), Some("rs"));
        assert_eq!(menu.default_app().map(|o| o.app), Some(AppKind::RustRover));
        assert_eq!(default_label_pl("Cargo.toml"), "RustRover");
        let rec: Vec<AppKind> = menu.recommended().into_iter().map(|o| o.app).collect();
        assert_eq!(rec, vec![AppKind::RustRover, AppKind::VsCode]);
    }

    #[test]
    fn code_and_config_prefer_vscode() {
        for name in ["app.ts", "script.py", "styles.css", "config.yaml", "data.json"] {
            assert_eq!(default_app_for_name(name), AppKind::VsCode, "file: {name}");
        }
    }

    #[test]
    fn text_files_prefer_notepad() {
        assert_eq!(default_app_for_name("notatki.txt"), AppKind::Notepad);
        assert_eq!(default_app_for_name("server.log"), AppKind::Notepad);
        assert_eq!(default_label_pl("README"), "Notatnik");
    }

    #[test]
    fn web_files_prefer_browser() {
        assert_eq!(default_app_for_name("index.html"), AppKind::Browser);
        assert_eq!(default_app_for_name("logo.svg"), AppKind::Browser);
        assert_eq!(default_label_pl("page.htm"), "Przeglądarka internetowa");
    }

    #[test]
    fn media_files_prefer_media_player() {
        assert_eq!(default_app_for_name("film.mp4"), AppKind::MediaPlayer);
        assert_eq!(default_app_for_name("utwor.flac"), AppKind::MediaPlayer);
        assert_eq!(default_label_pl("clip.mkv"), "Odtwarzacz multimediów");
    }

    #[test]
    fn scripts_prefer_terminal() {
        assert_eq!(default_app_for_name("deploy.ps1"), AppKind::Terminal);
        assert_eq!(default_app_for_name("build.sh"), AppKind::Terminal);
        assert_eq!(default_app_for_name("start.bat"), AppKind::Terminal);
        assert_eq!(default_app_for_name(".bashrc"), AppKind::Terminal);
    }

    #[test]
    fn images_pdf_and_archives_map_sensibly() {
        assert_eq!(default_app_for_name("photo.png"), AppKind::ImageViewer);
        assert_eq!(default_app_for_name("raport.pdf"), AppKind::PdfReader);
        assert_eq!(default_app_for_name("backup.zip"), AppKind::ArchiveManager);
        assert_eq!(default_app_for_name("src.tar.gz"), AppKind::ArchiveManager);
        assert_eq!(
            build_menu("src.tar.gz").extension.as_deref(),
            Some("tar.gz")
        );
    }

    #[test]
    fn dotfiles_and_extensionless_project_files() {
        assert_eq!(default_app_for_name(".gitignore"), AppKind::VsCode);
        assert_eq!(default_app_for_name(".env"), AppKind::VsCode);
        assert_eq!(default_app_for_name("Makefile"), AppKind::VsCode);
        assert_eq!(default_app_for_name("Dockerfile"), AppKind::VsCode);
        assert_eq!(default_app_for_name("LICENSE"), AppKind::Notepad);
        assert_eq!(build_menu(".gitignore").extension, None);
    }

    #[test]
    fn unknown_extension_falls_back_cleanly() {
        let menu = build_menu("mystery.xyz");
        assert_eq!(
            menu.default_app().map(|o| o.app),
            Some(AppKind::SystemDefault)
        );
        assert_eq!(menu.others().len(), 1);
        assert_eq!(menu.fallback_label_pl, OPEN_WITH_CHOOSE_OTHER_PL);
    }

    #[test]
    fn menu_invariants_hold_for_representative_files() {
        let samples = [
            "main.rs",
            "app.ts",
            "notes.txt",
            "README.md",
            "index.html",
            "logo.svg",
            "raport.pdf",
            "photo.jpg",
            "movie.mp4",
            "run.ps1",
            "data.json",
            "archive.tar.gz",
            ".env",
            "Makefile",
            "unknown.qqq",
            "",
        ];

        for sample in samples {
            let menu = build_menu(sample);
            assert!(!menu.options.is_empty(), "empty menu for {sample:?}");
            let default_count = menu.options.iter().filter(|o| o.is_default).count();
            assert_eq!(default_count, 1, "expected 1 default for {sample:?}");

            let mut seen = HashSet::new();
            for opt in &menu.options {
                assert!(seen.insert(opt.app), "duplicate {:?} for {sample:?}", opt.app);
                assert!(!opt.label_pl.is_empty());
                assert!(!opt.reason_pl.is_empty());
                assert!(!opt.app.short_label_pl().is_empty());
                assert!(!opt.app.description_pl().is_empty());
            }
        }
    }
}
