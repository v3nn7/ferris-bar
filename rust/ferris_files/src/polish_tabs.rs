//! Tab strip layout, label truncation, reordering, and hit-testing helpers.
//!
//! Zero external dependencies; edition 2021. Pure functions designed for `ferris_files`
//! tab strips with smooth width shrinking between `TAB_MAX_WIDTH` and `TAB_MIN_WIDTH`.

/// Maximum logical width of a single tab in pixels.
pub const TAB_MAX_WIDTH: i32 = 220;

/// Minimum logical width of a single tab in pixels.
pub const TAB_MIN_WIDTH: i32 = 72;

/// Computes smooth tab widths in pixels for `count` tabs fitting inside `available_width`.
///
/// - Returns an empty `Vec` when `count == 0`.
/// - Each tab shrinks smoothly between [`TAB_MAX_WIDTH`] (`220px`) and [`TAB_MIN_WIDTH`] (`72px`).
/// - When tabs are strictly between min and max width, integer remainder pixels are
///   distributed `+1px` across the leading tabs so the strip fills `available_width` evenly.
/// - When `available_width` cannot fit all tabs at [`TAB_MIN_WIDTH`], every tab stays at
///   [`TAB_MIN_WIDTH`] so the caller can scroll or overflow.
pub fn compute_tab_widths(count: usize, available_width: i32, gap: i32) -> Vec<i32> {
    if count == 0 {
        return Vec::new();
    }

    let safe_gap = gap.max(0);
    let total_gap = safe_gap.saturating_mul(count.saturating_sub(1) as i32);
    let usable = available_width.max(0).saturating_sub(total_gap);

    let count_i32 = count as i32;
    let raw = usable / count_i32;

    if raw >= TAB_MAX_WIDTH {
        return vec![TAB_MAX_WIDTH; count];
    }
    if raw < TAB_MIN_WIDTH {
        return vec![TAB_MIN_WIDTH; count];
    }

    let remainder = (usable - raw * count_i32).max(0) as usize;
    (0..count)
        .map(|i| {
            if i < remainder {
                (raw + 1).min(TAB_MAX_WIDTH)
            } else {
                raw
            }
        })
        .collect()
}

/// Truncates `label` to at most `max_chars` Unicode scalar values, appending `'…'` when cut.
///
/// Trailing whitespace immediately before the ellipsis is trimmed for cleaner tab labels.
pub fn truncate_label(label: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }

    let char_count = label.chars().count();
    if char_count <= max_chars {
        return label.to_string();
    }

    if max_chars == 1 {
        return "…".to_string();
    }

    let mut prefix: String = label.chars().take(max_chars - 1).collect();
    let trimmed_len = prefix.trim_end().len();
    prefix.truncate(trimmed_len);
    prefix.push('…');
    prefix
}

/// Reorders a tab slice in place by moving the element at `from` to index `to`.
///
/// Shifts intermediate elements to preserve relative order (drag-and-drop semantics).
/// Returns `true` if a move occurred, or `false` if indices are out of bounds or equal.
pub fn reorder_tab<T>(tabs: &mut [T], from: usize, to: usize) -> bool {
    let len = tabs.len();
    if from >= len || to >= len || from == to {
        return false;
    }

    if from < to {
        tabs[from..=to].rotate_left(1);
    } else {
        tabs[to..=from].rotate_right(1);
    }
    true
}

/// Computes the next active tab index after closing tab `closed`.
///
/// Returns `None` if `tab_count <= 1` or `closed >= tab_count`.
/// Otherwise:
/// - If `closed < active`, the active tab shifts left by one.
/// - If `closed > active`, the active tab index stays unchanged.
/// - If `closed == active`, focus moves to the tab that slides into `closed`,
///   or the new last tab when closing the rightmost tab.
pub fn close_tab_next_active(tab_count: usize, active: usize, closed: usize) -> Option<usize> {
    if tab_count <= 1 || closed >= tab_count {
        return None;
    }

    let new_len = tab_count - 1;
    let clamped_active = active.min(tab_count - 1);

    let next = if closed < clamped_active {
        clamped_active - 1
    } else if closed == clamped_active {
        closed.min(new_len - 1)
    } else {
        clamped_active
    };

    Some(next)
}

/// Hit-tests horizontal coordinate `x` (relative to the start of the tab strip)
/// against tab `widths` separated by `gap` pixels.
///
/// Returns `Some(index)` when `x` lands inside a tab (`[start, start + width)`),
/// or `None` when `x` is negative, falls inside a gap, or lies past the last tab.
pub fn hit_test_tab(widths: &[i32], gap: i32, x: i32) -> Option<usize> {
    if x < 0 || widths.is_empty() {
        return None;
    }

    let safe_gap = gap.max(0);
    let mut cursor: i32 = 0;

    for (idx, &width) in widths.iter().enumerate() {
        let w = width.max(0);
        let end = cursor.saturating_add(w);
        if x >= cursor && x < end {
            return Some(idx);
        }
        cursor = end.saturating_add(safe_gap);
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widths_empty() {
        assert_eq!(compute_tab_widths(0, 800, 4), Vec::<i32>::new());
    }

    #[test]
    fn widths_capped_at_max() {
        let w = compute_tab_widths(2, 1000, 4);
        assert_eq!(w, vec![TAB_MAX_WIDTH, TAB_MAX_WIDTH]);
    }

    #[test]
    fn widths_clamped_at_min() {
        let w = compute_tab_widths(10, 400, 4);
        assert_eq!(w, vec![TAB_MIN_WIDTH; 10]);
    }

    #[test]
    fn widths_smooth_shrink_and_remainder() {
        // 3 tabs in 500px with 4px gap -> usable = 492 -> exact 164 each
        assert_eq!(compute_tab_widths(3, 500, 4), vec![164, 164, 164]);

        // 3 tabs in 501px with 4px gap -> usable = 493 -> 165, 164, 164
        let w = compute_tab_widths(3, 501, 4);
        assert_eq!(w, vec![165, 164, 164]);
        assert_eq!(w.iter().sum::<i32>() + 8, 501);
    }

    #[test]
    fn widths_negative_inputs() {
        assert_eq!(compute_tab_widths(2, -100, -5), vec![TAB_MIN_WIDTH, TAB_MIN_WIDTH]);
    }

    #[test]
    fn truncate_short_and_exact() {
        assert_eq!(truncate_label("Pulpit", 10), "Pulpit");
        assert_eq!(truncate_label("Pulpit", 6), "Pulpit");
    }

    #[test]
    fn truncate_long_and_unicode() {
        assert_eq!(truncate_label("Dokumenty projektu", 10), "Dokumenty…");
        assert_eq!(truncate_label("Załączniki_2026", 8), "Załączn…");
        assert_eq!(truncate_label("abcdef", 1), "…");
        assert_eq!(truncate_label("abcdef", 0), "");
    }

    #[test]
    fn reorder_forward_and_backward() {
        let mut tabs = vec!["A", "B", "C", "D"];
        assert!(reorder_tab(&mut tabs, 1, 3));
        assert_eq!(tabs, vec!["A", "C", "D", "B"]);

        assert!(reorder_tab(&mut tabs, 3, 0));
        assert_eq!(tabs, vec!["B", "A", "C", "D"]);
    }

    #[test]
    fn reorder_noop_and_oob() {
        let mut tabs = vec!["A", "B", "C"];
        assert!(!reorder_tab(&mut tabs, 1, 1));
        assert!(!reorder_tab(&mut tabs, 3, 0));
        assert!(!reorder_tab(&mut tabs, 0, 5));
        assert_eq!(tabs, vec!["A", "B", "C"]);
    }

    #[test]
    fn close_active_cases() {
        // Closing last tab or empty strip
        assert_eq!(close_tab_next_active(0, 0, 0), None);
        assert_eq!(close_tab_next_active(1, 0, 0), None);
        // Out of bounds close
        assert_eq!(close_tab_next_active(3, 1, 3), None);
        // Closing before active shifts active left
        assert_eq!(close_tab_next_active(4, 2, 0), Some(1));
        // Closing after active keeps active
        assert_eq!(close_tab_next_active(4, 1, 3), Some(1));
        // Closing active middle tab picks right neighbor (same index)
        assert_eq!(close_tab_next_active(4, 1, 1), Some(1));
        // Closing active rightmost tab picks new last tab
        assert_eq!(close_tab_next_active(4, 3, 3), Some(2));
    }

    #[test]
    fn hit_test_positions() {
        let widths = vec![100, 120, 80];
        // Tab 0: [0, 100), gap: [100, 104), Tab 1: [104, 224), gap: [224, 228), Tab 2: [228, 308)
        assert_eq!(hit_test_tab(&widths, 4, -1), None);
        assert_eq!(hit_test_tab(&widths, 4, 0), Some(0));
        assert_eq!(hit_test_tab(&widths, 4, 99), Some(0));
        assert_eq!(hit_test_tab(&widths, 4, 100), None);
        assert_eq!(hit_test_tab(&widths, 4, 103), None);
        assert_eq!(hit_test_tab(&widths, 4, 104), Some(1));
        assert_eq!(hit_test_tab(&widths, 4, 223), Some(1));
        assert_eq!(hit_test_tab(&widths, 4, 224), None);
        assert_eq!(hit_test_tab(&widths, 4, 228), Some(2));
        assert_eq!(hit_test_tab(&widths, 4, 307), Some(2));
        assert_eq!(hit_test_tab(&widths, 4, 308), None);
        assert_eq!(hit_test_tab(&[], 4, 10), None);
    }
}
