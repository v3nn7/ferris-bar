//! Safe Recycle Bin / Trash confirmation and path eligibility checks for Ferris Files.
//!
//! Zero external dependencies; edition 2021 pure `std`.
//! Provides `TrashItem`, `TrashSummary`, Polish confirmation dialog builders
//! with proper pluralization, and Windows path safety checks blocking drive roots,
//! UNC share roots, critical system directories, and traversal bypasses.

/// Mode for deleting or moving items to the Recycle Bin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TrashConfirmMode {
    /// Move items to the Windows Recycle Bin (recoverable).
    RecycleBin,
    /// Permanently delete items (irreversible).
    Permanent,
}

/// Reason a path is blocked from being trashed or deleted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TrashBlockReason {
    /// Path is empty or whitespace-only.
    EmptyPath,
    /// Path contains an embedded NUL byte.
    ContainsNullByte,
    /// Path points to a drive root (e.g. `C:\`) or bare drive specifier (`C:`).
    DriveRoot,
    /// Path points to a UNC server or share root (e.g. `\\server\share`).
    UncRoot,
    /// Path points to a critical system directory or a protected subtree inside one.
    SystemCriticalDir,
    /// Path points to a critical system file at a drive root (e.g. `pagefile.sys`).
    SystemCriticalFile,
    /// Path points directly to a user profile root (e.g. `C:\Users\Name`).
    UserProfileRoot,
}

impl TrashBlockReason {
    /// Returns a concise Polish explanation for why the path is protected.
    pub fn reason_pl(self) -> &'static str {
        match self {
            Self::EmptyPath => "ścieżka jest pusta",
            Self::ContainsNullByte => "ścieżka zawiera niedozwolony znak NUL",
            Self::DriveRoot => "nie można usunąć katalogu głównego dysku",
            Self::UncRoot => "nie można usunąć katalogu głównego udziału sieciowego",
            Self::SystemCriticalDir => "chroniony katalog systemowy",
            Self::SystemCriticalFile => "chroniony plik systemowy",
            Self::UserProfileRoot => "chroniony katalog profilu użytkownika",
        }
    }
}

/// Represents a single file or directory queued for trash/deletion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrashItem {
    /// Full path to the file or directory.
    pub path: String,
    /// Display name (file or folder basename).
    pub name: String,
    /// True when the item is a directory.
    pub is_dir: bool,
    /// Size in bytes (0 if unknown or empty).
    pub size_bytes: u64,
}

impl TrashItem {
    /// Creates a new `TrashItem` with an explicit display name.
    pub fn new(
        path: impl Into<String>,
        name: impl Into<String>,
        is_dir: bool,
        size_bytes: u64,
    ) -> Self {
        Self {
            path: path.into(),
            name: name.into(),
            is_dir,
            size_bytes,
        }
    }

    /// Creates a `TrashItem` deriving `name` from the trailing component of `path`.
    pub fn from_path(path: impl Into<String>, is_dir: bool, size_bytes: u64) -> Self {
        let path = path.into();
        let name = extract_display_name(&path);
        Self {
            path,
            name,
            is_dir,
            size_bytes,
        }
    }

    /// Checks whether this item's path is eligible to be moved to trash or deleted.
    pub fn eligibility(&self) -> Result<(), TrashBlockReason> {
        check_trash_eligibility(&self.path)
    }

    /// Returns `true` if this item's path passes all safety checks.
    pub fn is_eligible(&self) -> bool {
        self.eligibility().is_ok()
    }
}

/// Entry describing an item that was rejected by safety checks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockedTrashItem {
    /// Original item path.
    pub path: String,
    /// Display name for UI reporting.
    pub name: String,
    /// Reason the item was blocked.
    pub reason: TrashBlockReason,
}

/// Aggregated statistics and safety check results for a batch of `TrashItem`s.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrashSummary {
    /// Total number of items considered.
    pub total_items: usize,
    /// Number of files (including blocked ones).
    pub file_count: usize,
    /// Number of directories (including blocked ones).
    pub dir_count: usize,
    /// Total size of all items in bytes.
    pub total_bytes: u64,
    /// Number of items that passed safety checks.
    pub eligible_count: usize,
    /// Total size of eligible items in bytes.
    pub eligible_bytes: u64,
    /// Number of items blocked by safety checks.
    pub blocked_count: usize,
    /// Details for every blocked item, preserving input order.
    pub blocked: Vec<BlockedTrashItem>,
}

impl TrashSummary {
    /// Builds a `TrashSummary` by inspecting and validating each item.
    pub fn from_items(items: &[TrashItem]) -> Self {
        let mut summary = Self {
            total_items: items.len(),
            ..Self::default()
        };

        for item in items {
            if item.is_dir {
                summary.dir_count += 1;
            } else {
                summary.file_count += 1;
            }
            summary.total_bytes = summary.total_bytes.saturating_add(item.size_bytes);

            match check_trash_eligibility(&item.path) {
                Ok(()) => {
                    summary.eligible_count += 1;
                    summary.eligible_bytes =
                        summary.eligible_bytes.saturating_add(item.size_bytes);
                }
                Err(reason) => {
                    summary.blocked_count += 1;
                    summary.blocked.push(BlockedTrashItem {
                        path: item.path.clone(),
                        name: if item.name.is_empty() {
                            extract_display_name(&item.path)
                        } else {
                            item.name.clone()
                        },
                        reason,
                    });
                }
            }
        }

        summary
    }

    /// Returns `true` when there are no items in the batch.
    pub fn is_empty(&self) -> bool {
        self.total_items == 0
    }

    /// Returns `true` when at least one item was blocked.
    pub fn has_blocked(&self) -> bool {
        self.blocked_count > 0
    }

    /// Returns `true` when the batch is non-empty and every item is safe to trash.
    pub fn can_proceed_all(&self) -> bool {
        !self.is_empty() && !self.has_blocked()
    }
}

/// Fully formatted Polish confirmation dialog payload ready for UI rendering.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrashConfirmDialog {
    /// Dialog title in Polish.
    pub title: String,
    /// Multi-line descriptive body in Polish.
    pub message: String,
    /// Primary button label in Polish.
    pub confirm_label: String,
    /// Secondary cancel/close button label in Polish.
    pub cancel_label: String,
    /// True when the action is irreversible (`Permanent`).
    pub is_destructive: bool,
    /// True when there is at least one eligible item that can be processed.
    pub can_confirm: bool,
}

/// Extracts a readable display name from a Windows or POSIX-style path.
fn extract_display_name(path: &str) -> String {
    let trimmed = path.trim().trim_matches('"');
    let without_trailing = trimmed.trim_end_matches(['\\', '/']);
    if without_trailing.is_empty() {
        return trimmed.to_string();
    }
    match without_trailing.rsplit(['\\', '/']).next() {
        Some(part) if !part.is_empty() => part.to_string(),
        _ => without_trailing.to_string(),
    }
}

/// Normalizes a Windows path for safety checks:
/// - strips surrounding whitespace and quotes
/// - strips extended-length prefixes (`\\?\`, `\\.\`, `\\?\UNC\`)
/// - converts `/` to `\`
/// - resolves `.` and `..` segments
/// - preserves drive root (`C:\`) or UNC prefix (`\\server\share`)
fn normalize_path_for_check(raw: &str) -> Result<String, TrashBlockReason> {
    if raw.contains('\0') {
        return Err(TrashBlockReason::ContainsNullByte);
    }

    let trimmed = raw.trim().trim_matches('"').trim();
    if trimmed.is_empty() {
        return Err(TrashBlockReason::EmptyPath);
    }

    let mut s = trimmed.replace('/', "\\");

    // Strip Win32 device / extended-length prefixes.
    if let Some(rest) = strip_prefix_ascii_ci(&s, "\\\\?\\UNC\\") {
        s = format!("\\\\{rest}");
    } else if let Some(rest) = s.strip_prefix("\\\\?\\") {
        s = rest.to_string();
    } else if let Some(rest) = s.strip_prefix("\\\\.\\") {
        s = rest.to_string();
    }

    // Handle UNC paths: \\server\share\...
    if let Some(after_unc) = s.strip_prefix("\\\\") {
        let raw_parts: Vec<&str> = after_unc.split('\\').filter(|p| !p.is_empty()).collect();
        if raw_parts.is_empty() {
            return Err(TrashBlockReason::UncRoot);
        }
        let server = raw_parts[0];
        if raw_parts.len() == 1 {
            return Ok(format!("\\\\{server}"));
        }
        let share = raw_parts[1];
        let mut stack: Vec<&str> = Vec::new();
        for seg in &raw_parts[2..] {
            match *seg {
                "." => {}
                ".." => {
                    stack.pop();
                }
                other => stack.push(other),
            }
        }
        if stack.is_empty() {
            return Ok(format!("\\\\{server}\\{share}"));
        }
        let mut out = format!("\\\\{server}\\{share}");
        for seg in stack {
            out.push('\\');
            out.push_str(seg);
        }
        return Ok(out);
    }

    // Handle Windows drive paths: C:, C:\, C:\a\..\b
    let bytes = s.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let drive = (bytes[0] as char).to_ascii_uppercase();
        let rest = &s[2..];
        let mut stack: Vec<&str> = Vec::new();
        for seg in rest.split('\\').filter(|p| !p.is_empty()) {
            match seg {
                "." => {}
                ".." => {
                    stack.pop();
                }
                other => stack.push(other),
            }
        }
        if stack.is_empty() {
            return Ok(format!("{drive}:\\"));
        }
        let mut out = format!("{drive}:");
        for seg in stack {
            out.push('\\');
            out.push_str(seg);
        }
        return Ok(out);
    }

    // Fallback for root-relative (`\foo`) or relative paths (`foo\bar`).
    let rooted = s.starts_with('\\');
    let mut stack: Vec<&str> = Vec::new();
    for seg in s.split('\\').filter(|p| !p.is_empty()) {
        match seg {
            "." => {}
            ".." => {
                stack.pop();
            }
            other => stack.push(other),
        }
    }
    if rooted && stack.is_empty() {
        return Ok("\\".to_string());
    }
    let joined = stack.join("\\");
    if rooted {
        Ok(format!("\\{joined}"))
    } else {
        Ok(joined)
    }
}

fn strip_prefix_ascii_ci<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    if text.len() < prefix.len() {
        return None;
    }
    let head = &text[..prefix.len()];
    if head.eq_ignore_ascii_case(prefix) {
        Some(&text[prefix.len()..])
    } else {
        None
    }
}

/// Checks whether a path is safe to move to the Recycle Bin or delete.
///
/// Blocks:
/// - empty or NUL-containing paths
/// - drive roots (`C:\`, `D:`) and root slashes (`\`)
/// - UNC server and share roots (`\\server`, `\\server\share`)
/// - critical system directories and their subtrees (`Windows`, `$Recycle.Bin`,
///   `System Volume Information`, `Recovery`, `Boot`, `EFI`)
/// - top-level OS container directories (`Program Files`, `Program Files (x86)`,
///   `ProgramData`, `Users`, `Documents and Settings`, `PerfLogs`, `Users\Public`,
///   `Users\Default`)
/// - direct user profile roots (`C:\Users\<name>`)
/// - critical root files (`pagefile.sys`, `hiberfil.sys`, `swapfile.sys`, `bootmgr`,
///   `bootmgr.efi`, `ntldr`, `ntdetect.com`)
pub fn check_trash_eligibility(path: &str) -> Result<(), TrashBlockReason> {
    let normalized = normalize_path_for_check(path)?;
    if normalized.is_empty() {
        return Err(TrashBlockReason::EmptyPath);
    }

    if normalized == "\\" {
        return Err(TrashBlockReason::DriveRoot);
    }

    // UNC root checks: \\server or \\server\share
    if let Some(after_unc) = normalized.strip_prefix("\\\\") {
        let parts: Vec<&str> = after_unc.split('\\').filter(|p| !p.is_empty()).collect();
        if parts.len() <= 2 {
            return Err(TrashBlockReason::UncRoot);
        }
        return Ok(());
    }

    // Drive-rooted checks
    let bytes = normalized.as_bytes();
    if bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'\\' {
        let rest = &normalized[3..];
        if rest.is_empty() {
            return Err(TrashBlockReason::DriveRoot);
        }

        let parts: Vec<String> = rest
            .split('\\')
            .filter(|p| !p.is_empty())
            .map(|p| p.to_ascii_lowercase())
            .collect();

        if parts.is_empty() {
            return Err(TrashBlockReason::DriveRoot);
        }

        let first = parts[0].as_str();

        // Critical root files on any drive.
        if parts.len() == 1 && is_critical_root_file(first) {
            return Err(TrashBlockReason::SystemCriticalFile);
        }

        // Critical system directories including all descendants.
        if is_protected_subtree(first) {
            return Err(TrashBlockReason::SystemCriticalDir);
        }

        // Top-level system container directories (exact match only, so user data inside
        // normal folders isn't indiscriminately blocked).
        if parts.len() == 1 && is_protected_exact_root_dir(first) {
            return Err(TrashBlockReason::SystemCriticalDir);
        }

        // User profile roots: `<drive>:\Users\<name>` (exact match only).
        if first == "users" && parts.len() == 2 {
            let second = parts[1].as_str();
            if second == "public" || second == "default" || second == "all users" {
                return Err(TrashBlockReason::SystemCriticalDir);
            }
            return Err(TrashBlockReason::UserProfileRoot);
        }
    }

    Ok(())
}

/// Convenience boolean wrapper around [`check_trash_eligibility`].
pub fn is_safe_to_trash(path: &str) -> bool {
    check_trash_eligibility(path).is_ok()
}

fn is_protected_subtree(first_segment_lower: &str) -> bool {
    matches!(
        first_segment_lower,
        "windows"
            | "$recycle.bin"
            | "system volume information"
            | "recovery"
            | "boot"
            | "efi"
    )
}

fn is_protected_exact_root_dir(first_segment_lower: &str) -> bool {
    matches!(
        first_segment_lower,
        "program files"
            | "program files (x86)"
            | "programdata"
            | "users"
            | "documents and settings"
            | "perflogs"
            | "intel"
    )
}

fn is_critical_root_file(name_lower: &str) -> bool {
    matches!(
        name_lower,
        "pagefile.sys"
            | "hiberfil.sys"
            | "swapfile.sys"
            | "bootmgr"
            | "bootmgr.efi"
            | "ntldr"
            | "ntdetect.com"
    )
}

/// Formats a byte count using Polish units and decimal comma (e.g. `1,5 MB`).
pub fn format_bytes_pl(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    const TB: f64 = GB * 1024.0;

    let b = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} B")
    } else if b < MB {
        format_decimal_comma(b / KB, "KB")
    } else if b < GB {
        format_decimal_comma(b / MB, "MB")
    } else if b < TB {
        format_decimal_comma(b / GB, "GB")
    } else {
        format_decimal_comma(b / TB, "TB")
    }
}

fn format_decimal_comma(value: f64, unit: &str) -> String {
    let formatted = format!("{value:.1}").replace('.', ",");
    format!("{formatted} {unit}")
}

/// Selects the correct Polish noun form (singular / paucal / plural genitive).
pub fn polish_plural(count: usize, one: &'static str, few: &'static str, many: &'static str) -> &'static str {
    let mod100 = count % 100;
    let mod10 = count % 10;
    if count == 1 {
        one
    } else if (2..=4).contains(&mod10) && !(12..=14).contains(&mod100) {
        few
    } else {
        many
    }
}

fn format_counts_pl(summary: &TrashSummary) -> String {
    match (summary.file_count, summary.dir_count) {
        (f, 0) => format!("{f} {}", polish_plural(f, "plik", "pliki", "plików")),
        (0, d) => format!("{d} {}", polish_plural(d, "folder", "foldery", "folderów")),
        (f, d) => format!(
            "{f} {} i {d} {}",
            polish_plural(f, "plik", "pliki", "plików"),
            polish_plural(d, "folder", "foldery", "folderów")
        ),
    }
}

fn append_blocked_section(message: &mut String, summary: &TrashSummary) {
    if !summary.has_blocked() {
        return;
    }

    let word = polish_plural(
        summary.blocked_count,
        "zablokowany chroniony element",
        "zablokowane chronione elementy",
        "zablokowanych chronionych elementów",
    );
    message.push_str(&format!("\n\nPominięto ({} {word}):", summary.blocked_count));

    let shown = summary.blocked.len().min(3);
    for entry in &summary.blocked[..shown] {
        message.push_str(&format!(
            "\n• {} — {}",
            entry.name,
            entry.reason.reason_pl()
        ));
    }
    if summary.blocked.len() > shown {
        let rest = summary.blocked.len() - shown;
        message.push_str(&format!("\n• … oraz {rest} więcej"));
    }
}

/// Builds a complete Polish confirmation dialog for the given items and mode.
pub fn build_trash_confirm(items: &[TrashItem], mode: TrashConfirmMode) -> TrashConfirmDialog {
    let summary = TrashSummary::from_items(items);
    build_trash_confirm_from_summary(&summary, items, mode)
}

/// Builds a complete Polish confirmation dialog from a precomputed `TrashSummary`.
pub fn build_trash_confirm_from_summary(
    summary: &TrashSummary,
    items: &[TrashItem],
    mode: TrashConfirmMode,
) -> TrashConfirmDialog {
    let is_destructive = matches!(mode, TrashConfirmMode::Permanent);
    let cancel_label = "Anuluj".to_string();

    if summary.is_empty() {
        return TrashConfirmDialog {
            title: match mode {
                TrashConfirmMode::RecycleBin => "Przenoszenie do Kosza".to_string(),
                TrashConfirmMode::Permanent => "Trwałe usuwanie".to_string(),
            },
            message: "Nie zaznaczono żadnych elementów.".to_string(),
            confirm_label: "OK".to_string(),
            cancel_label,
            is_destructive,
            can_confirm: false,
        };
    }

    // All selected items are protected/blocked.
    if summary.eligible_count == 0 {
        let mut message = "Wybrane elementy są chronione i nie mogą zostać usunięte.".to_string();
        append_blocked_section(&mut message, summary);
        return TrashConfirmDialog {
            title: "Operacja zablokowana".to_string(),
            message,
            confirm_label: "Zamknij".to_string(),
            cancel_label,
            is_destructive: false,
            can_confirm: false,
        };
    }

    let title = match mode {
        TrashConfirmMode::RecycleBin => {
            if summary.total_items == 1 {
                "Przenieść do Kosza?".to_string()
            } else {
                format!(
                    "Przenieść {} {} do Kosza?",
                    summary.eligible_count,
                    polish_plural(summary.eligible_count, "element", "elementy", "elementów")
                )
            }
        }
        TrashConfirmMode::Permanent => {
            if summary.total_items == 1 {
                "Trwale usunąć?".to_string()
            } else {
                format!(
                    "Trwale usunąć {} {}?",
                    summary.eligible_count,
                    polish_plural(summary.eligible_count, "element", "elementy", "elementów")
                )
            }
        }
    };

    let mut message = if summary.total_items == 1 && items.len() == 1 {
        let item = &items[0];
        let kind = if item.is_dir { "folder" } else { "plik" };
        let size_note = if item.size_bytes > 0 {
            format!(" ({})", format_bytes_pl(item.size_bytes))
        } else {
            String::new()
        };
        match mode {
            TrashConfirmMode::RecycleBin => {
                format!(
                    "Czy na pewno chcesz przenieść {kind} „{}”{size_note} do Kosza?",
                    item.name
                )
            }
            TrashConfirmMode::Permanent => {
                format!(
                    "Czy na pewno chcesz trwale usunąć {kind} „{}”{size_note}?\nTej operacji nie można cofnąć.",
                    item.name
                )
            }
        }
    } else {
        let counts = format_counts_pl(summary);
        let size_note = if summary.eligible_bytes > 0 {
            format!(" ({})", format_bytes_pl(summary.eligible_bytes))
        } else {
            String::new()
        };
        match mode {
            TrashConfirmMode::RecycleBin => {
                if summary.has_blocked() {
                    format!(
                        "Wybrano {counts}. Do Kosza trafi {} {}{size_note}.",
                        summary.eligible_count,
                        polish_plural(summary.eligible_count, "element", "elementy", "elementów")
                    )
                } else {
                    format!("Czy na pewno chcesz przenieść {counts}{size_note} do Kosza?")
                }
            }
            TrashConfirmMode::Permanent => {
                if summary.has_blocked() {
                    format!(
                        "Wybrano {counts}. Trwale usuniętych zostanie {} {}{size_note}.\nTej operacji nie można cofnąć.",
                        summary.eligible_count,
                        polish_plural(summary.eligible_count, "element", "elementy", "elementów")
                    )
                } else {
                    format!(
                        "Czy na pewno chcesz trwale usunąć {counts}{size_note}?\nTej operacji nie można cofnąć."
                    )
                }
            }
        }
    };

    append_blocked_section(&mut message, summary);

    let confirm_label = match mode {
        TrashConfirmMode::RecycleBin => "Przenieś do Kosza".to_string(),
        TrashConfirmMode::Permanent => "Usuń trwale".to_string(),
    };

    TrashConfirmDialog {
        title,
        message,
        confirm_label,
        cancel_label,
        is_destructive,
        can_confirm: true,
    }
}

/// Convenience helper returning just the Polish confirmation message body.
pub fn build_confirm_message(items: &[TrashItem], mode: TrashConfirmMode) -> String {
    build_trash_confirm(items, mode).message
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_drive_roots_and_unc_roots() {
        assert_eq!(check_trash_eligibility(""), Err(TrashBlockReason::EmptyPath));
        assert_eq!(
            check_trash_eligibility("   "),
            Err(TrashBlockReason::EmptyPath)
        );
        assert_eq!(
            check_trash_eligibility("C:\\bad\0path"),
            Err(TrashBlockReason::ContainsNullByte)
        );
        assert_eq!(check_trash_eligibility("C:\\"), Err(TrashBlockReason::DriveRoot));
        assert_eq!(check_trash_eligibility("c:"), Err(TrashBlockReason::DriveRoot));
        assert_eq!(check_trash_eligibility("D:/"), Err(TrashBlockReason::DriveRoot));
        assert_eq!(
            check_trash_eligibility("\\\\?\\C:\\"),
            Err(TrashBlockReason::DriveRoot)
        );
        assert_eq!(check_trash_eligibility("\\"), Err(TrashBlockReason::DriveRoot));
        assert_eq!(
            check_trash_eligibility("\\\\server"),
            Err(TrashBlockReason::UncRoot)
        );
        assert_eq!(
            check_trash_eligibility("\\\\server\\share\\"),
            Err(TrashBlockReason::UncRoot)
        );
        assert_eq!(
            check_trash_eligibility("\\\\?\\UNC\\server\\share"),
            Err(TrashBlockReason::UncRoot)
        );
    }

    #[test]
    fn blocks_system_critical_dirs_and_traversal() {
        assert_eq!(
            check_trash_eligibility("C:\\Windows"),
            Err(TrashBlockReason::SystemCriticalDir)
        );
        assert_eq!(
            check_trash_eligibility("c:/windows/system32/cmd.exe"),
            Err(TrashBlockReason::SystemCriticalDir)
        );
        assert_eq!(
            check_trash_eligibility("C:\\Users\\Alice\\..\\..\\Windows\\System32"),
            Err(TrashBlockReason::SystemCriticalDir)
        );
        assert_eq!(
            check_trash_eligibility("D:\\$Recycle.Bin\\S-1-5-21"),
            Err(TrashBlockReason::SystemCriticalDir)
        );
        assert_eq!(
            check_trash_eligibility("C:\\System Volume Information"),
            Err(TrashBlockReason::SystemCriticalDir)
        );
        assert_eq!(
            check_trash_eligibility("C:\\Program Files"),
            Err(TrashBlockReason::SystemCriticalDir)
        );
        assert_eq!(
            check_trash_eligibility("C:\\Program Files (x86)"),
            Err(TrashBlockReason::SystemCriticalDir)
        );
        assert_eq!(
            check_trash_eligibility("C:\\Users"),
            Err(TrashBlockReason::SystemCriticalDir)
        );
        assert_eq!(
            check_trash_eligibility("C:\\Users\\Public"),
            Err(TrashBlockReason::SystemCriticalDir)
        );
        assert_eq!(
            check_trash_eligibility("C:\\Users\\Alice"),
            Err(TrashBlockReason::UserProfileRoot)
        );
        assert_eq!(
            check_trash_eligibility("C:\\pagefile.sys"),
            Err(TrashBlockReason::SystemCriticalFile)
        );
        assert_eq!(
            check_trash_eligibility("\"C:\\bootmgr\""),
            Err(TrashBlockReason::SystemCriticalFile)
        );
    }

    #[test]
    fn allows_normal_user_paths_and_unc_files() {
        assert!(is_safe_to_trash("C:\\Users\\Alice\\Documents\\raport.pdf"));
        assert!(is_safe_to_trash("C:\\Users\\Alice\\Desktop\\stary_folder"));
        assert!(is_safe_to_trash("D:\\Projects\\ferris-bar\\temp.log"));
        assert!(is_safe_to_trash("C:\\Program Files\\MyApp\\cache.tmp"));
        assert!(is_safe_to_trash("\\\\server\\share\\docs\\notes.txt"));
        assert!(is_safe_to_trash("C:\\Users\\Alice\\pagefile.sys"));
    }

    #[test]
    fn trash_item_from_path_extracts_name() {
        let f = TrashItem::from_path("C:\\Users\\Alice\\Documents\\test.txt", false, 2048);
        assert_eq!(f.name, "test.txt");
        assert!(!f.is_dir);
        assert_eq!(f.size_bytes, 2048);
        assert!(f.is_eligible());

        let d = TrashItem::from_path("D:\\Downloads\\Archive\\", true, 0);
        assert_eq!(d.name, "Archive");
        assert!(d.is_dir);
        assert!(d.is_eligible());
    }

    #[test]
    fn summary_counts_eligible_and_blocked() {
        let items = vec![
            TrashItem::from_path("C:\\Users\\Alice\\a.txt", false, 100),
            TrashItem::from_path("C:\\Users\\Alice\\folder", true, 400),
            TrashItem::from_path("C:\\Windows\\System32", true, 1_000),
            TrashItem::from_path("D:\\", true, 5_000),
        ];
        let summary = TrashSummary::from_items(&items);
        assert_eq!(summary.total_items, 4);
        assert_eq!(summary.file_count, 1);
        assert_eq!(summary.dir_count, 3);
        assert_eq!(summary.total_bytes, 6_500);
        assert_eq!(summary.eligible_count, 2);
        assert_eq!(summary.eligible_bytes, 500);
        assert_eq!(summary.blocked_count, 2);
        assert!(summary.has_blocked());
        assert!(!summary.can_proceed_all());
        assert_eq!(summary.blocked[0].reason, TrashBlockReason::SystemCriticalDir);
        assert_eq!(summary.blocked[1].reason, TrashBlockReason::DriveRoot);
    }

    #[test]
    fn polish_pluralization_rules() {
        assert_eq!(polish_plural(1, "plik", "pliki", "plików"), "plik");
        assert_eq!(polish_plural(2, "plik", "pliki", "plików"), "pliki");
        assert_eq!(polish_plural(4, "plik", "pliki", "plików"), "pliki");
        assert_eq!(polish_plural(5, "plik", "pliki", "plików"), "plików");
        assert_eq!(polish_plural(12, "plik", "pliki", "plików"), "plików");
        assert_eq!(polish_plural(14, "plik", "pliki", "plików"), "plików");
        assert_eq!(polish_plural(22, "plik", "pliki", "plików"), "pliki");
        assert_eq!(polish_plural(25, "plik", "pliki", "plików"), "plików");
        assert_eq!(polish_plural(0, "plik", "pliki", "plików"), "plików");
    }

    #[test]
    fn format_bytes_uses_polish_comma() {
        assert_eq!(format_bytes_pl(0), "0 B");
        assert_eq!(format_bytes_pl(512), "512 B");
        assert_eq!(format_bytes_pl(1536), "1,5 KB");
        assert_eq!(format_bytes_pl(2 * 1024 * 1024 + 512 * 1024), "2,5 MB");
    }

    #[test]
    fn confirm_dialog_single_file_recycle_and_permanent() {
        let items = vec![TrashItem::from_path(
            "C:\\Users\\Alice\\Documents\\notatka.txt",
            false,
            1536,
        )];
        let recycle = build_trash_confirm(&items, TrashConfirmMode::RecycleBin);
        assert!(recycle.can_confirm);
        assert!(!recycle.is_destructive);
        assert_eq!(recycle.title, "Przenieść do Kosza?");
        assert_eq!(recycle.confirm_label, "Przenieś do Kosza");
        assert!(recycle.message.contains("plik „notatka.txt” (1,5 KB)"));
        assert!(recycle.message.contains("do Kosza"));

        let perm = build_trash_confirm(&items, TrashConfirmMode::Permanent);
        assert!(perm.can_confirm);
        assert!(perm.is_destructive);
        assert_eq!(perm.title, "Trwale usunąć?");
        assert_eq!(perm.confirm_label, "Usuń trwale");
        assert!(perm.message.contains("trwale usunąć plik „notatka.txt”"));
        assert!(perm.message.contains("nie można cofnąć"));
    }

    #[test]
    fn confirm_dialog_multiple_and_blocked_only() {
        let mixed = vec![
            TrashItem::from_path("C:\\Users\\Alice\\a.txt", false, 500),
            TrashItem::from_path("C:\\Users\\Alice\\b.txt", false, 524),
            TrashItem::from_path("C:\\Users\\Alice\\dir", true, 1024),
            TrashItem::from_path("C:\\Windows", true, 0),
        ];
        let dialog = build_trash_confirm(&mixed, TrashConfirmMode::RecycleBin);
        assert!(dialog.can_confirm);
        assert!(dialog.title.contains("3 elementy"));
        assert!(dialog.message.contains("2 pliki i 2 foldery"));
        assert!(dialog.message.contains("Pominięto (1 zablokowany chroniony element):"));
        assert!(dialog.message.contains("Windows — chroniony katalog systemowy"));

        let only_blocked = vec![TrashItem::from_path("C:\\", true, 0)];
        let blocked_dialog = build_trash_confirm(&only_blocked, TrashConfirmMode::Permanent);
        assert!(!blocked_dialog.can_confirm);
        assert!(!blocked_dialog.is_destructive);
        assert_eq!(blocked_dialog.title, "Operacja zablokowana");
        assert!(blocked_dialog.message.contains("nie mogą zostać usunięte"));
    }

    #[test]
    fn confirm_dialog_empty_selection() {
        let dialog = build_trash_confirm(&[], TrashConfirmMode::RecycleBin);
        assert!(!dialog.can_confirm);
        assert_eq!(dialog.message, "Nie zaznaczono żadnych elementów.");
    }
}
