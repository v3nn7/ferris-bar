//! Rich Polish file type descriptions, categories, and subtle badge colors.
//!
//! Zero external dependencies; edition 2021. Provides Win11 Explorer-style
//! Polish type labels, coarse [`FileCategory`] grouping, and muted RGB badge
//! colors for 90+ common file extensions, plus compound archive and well-known
//! extensionless filename recognition.

/// Coarse semantic category for a file system entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FileCategory {
    Folder,
    Code,
    Markup,
    Data,
    Document,
    Spreadsheet,
    Presentation,
    Image,
    Video,
    Audio,
    Archive,
    Executable,
    Library,
    Script,
    Database,
    Shortcut,
    Font,
    System,
    Other,
}

impl FileCategory {
    /// Returns a concise Polish label for this category.
    pub const fn label_pl(self) -> &'static str {
        match self {
            Self::Folder => "Folder",
            Self::Code => "Kod źródłowy",
            Self::Markup => "Znaczniki i styl",
            Self::Data => "Dane i konfiguracja",
            Self::Document => "Dokument",
            Self::Spreadsheet => "Arkusz kalkulacyjny",
            Self::Presentation => "Prezentacja",
            Self::Image => "Obraz",
            Self::Video => "Wideo",
            Self::Audio => "Audio",
            Self::Archive => "Archiwum",
            Self::Executable => "Program",
            Self::Library => "Biblioteka",
            Self::Script => "Skrypt",
            Self::Database => "Baza danych",
            Self::Shortcut => "Skrót",
            Self::Font => "Czcionka",
            Self::System => "Plik systemowy",
            Self::Other => "Inny plik",
        }
    }

    /// Returns a subtle, muted RGB badge accent color suitable for Win11-style UI pills.
    pub const fn badge_rgb(self) -> (u8, u8, u8) {
        match self {
            Self::Folder => (219, 178, 92),        // warm folder gold
            Self::Code => (116, 168, 219),         // muted steel blue
            Self::Markup => (130, 184, 198),       // soft teal
            Self::Data => (162, 176, 194),         // cool slate
            Self::Document => (124, 158, 212),     // calm document blue
            Self::Spreadsheet => (108, 179, 134),  // soft sage green
            Self::Presentation => (214, 146, 108), // muted terracotta
            Self::Image => (172, 138, 206),        // soft lavender
            Self::Video => (208, 128, 148),        // dusty rose
            Self::Audio => (118, 186, 174),        // muted seafoam
            Self::Archive => (202, 168, 112),      // warm ochre
            Self::Executable => (126, 178, 160),   // muted mint
            Self::Library => (154, 150, 182),      // dusky indigo
            Self::Script => (148, 176, 118),       // muted olive
            Self::Database => (196, 156, 126),     // muted bronze
            Self::Shortcut => (138, 180, 214),     // soft sky blue
            Self::Font => (182, 162, 174),         // muted mauve
            Self::System => (156, 156, 162),       // neutral grey
            Self::Other => (142, 146, 154),        // subdued grey
        }
    }

    /// Packs [`Self::badge_rgb`] as a Win32 `COLORREF` (`0x00BBGGRR`).
    pub const fn badge_colorref(self) -> u32 {
        let (r, g, b) = self.badge_rgb();
        ((b as u32) << 16) | ((g as u32) << 8) | (r as u32)
    }
}

/// Static descriptor for a known file extension or special entry type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileTypeInfo {
    /// Canonical lowercase extension without a leading dot (or `""` for folders/unknown).
    pub extension: &'static str,
    /// Human-readable Polish description shown in Explorer's "Typ" column.
    pub description: &'static str,
    /// Semantic file category.
    pub category: FileCategory,
    /// Subtle RGB color used for file-type badges or accents.
    pub badge_rgb: (u8, u8, u8),
    /// Short uppercase tag for compact badge pills (e.g. `"RS"`, `"PNG"`).
    pub short_badge: &'static str,
}

impl FileTypeInfo {
    /// Packs [`Self::badge_rgb`] as a Win32 `COLORREF` (`0x00BBGGRR`).
    pub const fn badge_colorref(self) -> u32 {
        let (r, g, b) = self.badge_rgb;
        ((b as u32) << 16) | ((g as u32) << 8) | (r as u32)
    }
}

/// Owned descriptor returned when fallback formatting creates a dynamic label
/// (for example `"Plik XYZ"` for an unknown extension).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedFileType {
    /// Normalized lowercase extension (without dot) or `""`.
    pub extension: String,
    /// Polish type description.
    pub description: String,
    /// Semantic file category.
    pub category: FileCategory,
    /// Subtle RGB badge color.
    pub badge_rgb: (u8, u8, u8),
    /// Short uppercase badge tag (up to 4 chars).
    pub short_badge: String,
}

impl ResolvedFileType {
    /// Packs [`Self::badge_rgb`] as a Win32 `COLORREF` (`0x00BBGGRR`).
    pub fn badge_colorref(&self) -> u32 {
        let (r, g, b) = self.badge_rgb;
        ((b as u32) << 16) | ((g as u32) << 8) | (r as u32)
    }

    fn from_static(info: FileTypeInfo) -> Self {
        Self {
            extension: info.extension.to_string(),
            description: info.description.to_string(),
            category: info.category,
            badge_rgb: info.badge_rgb,
            short_badge: info.short_badge.to_string(),
        }
    }
}

const fn entry(
    extension: &'static str,
    description: &'static str,
    category: FileCategory,
    short_badge: &'static str,
) -> FileTypeInfo {
    FileTypeInfo {
        extension,
        description,
        category,
        badge_rgb: category.badge_rgb(),
        short_badge,
    }
}

const fn entry_rgb(
    extension: &'static str,
    description: &'static str,
    category: FileCategory,
    badge_rgb: (u8, u8, u8),
    short_badge: &'static str,
) -> FileTypeInfo {
    FileTypeInfo {
        extension,
        description,
        category,
        badge_rgb,
        short_badge,
    }
}

/// Static folder descriptor.
pub const FOLDER_TYPE: FileTypeInfo =
    entry("", "Folder plików", FileCategory::Folder, "DIR");

/// Static table of known file types with rich Polish descriptions and subtle badge colors.
static KNOWN_FILE_TYPES: &[FileTypeInfo] = &[
    // --- Code ---
    entry_rgb("rs", "Kod źródłowy Rust", FileCategory::Code, (206, 134, 106), "RS"),
    entry_rgb("cs", "Kod źródłowy C#", FileCategory::Code, (132, 168, 206), "CS"),
    entry_rgb("py", "Skrypt języka Python", FileCategory::Code, (124, 168, 198), "PY"),
    entry_rgb("pyw", "Skrypt okienkowy Python", FileCategory::Code, (124, 168, 198), "PYW"),
    entry_rgb("js", "Skrypt języka JavaScript", FileCategory::Code, (212, 192, 114), "JS"),
    entry_rgb("mjs", "Moduł ES JavaScript", FileCategory::Code, (212, 192, 114), "MJS"),
    entry_rgb("cjs", "Moduł CommonJS", FileCategory::Code, (212, 192, 114), "CJS"),
    entry_rgb("ts", "Kod źródłowy TypeScript", FileCategory::Code, (108, 158, 206), "TS"),
    entry_rgb("tsx", "Komponent React TypeScript", FileCategory::Code, (108, 168, 214), "TSX"),
    entry_rgb("jsx", "Komponent React JavaScript", FileCategory::Code, (118, 182, 208), "JSX"),
    entry("c", "Kod źródłowy C", FileCategory::Code, "C"),
    entry("h", "Plik nagłówkowy C/C++", FileCategory::Code, "H"),
    entry("cpp", "Kod źródłowy C++", FileCategory::Code, "CPP"),
    entry("cc", "Kod źródłowy C++", FileCategory::Code, "CC"),
    entry("hpp", "Plik nagłówkowy C++", FileCategory::Code, "HPP"),
    entry_rgb("java", "Kod źródłowy Java", FileCategory::Code, (204, 144, 116), "JAVA"),
    entry_rgb("kt", "Kod źródłowy Kotlin", FileCategory::Code, (162, 138, 204), "KT"),
    entry_rgb("go", "Kod źródłowy Go", FileCategory::Code, (112, 184, 198), "GO"),
    entry_rgb("php", "Skrypt języka PHP", FileCategory::Code, (148, 148, 196), "PHP"),
    entry_rgb("rb", "Skrypt języka Ruby", FileCategory::Code, (198, 122, 126), "RB"),
    entry_rgb("swift", "Kod źródłowy Swift", FileCategory::Code, (214, 142, 112), "SWF"),
    entry("lua", "Skrypt języka Lua", FileCategory::Code, "LUA"),
    entry_rgb("zig", "Kod źródłowy Zig", FileCategory::Code, (210, 172, 108), "ZIG"),
    entry("r", "Skrypt statystyczny R", FileCategory::Code, "R"),
    entry("scala", "Kod źródłowy Scala", FileCategory::Code, "SC"),
    entry("dart", "Kod źródłowy Dart", FileCategory::Code, "DART"),
    entry("ex", "Kod źródłowy Elixir", FileCategory::Code, "EX"),
    entry("exs", "Skrypt Elixir", FileCategory::Code, "EXS"),
    // --- Markup / Web / Styles ---
    entry_rgb("html", "Dokument HTML", FileCategory::Markup, (210, 142, 112), "HTML"),
    entry_rgb("htm", "Dokument HTML", FileCategory::Markup, (210, 142, 112), "HTM"),
    entry("xml", "Dokument XML", FileCategory::Markup, "XML"),
    entry_rgb("css", "Arkusz stylów CSS", FileCategory::Markup, (112, 158, 208), "CSS"),
    entry_rgb("scss", "Arkusz stylów SCSS", FileCategory::Markup, (194, 136, 168), "SCSS"),
    entry_rgb("sass", "Arkusz stylów Sass", FileCategory::Markup, (194, 136, 168), "SASS"),
    entry("less", "Arkusz stylów Less", FileCategory::Markup, "LESS"),
    entry_rgb("vue", "Komponent Vue", FileCategory::Markup, (114, 182, 146), "VUE"),
    entry_rgb("svelte", "Komponent Svelte", FileCategory::Markup, (212, 138, 110), "SVLT"),
    entry("md", "Dokument Markdown", FileCategory::Markup, "MD"),
    entry("markdown", "Dokument Markdown", FileCategory::Markup, "MD"),
    entry("rst", "Dokument reStructuredText", FileCategory::Markup, "RST"),
    entry("tex", "Dokument LaTeX", FileCategory::Markup, "TEX"),
    // --- Data / Config ---
    entry_rgb("json", "Plik danych JSON", FileCategory::Data, (196, 180, 118), "JSON"),
    entry_rgb("jsonc", "Plik JSON z komentarzami", FileCategory::Data, (196, 180, 118), "JSON"),
    entry_rgb("toml", "Plik konfiguracji TOML", FileCategory::Data, (176, 162, 146), "TOML"),
    entry_rgb("yaml", "Plik konfiguracji YAML", FileCategory::Data, (192, 148, 142), "YAML"),
    entry_rgb("yml", "Plik konfiguracji YAML", FileCategory::Data, (192, 148, 142), "YML"),
    entry("ini", "Ustawienia konfiguracji INI", FileCategory::Data, "INI"),
    entry("cfg", "Plik konfiguracji CFG", FileCategory::Data, "CFG"),
    entry("conf", "Plik konfiguracji", FileCategory::Data, "CONF"),
    entry("env", "Zmienne środowiskowe", FileCategory::Data, "ENV"),
    entry_rgb("csv", "Dane rozdzielane przecinkami CSV", FileCategory::Data, (118, 178, 138), "CSV"),
    entry_rgb("tsv", "Dane rozdzielane tabulatorami TSV", FileCategory::Data, (118, 178, 138), "TSV"),
    entry("lock", "Plik blokady zależności", FileCategory::Data, "LOCK"),
    entry("log", "Dziennik zdarzeń (log)", FileCategory::Data, "LOG"),
    // --- Documents ---
    entry("txt", "Dokument tekstowy", FileCategory::Document, "TXT"),
    entry_rgb("pdf", "Dokument PDF", FileCategory::Document, (206, 118, 116), "PDF"),
    entry_rgb("doc", "Dokument Microsoft Word", FileCategory::Document, (112, 152, 208), "DOC"),
    entry_rgb("docx", "Dokument Microsoft Word", FileCategory::Document, (112, 152, 208), "DOCX"),
    entry("odt", "Dokument tekstowy OpenDocument", FileCategory::Document, "ODT"),
    entry("rtf", "Dokument w formacie RTF", FileCategory::Document, "RTF"),
    entry("epub", "E-book EPUB", FileCategory::Document, "EPUB"),
    // --- Spreadsheets ---
    entry("xls", "Arkusz Microsoft Excel", FileCategory::Spreadsheet, "XLS"),
    entry("xlsx", "Arkusz Microsoft Excel", FileCategory::Spreadsheet, "XLSX"),
    entry("ods", "Arkusz kalkulacyjny OpenDocument", FileCategory::Spreadsheet, "ODS"),
    // --- Presentations ---
    entry("ppt", "Prezentacja Microsoft PowerPoint", FileCategory::Presentation, "PPT"),
    entry("pptx", "Prezentacja Microsoft PowerPoint", FileCategory::Presentation, "PPTX"),
    entry("odp", "Prezentacja OpenDocument", FileCategory::Presentation, "ODP"),
    // --- Images ---
    entry("png", "Obraz PNG", FileCategory::Image, "PNG"),
    entry("jpg", "Obraz JPEG", FileCategory::Image, "JPG"),
    entry("jpeg", "Obraz JPEG", FileCategory::Image, "JPEG"),
    entry("webp", "Obraz WebP", FileCategory::Image, "WEBP"),
    entry_rgb("svg", "Grafika wektorowa SVG", FileCategory::Image, (206, 168, 108), "SVG"),
    entry("gif", "Obraz animowany GIF", FileCategory::Image, "GIF"),
    entry("bmp", "Mapa bitowa BMP", FileCategory::Image, "BMP"),
    entry("ico", "Ikona systemu Windows", FileCategory::Image, "ICO"),
    entry("tif", "Obraz TIFF", FileCategory::Image, "TIF"),
    entry("tiff", "Obraz TIFF", FileCategory::Image, "TIFF"),
    entry("heic", "Obraz HEIC", FileCategory::Image, "HEIC"),
    entry("avif", "Obraz AVIF", FileCategory::Image, "AVIF"),
    entry("raw", "Obraz surowy RAW", FileCategory::Image, "RAW"),
    entry_rgb("psd", "Projekt Adobe Photoshop", FileCategory::Image, (118, 152, 206), "PSD"),
    // --- Video ---
    entry("mp4", "Film MP4", FileCategory::Video, "MP4"),
    entry("mkv", "Film Matroska MKV", FileCategory::Video, "MKV"),
    entry("avi", "Film AVI", FileCategory::Video, "AVI"),
    entry("mov", "Film QuickTime MOV", FileCategory::Video, "MOV"),
    entry("wmv", "Film Windows Media WMV", FileCategory::Video, "WMV"),
    entry("webm", "Film WebM", FileCategory::Video, "WEBM"),
    entry("flv", "Film Flash FLV", FileCategory::Video, "FLV"),
    entry("m4v", "Film M4V", FileCategory::Video, "M4V"),
    // --- Audio ---
    entry("mp3", "Plik audio MP3", FileCategory::Audio, "MP3"),
    entry("wav", "Dźwięk bezstratny WAV", FileCategory::Audio, "WAV"),
    entry("flac", "Dźwięk bezstratny FLAC", FileCategory::Audio, "FLAC"),
    entry("ogg", "Plik audio OGG", FileCategory::Audio, "OGG"),
    entry("aac", "Plik audio AAC", FileCategory::Audio, "AAC"),
    entry("m4a", "Plik audio M4A", FileCategory::Audio, "M4A"),
    entry("wma", "Plik audio Windows Media", FileCategory::Audio, "WMA"),
    entry("opus", "Plik audio Opus", FileCategory::Audio, "OPUS"),
    entry("mid", "Sekwencja MIDI", FileCategory::Audio, "MIDI"),
    entry("midi", "Sekwencja MIDI", FileCategory::Audio, "MIDI"),
    // --- Archives ---
    entry("zip", "Archiwum ZIP", FileCategory::Archive, "ZIP"),
    entry("7z", "Archiwum 7-Zip", FileCategory::Archive, "7Z"),
    entry("rar", "Archiwum WinRAR", FileCategory::Archive, "RAR"),
    entry("tar", "Archiwum TAR", FileCategory::Archive, "TAR"),
    entry("gz", "Archiwum GZIP", FileCategory::Archive, "GZ"),
    entry("bz2", "Archiwum BZIP2", FileCategory::Archive, "BZ2"),
    entry("xz", "Archiwum XZ", FileCategory::Archive, "XZ"),
    entry("zst", "Archiwum Zstandard", FileCategory::Archive, "ZST"),
    entry("iso", "Obraz dysku ISO", FileCategory::Archive, "ISO"),
    entry("cab", "Archiwum Windows CAB", FileCategory::Archive, "CAB"),
    entry("whl", "Pakiet Python Wheel", FileCategory::Archive, "WHL"),
    // --- Executables & Installers ---
    entry("exe", "Aplikacja", FileCategory::Executable, "EXE"),
    entry("msi", "Instalator Windows", FileCategory::Executable, "MSI"),
    entry("msix", "Pakiet aplikacji MSIX", FileCategory::Executable, "MSIX"),
    entry("appx", "Pakiet aplikacji AppX", FileCategory::Executable, "APPX"),
    entry("com", "Program DOS/Windows", FileCategory::Executable, "COM"),
    entry("scr", "Wygaszacz ekranu", FileCategory::Executable, "SCR"),
    // --- Libraries & Symbols ---
    entry("dll", "Biblioteka DLL", FileCategory::Library, "DLL"),
    entry("sys", "Sterownik systemowy", FileCategory::Library, "SYS"),
    entry("lib", "Biblioteka statyczna", FileCategory::Library, "LIB"),
    entry("so", "Biblioteka współdzielona SO", FileCategory::Library, "SO"),
    entry("dylib", "Biblioteka dynamiczna macOS", FileCategory::Library, "DYLB"),
    entry("pdb", "Symbole debugowania PDB", FileCategory::Library, "PDB"),
    // --- Scripts ---
    entry("ps1", "Skrypt PowerShell", FileCategory::Script, "PS1"),
    entry("psm1", "Moduł PowerShell", FileCategory::Script, "PSM1"),
    entry("bat", "Plik wsadowy Windows", FileCategory::Script, "BAT"),
    entry("cmd", "Skrypt poleceń Windows", FileCategory::Script, "CMD"),
    entry("sh", "Skrypt powłoki Shell", FileCategory::Script, "SH"),
    entry("bash", "Skrypt powłoki Bash", FileCategory::Script, "BASH"),
    entry("vbs", "Skrypt VBScript", FileCategory::Script, "VBS"),
    entry("reg", "Wpisy rejestru Windows", FileCategory::Script, "REG"),
    // --- Database ---
    entry("sql", "Skrypt bazy danych SQL", FileCategory::Database, "SQL"),
    entry("db", "Plik bazy danych", FileCategory::Database, "DB"),
    entry("sqlite", "Baza danych SQLite", FileCategory::Database, "SQL3"),
    entry("sqlite3", "Baza danych SQLite 3", FileCategory::Database, "SQL3"),
    entry("mdb", "Baza danych Microsoft Access", FileCategory::Database, "MDB"),
    entry("accdb", "Baza danych Microsoft Access", FileCategory::Database, "ACCDB"),
    // --- Shortcuts ---
    entry("lnk", "Skrót systemu Windows", FileCategory::Shortcut, "LNK"),
    entry("url", "Skrót internetowy", FileCategory::Shortcut, "URL"),
    // --- Fonts ---
    entry("ttf", "Czcionka TrueType", FileCategory::Font, "TTF"),
    entry("otf", "Czcionka OpenType", FileCategory::Font, "OTF"),
    entry("woff", "Czcionka internetowa WOFF", FileCategory::Font, "WOFF"),
    entry("woff2", "Czcionka internetowa WOFF2", FileCategory::Font, "WOF2"),
    // --- System / Misc ---
    entry("tmp", "Plik tymczasowy", FileCategory::System, "TMP"),
    entry("bak", "Kopia zapasowa", FileCategory::System, "BAK"),
    entry("old", "Poprzednia wersja pliku", FileCategory::System, "OLD"),
    entry("dmp", "Zrzut pamięci", FileCategory::System, "DMP"),
    entry("inf", "Informacje instalacyjne INF", FileCategory::System, "INF"),
    entry("cat", "Katalog zabezpieczeń Windows", FileCategory::System, "CAT"),
    entry("cer", "Certyfikat zabezpieczeń", FileCategory::System, "CER"),
    entry("pem", "Klucz lub certyfikat PEM", FileCategory::System, "PEM"),
];

/// Compound archive extensions checked before single-extension lookup.
static COMPOUND_FILE_TYPES: &[FileTypeInfo] = &[
    entry("tar.gz", "Archiwum TAR skompresowane GZIP", FileCategory::Archive, "TGZ"),
    entry("tar.bz2", "Archiwum TAR skompresowane BZIP2", FileCategory::Archive, "TBZ"),
    entry("tar.xz", "Archiwum TAR skompresowane XZ", FileCategory::Archive, "TXZ"),
    entry("tar.zst", "Archiwum TAR skompresowane Zstd", FileCategory::Archive, "TZST"),
];

/// Returns the full static table of known file types.
pub fn known_extensions() -> &'static [FileTypeInfo] {
    KNOWN_FILE_TYPES
}

/// Normalizes an extension string or filename suffix into a lowercase extension
/// without any leading dot. Returns an empty string if none is present.
pub fn normalize_ext(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    // Isolate the final path segment if a full path was passed.
    let file_name = trimmed
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(trimmed)
        .trim();

    if file_name.is_empty() {
        return String::new();
    }

    // If the input looks like a bare extension with leading dot (e.g. ".rs"),
    // treat what follows as the extension.
    if let Some(after_dot) = file_name.strip_prefix('.') {
        if !after_dot.contains('.') && !after_dot.is_empty() {
            return after_dot.to_ascii_lowercase();
        }
    }

    match file_name.rfind('.') {
        Some(pos) if pos + 1 < file_name.len() && pos > 0 => {
            file_name[pos + 1..].to_ascii_lowercase()
        }
        None if !file_name.is_empty() => file_name.to_ascii_lowercase(),
        _ => String::new(),
    }
}

/// Looks up a known file type descriptor by extension (with or without leading dot,
/// case-insensitive).
pub fn lookup_extension(ext: &str) -> Option<FileTypeInfo> {
    let trimmed = ext.trim().trim_start_matches('.');
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    COMPOUND_FILE_TYPES
        .iter()
        .chain(KNOWN_FILE_TYPES.iter())
        .copied()
        .find(|info| info.extension == lower)
}

/// Describes an extension (with or without leading dot), falling back to a
/// clean Polish label (`"Plik EXT"` or `"Plik"`) for unknown extensions.
pub fn describe_extension(ext: &str) -> ResolvedFileType {
    let normalized = ext.trim().trim_start_matches('.').to_ascii_lowercase();
    if normalized.is_empty() {
        return ResolvedFileType {
            extension: String::new(),
            description: "Plik".to_string(),
            category: FileCategory::Other,
            badge_rgb: FileCategory::Other.badge_rgb(),
            short_badge: String::new(),
        };
    }

    if let Some(info) = lookup_extension(&normalized) {
        return ResolvedFileType::from_static(info);
    }

    let upper = normalized.to_ascii_uppercase();
    let short_badge: String = upper.chars().take(4).collect();
    ResolvedFileType {
        extension: normalized,
        description: format!("Plik {upper}"),
        category: FileCategory::Other,
        badge_rgb: FileCategory::Other.badge_rgb(),
        short_badge,
    }
}

/// Resolves a rich Polish file type descriptor from a filename or path and directory flag.
///
/// Handles folders, compound `.tar.*` archives, well-known dotfiles (`.gitignore`,
/// `.env`, `.editorconfig`), and common extensionless project files (`Makefile`,
/// `Dockerfile`, `LICENSE`, `README`, `Cargo.lock`).
pub fn describe_filename(name: &str, is_dir: bool) -> ResolvedFileType {
    if is_dir {
        return ResolvedFileType::from_static(FOLDER_TYPE);
    }

    let base = name
        .trim()
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(name)
        .trim();

    if base.is_empty() {
        return describe_extension("");
    }

    let lower = base.to_ascii_lowercase();

    // Well-known dotfiles and extensionless project files.
    match lower.as_str() {
        ".gitignore" | ".gitattributes" | ".gitmodules" => {
            return ResolvedFileType {
                extension: lower,
                description: "Konfiguracja Git".to_string(),
                category: FileCategory::Data,
                badge_rgb: (196, 134, 114),
                short_badge: "GIT".to_string(),
            };
        }
        ".env" | ".env.local" | ".env.example" | ".env.production" | ".env.development" => {
            return ResolvedFileType {
                extension: "env".to_string(),
                description: "Zmienne środowiskowe".to_string(),
                category: FileCategory::Data,
                badge_rgb: FileCategory::Data.badge_rgb(),
                short_badge: "ENV".to_string(),
            };
        }
        ".editorconfig" => {
            return ResolvedFileType {
                extension: "editorconfig".to_string(),
                description: "Konfiguracja edytora".to_string(),
                category: FileCategory::Data,
                badge_rgb: FileCategory::Data.badge_rgb(),
                short_badge: "CFG".to_string(),
            };
        }
        "makefile" => {
            return ResolvedFileType {
                extension: String::new(),
                description: "Plik budowania Makefile".to_string(),
                category: FileCategory::Script,
                badge_rgb: FileCategory::Script.badge_rgb(),
                short_badge: "MAKE".to_string(),
            };
        }
        "dockerfile" => {
            return ResolvedFileType {
                extension: String::new(),
                description: "Konfiguracja obrazu Docker".to_string(),
                category: FileCategory::Data,
                badge_rgb: (116, 168, 212),
                short_badge: "DCKR".to_string(),
            };
        }
        "license" | "licence" => {
            return ResolvedFileType {
                extension: String::new(),
                description: "Plik licencji".to_string(),
                category: FileCategory::Document,
                badge_rgb: FileCategory::Document.badge_rgb(),
                short_badge: "LIC".to_string(),
            };
        }
        "readme" => {
            return ResolvedFileType {
                extension: String::new(),
                description: "Dokument informacyjny README".to_string(),
                category: FileCategory::Document,
                badge_rgb: FileCategory::Document.badge_rgb(),
                short_badge: "READ".to_string(),
            };
        }
        _ => {}
    }

    // Compound archives such as `.tar.gz`, `.tar.xz`, `.tar.bz2`, `.tar.zst`.
    for compound in COMPOUND_FILE_TYPES {
        let suffix = format!(".{}", compound.extension);
        if lower.ends_with(&suffix) {
            return ResolvedFileType::from_static(*compound);
        }
    }

    let ext = match base.rfind('.') {
        Some(pos) if pos > 0 && pos + 1 < base.len() => &base[pos + 1..],
        _ => "",
    };

    describe_extension(ext)
}

/// Convenience helper returning only the Polish type description string.
pub fn polish_type_label(name: &str, is_dir: bool) -> String {
    describe_filename(name, is_dir).description
}

/// Returns `true` if the extension belongs to an archive or disk image category.
pub fn is_archive(ext: &str) -> bool {
    matches!(
        lookup_extension(ext).map(|i| i.category),
        Some(FileCategory::Archive)
    )
}

/// Returns `true` if the extension is an image, video, or audio media file.
pub fn is_media(ext: &str) -> bool {
    matches!(
        lookup_extension(ext).map(|i| i.category),
        Some(FileCategory::Image | FileCategory::Video | FileCategory::Audio)
    )
}

/// Returns `true` if the extension is source code, markup, script, or SQL.
pub fn is_code_like(ext: &str) -> bool {
    matches!(
        lookup_extension(ext).map(|i| i.category),
        Some(
            FileCategory::Code
                | FileCategory::Markup
                | FileCategory::Script
                | FileCategory::Database
        )
    )
}

/// Returns `true` if the extension is an executable or Windows installer package.
pub fn is_executable_like(ext: &str) -> bool {
    matches!(
        lookup_extension(ext).map(|i| i.category),
        Some(FileCategory::Executable)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn has_at_least_60_unique_extensions() {
        let all = known_extensions();
        assert!(
            all.len() >= 60,
            "expected at least 60 extensions, got {}",
            all.len()
        );
        let mut seen = HashSet::new();
        for info in all {
            assert!(!info.extension.is_empty());
            assert!(
                info.extension == info.extension.to_ascii_lowercase(),
                "extension {} must be lowercase",
                info.extension
            );
            assert!(
                seen.insert(info.extension),
                "duplicate extension: {}",
                info.extension
            );
            assert!(!info.description.is_empty());
            assert!(!info.short_badge.is_empty());
        }
    }

    #[test]
    fn covers_all_requested_core_extensions() {
        let required = [
            "rs", "cs", "py", "js", "ts", "json", "toml", "yaml", "md", "txt", "png", "jpg",
            "webp", "svg", "mp4", "mp3", "wav", "zip", "7z", "rar", "exe", "msi", "lnk", "dll",
            "ps1", "bat", "sql", "pdf", "docx",
        ];
        for ext in required {
            assert!(
                lookup_extension(ext).is_some(),
                "missing required extension: {ext}"
            );
        }
    }

    #[test]
    fn lookup_is_case_insensitive_and_ignores_leading_dot() {
        let a = lookup_extension("rs").unwrap();
        let b = lookup_extension(".RS").unwrap();
        let c = lookup_extension("  .Rs  ").unwrap();
        assert_eq!(a, b);
        assert_eq!(b, c);
        assert_eq!(a.description, "Kod źródłowy Rust");
        assert_eq!(a.category, FileCategory::Code);
    }

    #[test]
    fn describe_filename_handles_directories() {
        let info = describe_filename("Dokumenty", true);
        assert_eq!(info.description, "Folder plików");
        assert_eq!(info.category, FileCategory::Folder);
        assert_eq!(info.badge_rgb, FileCategory::Folder.badge_rgb());
    }

    #[test]
    fn describe_filename_handles_paths_and_uppercase() {
        let info = describe_filename(r"C:\Users\jan\Obrazy\ZDJECIE.JPG", false);
        assert_eq!(info.extension, "jpg");
        assert_eq!(info.description, "Obraz JPEG");
        assert_eq!(info.category, FileCategory::Image);
    }

    #[test]
    fn describe_filename_handles_compound_archives() {
        let gz = describe_filename("backup-2026.tar.gz", false);
        assert_eq!(gz.extension, "tar.gz");
        assert_eq!(gz.category, FileCategory::Archive);
        assert_eq!(gz.short_badge, "TGZ");

        let xz = describe_filename("source.TAR.XZ", false);
        assert_eq!(xz.extension, "tar.xz");
        assert_eq!(xz.category, FileCategory::Archive);
    }

    #[test]
    fn describe_filename_handles_dotfiles_and_extensionless_names() {
        assert_eq!(polish_type_label(".gitignore", false), "Konfiguracja Git");
        assert_eq!(polish_type_label(".env", false), "Zmienne środowiskowe");
        assert_eq!(
            polish_type_label("Dockerfile", false),
            "Konfiguracja obrazu Docker"
        );
        assert_eq!(
            polish_type_label("Makefile", false),
            "Plik budowania Makefile"
        );
        assert_eq!(polish_type_label("LICENSE", false), "Plik licencji");
        assert_eq!(polish_type_label("noext", false), "Plik");
    }

    #[test]
    fn describe_extension_fallback_formats_unknown_extensions() {
        let info = describe_extension(".xyz123");
        assert_eq!(info.extension, "xyz123");
        assert_eq!(info.description, "Plik XYZ123");
        assert_eq!(info.category, FileCategory::Other);
        assert_eq!(info.short_badge, "XYZ1");
    }

    #[test]
    fn normalize_ext_behaves_predictably() {
        assert_eq!(normalize_ext(".RS"), "rs");
        assert_eq!(normalize_ext("main.rs"), "rs");
        assert_eq!(normalize_ext(r"C:\a\b\file.TOML"), "toml");
        assert_eq!(normalize_ext("   "), "");
        assert_eq!(normalize_ext(".gitignore"), "gitignore");
    }

    #[test]
    fn colorref_packs_bgr_correctly() {
        let cat = FileCategory::Code;
        let (r, g, b) = cat.badge_rgb();
        let cref = cat.badge_colorref();
        assert_eq!(cref & 0xFF, r as u32);
        assert_eq!((cref >> 8) & 0xFF, g as u32);
        assert_eq!((cref >> 16) & 0xFF, b as u32);
        assert_eq!((cref >> 24) & 0xFF, 0);
    }

    #[test]
    fn category_predicates_classify_correctly() {
        assert!(is_archive("zip"));
        assert!(is_archive(".tar.gz"));
        assert!(!is_archive("png"));

        assert!(is_media("png"));
        assert!(is_media("mp4"));
        assert!(is_media("flac"));
        assert!(!is_media("rs"));

        assert!(is_code_like("rs"));
        assert!(is_code_like("html"));
        assert!(is_code_like("ps1"));
        assert!(is_code_like("sql"));
        assert!(!is_code_like("jpg"));

        assert!(is_executable_like("exe"));
        assert!(is_executable_like("msi"));
        assert!(!is_executable_like("dll"));
    }

    #[test]
    fn all_categories_have_polish_labels_and_subtle_colors() {
        let cats = [
            FileCategory::Folder,
            FileCategory::Code,
            FileCategory::Markup,
            FileCategory::Data,
            FileCategory::Document,
            FileCategory::Spreadsheet,
            FileCategory::Presentation,
            FileCategory::Image,
            FileCategory::Video,
            FileCategory::Audio,
            FileCategory::Archive,
            FileCategory::Executable,
            FileCategory::Library,
            FileCategory::Script,
            FileCategory::Database,
            FileCategory::Shortcut,
            FileCategory::Font,
            FileCategory::System,
            FileCategory::Other,
        ];
        for cat in cats {
            assert!(!cat.label_pl().is_empty());
            let (r, g, b) = cat.badge_rgb();
            // Subtle colors stay away from harsh pure neon 0/255 extremes.
            assert!(r >= 80 && r <= 230, "r out of subtle range for {cat:?}: {r}");
            assert!(g >= 80 && g <= 230, "g out of subtle range for {cat:?}: {g}");
            assert!(b >= 80 && b <= 230, "b out of subtle range for {cat:?}: {b}");
        }
    }
}
