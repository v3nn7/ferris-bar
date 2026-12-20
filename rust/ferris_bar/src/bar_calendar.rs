//! Pure-Rust month-grid generator ported from `FerrisCalendar.cs`.
//!
//! Zero external crates (`std` only, Rust 2021). Provides:
//! - Gregorian leap-year and day-of-week math (Monday = 0 .. Sunday = 6)
//! - Previous / next month rollover clamped to years `1..=9999`
//! - Polish month, genitive month, and weekday names
//! - 6×7 (42-cell) Monday–Sunday calendar grid with today / selected / weekend flags

/// Number of columns in the calendar grid (Mon..Sun).
pub const GRID_COLS: usize = 7;

/// Number of rows in the calendar grid.
pub const GRID_ROWS: usize = 6;

/// Total number of cells in a month grid (6 × 7 = 42).
pub const GRID_CELLS: usize = GRID_ROWS * GRID_COLS;

/// Minimum supported Gregorian year (mirrors .NET `DateTime.MinValue`).
pub const MIN_YEAR: i32 = 1;

/// Maximum supported Gregorian year (mirrors .NET `DateTime.MaxValue`).
pub const MAX_YEAR: i32 = 9999;

/// Short Polish weekday headers matching `FerrisCalendar.DayHeaders`.
pub const DAY_HEADERS_PL: [&str; 7] = ["Pon", "Wt", "Śr", "Czw", "Pt", "Sob", "Nd"];

/// Full Polish weekday names indexed Monday = 0 .. Sunday = 6.
pub const WEEKDAY_NAMES_PL: [&str; 7] = [
    "Poniedziałek",
    "Wtorek",
    "Środa",
    "Czwartek",
    "Piątek",
    "Sobota",
    "Niedziela",
];

/// Capitalized Polish nominative month names (for grid headers).
pub const MONTH_NAMES_PL: [&str; 12] = [
    "Styczeń",
    "Luty",
    "Marzec",
    "Kwiecień",
    "Maj",
    "Czerwiec",
    "Lipiec",
    "Sierpień",
    "Wrzesień",
    "Październik",
    "Listopad",
    "Grudzień",
];

/// Lowercase Polish genitive month names (for full dates like "19 grudnia 2026").
pub const MONTH_NAMES_PL_GENITIVE: [&str; 12] = [
    "stycznia",
    "lutego",
    "marca",
    "kwietnia",
    "maja",
    "czerwca",
    "lipca",
    "sierpnia",
    "września",
    "października",
    "listopada",
    "grudnia",
];

/// A calendar date in the proleptic Gregorian calendar (`1..=9999`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CalendarDate {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

impl CalendarDate {
    /// Creates a validated `CalendarDate`, returning `None` if out of range.
    pub fn new(year: i32, month: u8, day: u8) -> Option<Self> {
        if is_valid_date(year, month, day) {
            Some(Self { year, month, day })
        } else {
            None
        }
    }

    /// Returns the weekday index with Monday = 0 through Sunday = 6.
    pub fn weekday(self) -> u8 {
        day_of_week_mon0(self.year, self.month, self.day)
    }

    /// Returns `true` if the date falls on Saturday (5) or Sunday (6).
    pub fn is_weekend(self) -> bool {
        self.weekday() >= 5
    }

    /// Returns a new date offset by `delta` days, or `None` if outside `0001-01-01..=9999-12-31`.
    pub fn add_days(self, delta: i64) -> Option<Self> {
        let days = days_from_civil(self.year, self.month, self.day).checked_add(delta)?;
        let (year, month, day) = civil_from_days(days);
        Self::new(year, month, day)
    }

    /// Formats the date in Polish full style: `"Sobota, 19 grudnia 2026"`.
    pub fn format_pl_full(self) -> String {
        let dow = WEEKDAY_NAMES_PL[self.weekday() as usize];
        let month_idx = (self.month.saturating_sub(1) as usize).min(11);
        let month = MONTH_NAMES_PL_GENITIVE[month_idx];
        format!("{dow}, {} {month} {}", self.day, self.year)
    }
}

/// One cell in the 6×7 month grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CalendarCell {
    pub date: CalendarDate,
    pub in_current_month: bool,
    pub is_today: bool,
    pub is_selected: bool,
    pub is_weekend: bool,
    pub row: usize,
    pub col: usize,
}

/// A rendered 6×7 Monday–Sunday month grid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarMonthGrid {
    pub year: i32,
    pub month: u8,
    pub title_pl: String,
    pub headers_pl: [&'static str; GRID_COLS],
    pub cells: [Option<CalendarCell>; GRID_CELLS],
}

impl CalendarMonthGrid {
    /// Returns the cell at `(row, col)` if indices are in bounds and the date is representable.
    pub fn cell_at(&self, row: usize, col: usize) -> Option<&CalendarCell> {
        if row >= GRID_ROWS || col >= GRID_COLS {
            return None;
        }
        self.cells[row * GRID_COLS + col].as_ref()
    }

    /// Returns the cell marked `is_today`, if present in this 42-day window.
    pub fn today_cell(&self) -> Option<&CalendarCell> {
        self.cells.iter().flatten().find(|c| c.is_today)
    }

    /// Returns the number of cells belonging to `(self.year, self.month)`.
    pub fn in_month_count(&self) -> usize {
        self.cells
            .iter()
            .flatten()
            .filter(|c| c.in_current_month)
            .count()
    }
}

/// Stateful month view mirroring `_displayMonth` / `_selectedDate` in `FerrisCalendar.cs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CalendarState {
    pub display_year: i32,
    pub display_month: u8,
    pub selected_date: CalendarDate,
    pub today: CalendarDate,
}

impl CalendarState {
    /// Initializes the calendar viewing `today`'s month with `today` selected.
    pub fn new(today: CalendarDate) -> Self {
        Self {
            display_year: today.year,
            display_month: today.month,
            selected_date: today,
            today,
        }
    }

    /// Moves the displayed month backward by one month, clamping at `0001-01`.
    pub fn go_prev_month(&mut self) {
        let (y, m) = prev_month(self.display_year, self.display_month);
        self.display_year = y;
        self.display_month = m;
    }

    /// Moves the displayed month forward by one month, clamping at `9999-12`.
    pub fn go_next_month(&mut self) {
        let (y, m) = next_month(self.display_year, self.display_month);
        self.display_year = y;
        self.display_month = m;
    }

    /// Jumps back to `self.today`'s month and selects `self.today`.
    pub fn go_today(&mut self) {
        self.display_year = self.today.year;
        self.display_month = self.today.month;
        self.selected_date = self.today;
    }

    /// Selects a date and rolls the displayed month if it belongs to a different month.
    pub fn select_date(&mut self, date: CalendarDate) {
        self.selected_date = date;
        if date.year != self.display_year || date.month != self.display_month {
            self.display_year = date.year;
            self.display_month = date.month;
        }
    }

    /// Updates `today` (e.g. after crossing midnight).
    pub fn set_today(&mut self, today: CalendarDate) {
        self.today = today;
    }

    /// Builds the 6×7 grid for the current state.
    pub fn grid(&self) -> CalendarMonthGrid {
        generate_month_grid(
            self.display_year,
            self.display_month,
            self.today,
            Some(self.selected_date),
        )
    }
}

/// Returns `true` if `year` is a leap year in the proleptic Gregorian calendar.
pub fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

/// Returns the number of days in `(year, month)`, or `0` if `month` is not in `1..=12`.
pub fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// Validates a Gregorian date within `MIN_YEAR..=MAX_YEAR`.
pub fn is_valid_date(year: i32, month: u8, day: u8) -> bool {
    if !(MIN_YEAR..=MAX_YEAR).contains(&year) {
        return false;
    }
    let dim = days_in_month(year, month);
    dim > 0 && day >= 1 && day <= dim
}

/// Converts a Gregorian date to days since Unix epoch (`1970-01-01` = 0).
///
/// Uses Howard Hinnant's branchless civil-date algorithm.
pub fn days_from_civil(year: i32, month: u8, day: u8) -> i64 {
    let y = year as i64 - i64::from(month <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400; // [0, 399]
    let m = month as i64;
    let d = day as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1; // [0, 365]
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy; // [0, 146096]
    era * 146_097 + doe - 719_468
}

/// Converts days since Unix epoch (`1970-01-01` = 0) back to `(year, month, day)`.
///
/// Uses Howard Hinnant's inverse civil-date algorithm.
pub fn civil_from_days(z: i64) -> (i32, u8, u8) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097; // [0, 146096]
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
    let year = y + i64::from(m <= 2);
    (year as i32, m as u8, d as u8)
}

/// Returns the day of week with Monday = 0, Tuesday = 1, ..., Sunday = 6.
pub fn day_of_week_mon0(year: i32, month: u8, day: u8) -> u8 {
    // 1970-01-01 (days = 0) was a Thursday (index 3 in Mon=0..Sun=6).
    let days = days_from_civil(year, month, day);
    (days + 3).rem_euclid(7) as u8
}

/// Returns the previous `(year, month)` with Jan -> Dec rollover, clamped at `(MIN_YEAR, 1)`.
pub fn prev_month(year: i32, month: u8) -> (i32, u8) {
    add_months(year, month, -1)
}

/// Returns the next `(year, month)` with Dec -> Jan rollover, clamped at `(MAX_YEAR, 12)`.
pub fn next_month(year: i32, month: u8) -> (i32, u8) {
    add_months(year, month, 1)
}

/// Adds `delta` months to `(year, month)`, clamping to `(MIN_YEAR, 1)..=(MAX_YEAR, 12)`.
pub fn add_months(year: i32, month: u8, delta: i32) -> (i32, u8) {
    let clamped_month = month.clamp(1, 12) as i64;
    let total = (year.clamp(MIN_YEAR, MAX_YEAR) as i64) * 12 + (clamped_month - 1) + delta as i64;
    let min_total = (MIN_YEAR as i64) * 12;
    let max_total = (MAX_YEAR as i64) * 12 + 11;
    let bounded = total.clamp(min_total, max_total);
    ((bounded / 12) as i32, (bounded % 12 + 1) as u8)
}

/// Formats the Polish calendar header title, e.g. `"Grudzień 2026"`.
pub fn month_title_pl(year: i32, month: u8) -> String {
    let idx = (month.clamp(1, 12) - 1) as usize;
    format!("{} {year}", MONTH_NAMES_PL[idx])
}

/// Generates a 6×7 Monday–Sunday month grid matching `FerrisCalendar.RenderCalendar()`.
///
/// Cells that would fall outside `0001-01-01..=9999-12-31` are left as `None`.
pub fn generate_month_grid(
    year: i32,
    month: u8,
    today: CalendarDate,
    selected: Option<CalendarDate>,
) -> CalendarMonthGrid {
    let y = year.clamp(MIN_YEAR, MAX_YEAR);
    let m = month.clamp(1, 12);
    let first = CalendarDate {
        year: y,
        month: m,
        day: 1,
    };
    let offset = first.weekday() as i64; // Monday = 0 .. Sunday = 6

    let mut cells: [Option<CalendarCell>; GRID_CELLS] = [None; GRID_CELLS];
    for (i, slot) in cells.iter_mut().enumerate() {
        let day_delta = i as i64 - offset;
        if let Some(date) = first.add_days(day_delta) {
            let col = i % GRID_COLS;
            let row = i / GRID_COLS;
            *slot = Some(CalendarCell {
                date,
                in_current_month: date.year == y && date.month == m,
                is_today: date == today,
                is_selected: selected == Some(date),
                is_weekend: col >= 5,
                row,
                col,
            });
        }
    }

    CalendarMonthGrid {
        year: y,
        month: m,
        title_pl: month_title_pl(y, m),
        headers_pl: DAY_HEADERS_PL,
        cells,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(year: i32, month: u8, day: u8) -> CalendarDate {
        CalendarDate::new(year, month, day).expect("valid test date")
    }

    #[test]
    fn leap_year_rules() {
        assert!(is_leap_year(2000));
        assert!(is_leap_year(2024));
        assert!(is_leap_year(2028));
        assert!(!is_leap_year(1900));
        assert!(!is_leap_year(2100));
        assert!(!is_leap_year(2023));
        assert!(!is_leap_year(2026));
    }

    #[test]
    fn days_in_month_and_validation() {
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2026, 2), 28);
        assert_eq!(days_in_month(1900, 2), 28);
        assert_eq!(days_in_month(2000, 2), 29);
        assert_eq!(days_in_month(2026, 4), 30);
        assert_eq!(days_in_month(2026, 12), 31);
        assert_eq!(days_in_month(2026, 0), 0);
        assert_eq!(days_in_month(2026, 13), 0);

        assert!(CalendarDate::new(2024, 2, 29).is_some());
        assert!(CalendarDate::new(2026, 2, 29).is_none());
        assert!(CalendarDate::new(0, 1, 1).is_none());
        assert!(CalendarDate::new(10_000, 1, 1).is_none());
    }

    #[test]
    fn weekday_and_civil_roundtrip() {
        // Known reference dates (Monday = 0 .. Sunday = 6)
        assert_eq!(day_of_week_mon0(1970, 1, 1), 3); // Thursday
        assert_eq!(day_of_week_mon0(2000, 1, 1), 5); // Saturday
        assert_eq!(day_of_week_mon0(2024, 2, 29), 3); // Thursday
        assert_eq!(day_of_week_mon0(2026, 12, 19), 5); // Saturday
        assert_eq!(day_of_week_mon0(2026, 12, 20), 6); // Sunday
        assert_eq!(day_of_week_mon0(2026, 12, 21), 0); // Monday

        let samples = [
            (1, 1, 1),
            (1900, 2, 28),
            (1970, 1, 1),
            (2000, 2, 29),
            (2024, 2, 29),
            (2026, 12, 19),
            (9999, 12, 31),
        ];
        for (y, m, day) in samples {
            let serial = days_from_civil(y, m, day);
            assert_eq!(civil_from_days(serial), (y, m, day));
        }
    }

    #[test]
    fn month_rollover_and_bounds() {
        assert_eq!(prev_month(2026, 1), (2025, 12));
        assert_eq!(next_month(2026, 12), (2027, 1));
        assert_eq!(prev_month(2026, 5), (2026, 4));
        assert_eq!(next_month(2026, 5), (2026, 6));
        assert_eq!(prev_month(1, 1), (1, 1));
        assert_eq!(next_month(9999, 12), (9999, 12));
        assert_eq!(add_months(2026, 11, 3), (2027, 2));
        assert_eq!(add_months(2026, 2, -4), (2025, 10));
    }

    #[test]
    fn polish_labels_and_formatting() {
        assert_eq!(DAY_HEADERS_PL, ["Pon", "Wt", "Śr", "Czw", "Pt", "Sob", "Nd"]);
        assert_eq!(month_title_pl(2026, 12), "Grudzień 2026");
        assert_eq!(month_title_pl(2024, 2), "Luty 2024");
        assert_eq!(d(2026, 12, 19).format_pl_full(), "Sobota, 19 grudnia 2026");
        assert_eq!(d(2026, 12, 21).format_pl_full(), "Poniedziałek, 21 grudnia 2026");
    }

    #[test]
    fn grid_layout_december_2026() {
        // 2026-12-01 is Tuesday (col 1)
        let today = d(2026, 12, 19);
        let selected = d(2026, 12, 25);
        let grid = generate_month_grid(2026, 12, today, Some(selected));

        assert_eq!(grid.title_pl, "Grudzień 2026");
        assert_eq!(grid.headers_pl, DAY_HEADERS_PL);
        assert_eq!(grid.in_month_count(), 31);

        // Leading cell is Monday 2026-11-30
        let first_cell = grid.cell_at(0, 0).unwrap();
        assert_eq!(first_cell.date, d(2026, 11, 30));
        assert!(!first_cell.in_current_month);
        assert!(!first_cell.is_weekend);

        // First day of December is at (0, 1)
        let dec1 = grid.cell_at(0, 1).unwrap();
        assert_eq!(dec1.date, d(2026, 12, 1));
        assert!(dec1.in_current_month);

        // Today highlight
        let today_cell = grid.today_cell().unwrap();
        assert_eq!(today_cell.date, today);
        assert!(today_cell.is_today);
        assert!(today_cell.is_weekend); // Saturday
        assert!(!today_cell.is_selected);

        // Selected highlight
        let sel_cell = grid.cells.iter().flatten().find(|c| c.is_selected).unwrap();
        assert_eq!(sel_cell.date, selected);

        // Trailing cell (5, 6) is Sunday 2027-01-10
        let last_cell = grid.cell_at(5, 6).unwrap();
        assert_eq!(last_cell.date, d(2027, 1, 10));
        assert!(!last_cell.in_current_month);
        assert!(last_cell.is_weekend);
    }

    #[test]
    fn grid_handles_leap_february_2024_and_boundaries() {
        let feb = generate_month_grid(2024, 2, d(2024, 2, 29), None);
        assert_eq!(feb.in_month_count(), 29);
        assert!(feb.today_cell().is_some());
        assert_eq!(feb.today_cell().unwrap().date, d(2024, 2, 29));

        // 0001-01-01 is Monday (col 0), no underflow
        let min_grid = generate_month_grid(1, 1, d(1, 1, 1), None);
        assert_eq!(min_grid.cell_at(0, 0).unwrap().date, d(1, 1, 1));
        assert_eq!(min_grid.in_month_count(), 31);

        // 9999-12-31 is Friday (col 4), trailing cells after 9999-12-31 are None
        let max_grid = generate_month_grid(9999, 12, d(9999, 12, 31), None);
        assert_eq!(max_grid.in_month_count(), 31);
        assert!(max_grid.cell_at(5, 6).is_none());
    }

    #[test]
    fn calendar_state_navigation_and_selection_rollover() {
        let today = d(2026, 12, 19);
        let mut state = CalendarState::new(today);
        state.go_next_month();
        assert_eq!((state.display_year, state.display_month), (2027, 1));
        state.go_prev_month();
        assert_eq!((state.display_year, state.display_month), (2026, 12));

        // Clicking a trailing January cell rolls the display month to Jan 2027.
        state.select_date(d(2027, 1, 3));
        assert_eq!((state.display_year, state.display_month), (2027, 1));
        assert_eq!(state.selected_date, d(2027, 1, 3));
        assert!(state.grid().today_cell().is_none());

        state.go_today();
        assert_eq!((state.display_year, state.display_month), (2026, 12));
        assert_eq!(state.selected_date, today);
        assert!(state.grid().today_cell().is_some());
    }
}
