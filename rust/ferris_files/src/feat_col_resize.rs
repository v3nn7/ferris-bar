//! Draggable column width state for `ferris_files`.
//!
//! Covers the four detail-view columns (`Nazwa`, `Data`, `Typ`, `Rozmiar`)
//! with per-column min/max clamps, divider hit-testing, drag lifecycle,
//! and double-click auto-fit helpers. Zero external crates; edition 2021.

/// Number of columns managed by [`ColumnState`].
pub const COLUMN_COUNT: usize = 4;

/// Default half-width (in pixels) of a draggable column divider hit zone.
pub const DEFAULT_HIT_SLOP: i32 = 5;

/// Default horizontal padding (in pixels) added when auto-fitting a column.
pub const DEFAULT_AUTO_FIT_PADDING: i32 = 24;

/// Detail-view columns displayed in `ferris_files`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Column {
    Nazwa,
    Data,
    Typ,
    Rozmiar,
}

impl Column {
    /// Columns in left-to-right display order.
    pub const ALL: [Column; COLUMN_COUNT] = [
        Column::Nazwa,
        Column::Data,
        Column::Typ,
        Column::Rozmiar,
    ];

    /// Zero-based array index in [`Column::ALL`].
    #[inline]
    pub const fn index(self) -> usize {
        match self {
            Column::Nazwa => 0,
            Column::Data => 1,
            Column::Typ => 2,
            Column::Rozmiar => 3,
        }
    }

    /// Converts a zero-based index back into a [`Column`].
    #[inline]
    pub const fn from_index(idx: usize) -> Option<Column> {
        match idx {
            0 => Some(Column::Nazwa),
            1 => Some(Column::Data),
            2 => Some(Column::Typ),
            3 => Some(Column::Rozmiar),
            _ => None,
        }
    }

    /// Polish UI header label.
    #[inline]
    pub const fn label(self) -> &'static str {
        match self {
            Column::Nazwa => "Nazwa",
            Column::Data => "Data",
            Column::Typ => "Typ",
            Column::Rozmiar => "Rozmiar",
        }
    }

    /// Default initial width in pixels.
    #[inline]
    pub const fn default_width(self) -> i32 {
        match self {
            Column::Nazwa => 280,
            Column::Data => 150,
            Column::Typ => 140,
            Column::Rozmiar => 100,
        }
    }

    /// Default minimum/maximum width bounds in pixels.
    #[inline]
    pub const fn default_bounds(self) -> ColumnBounds {
        match self {
            Column::Nazwa => ColumnBounds::new(120, 960),
            Column::Data => ColumnBounds::new(90, 320),
            Column::Typ => ColumnBounds::new(80, 320),
            Column::Rozmiar => ColumnBounds::new(72, 240),
        }
    }
}

/// Inclusive pixel bounds `[min, max]` for a column width.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColumnBounds {
    pub min: i32,
    pub max: i32,
}

impl ColumnBounds {
    /// Creates new bounds, normalizing non-negative values and ensuring `min <= max`.
    #[inline]
    pub const fn new(min: i32, max: i32) -> Self {
        let min = if min < 0 { 0 } else { min };
        let max = if max < min { min } else { max };
        Self { min, max }
    }

    /// Clamps `width` into `[self.min, self.max]`.
    #[inline]
    pub const fn clamp(self, width: i32) -> i32 {
        if width < self.min {
            self.min
        } else if width > self.max {
            self.max
        } else {
            width
        }
    }
}

/// Computed horizontal layout slice for a single column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColumnRect {
    pub column: Column,
    pub x: i32,
    pub width: i32,
}

impl ColumnRect {
    /// Exclusive right edge (and divider x-coordinate) of this column.
    #[inline]
    pub const fn right(self) -> i32 {
        self.x.saturating_add(self.width)
    }

    /// Divider x-coordinate on the right edge of this column.
    #[inline]
    pub const fn divider_x(self) -> i32 {
        self.right()
    }

    /// Returns `true` if `x` falls inside `[self.x, self.right())`.
    #[inline]
    pub const fn contains(self, x: i32) -> bool {
        x >= self.x && x < self.right()
    }
}

/// Active divider drag snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColumnDrag {
    pub column: Column,
    pub start_x: i32,
    pub start_width: i32,
}

/// Stateful controller for draggable column widths.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColumnState {
    widths: [i32; COLUMN_COUNT],
    bounds: [ColumnBounds; COLUMN_COUNT],
    active_drag: Option<ColumnDrag>,
    hit_slop: i32,
}

impl Default for ColumnState {
    fn default() -> Self {
        Self::new()
    }
}

impl ColumnState {
    /// Creates a new state using each column's default width and bounds.
    pub const fn new() -> Self {
        Self {
            widths: [
                Column::Nazwa.default_width(),
                Column::Data.default_width(),
                Column::Typ.default_width(),
                Column::Rozmiar.default_width(),
            ],
            bounds: [
                Column::Nazwa.default_bounds(),
                Column::Data.default_bounds(),
                Column::Typ.default_bounds(),
                Column::Rozmiar.default_bounds(),
            ],
            active_drag: None,
            hit_slop: DEFAULT_HIT_SLOP,
        }
    }

    /// Creates a new state with custom initial widths clamped to default bounds.
    pub fn with_widths(widths: [i32; COLUMN_COUNT]) -> Self {
        let mut state = Self::new();
        for col in Column::ALL {
            let idx = col.index();
            state.widths[idx] = state.bounds[idx].clamp(widths[idx]);
        }
        state
    }

    /// Returns the configured width bounds for `col`.
    #[inline]
    pub const fn bounds(&self, col: Column) -> ColumnBounds {
        self.bounds[col.index()]
    }

    /// Updates the width bounds for `col` and immediately re-clamps its width.
    pub fn set_bounds(&mut self, col: Column, min: i32, max: i32) -> i32 {
        let idx = col.index();
        let b = ColumnBounds::new(min, max);
        self.bounds[idx] = b;
        self.widths[idx] = b.clamp(self.widths[idx]);
        self.widths[idx]
    }

    /// Returns the divider hit-test half-width in pixels.
    #[inline]
    pub const fn hit_slop(&self) -> i32 {
        self.hit_slop
    }

    /// Sets the divider hit-test half-width (clamped to `>= 0`).
    #[inline]
    pub fn set_hit_slop(&mut self, slop: i32) {
        self.hit_slop = slop.max(0);
    }

    /// Returns the current clamped width of `col`.
    #[inline]
    pub const fn width(&self, col: Column) -> i32 {
        self.widths[col.index()]
    }

    /// Returns all column widths in display order.
    #[inline]
    pub const fn widths(&self) -> [i32; COLUMN_COUNT] {
        self.widths
    }

    /// Sets `col`'s width after clamping to its bounds. Returns the stored width.
    pub fn set_width(&mut self, col: Column, width: i32) -> i32 {
        let idx = col.index();
        let clamped = self.bounds[idx].clamp(width);
        self.widths[idx] = clamped;
        clamped
    }

    /// Sum of all column widths (saturating).
    pub fn total_width(&self) -> i32 {
        self.widths
            .iter()
            .copied()
            .fold(0i32, i32::saturating_add)
    }

    /// Computes horizontal column rectangles starting at `origin_x`.
    pub fn layout(&self, origin_x: i32) -> [ColumnRect; COLUMN_COUNT] {
        let mut x = origin_x;
        let mut rects = [ColumnRect {
            column: Column::Nazwa,
            x: 0,
            width: 0,
        }; COLUMN_COUNT];

        for col in Column::ALL {
            let w = self.widths[col.index()];
            rects[col.index()] = ColumnRect {
                column: col,
                x,
                width: w,
            };
            x = x.saturating_add(w);
        }
        rects
    }

    /// Returns the right-edge divider x-coordinate for `col`.
    pub fn divider_x(&self, origin_x: i32, col: Column) -> i32 {
        let mut x = origin_x;
        for c in Column::ALL {
            x = x.saturating_add(self.widths[c.index()]);
            if c == col {
                return x;
            }
        }
        x
    }

    /// Finds the column whose right divider is closest to `x` within `hit_slop`.
    ///
    /// On exact distance ties, the later (rightmost) divider wins so ultra-narrow
    /// columns remain reachable.
    pub fn hit_test_divider(&self, origin_x: i32, x: i32) -> Option<Column> {
        let mut best: Option<(Column, i64)> = None;
        for rect in self.layout(origin_x) {
            let dist = (i64::from(x) - i64::from(rect.divider_x())).abs();
            if dist <= i64::from(self.hit_slop) {
                match best {
                    Some((_, best_dist)) if dist > best_dist => {}
                    _ => best = Some((rect.column, dist)),
                }
            }
        }
        best.map(|(col, _)| col)
    }

    /// Finds the column body containing `x`.
    pub fn hit_test_column(&self, origin_x: i32, x: i32) -> Option<Column> {
        self.layout(origin_x)
            .into_iter()
            .find(|rect| rect.contains(x))
            .map(|rect| rect.column)
    }

    /// Returns `true` if a divider drag is currently active.
    #[inline]
    pub const fn is_dragging(&self) -> bool {
        self.active_drag.is_some()
    }

    /// Returns the active drag snapshot, if any.
    #[inline]
    pub const fn active_drag(&self) -> Option<ColumnDrag> {
        self.active_drag
    }

    /// Starts dragging whichever divider is hit at `x`.
    pub fn begin_drag(&mut self, origin_x: i32, x: i32) -> Option<Column> {
        let col = self.hit_test_divider(origin_x, x)?;
        self.begin_drag_column(col, x);
        Some(col)
    }

    /// Starts dragging a specific column's right divider at pointer position `x`.
    pub fn begin_drag_column(&mut self, col: Column, x: i32) -> i32 {
        let start_width = self.width(col);
        self.active_drag = Some(ColumnDrag {
            column: col,
            start_x: x,
            start_width,
        });
        start_width
    }

    /// Updates the active drag for pointer position `x`.
    /// Returns `Some((column, new_width))` if dragging.
    pub fn update_drag(&mut self, x: i32) -> Option<(Column, i32)> {
        let drag = self.active_drag?;
        let delta = i64::from(x) - i64::from(drag.start_x);
        let raw = i64::from(drag.start_width)
            .saturating_add(delta)
            .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        let clamped = self.set_width(drag.column, raw);
        Some((drag.column, clamped))
    }

    /// Commits and ends the active drag, returning `(column, final_width)`.
    pub fn end_drag(&mut self) -> Option<(Column, i32)> {
        let drag = self.active_drag.take()?;
        Some((drag.column, self.width(drag.column)))
    }

    /// Cancels the active drag and restores the column's starting width.
    pub fn cancel_drag(&mut self) -> Option<Column> {
        let drag = self.active_drag.take()?;
        self.set_width(drag.column, drag.start_width);
        Some(drag.column)
    }

    /// Cancels any active drag and restores default widths for all columns.
    pub fn reset(&mut self) {
        self.active_drag = None;
        for col in Column::ALL {
            self.set_width(col, col.default_width());
        }
    }

    /// Auto-fits `col` from measured pixel widths plus `padding`, clamped to bounds.
    pub fn auto_fit_column(
        &mut self,
        col: Column,
        content_widths: impl IntoIterator<Item = i32>,
        padding: i32,
    ) -> i32 {
        let target = compute_auto_fit_width(content_widths, padding, self.bounds(col));
        self.set_width(col, target)
    }

    /// Auto-fits `col` by estimating text width as `chars * char_width + padding`,
    /// always considering the column's own header label.
    pub fn auto_fit_from_texts<'a>(
        &mut self,
        col: Column,
        items: impl IntoIterator<Item = &'a str>,
        char_width: i32,
        padding: i32,
    ) -> i32 {
        let cw = char_width.max(0);
        let header_w = (col.label().chars().count() as i32).saturating_mul(cw);
        let item_widths = items
            .into_iter()
            .map(|s| (s.chars().count() as i32).saturating_mul(cw));
        self.auto_fit_column(col, std::iter::once(header_w).chain(item_widths), padding)
    }

    /// Double-click helper: if `x` hits a divider, auto-fits that column.
    pub fn auto_fit_at_divider(
        &mut self,
        origin_x: i32,
        x: i32,
        content_widths: impl IntoIterator<Item = i32>,
        padding: i32,
    ) -> Option<(Column, i32)> {
        let col = self.hit_test_divider(origin_x, x)?;
        let width = self.auto_fit_column(col, content_widths, padding);
        Some((col, width))
    }

    /// Adjusts `Nazwa` so the total width matches `available_width` when possible,
    /// without violating `Nazwa`'s min/max bounds.
    pub fn fit_name_to_available(&mut self, available_width: i32) -> i32 {
        let others = self.width(Column::Data)
            .saturating_add(self.width(Column::Typ))
            .saturating_add(self.width(Column::Rozmiar));
        let desired = available_width.saturating_sub(others);
        self.set_width(Column::Nazwa, desired)
    }
}

/// Pure helper computing a clamped auto-fit width from measured content widths.
pub fn compute_auto_fit_width(
    content_widths: impl IntoIterator<Item = i32>,
    padding: i32,
    bounds: ColumnBounds,
) -> i32 {
    let max_content = content_widths
        .into_iter()
        .map(|w| w.max(0))
        .max()
        .unwrap_or(0);
    let pad = padding.max(0);
    bounds.clamp(max_content.saturating_add(pad))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_labels_match_polish_columns() {
        let state = ColumnState::new();
        assert_eq!(
            Column::ALL.map(Column::label),
            ["Nazwa", "Data", "Typ", "Rozmiar"]
        );
        for (i, col) in Column::ALL.into_iter().enumerate() {
            assert_eq!(col.index(), i);
            assert_eq!(Column::from_index(i), Some(col));
            assert_eq!(state.width(col), col.default_width());
            let b = state.bounds(col);
            assert!(b.min <= state.width(col) && state.width(col) <= b.max);
        }
        assert_eq!(Column::from_index(4), None);
        assert_eq!(state.total_width(), 280 + 150 + 140 + 100);
    }

    #[test]
    fn set_width_and_bounds_clamp_correctly() {
        let mut state = ColumnState::new();
        assert_eq!(state.set_width(Column::Nazwa, 10), 120);
        assert_eq!(state.set_width(Column::Nazwa, 5000), 960);
        assert_eq!(state.set_width(Column::Rozmiar, -50), 72);
        assert_eq!(state.set_width(Column::Rozmiar, 999), 240);

        // set_bounds re-clamps current width and normalizes inverted ranges.
        assert_eq!(state.set_bounds(Column::Rozmiar, 80, 150), 150);
        assert_eq!(state.width(Column::Rozmiar), 150);
        assert_eq!(state.set_bounds(Column::Typ, 200, 100), 200);
        assert_eq!(state.bounds(Column::Typ), ColumnBounds::new(200, 200));
    }

    #[test]
    fn with_widths_clamps_initial_values() {
        let state = ColumnState::with_widths([50, 999, 140, 10]);
        assert_eq!(state.widths(), [120, 320, 140, 72]);
    }

    #[test]
    fn layout_and_divider_hit_testing() {
        let state = ColumnState::new();
        let origin = 20;
        let rects = state.layout(origin);
        assert_eq!(rects[0].x, 20);
        assert_eq!(rects[0].divider_x(), 300);
        assert_eq!(rects[1].x, 300);
        assert_eq!(rects[1].divider_x(), 450);
        assert_eq!(rects[2].x, 450);
        assert_eq!(rects[2].divider_x(), 590);
        assert_eq!(rects[3].x, 590);
        assert_eq!(rects[3].divider_x(), 690);

        assert_eq!(state.divider_x(origin, Column::Typ), 590);
        assert_eq!(state.hit_test_divider(origin, 295), Some(Column::Nazwa));
        assert_eq!(state.hit_test_divider(origin, 305), Some(Column::Nazwa));
        assert_eq!(state.hit_test_divider(origin, 306), None);
        assert_eq!(state.hit_test_divider(origin, 592), Some(Column::Typ));
        assert_eq!(state.hit_test_divider(origin, 690), Some(Column::Rozmiar));

        assert_eq!(state.hit_test_column(origin, 19), None);
        assert_eq!(state.hit_test_column(origin, 20), Some(Column::Nazwa));
        assert_eq!(state.hit_test_column(origin, 300), Some(Column::Data));
        assert_eq!(state.hit_test_column(origin, 690), None);
    }

    #[test]
    fn drag_lifecycle_update_end_and_cancel() {
        let mut state = ColumnState::new();
        assert!(!state.is_dragging());
        assert_eq!(state.begin_drag(0, 100), None);
        assert_eq!(state.update_drag(150), None);

        // Hit Nazwa divider at x = 280.
        assert_eq!(state.begin_drag(0, 282), Some(Column::Nazwa));
        assert!(state.is_dragging());
        assert_eq!(state.update_drag(382), Some((Column::Nazwa, 380)));
        assert_eq!(state.update_drag(50), Some((Column::Nazwa, 120))); // clamped min
        assert_eq!(state.update_drag(2000), Some((Column::Nazwa, 960))); // clamped max
        assert_eq!(state.end_drag(), Some((Column::Nazwa, 960)));
        assert!(!state.is_dragging());
        assert_eq!(state.width(Column::Nazwa), 960);

        // Cancel restores start width.
        state.begin_drag_column(Column::Data, 400);
        assert_eq!(state.update_drag(500), Some((Column::Data, 250)));
        assert_eq!(state.cancel_drag(), Some(Column::Data));
        assert_eq!(state.width(Column::Data), Column::Data.default_width());
        assert!(!state.is_dragging());
    }

    #[test]
    fn auto_fit_helpers_and_double_click() {
        let mut state = ColumnState::new();
        let w = compute_auto_fit_width([100, 180, 140], 24, Column::Typ.default_bounds());
        assert_eq!(w, 204);

        // Empty list falls back to min bound.
        assert_eq!(
            compute_auto_fit_width(std::iter::empty(), 10, Column::Data.default_bounds()),
            90
        );

        // Double-click hit on Data divider (280 + 150 = 430).
        assert_eq!(
            state.auto_fit_at_divider(0, 431, [120, 160, 200], DEFAULT_AUTO_FIT_PADDING),
            Some((Column::Data, 224))
        );
        // Miss returns None.
        assert_eq!(
            state.auto_fit_at_divider(0, 10, [100], DEFAULT_AUTO_FIT_PADDING),
            None
        );

        // Text-based auto-fit includes Unicode chars and header length.
        let fitted = state.auto_fit_from_texts(Column::Typ, ["Dokument PDF", "Plik"], 8, 16);
        assert_eq!(fitted, 12 * 8 + 16);
        assert_eq!(state.width(Column::Typ), 112);
    }

    #[test]
    fn fit_name_and_reset() {
        let mut state = ColumnState::new();
        // Others = 150 + 140 + 100 = 390.
        assert_eq!(state.fit_name_to_available(900), 510);
        assert_eq!(state.fit_name_to_available(400), 120); // min clamp
        assert_eq!(state.fit_name_to_available(2000), 960); // max clamp

        state.begin_drag_column(Column::Data, 0);
        state.reset();
        assert!(!state.is_dragging());
        assert_eq!(state.widths(), [280, 150, 140, 100]);
    }
}
