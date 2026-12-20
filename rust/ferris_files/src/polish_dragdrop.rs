//! Drag-and-drop target validation, action resolution, and Polish hover tooltips.
//!
//! Zero external dependencies; edition 2021. Pure logic module designed for
//! `ferris_files` to resolve `Move` / `Copy` / `None` drop operations, guard
//! against dropping a folder into itself or a descendant, and format Polish
//! drop hover tooltips (`"Przenieś do: <folder>"` / `"Kopiuj do: <folder>"`).

use std::path::Path;

/// Resulting operation for a drag-and-drop gesture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropOp {
    Copy,
    Move,
    None,
}

impl DropOp {
    /// Returns `true` if this operation performs a filesystem transfer.
    pub fn is_valid(self) -> bool {
        !matches!(self, Self::None)
    }

    /// Formats the Polish hover tooltip for this operation and target folder.
    ///
    /// Returns `None` when `self` is [`DropOp::None`].
    pub fn tooltip(self, target_folder: &str) -> Option<String> {
        format_drop_tooltip(self, target_folder)
    }
}

/// Resolved drag-and-drop hover state for a candidate target row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DropTargetState {
    pub op: DropOp,
    pub tooltip: Option<String>,
    pub is_valid: bool,
}

impl DropTargetState {
    /// Empty invalid drop state (no active target or rejected drop).
    pub fn none() -> Self {
        Self {
            op: DropOp::None,
            tooltip: None,
            is_valid: false,
        }
    }

    /// Evaluates a drop of `sources` onto `target` with the given modifier keys.
    pub fn evaluate(
        sources: &[&Path],
        target: &Path,
        target_is_dir: bool,
        ctrl: bool,
        shift: bool,
    ) -> Self {
        let op = resolve_drop_for_paths(sources, target, target_is_dir, ctrl, shift);
        let tooltip = drop_tooltip_for_path(op, target);
        Self {
            op,
            tooltip,
            is_valid: op.is_valid(),
        }
    }
}

/// Resolves the drop operation from drive locality, modifier keys, and target kind.
///
/// Precedence (matching Windows Explorer defaults):
/// 1. Non-directory targets always yield [`DropOp::None`].
/// 2. `Shift` forces [`DropOp::Move`].
/// 3. `Ctrl` forces [`DropOp::Copy`].
/// 4. Without modifiers: same drive yields [`DropOp::Move`], cross-drive yields [`DropOp::Copy`].
pub fn resolve_drop_op(same_drive: bool, ctrl: bool, shift: bool, target_is_dir: bool) -> DropOp {
    if !target_is_dir {
        return DropOp::None;
    }
    if shift {
        DropOp::Move
    } else if ctrl {
        DropOp::Copy
    } else if same_drive {
        DropOp::Move
    } else {
        DropOp::Copy
    }
}

/// Formats a Polish drop hover tooltip for a folder display name.
///
/// Returns `"Przenieś do: <folder>"` for [`DropOp::Move`],
/// `"Kopiuj do: <folder>"` for [`DropOp::Copy`], and `None` for [`DropOp::None`].
pub fn format_drop_tooltip(op: DropOp, folder_name: &str) -> Option<String> {
    let trimmed = folder_name.trim();
    match op {
        DropOp::Move => Some(format!("Przenieś do: {trimmed}")),
        DropOp::Copy => Some(format!("Kopiuj do: {trimmed}")),
        DropOp::None => None,
    }
}

/// Formats a Polish drop hover tooltip using the folder's display name from `target_dir`.
pub fn drop_tooltip_for_path(op: DropOp, target_dir: &Path) -> Option<String> {
    if !op.is_valid() {
        return None;
    }
    let name = folder_display_name(target_dir);
    format_drop_tooltip(op, &name)
}

/// Extracts a human-friendly folder name for tooltips (falling back to the root/path).
pub fn folder_display_name(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let trimmed = raw.trim_end_matches(['\\', '/']);
    if let Some(name) = Path::new(trimmed).file_name().and_then(|s| s.to_str()) {
        if !name.is_empty() && !is_drive_root_str(name) {
            return name.to_string();
        }
    }
    // Preserve trailing backslash for drive roots like `C:\`.
    if trimmed.len() == 2 && trimmed.as_bytes()[0].is_ascii_alphabetic() && trimmed.ends_with(':') {
        return format!("{}\\", trimmed.to_ascii_uppercase());
    }
    if trimmed.is_empty() {
        raw.into_owned()
    } else {
        trimmed.to_string()
    }
}

/// Returns `true` if `a` and `b` reside on the same drive/volume prefix.
///
/// Handles Windows drive letters (`C:` vs `c:` -> same) and UNC shares
/// (`\\server\share`). Paths without a volume prefix are compared as matching
/// only when neither path has a volume prefix.
pub fn is_same_drive(a: &Path, b: &Path) -> bool {
    extract_volume(a) == extract_volume(b)
}

/// Returns `true` if `target` is the same path as `source` or a descendant of `source`.
///
/// Compares normalized path components (resolving `.` and `..`, unifying `/` and `\`,
/// and matching ASCII case-insensitively on Windows drive paths) so sibling prefixes
/// like `C:\Foo` and `C:\Foobar` are not falsely treated as parent/child.
pub fn is_self_or_descendant(source: &Path, target: &Path) -> bool {
    let src = normalize_path_key(source);
    let dst = normalize_path_key(target);
    if src.volume != dst.volume {
        return false;
    }
    if src.components.is_empty() && src.volume.is_none() {
        return false;
    }
    if dst.components.len() < src.components.len() {
        return false;
    }
    dst.components
        .iter()
        .zip(src.components.iter())
        .all(|(d, s)| d == s)
}

/// Returns `true` if `op` would move `source` directly into its own parent folder.
pub fn is_noop_move(source: &Path, target_dir: &Path, op: DropOp) -> bool {
    if op != DropOp::Move {
        return false;
    }
    let src = normalize_path_key(source);
    let dst = normalize_path_key(target_dir);
    if src.volume != dst.volume || src.components.is_empty() {
        return false;
    }
    src.components[..src.components.len() - 1] == dst.components[..]
}

/// Validates whether `sources` may be dropped onto `target`.
///
/// Rejects empty source lists, non-directory targets, and any drop where a source
/// folder is the target itself or an ancestor of the target.
pub fn can_drop_onto(sources: &[&Path], target: &Path, target_is_dir: bool) -> bool {
    if !target_is_dir || sources.is_empty() {
        return false;
    }
    !sources
        .iter()
        .any(|src| is_self_or_descendant(src, target))
}

/// Resolves the drop operation for concrete source and target paths.
///
/// Returns [`DropOp::None`] if the target is not a directory, `sources` is empty,
/// or any source would be dropped into itself or one of its descendants.
/// When sources span multiple drives, `same_drive` is `true` only if every source
/// shares the target's drive.
pub fn resolve_drop_for_paths(
    sources: &[&Path],
    target: &Path,
    target_is_dir: bool,
    ctrl: bool,
    shift: bool,
) -> DropOp {
    if !can_drop_onto(sources, target, target_is_dir) {
        return DropOp::None;
    }
    let same_drive = sources.iter().all(|src| is_same_drive(src, target));
    resolve_drop_op(same_drive, ctrl, shift, target_is_dir)
}

#[derive(Debug, PartialEq, Eq)]
struct NormalizedPath {
    volume: Option<String>,
    components: Vec<String>,
}

fn is_drive_root_str(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
}

fn extract_volume(path: &Path) -> Option<String> {
    let s = path.to_string_lossy().replace('/', "\\");
    let bytes = s.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Some(format!("{}:", (bytes[0] as char).to_ascii_lowercase()));
    }
    if let Some(rest) = s.strip_prefix("\\\\") {
        let mut parts = rest.split('\\').filter(|p| !p.is_empty());
        if let (Some(server), Some(share)) = (parts.next(), parts.next()) {
            return Some(format!(
                "\\\\{}\\{}",
                server.to_ascii_lowercase(),
                share.to_ascii_lowercase()
            ));
        }
    }
    None
}

fn normalize_path_key(path: &Path) -> NormalizedPath {
    let raw = path.to_string_lossy().replace('/', "\\");
    let volume = extract_volume(path);
    let fold_case = volume.is_some() || cfg!(windows);

    let remainder = if let Some(ref vol) = volume {
        if vol.starts_with("\\\\") {
            let rest = raw.strip_prefix("\\\\").unwrap_or(&raw);
            let mut count = 0usize;
            let mut idx = 0usize;
            for (i, ch) in rest.char_indices() {
                if ch == '\\' {
                    count += 1;
                    if count == 2 {
                        idx = i + 1;
                        break;
                    }
                }
            }
            if count >= 2 {
                &rest[idx..]
            } else {
                ""
            }
        } else {
            &raw[2..]
        }
    } else {
        &raw
    };

    let mut components: Vec<String> = Vec::new();
    for part in remainder.split('\\') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            components.pop();
            continue;
        }
        if fold_case {
            components.push(part.to_lowercase());
        } else {
            components.push(part.to_string());
        }
    }

    NormalizedPath { volume, components }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_drop_op_non_dir_always_none() {
        assert_eq!(resolve_drop_op(true, false, false, false), DropOp::None);
        assert_eq!(resolve_drop_op(false, false, false, false), DropOp::None);
        assert_eq!(resolve_drop_op(true, true, false, false), DropOp::None);
        assert_eq!(resolve_drop_op(false, false, true, false), DropOp::None);
    }

    #[test]
    fn resolve_drop_op_defaults_by_drive() {
        assert_eq!(resolve_drop_op(true, false, false, true), DropOp::Move);
        assert_eq!(resolve_drop_op(false, false, false, true), DropOp::Copy);
    }

    #[test]
    fn resolve_drop_op_modifiers_override_defaults() {
        assert_eq!(resolve_drop_op(true, true, false, true), DropOp::Copy);
        assert_eq!(resolve_drop_op(false, true, false, true), DropOp::Copy);
        assert_eq!(resolve_drop_op(true, false, true, true), DropOp::Move);
        assert_eq!(resolve_drop_op(false, false, true, true), DropOp::Move);
        // Shift takes precedence when both are held.
        assert_eq!(resolve_drop_op(false, true, true, true), DropOp::Move);
    }

    #[test]
    fn format_tooltip_polish_strings() {
        assert_eq!(
            format_drop_tooltip(DropOp::Move, "Dokumenty"),
            Some("Przenieś do: Dokumenty".to_string())
        );
        assert_eq!(
            format_drop_tooltip(DropOp::Copy, "Zdjęcia"),
            Some("Kopiuj do: Zdjęcia".to_string())
        );
        assert_eq!(format_drop_tooltip(DropOp::None, "Dokumenty"), None);
    }

    #[test]
    fn drop_tooltip_for_path_uses_folder_name_and_drive_root() {
        assert_eq!(
            drop_tooltip_for_path(DropOp::Move, Path::new(r"C:\Users\jan\Dokumenty")),
            Some("Przenieś do: Dokumenty".to_string())
        );
        assert_eq!(
            drop_tooltip_for_path(DropOp::Copy, Path::new(r"D:\")),
            Some("Kopiuj do: D:\\".to_string())
        );
        assert_eq!(
            drop_tooltip_for_path(DropOp::None, Path::new(r"C:\Users\jan\Dokumenty")),
            None
        );
    }

    #[test]
    fn same_drive_handles_case_and_unc() {
        assert!(is_same_drive(Path::new(r"C:\a"), Path::new(r"c:/b/c")));
        assert!(!is_same_drive(Path::new(r"C:\a"), Path::new(r"D:\a")));
        assert!(is_same_drive(
            Path::new(r"\\Srv\Share\dir1"),
            Path::new(r"\\srv\share\dir2")
        ));
        assert!(!is_same_drive(
            Path::new(r"\\Srv\ShareA\dir1"),
            Path::new(r"\\Srv\ShareB\dir1")
        ));
    }

    #[test]
    fn prevents_dropping_folder_into_self_or_child() {
        let src = Path::new(r"C:\Projects\App");
        assert!(is_self_or_descendant(src, Path::new(r"C:\Projects\App")));
        assert!(is_self_or_descendant(src, Path::new(r"c:/projects/app/")));
        assert!(is_self_or_descendant(
            src,
            Path::new(r"C:\Projects\App\src\ui")
        ));
        assert!(is_self_or_descendant(
            src,
            Path::new(r"C:\Projects\Other\..\App\nested")
        ));
    }

    #[test]
    fn allows_sibling_with_shared_prefix_and_other_drive() {
        let src = Path::new(r"C:\Projects\App");
        assert!(!is_self_or_descendant(
            src,
            Path::new(r"C:\Projects\AppBackup")
        ));
        assert!(!is_self_or_descendant(src, Path::new(r"D:\Projects\App")));
    }

    #[test]
    fn resolve_drop_for_paths_and_state() {
        let folder = Path::new(r"C:\Work\Docs");
        let child = Path::new(r"C:\Work\Docs\2026");
        let sibling = Path::new(r"C:\Work\Archive");
        let other_drive = Path::new(r"D:\Backup");

        // Self and child are rejected.
        assert_eq!(
            resolve_drop_for_paths(&[folder], folder, true, false, false),
            DropOp::None
        );
        let child_state = DropTargetState::evaluate(&[folder], child, true, true, false);
        assert!(!child_state.is_valid);
        assert_eq!(child_state.op, DropOp::None);
        assert_eq!(child_state.tooltip, None);

        // Same drive move.
        let move_state = DropTargetState::evaluate(&[folder], sibling, true, false, false);
        assert!(move_state.is_valid);
        assert_eq!(move_state.op, DropOp::Move);
        assert_eq!(
            move_state.tooltip,
            Some("Przenieś do: Archive".to_string())
        );

        // Cross drive copy.
        let copy_state = DropTargetState::evaluate(&[folder], other_drive, true, false, false);
        assert!(copy_state.is_valid);
        assert_eq!(copy_state.op, DropOp::Copy);
        assert_eq!(copy_state.tooltip, Some("Kopiuj do: Backup".to_string()));

        // Mixed drives default to Copy even if one source shares the target drive.
        assert_eq!(
            resolve_drop_for_paths(&[folder, other_drive], sibling, true, false, false),
            DropOp::Copy
        );

        // Empty sources rejected.
        assert_eq!(
            resolve_drop_for_paths(&[], sibling, true, false, false),
            DropOp::None
        );
    }

    #[test]
    fn detects_noop_move_to_own_parent() {
        let file = Path::new(r"C:\Work\Docs\note.txt");
        let parent = Path::new(r"C:\Work\Docs");
        let other = Path::new(r"C:\Work\Archive");

        assert!(is_noop_move(file, parent, DropOp::Move));
        assert!(!is_noop_move(file, parent, DropOp::Copy));
        assert!(!is_noop_move(file, other, DropOp::Move));
    }
}
