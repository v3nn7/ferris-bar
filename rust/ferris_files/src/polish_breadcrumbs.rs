//! Overflow-aware clickable breadcrumb path bar model.
//!
//! Zero external dependencies; edition 2021. Provides path normalization for
//! user-entered strings, splitting into clickable [`Crumb`] segments, and
//! width-aware layout collapsing deep paths into `… > parent > leaf` with the
//! hidden prefix preserved for an overflow dropdown menu.

/// Ellipsis glyph used for the collapsed overflow crumb.
pub const ELLIPSIS: &str = "…";

/// Separator glyph rendered between adjacent breadcrumb items.
pub const SEPARATOR: &str = ">";

/// Default horizontal padding added inside each crumb chip (per side).
pub const CRUMB_PADDING_X: i32 = 8;

/// Default horizontal width reserved for a separator between adjacent crumbs.
pub const SEPARATOR_WIDTH: i32 = 16;

/// Layout spacing metrics for [`layout_crumbs_with_metrics`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrumbMetrics {
    pub crumb_padding_x: i32,
    pub separator_width: i32,
}

impl Default for CrumbMetrics {
    fn default() -> Self {
        Self {
            crumb_padding_x: CRUMB_PADDING_X,
            separator_width: SEPARATOR_WIDTH,
        }
    }
}

/// A single navigable segment of a breadcrumb path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crumb {
    /// Short label displayed in the path bar (e.g. `"C:"`, `"Users"`, `"docs"`).
    pub label: String,
    /// Full normalized path navigated to when this crumb is clicked.
    pub full_path: String,
}

impl Crumb {
    pub fn new(label: impl Into<String>, full_path: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            full_path: full_path.into(),
        }
    }
}

/// A positioned element inside a laid-out breadcrumb bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayoutItem {
    /// A visible clickable path segment.
    Crumb {
        label: String,
        full_path: String,
        x: i32,
        width: i32,
        is_last: bool,
    },
    /// An overflow button (`…`) holding the collapsed leading segments.
    Ellipsis {
        hidden: Vec<Crumb>,
        x: i32,
        width: i32,
    },
}

impl LayoutItem {
    /// Display text for this item (`"…"` for [`LayoutItem::Ellipsis`]).
    pub fn label(&self) -> &str {
        match self {
            Self::Crumb { label, .. } => label.as_str(),
            Self::Ellipsis { .. } => ELLIPSIS,
        }
    }

    /// Left edge in logical pixels relative to the breadcrumb bar origin.
    pub fn x(&self) -> i32 {
        match self {
            Self::Crumb { x, .. } | Self::Ellipsis { x, .. } => *x,
        }
    }

    /// Width in logical pixels.
    pub fn width(&self) -> i32 {
        match self {
            Self::Crumb { width, .. } | Self::Ellipsis { width, .. } => *width,
        }
    }

    /// Returns `true` if `px` falls within `[x, x + width)`.
    pub fn contains_x(&self, px: i32) -> bool {
        let x = self.x();
        let w = self.width();
        w > 0 && px >= x && px < x.saturating_add(w)
    }
}

/// Result of laying out breadcrumbs within a horizontal pixel budget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrumbLayout {
    pub items: Vec<LayoutItem>,
    pub total_width: i32,
    pub collapsed: bool,
}

impl CrumbLayout {
    /// Returns the collapsed leading crumbs if overflow occurred, else an empty slice.
    pub fn hidden_crumbs(&self) -> &[Crumb] {
        match self.items.first() {
            Some(LayoutItem::Ellipsis { hidden, .. }) => hidden.as_slice(),
            _ => &[],
        }
    }

    /// Returns the item hit at horizontal coordinate `px`, if any.
    pub fn hit_test(&self, px: i32) -> Option<&LayoutItem> {
        self.items.iter().find(|item| item.contains_x(px))
    }

    /// Joins visible labels with `" > "` (e.g. `"… > parent > leaf"`).
    pub fn display_text(&self) -> String {
        let sep = format!(" {} ", SEPARATOR);
        self.items
            .iter()
            .map(LayoutItem::label)
            .collect::<Vec<_>>()
            .join(&sep)
    }
}

/// Normalizes a user-entered path string by trimming surrounding whitespace,
/// quotes (`"` / `'`), and redundant slashes.
///
/// Rules:
/// - Forward slashes (`/`) are converted to backslashes (`\`).
/// - Repeated interior backslashes are collapsed, while a leading UNC prefix
///   (`\\`) is preserved.
/// - Trailing backslashes are removed except for drive roots (`C:\`) and bare
///   root (`\`).
/// - A bare drive letter like `C:` is normalized to `C:\`.
/// - Empty, whitespace-only, or quote-only inputs return an empty `String`.
pub fn normalize_user_path(raw: &str) -> String {
    // Repeatedly strip outer whitespace and quotes (handles `"  'C:\dir\'  "`).
    let mut s = raw.trim();
    loop {
        let trimmed = s.trim_matches(|c: char| c.is_whitespace() || c == '"' || c == '\'');
        if trimmed.len() == s.len() {
            break;
        }
        s = trimmed;
    }
    if s.is_empty() {
        return String::new();
    }

    // Convert forward slashes to backslashes.
    let replaced: String = s
        .chars()
        .map(|c| if c == '/' { '\\' } else { c })
        .collect();

    let is_unc = replaced.starts_with("\\\\");

    // Collapse consecutive backslashes.
    let mut collapsed = String::with_capacity(replaced.len());
    if is_unc {
        collapsed.push_str("\\\\");
    }
    let rest = if is_unc {
        replaced.trim_start_matches('\\')
    } else {
        replaced.as_str()
    };

    let mut prev_slash = false;
    for c in rest.chars() {
        if c == '\\' {
            if !prev_slash {
                collapsed.push('\\');
                prev_slash = true;
            }
        } else {
            collapsed.push(c);
            prev_slash = false;
        }
    }

    // Bare drive letter (e.g. "C:") becomes "C:\".
    if is_drive_letter_only(&collapsed) {
        collapsed.push('\\');
        return collapsed;
    }

    // Drive root ("C:\...") with only trailing slashes stays "C:\".
    if is_drive_root_prefix(&collapsed) {
        let trimmed = collapsed.trim_end_matches('\\');
        if trimmed.len() == 2 {
            return format!("{}\\", trimmed);
        }
        return trimmed.to_string();
    }

    // Bare root ("\") stays "\".
    if !is_unc && collapsed == "\\" {
        return collapsed;
    }

    // Strip trailing backslashes for UNC and relative paths.
    let trimmed = collapsed.trim_end_matches('\\');
    if trimmed.is_empty() {
        if is_unc {
            String::new()
        } else {
            "\\".to_string()
        }
    } else {
        trimmed.to_string()
    }
}

/// Splits a path into clickable [`Crumb`] segments with cumulative `full_path`s.
///
/// The input is first passed through [`normalize_user_path`].
pub fn split_path(path: &str) -> Vec<Crumb> {
    let norm = normalize_user_path(path);
    if norm.is_empty() {
        return Vec::new();
    }

    // UNC path: \\server\share\dir\sub
    if let Some(after_unc) = norm.strip_prefix("\\\\") {
        let parts: Vec<&str> = after_unc
            .split('\\')
            .filter(|p| !p.is_empty())
            .collect();
        if parts.is_empty() {
            return Vec::new();
        }

        let mut crumbs = Vec::with_capacity(parts.len());
        if parts.len() >= 2 {
            let root = format!("\\\\{}\\{}", parts[0], parts[1]);
            crumbs.push(Crumb::new(root.clone(), root.clone()));
            let mut acc = root;
            for seg in &parts[2..] {
                acc.push('\\');
                acc.push_str(seg);
                crumbs.push(Crumb::new(*seg, acc.clone()));
            }
        } else {
            let root = format!("\\\\{}", parts[0]);
            crumbs.push(Crumb::new(root.clone(), root));
        }
        return crumbs;
    }

    // Windows drive path: C:\Users\alice
    if is_drive_root_prefix(&norm) {
        let drive = &norm[..2];
        let mut crumbs = vec![Crumb::new(drive, format!("{}\\", drive))];
        let rest = &norm[3..];
        let mut acc = format!("{}\\", drive);
        for (i, seg) in rest.split('\\').filter(|p| !p.is_empty()).enumerate() {
            if i > 0 {
                acc.push('\\');
            }
            acc.push_str(seg);
            crumbs.push(Crumb::new(seg, acc.clone()));
        }
        return crumbs;
    }

    // Root-relative path: \foo\bar
    if let Some(rest) = norm.strip_prefix('\\') {
        let mut crumbs = vec![Crumb::new("\\", "\\")];
        let mut acc = String::from("\\");
        for (i, seg) in rest.split('\\').filter(|p| !p.is_empty()).enumerate() {
            if i > 0 {
                acc.push('\\');
            }
            acc.push_str(seg);
            crumbs.push(Crumb::new(seg, acc.clone()));
        }
        return crumbs;
    }

    // Relative path: foo\bar\baz
    let mut crumbs = Vec::new();
    let mut acc = String::new();
    for (i, seg) in norm.split('\\').filter(|p| !p.is_empty()).enumerate() {
        if i > 0 {
            acc.push('\\');
        }
        acc.push_str(seg);
        crumbs.push(Crumb::new(seg, acc.clone()));
    }
    crumbs
}

/// Lays out breadcrumbs within `max_width` logical pixels using default spacing
/// metrics ([`CRUMB_PADDING_X`] and [`SEPARATOR_WIDTH`]).
///
/// When all crumbs fit, they are returned uncollapsed. Otherwise, a leading
/// prefix is collapsed into an [`LayoutItem::Ellipsis`] (`…`), keeping as many
/// trailing segments as fit (e.g. `… > parent > leaf`, or `… > leaf` when the
/// bar is very narrow).
pub fn layout_crumbs<F>(crumbs: &[Crumb], max_width: i32, measure_fn: F) -> CrumbLayout
where
    F: FnMut(&str) -> i32,
{
    layout_crumbs_with_metrics(crumbs, max_width, CrumbMetrics::default(), measure_fn)
}

/// Lays out breadcrumbs within `max_width` logical pixels using custom [`CrumbMetrics`].
pub fn layout_crumbs_with_metrics<F>(
    crumbs: &[Crumb],
    max_width: i32,
    metrics: CrumbMetrics,
    mut measure_fn: F,
) -> CrumbLayout
where
    F: FnMut(&str) -> i32,
{
    if crumbs.is_empty() {
        return CrumbLayout {
            items: Vec::new(),
            total_width: 0,
            collapsed: false,
        };
    }

    let pad_x = metrics.crumb_padding_x.max(0);
    let sep_w = metrics.separator_width.max(0);
    let budget = max_width.max(0);

    let chip_widths: Vec<i32> = crumbs
        .iter()
        .map(|c| measure_fn(&c.label).max(0).saturating_add(pad_x * 2))
        .collect();

    let full_width = sum_with_seps(&chip_widths, sep_w);
    if full_width <= budget || crumbs.len() == 1 {
        return build_uncollapsed(crumbs, &chip_widths, sep_w);
    }

    let ellipsis_w = measure_fn(ELLIPSIS).max(0).saturating_add(pad_x * 2);

    // Find the smallest hidden prefix length (1..=len-1) whose visible suffix fits.
    let mut chosen_start = crumbs.len() - 1;
    for start in 1..crumbs.len() {
        let suffix_w = sum_with_seps(&chip_widths[start..], sep_w);
        let candidate_w = ellipsis_w.saturating_add(sep_w).saturating_add(suffix_w);
        if candidate_w <= budget {
            chosen_start = start;
            break;
        }
    }

    build_collapsed(crumbs, &chip_widths, chosen_start, ellipsis_w, sep_w)
}

fn sum_with_seps(widths: &[i32], sep_w: i32) -> i32 {
    if widths.is_empty() {
        return 0;
    }
    let items_sum: i32 = widths.iter().copied().fold(0, i32::saturating_add);
    let seps = sep_w.saturating_mul((widths.len() - 1) as i32);
    items_sum.saturating_add(seps)
}

fn build_uncollapsed(crumbs: &[Crumb], widths: &[i32], sep_w: i32) -> CrumbLayout {
    let mut items = Vec::with_capacity(crumbs.len());
    let mut x = 0i32;
    let last_idx = crumbs.len() - 1;

    for (i, (crumb, &w)) in crumbs.iter().zip(widths.iter()).enumerate() {
        items.push(LayoutItem::Crumb {
            label: crumb.label.clone(),
            full_path: crumb.full_path.clone(),
            x,
            width: w,
            is_last: i == last_idx,
        });
        x = x.saturating_add(w);
        if i < last_idx {
            x = x.saturating_add(sep_w);
        }
    }

    CrumbLayout {
        items,
        total_width: x,
        collapsed: false,
    }
}

fn build_collapsed(
    crumbs: &[Crumb],
    widths: &[i32],
    start: usize,
    ellipsis_w: i32,
    sep_w: i32,
) -> CrumbLayout {
    let visible = &crumbs[start..];
    let visible_widths = &widths[start..];
    let mut items = Vec::with_capacity(1 + visible.len());
    let mut x = 0i32;

    items.push(LayoutItem::Ellipsis {
        hidden: crumbs[..start].to_vec(),
        x,
        width: ellipsis_w,
    });
    x = x.saturating_add(ellipsis_w).saturating_add(sep_w);

    let last_idx = visible.len() - 1;
    for (i, (crumb, &w)) in visible.iter().zip(visible_widths.iter()).enumerate() {
        items.push(LayoutItem::Crumb {
            label: crumb.label.clone(),
            full_path: crumb.full_path.clone(),
            x,
            width: w,
            is_last: i == last_idx,
        });
        x = x.saturating_add(w);
        if i < last_idx {
            x = x.saturating_add(sep_w);
        }
    }

    CrumbLayout {
        items,
        total_width: x,
        collapsed: true,
    }
}

fn is_drive_letter_only(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
}

fn is_drive_root_prefix(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\'
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mono_measure(label: &str) -> i32 {
        (label.chars().count() as i32) * 8
    }

    #[test]
    fn normalize_trims_quotes_whitespace_and_slashes() {
        assert_eq!(
            normalize_user_path("  \"C:\\Users\\alice\\Documents\\\"  "),
            "C:\\Users\\alice\\Documents"
        );
        assert_eq!(
            normalize_user_path("'C:/Users//alice///Downloads/'"),
            "C:\\Users\\alice\\Downloads"
        );
        assert_eq!(normalize_user_path("  \"  'C:\\temp'  \"  "), "C:\\temp");
        assert_eq!(normalize_user_path("C:"), "C:\\");
        assert_eq!(normalize_user_path("C:\\\\\\"), "C:\\");
        assert_eq!(normalize_user_path("\\\\server\\share\\dir\\"), "\\\\server\\share\\dir");
        assert_eq!(normalize_user_path("   \"\"   "), "");
    }

    #[test]
    fn split_path_windows_drive_and_root() {
        let crumbs = split_path("C:\\Users\\alice\\Projects\\ferris");
        assert_eq!(
            crumbs,
            vec![
                Crumb::new("C:", "C:\\"),
                Crumb::new("Users", "C:\\Users"),
                Crumb::new("alice", "C:\\Users\\alice"),
                Crumb::new("Projects", "C:\\Users\\alice\\Projects"),
                Crumb::new("ferris", "C:\\Users\\alice\\Projects\\ferris"),
            ]
        );

        let root_only = split_path("D:");
        assert_eq!(root_only, vec![Crumb::new("D:", "D:\\")]);
    }

    #[test]
    fn split_path_unc_and_relative() {
        let unc = split_path("//fileserver/shared/team/notes/");
        assert_eq!(
            unc,
            vec![
                Crumb::new("\\\\fileserver\\shared", "\\\\fileserver\\shared"),
                Crumb::new("team", "\\\\fileserver\\shared\\team"),
                Crumb::new("notes", "\\\\fileserver\\shared\\team\\notes"),
            ]
        );

        let rel = split_path("src/ui/breadcrumbs/");
        assert_eq!(
            rel,
            vec![
                Crumb::new("src", "src"),
                Crumb::new("ui", "src\\ui"),
                Crumb::new("breadcrumbs", "src\\ui\\breadcrumbs"),
            ]
        );

        assert!(split_path("   ").is_empty());
    }

    #[test]
    fn layout_uncollapsed_when_all_crumbs_fit() {
        let crumbs = split_path("C:\\Users\\alice");
        let layout = layout_crumbs(&crumbs, 400, mono_measure);

        assert!(!layout.collapsed);
        assert!(layout.hidden_crumbs().is_empty());
        assert_eq!(layout.display_text(), "C: > Users > alice");
        assert_eq!(layout.items.len(), 3);
        assert!(layout.total_width <= 400);

        match &layout.items[2] {
            LayoutItem::Crumb { is_last, full_path, .. } => {
                assert!(*is_last);
                assert_eq!(full_path, "C:\\Users\\alice");
            }
            LayoutItem::Ellipsis { .. } => panic!("expected leaf crumb"),
        }
    }

    #[test]
    fn layout_collapses_deep_path_to_ellipsis_parent_leaf() {
        let crumbs = split_path("C:\\Users\\alice\\Documents\\parent\\leaf");
        let metrics = CrumbMetrics {
            crumb_padding_x: 0,
            separator_width: 10,
        };
        // Exact budget for `… > parent > leaf`:
        // ellipsis(8) + sep(10) + parent(48) + sep(10) + leaf(32) = 108
        let layout = layout_crumbs_with_metrics(&crumbs, 108, metrics, mono_measure);

        assert!(layout.collapsed);
        assert_eq!(layout.display_text(), "… > parent > leaf");
        assert_eq!(layout.total_width, 108);
        assert_eq!(
            layout.hidden_crumbs(),
            &[
                Crumb::new("C:", "C:\\"),
                Crumb::new("Users", "C:\\Users"),
                Crumb::new("alice", "C:\\Users\\alice"),
                Crumb::new("Documents", "C:\\Users\\alice\\Documents"),
            ]
        );
    }

    #[test]
    fn layout_collapses_to_ellipsis_leaf_when_extremely_narrow() {
        let crumbs = split_path("C:\\Users\\alice\\Documents\\leaf");
        let layout = layout_crumbs(&crumbs, 20, mono_measure);

        assert!(layout.collapsed);
        assert_eq!(layout.display_text(), "… > leaf");
        assert_eq!(layout.hidden_crumbs().len(), 4);
    }

    #[test]
    fn layout_single_crumb_and_empty() {
        assert_eq!(
            layout_crumbs(&[], 200, mono_measure),
            CrumbLayout {
                items: Vec::new(),
                total_width: 0,
                collapsed: false,
            }
        );

        let single = split_path("C:\\");
        let layout = layout_crumbs(&single, 5, mono_measure);
        assert!(!layout.collapsed);
        assert_eq!(layout.display_text(), "C:");
    }

    #[test]
    fn hit_test_matches_crumbs_and_gaps() {
        let crumbs = split_path("C:\\Users\\alice\\parent\\leaf");
        let metrics = CrumbMetrics {
            crumb_padding_x: 0,
            separator_width: 10,
        };
        let layout = layout_crumbs_with_metrics(&crumbs, 108, metrics, mono_measure);
        // Layout: […: x=0,w=8] [gap 8..18] [parent: x=18,w=48] [gap 66..76] [leaf: x=76,w=32]
        assert_eq!(layout.hit_test(0).map(LayoutItem::label), Some("…"));
        assert_eq!(layout.hit_test(7).map(LayoutItem::label), Some("…"));
        assert_eq!(layout.hit_test(10), None);
        assert_eq!(layout.hit_test(18).map(LayoutItem::label), Some("parent"));
        assert_eq!(layout.hit_test(70), None);
        assert_eq!(layout.hit_test(76).map(LayoutItem::label), Some("leaf"));
        assert_eq!(layout.hit_test(108), None);
        assert_eq!(layout.hit_test(-1), None);
    }
}
