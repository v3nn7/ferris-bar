//! Multi-selection state machine and marquee hit-testing helpers.
//!
//! Zero external dependencies; edition 2021. Provides Explorer-style selection
//! semantics (`Click`, `Ctrl+Click` toggle, `Shift+Click` range from anchor,
//! `Ctrl+A` select all, `clear`, and `marquee_select` rectangle intersection).

use std::collections::BTreeSet;

/// Axis-aligned rectangle in logical pixels (`left <= right`, `top <= bottom` once normalized).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectionRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl SelectionRect {
    /// Creates a normalized rectangle from two arbitrary corner points (handles reverse drags).
    pub fn from_points(x0: i32, y0: i32, x1: i32, y1: i32) -> Self {
        Self {
            left: x0.min(x1),
            top: y0.min(y1),
            right: x0.max(x1),
            bottom: y0.max(y1),
        }
    }

    /// Creates a normalized rectangle from origin and size.
    pub fn from_xywh(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self::from_points(x, y, x.saturating_add(w), y.saturating_add(h))
    }

    /// Width of the rectangle (always `>= 0`).
    pub fn width(self) -> i32 {
        self.right.saturating_sub(self.left)
    }

    /// Height of the rectangle (always `>= 0`).
    pub fn height(self) -> i32 {
        self.bottom.saturating_sub(self.top)
    }

    /// Returns `true` if the rectangle has zero width or zero height.
    pub fn is_empty(self) -> bool {
        self.left >= self.right || self.top >= self.bottom
    }

    /// Returns `true` if `self` and `other` have a non-empty overlapping area.
    pub fn intersects(self, other: Self) -> bool {
        rects_intersect(self, other)
    }
}

/// Returns `true` if two normalized rectangles overlap with positive area.
///
/// Empty rectangles never intersect anything, and edge-only touching returns `false`.
pub fn rects_intersect(a: SelectionRect, b: SelectionRect) -> bool {
    if a.is_empty() || b.is_empty() {
        return false;
    }
    a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top
}

/// Returns the sorted indices of all item rectangles that intersect `marquee`.
pub fn marquee_hits(marquee: SelectionRect, item_rects: &[SelectionRect]) -> Vec<usize> {
    if marquee.is_empty() {
        return Vec::new();
    }
    item_rects
        .iter()
        .enumerate()
        .filter_map(|(idx, &rect)| marquee.intersects(rect).then_some(idx))
        .collect()
}

/// Modifier key state associated with a pointer click or marquee drag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SelectionModifiers {
    pub ctrl: bool,
    pub shift: bool,
}

impl SelectionModifiers {
    pub const NONE: Self = Self {
        ctrl: false,
        shift: false,
    };
    pub const CTRL: Self = Self {
        ctrl: true,
        shift: false,
    };
    pub const SHIFT: Self = Self {
        ctrl: false,
        shift: true,
    };
    pub const CTRL_SHIFT: Self = Self {
        ctrl: true,
        shift: true,
    };
}

/// Explorer-style multi-selection state machine over `0..item_count`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SelectionState {
    selected: BTreeSet<usize>,
    anchor: Option<usize>,
    focus: Option<usize>,
}

impl SelectionState {
    /// Creates an empty selection state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` if no items are selected.
    pub fn is_empty(&self) -> bool {
        self.selected.is_empty()
    }

    /// Returns the number of selected items.
    pub fn len(&self) -> usize {
        self.selected.len()
    }

    /// Returns `true` if `index` is currently selected.
    pub fn is_selected(&self, index: usize) -> bool {
        self.selected.contains(&index)
    }

    /// Returns the current anchor index used as the start of `Shift+Click` ranges.
    pub fn anchor(&self) -> Option<usize> {
        self.anchor
    }

    /// Returns the most recently interacted item index.
    pub fn focus(&self) -> Option<usize> {
        self.focus
    }

    /// Returns the selected indices in ascending order.
    pub fn selected_indices(&self) -> Vec<usize> {
        self.selected.iter().copied().collect()
    }

    /// Returns a reference to the underlying sorted set of selected indices.
    pub fn as_set(&self) -> &BTreeSet<usize> {
        &self.selected
    }

    /// Clears all selected items as well as the anchor and focus.
    pub fn clear(&mut self) {
        self.selected.clear();
        self.anchor = None;
        self.focus = None;
    }

    /// Selects a single item (`Click`), clearing any previous selection.
    ///
    /// Does nothing if `index >= item_count`.
    pub fn click(&mut self, index: usize, item_count: usize) {
        if index >= item_count {
            return;
        }
        self.selected.clear();
        self.selected.insert(index);
        self.anchor = Some(index);
        self.focus = Some(index);
    }

    /// Toggles selection of a single item (`Ctrl+Click`) and updates anchor/focus.
    ///
    /// Does nothing if `index >= item_count`.
    pub fn ctrl_click(&mut self, index: usize, item_count: usize) {
        if index >= item_count {
            return;
        }
        if !self.selected.remove(&index) {
            self.selected.insert(index);
        }
        self.anchor = Some(index);
        self.focus = Some(index);
    }

    /// Selects the inclusive range between `anchor` and `index` (`Shift+Click`).
    ///
    /// Keeps the existing `anchor` intact so subsequent `Shift+Click` actions extend or
    /// shrink from the same origin. If no anchor is set, falls back to single selection.
    /// Does nothing if `index >= item_count`.
    pub fn shift_click(&mut self, index: usize, item_count: usize) {
        if index >= item_count {
            return;
        }
        let anchor = self.anchor.filter(|&a| a < item_count).unwrap_or(index);
        let (start, end) = (anchor.min(index), anchor.max(index));
        self.selected.clear();
        for i in start..=end {
            self.selected.insert(i);
        }
        self.anchor = Some(anchor);
        self.focus = Some(index);
    }

    /// Adds the inclusive range between `anchor` and `index` without clearing existing items
    /// (`Ctrl+Shift+Click`).
    ///
    /// Does nothing if `index >= item_count`.
    pub fn ctrl_shift_click(&mut self, index: usize, item_count: usize) {
        if index >= item_count {
            return;
        }
        let anchor = self.anchor.filter(|&a| a < item_count).unwrap_or(index);
        let (start, end) = (anchor.min(index), anchor.max(index));
        for i in start..=end {
            self.selected.insert(i);
        }
        self.anchor = Some(anchor);
        self.focus = Some(index);
    }

    /// Dispatches a click according to the active modifier flags.
    pub fn handle_click(&mut self, index: usize, item_count: usize, mods: SelectionModifiers) {
        match (mods.ctrl, mods.shift) {
            (false, false) => self.click(index, item_count),
            (true, false) => self.ctrl_click(index, item_count),
            (false, true) => self.shift_click(index, item_count),
            (true, true) => self.ctrl_shift_click(index, item_count),
        }
    }

    /// Selects every item in `0..item_count` (`Ctrl+A`).
    ///
    /// Preserves an existing valid anchor/focus when possible; otherwise sets both to `0`.
    /// Clears selection when `item_count == 0`.
    pub fn select_all(&mut self, item_count: usize) {
        self.selected.clear();
        if item_count == 0 {
            self.anchor = None;
            self.focus = None;
            return;
        }
        for i in 0..item_count {
            self.selected.insert(i);
        }
        self.anchor = self.anchor.filter(|&a| a < item_count).or(Some(0));
        self.focus = self.focus.filter(|&f| f < item_count).or(Some(0));
    }

    /// Updates selection from a marquee drag rectangle against `item_rects`.
    ///
    /// When `additive` is `false`, replaces the current selection with the hit items.
    /// When `additive` is `true` (`Ctrl` + drag), unions hit items into the selection.
    /// Returns the newly matched item indices in ascending order.
    pub fn marquee_select(
        &mut self,
        marquee: SelectionRect,
        item_rects: &[SelectionRect],
        additive: bool,
    ) -> Vec<usize> {
        let hits = marquee_hits(marquee, item_rects);
        if !additive {
            self.selected.clear();
        }
        for &idx in &hits {
            self.selected.insert(idx);
        }
        if let Some(&first) = hits.first() {
            if !additive || self.anchor.is_none() {
                self.anchor = Some(first);
            }
            self.focus = hits.last().copied();
        } else if !additive {
            self.anchor = None;
            self.focus = None;
        }
        hits
    }

    /// Drops any indices `>= item_count` (useful after deleting items or reloading a folder).
    pub fn clamp_to_count(&mut self, item_count: usize) {
        self.selected.retain(|&idx| idx < item_count);
        self.anchor = self.anchor.filter(|&idx| idx < item_count);
        self.focus = self.focus.filter(|&idx| idx < item_count);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row_rects(count: usize, width: i32, row_h: i32) -> Vec<SelectionRect> {
        (0..count)
            .map(|i| SelectionRect::from_xywh(0, i as i32 * row_h, width, row_h))
            .collect()
    }

    #[test]
    fn initial_state_is_empty() {
        let sel = SelectionState::new();
        assert!(sel.is_empty());
        assert_eq!(sel.len(), 0);
        assert_eq!(sel.anchor(), None);
        assert_eq!(sel.focus(), None);
        assert!(sel.selected_indices().is_empty());
    }

    #[test]
    fn click_replaces_selection_and_sets_anchor() {
        let mut sel = SelectionState::new();
        sel.click(2, 5);
        assert_eq!(sel.selected_indices(), vec![2]);
        assert_eq!(sel.anchor(), Some(2));
        assert_eq!(sel.focus(), Some(2));

        sel.click(4, 5);
        assert_eq!(sel.selected_indices(), vec![4]);
        assert_eq!(sel.anchor(), Some(4));
        assert_eq!(sel.focus(), Some(4));
        assert!(!sel.is_selected(2));
    }

    #[test]
    fn click_out_of_bounds_is_ignored() {
        let mut sel = SelectionState::new();
        sel.click(1, 3);
        sel.click(5, 3);
        assert_eq!(sel.selected_indices(), vec![1]);
        assert_eq!(sel.anchor(), Some(1));
        assert_eq!(sel.focus(), Some(1));
    }

    #[test]
    fn ctrl_click_toggles_individual_items() {
        let mut sel = SelectionState::new();
        sel.click(1, 6);
        sel.ctrl_click(3, 6);
        sel.ctrl_click(5, 6);
        assert_eq!(sel.selected_indices(), vec![1, 3, 5]);
        assert_eq!(sel.anchor(), Some(5));
        assert_eq!(sel.focus(), Some(5));

        sel.ctrl_click(3, 6);
        assert_eq!(sel.selected_indices(), vec![1, 5]);
        assert_eq!(sel.anchor(), Some(3));
        assert_eq!(sel.focus(), Some(3));
    }

    #[test]
    fn shift_click_selects_range_and_preserves_anchor() {
        let mut sel = SelectionState::new();
        sel.click(2, 8);
        sel.shift_click(5, 8);
        assert_eq!(sel.selected_indices(), vec![2, 3, 4, 5]);
        assert_eq!(sel.anchor(), Some(2));
        assert_eq!(sel.focus(), Some(5));

        // Backward range from the same anchor
        sel.shift_click(0, 8);
        assert_eq!(sel.selected_indices(), vec![0, 1, 2]);
        assert_eq!(sel.anchor(), Some(2));
        assert_eq!(sel.focus(), Some(0));
    }

    #[test]
    fn shift_click_without_anchor_selects_single_item() {
        let mut sel = SelectionState::new();
        sel.shift_click(3, 6);
        assert_eq!(sel.selected_indices(), vec![3]);
        assert_eq!(sel.anchor(), Some(3));
        assert_eq!(sel.focus(), Some(3));
    }

    #[test]
    fn ctrl_shift_click_adds_range_to_existing_selection() {
        let mut sel = SelectionState::new();
        sel.click(0, 8);
        sel.ctrl_click(4, 8);
        sel.ctrl_shift_click(6, 8);
        assert_eq!(sel.selected_indices(), vec![0, 4, 5, 6]);
        assert_eq!(sel.anchor(), Some(4));
        assert_eq!(sel.focus(), Some(6));
    }

    #[test]
    fn handle_click_dispatches_modifiers() {
        let mut sel = SelectionState::new();
        sel.handle_click(1, 6, SelectionModifiers::NONE);
        sel.handle_click(3, 6, SelectionModifiers::SHIFT);
        assert_eq!(sel.selected_indices(), vec![1, 2, 3]);

        sel.handle_click(5, 6, SelectionModifiers::CTRL);
        assert_eq!(sel.selected_indices(), vec![1, 2, 3, 5]);

        sel.handle_click(4, 6, SelectionModifiers::CTRL_SHIFT);
        assert_eq!(sel.selected_indices(), vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn select_all_and_clear() {
        let mut sel = SelectionState::new();
        sel.select_all(4);
        assert_eq!(sel.selected_indices(), vec![0, 1, 2, 3]);
        assert_eq!(sel.len(), 4);
        assert_eq!(sel.anchor(), Some(0));
        assert_eq!(sel.focus(), Some(0));

        sel.clear();
        assert!(sel.is_empty());
        assert_eq!(sel.anchor(), None);
        assert_eq!(sel.focus(), None);

        sel.select_all(0);
        assert!(sel.is_empty());
        assert_eq!(sel.anchor(), None);
    }

    #[test]
    fn rect_normalization_and_intersection() {
        let normal = SelectionRect::from_points(10, 20, 50, 60);
        let reversed = SelectionRect::from_points(50, 60, 10, 20);
        assert_eq!(normal, reversed);
        assert_eq!(normal.width(), 40);
        assert_eq!(normal.height(), 40);

        let overlapping = SelectionRect::from_xywh(40, 50, 20, 20);
        let touching = SelectionRect::from_xywh(50, 20, 20, 20);
        let disjoint = SelectionRect::from_xywh(60, 70, 10, 10);
        let empty = SelectionRect::from_xywh(20, 30, 0, 10);

        assert!(rects_intersect(normal, overlapping));
        assert!(!rects_intersect(normal, touching));
        assert!(!rects_intersect(normal, disjoint));
        assert!(!rects_intersect(normal, empty));
    }

    #[test]
    fn marquee_select_replace_and_additive() {
        let rects = row_rects(6, 200, 30);
        let mut sel = SelectionState::new();

        // Reverse drag across rows 1, 2, and 3 (y from 100 up to 40)
        let hits = sel.marquee_select(SelectionRect::from_points(180, 100, 20, 40), &rects, false);
        assert_eq!(hits, vec![1, 2, 3]);
        assert_eq!(sel.selected_indices(), vec![1, 2, 3]);
        assert_eq!(sel.anchor(), Some(1));
        assert_eq!(sel.focus(), Some(3));

        // Additive marquee adds row 5 without dropping 1..=3
        let hits2 = sel.marquee_select(SelectionRect::from_points(0, 155, 50, 175), &rects, true);
        assert_eq!(hits2, vec![5]);
        assert_eq!(sel.selected_indices(), vec![1, 2, 3, 5]);
        assert_eq!(sel.anchor(), Some(1));
        assert_eq!(sel.focus(), Some(5));

        // Empty non-additive marquee clears selection
        let hits3 = sel.marquee_select(SelectionRect::from_xywh(10, 10, 0, 0), &rects, false);
        assert!(hits3.is_empty());
        assert!(sel.is_empty());
        assert_eq!(sel.anchor(), None);
        assert_eq!(sel.focus(), None);
    }

    #[test]
    fn clamp_to_count_prunes_stale_indices() {
        let mut sel = SelectionState::new();
        sel.select_all(6);
        sel.click(5, 6);
        sel.ctrl_click(2, 6);
        sel.ctrl_click(4, 6);
        sel.clamp_to_count(4);
        assert_eq!(sel.selected_indices(), vec![2]);
        assert_eq!(sel.anchor(), None);
        assert_eq!(sel.focus(), None);
    }
}
