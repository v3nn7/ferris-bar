//! Global hotkey chord parser and in-memory registry.
//!
//! Pure-Rust port of `FerrisHotkeys.cs` chord parsing, Win32 modifier
//! bitmasks, default bindings, and conflict-checked registration table.
//! Zero external crates (`std` only, edition 2021).

use std::collections::{BTreeMap, HashMap};
use std::error::Error;
use std::fmt;
use std::str::FromStr;

/// Win32 message sent when a registered global hotkey is pressed.
pub const WM_HOTKEY: u32 = 0x0312;

/// Win32 modifier flag for Alt.
pub const MOD_ALT: u32 = 0x0001;
/// Win32 modifier flag for Ctrl.
pub const MOD_CONTROL: u32 = 0x0002;
/// Win32 modifier flag for Shift.
pub const MOD_SHIFT: u32 = 0x0004;
/// Win32 modifier flag for the Windows / Super key.
pub const MOD_WIN: u32 = 0x0008;
/// Win32 modifier flag suppressing auto-repeat `WM_HOTKEY` messages.
pub const MOD_NOREPEAT: u32 = 0x4000;

/// Bitmask covering the four chord modifiers (excluding `MOD_NOREPEAT`).
pub const MOD_MASK: u32 = MOD_ALT | MOD_CONTROL | MOD_SHIFT | MOD_WIN;

/// Win32 error code returned when a hotkey chord is already registered.
pub const ERROR_HOTKEY_ALREADY_REGISTERED: u32 = 1409;

/// Base identifier assigned to FerrisBar global hotkeys (`0x4650`).
pub const BASE_HOTKEY_ID: i32 = 0x4650;

/// Default FerrisBar bindings matching `FerrisHotkeys.cs` and `hotkeys.ini`.
pub const DEFAULT_BINDINGS: &[(&str, &str)] = &[
    ("launcher", "Alt+Space"),
    ("clipboard", "Ctrl+Shift+V"),
    ("switcher", "Ctrl+Shift+Tab"),
    ("sysmon", "Ctrl+Shift+M"),
    ("widgets", "Ctrl+Shift+W"),
    ("calendar", "Ctrl+Shift+C"),
    ("quicksettings", "Ctrl+Shift+Q"),
];

/// Error returned when parsing a hotkey chord specification fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotkeyParseError {
    /// Input string was empty or contained only whitespace / `+` separators.
    Empty,
    /// Specification contained modifiers (or no key token) without a virtual key.
    MissingKey,
    /// Specification contained more than one non-modifier key token.
    MultipleKeys,
    /// Token was not a recognized modifier, key name, ASCII alphanumeric, function key, or hex VK.
    UnknownToken(String),
}

impl fmt::Display for HotkeyParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("hotkey specification is empty"),
            Self::MissingKey => f.write_str("hotkey specification is missing a key"),
            Self::MultipleKeys => f.write_str("hotkey specification has multiple keys"),
            Self::UnknownToken(tok) => write!(f, "unknown hotkey token '{tok}'"),
        }
    }
}

impl Error for HotkeyParseError {}

/// A parsed Win32 hotkey chord consisting of modifier flags and a virtual-key code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HotkeyChord {
    /// Bitwise combination of `MOD_ALT`, `MOD_CONTROL`, `MOD_SHIFT`, `MOD_WIN`,
    /// and optionally `MOD_NOREPEAT`.
    pub modifiers: u32,
    /// Win32 virtual-key code (nonzero for valid parsed chords).
    pub virtual_key: u32,
}

impl HotkeyChord {
    /// Creates a new chord from raw Win32 modifier flags and a virtual-key code.
    #[inline]
    pub const fn new(modifiers: u32, virtual_key: u32) -> Self {
        Self {
            modifiers,
            virtual_key,
        }
    }

    /// Parses a chord specification such as `"Ctrl+Shift+Esc"` or `"Alt+Space"`.
    #[inline]
    pub fn parse(spec: &str) -> Result<Self, HotkeyParseError> {
        parse_hotkey(spec)
    }

    /// Returns a copy of this chord with `MOD_NOREPEAT` cleared so conflict
    /// comparisons ignore the repeat-suppression flag.
    #[inline]
    pub const fn normalized(self) -> Self {
        Self {
            modifiers: self.modifiers & !MOD_NOREPEAT,
            virtual_key: self.virtual_key,
        }
    }

    /// Returns a copy of this chord with `MOD_NOREPEAT` set.
    #[inline]
    pub const fn with_norepeat(self) -> Self {
        Self {
            modifiers: self.modifiers | MOD_NOREPEAT,
            virtual_key: self.virtual_key,
        }
    }

    /// Returns the modifier bitmask passed to Win32 `RegisterHotKey`
    /// (`modifiers | MOD_NOREPEAT`).
    #[inline]
    pub const fn register_modifiers(self) -> u32 {
        self.modifiers | MOD_NOREPEAT
    }

    /// Returns `true` if `MOD_CONTROL` is set.
    #[inline]
    pub const fn has_ctrl(self) -> bool {
        (self.modifiers & MOD_CONTROL) != 0
    }

    /// Returns `true` if `MOD_ALT` is set.
    #[inline]
    pub const fn has_alt(self) -> bool {
        (self.modifiers & MOD_ALT) != 0
    }

    /// Returns `true` if `MOD_SHIFT` is set.
    #[inline]
    pub const fn has_shift(self) -> bool {
        (self.modifiers & MOD_SHIFT) != 0
    }

    /// Returns `true` if `MOD_WIN` is set.
    #[inline]
    pub const fn has_win(self) -> bool {
        (self.modifiers & MOD_WIN) != 0
    }

    /// Returns `true` if `MOD_NOREPEAT` is set.
    #[inline]
    pub const fn has_norepeat(self) -> bool {
        (self.modifiers & MOD_NOREPEAT) != 0
    }
}

impl FromStr for HotkeyChord {
    type Err = HotkeyParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        parse_hotkey(s)
    }
}

impl fmt::Display for HotkeyChord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.has_ctrl() {
            f.write_str("Ctrl+")?;
        }
        if self.has_alt() {
            f.write_str("Alt+")?;
        }
        if self.has_shift() {
            f.write_str("Shift+")?;
        }
        if self.has_win() {
            f.write_str("Win+")?;
        }
        format_virtual_key(self.virtual_key, f)
    }
}

/// Parses a hotkey chord string (case-insensitive, `+`-separated) into a [`HotkeyChord`].
///
/// Supported modifiers: `Ctrl`/`Control`, `Alt`, `Shift`, `Win`/`Windows`/`Super`.
/// Supported keys: `A`–`Z`, `0`–`9`, `F1`–`F24`, hex literals (`0x..`), and named keys
/// matching `FerrisHotkeys.cs` (`Space`, `Tab`, `Enter`/`Return`, `Esc`/`Escape`,
/// `Backspace`, `Delete`/`Del`, `Insert`/`Ins`, `Home`, `End`, `PageUp`/`PgUp`,
/// `PageDown`/`PgDn`, `Left`, `Up`, `Right`, `Down`, `OemTilde`/`Backtick`).
pub fn parse_hotkey(spec: &str) -> Result<HotkeyChord, HotkeyParseError> {
    if spec.trim().is_empty() {
        return Err(HotkeyParseError::Empty);
    }

    let mut modifiers = 0u32;
    let mut virtual_key = 0u32;
    let mut saw_token = false;

    for raw in spec.split('+') {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        saw_token = true;
        let upper = trimmed.to_ascii_uppercase();
        match upper.as_str() {
            "CTRL" | "CONTROL" => modifiers |= MOD_CONTROL,
            "ALT" => modifiers |= MOD_ALT,
            "SHIFT" => modifiers |= MOD_SHIFT,
            "WIN" | "WINDOWS" | "SUPER" => modifiers |= MOD_WIN,
            _ => {
                let vk = parse_virtual_key(&upper)
                    .filter(|&v| v != 0)
                    .ok_or_else(|| HotkeyParseError::UnknownToken(trimmed.to_string()))?;
                if virtual_key != 0 {
                    return Err(HotkeyParseError::MultipleKeys);
                }
                virtual_key = vk;
            }
        }
    }

    if !saw_token {
        return Err(HotkeyParseError::Empty);
    }
    if virtual_key == 0 {
        return Err(HotkeyParseError::MissingKey);
    }

    Ok(HotkeyChord::new(modifiers, virtual_key))
}

/// Parses an uppercase key token into a Win32 virtual-key code.
///
/// Matches `FerrisHotkeys.ParseVirtualKey`. Returns `None` if unrecognized.
pub fn parse_virtual_key(token: &str) -> Option<u32> {
    let t = token.trim().to_ascii_uppercase();
    if t.is_empty() {
        return None;
    }

    let bytes = t.as_bytes();
    if bytes.len() == 1 && (bytes[0].is_ascii_uppercase() || bytes[0].is_ascii_digit()) {
        return Some(u32::from(bytes[0]));
    }

    if let Some(rest) = t.strip_prefix('F') {
        if rest.len() <= 2 {
            if let Ok(n) = rest.parse::<u32>() {
                if (1..=24).contains(&n) {
                    return Some(0x70 + n - 1);
                }
            }
        }
    }

    if let Some(hex) = t.strip_prefix("0X") {
        if !hex.is_empty() {
            if let Ok(val) = u32::from_str_radix(hex, 16) {
                return Some(val);
            }
        }
        return None;
    }

    let vk = match t.as_str() {
        "SPACE" => 0x20,
        "TAB" => 0x09,
        "ENTER" | "RETURN" => 0x0D,
        "ESC" | "ESCAPE" => 0x1B,
        "BACKSPACE" => 0x08,
        "DELETE" | "DEL" => 0x2E,
        "INSERT" | "INS" => 0x2D,
        "HOME" => 0x24,
        "END" => 0x23,
        "PAGEUP" | "PGUP" => 0x21,
        "PAGEDOWN" | "PGDN" => 0x22,
        "LEFT" => 0x25,
        "UP" => 0x26,
        "RIGHT" => 0x27,
        "DOWN" => 0x28,
        "OEMTILDE" | "BACKTICK" => 0xC0,
        _ => return None,
    };
    Some(vk)
}

fn format_virtual_key(vk: u32, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    if (0x41..=0x5A).contains(&vk) || (0x30..=0x39).contains(&vk) {
        return write!(f, "{}", (vk as u8) as char);
    }
    if (0x70..=0x87).contains(&vk) {
        return write!(f, "F{}", vk - 0x70 + 1);
    }
    let name = match vk {
        0x20 => "Space",
        0x09 => "Tab",
        0x0D => "Enter",
        0x1B => "Esc",
        0x08 => "Backspace",
        0x2E => "Delete",
        0x2D => "Insert",
        0x24 => "Home",
        0x23 => "End",
        0x21 => "PageUp",
        0x22 => "PageDown",
        0x25 => "Left",
        0x26 => "Up",
        0x27 => "Right",
        0x28 => "Down",
        0xC0 => "OemTilde",
        _ => return write!(f, "0x{vk:02X}"),
    };
    f.write_str(name)
}

/// A registered entry in [`HotkeyTable`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotkeyEntry {
    /// Win32 hotkey identifier (`wParam` on `WM_HOTKEY`).
    pub id: i32,
    /// Action name (e.g. `"launcher"`, `"clipboard"`).
    pub name: String,
    /// Normalized chord (`MOD_NOREPEAT` cleared).
    pub chord: HotkeyChord,
    /// Canonical or configured chord specification string.
    pub spec: String,
}

/// Error returned when registering a binding into [`HotkeyTable`] fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegisterError {
    /// The chord has a zero virtual-key code.
    InvalidChord,
    /// The numeric hotkey ID is already in use.
    IdAlreadyRegistered {
        /// Conflicting hotkey ID.
        id: i32,
    },
    /// An entry with the same name (ASCII case-insensitive) is already registered.
    NameAlreadyRegistered {
        /// Conflicting action name.
        name: String,
        /// Existing entry ID.
        existing_id: i32,
    },
    /// Another entry is already bound to the same normalized chord.
    ChordConflict {
        /// Conflicting normalized chord.
        chord: HotkeyChord,
        /// Existing entry ID.
        existing_id: i32,
        /// Existing entry name.
        existing_name: String,
    },
}

impl fmt::Display for RegisterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChord => f.write_str("hotkey chord has virtual_key 0"),
            Self::IdAlreadyRegistered { id } => write!(f, "hotkey id 0x{id:X} already registered"),
            Self::NameAlreadyRegistered { name, existing_id } => {
                write!(f, "hotkey '{name}' already registered as id 0x{existing_id:X}")
            }
            Self::ChordConflict {
                chord,
                existing_id,
                existing_name,
            } => write!(
                f,
                "hotkey chord '{chord}' conflicts with '{existing_name}' (id 0x{existing_id:X})"
            ),
        }
    }
}

impl Error for RegisterError {}

/// In-memory hotkey registry supporting register, unregister, lookup, and
/// chord conflict detection.
#[derive(Debug, Clone)]
pub struct HotkeyTable {
    by_id: BTreeMap<i32, HotkeyEntry>,
    by_chord: HashMap<HotkeyChord, i32>,
    by_name: HashMap<String, i32>,
    next_id: i32,
}

impl Default for HotkeyTable {
    fn default() -> Self {
        Self::new()
    }
}

impl HotkeyTable {
    /// Creates an empty hotkey table with auto-allocation starting at `BASE_HOTKEY_ID + 1`.
    pub fn new() -> Self {
        Self {
            by_id: BTreeMap::new(),
            by_chord: HashMap::new(),
            by_name: HashMap::new(),
            next_id: BASE_HOTKEY_ID + 1,
        }
    }

    /// Creates a table pre-populated with `DEFAULT_BINDINGS` from `FerrisHotkeys.cs`.
    pub fn with_defaults() -> Self {
        let mut table = Self::new();
        for (idx, &(name, spec)) in DEFAULT_BINDINGS.iter().enumerate() {
            let id = BASE_HOTKEY_ID + 1 + idx as i32;
            if let Ok(chord) = parse_hotkey(spec) {
                let _ = table.register_with_spec(id, name, chord, spec);
            }
        }
        table.next_id = BASE_HOTKEY_ID + 1 + DEFAULT_BINDINGS.len() as i32;
        table
    }

    /// Returns the number of registered hotkeys.
    #[inline]
    pub fn len(&self) -> usize {
        self.by_id.len()
    }

    /// Returns `true` if no hotkeys are registered.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }

    /// Allocates the next unused hotkey ID starting from `self.next_id`.
    pub fn alloc_id(&mut self) -> i32 {
        while self.by_id.contains_key(&self.next_id) {
            self.next_id = self.next_id.wrapping_add(1);
        }
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        id
    }

    /// Registers a chord under an explicit `id` and `name`, rejecting duplicate
    /// IDs, duplicate names (ASCII case-insensitive), and conflicting chords
    /// (normalized without `MOD_NOREPEAT`).
    pub fn register(
        &mut self,
        id: i32,
        name: impl Into<String>,
        chord: HotkeyChord,
    ) -> Result<(), RegisterError> {
        let spec = chord.normalized().to_string();
        self.register_with_spec(id, name, chord, spec)
    }

    /// Registers a chord while preserving the original specification string.
    pub fn register_with_spec(
        &mut self,
        id: i32,
        name: impl Into<String>,
        chord: HotkeyChord,
        spec: impl Into<String>,
    ) -> Result<(), RegisterError> {
        let normalized = chord.normalized();
        if normalized.virtual_key == 0 {
            return Err(RegisterError::InvalidChord);
        }
        if self.by_id.contains_key(&id) {
            return Err(RegisterError::IdAlreadyRegistered { id });
        }

        let name = name.into();
        let name_key = name.to_ascii_lowercase();
        if let Some(&existing_id) = self.by_name.get(&name_key) {
            return Err(RegisterError::NameAlreadyRegistered { name, existing_id });
        }

        if let Some(&existing_id) = self.by_chord.get(&normalized) {
            let existing_name = self
                .by_id
                .get(&existing_id)
                .map(|e| e.name.clone())
                .unwrap_or_default();
            return Err(RegisterError::ChordConflict {
                chord: normalized,
                existing_id,
                existing_name,
            });
        }

        let entry = HotkeyEntry {
            id,
            name,
            chord: normalized,
            spec: spec.into(),
        };
        self.by_id.insert(id, entry);
        self.by_chord.insert(normalized, id);
        self.by_name.insert(name_key, id);
        Ok(())
    }

    /// Registers a chord with an automatically allocated ID, returning that ID.
    pub fn register_auto(
        &mut self,
        name: impl Into<String>,
        chord: HotkeyChord,
    ) -> Result<i32, RegisterError> {
        let name = name.into();
        let normalized = chord.normalized();
        if normalized.virtual_key == 0 {
            return Err(RegisterError::InvalidChord);
        }
        let name_key = name.to_ascii_lowercase();
        if let Some(&existing_id) = self.by_name.get(&name_key) {
            return Err(RegisterError::NameAlreadyRegistered { name, existing_id });
        }
        if let Some(&existing_id) = self.by_chord.get(&normalized) {
            let existing_name = self
                .by_id
                .get(&existing_id)
                .map(|e| e.name.clone())
                .unwrap_or_default();
            return Err(RegisterError::ChordConflict {
                chord: normalized,
                existing_id,
                existing_name,
            });
        }
        let id = self.alloc_id();
        self.register(id, name, normalized)?;
        Ok(id)
    }

    /// Unregisters the entry with the given `id`, returning it if present.
    pub fn unregister(&mut self, id: i32) -> Option<HotkeyEntry> {
        let entry = self.by_id.remove(&id)?;
        self.by_chord.remove(&entry.chord);
        self.by_name.remove(&entry.name.to_ascii_lowercase());
        Some(entry)
    }

    /// Unregisters the entry matching `name` (ASCII case-insensitive).
    pub fn unregister_by_name(&mut self, name: &str) -> Option<HotkeyEntry> {
        let id = *self.by_name.get(&name.to_ascii_lowercase())?;
        self.unregister(id)
    }

    /// Unregisters the entry bound to `chord` (ignoring `MOD_NOREPEAT`).
    pub fn unregister_chord(&mut self, chord: HotkeyChord) -> Option<HotkeyEntry> {
        let id = *self.by_chord.get(&chord.normalized())?;
        self.unregister(id)
    }

    /// Looks up a registered entry by Win32 hotkey ID.
    #[inline]
    pub fn lookup(&self, id: i32) -> Option<&HotkeyEntry> {
        self.by_id.get(&id)
    }

    /// Looks up a registered entry by action name (ASCII case-insensitive).
    #[inline]
    pub fn lookup_by_name(&self, name: &str) -> Option<&HotkeyEntry> {
        let id = self.by_name.get(&name.to_ascii_lowercase())?;
        self.by_id.get(id)
    }

    /// Looks up a registered entry by chord (ignoring `MOD_NOREPEAT`).
    #[inline]
    pub fn lookup_by_chord(&self, chord: HotkeyChord) -> Option<&HotkeyEntry> {
        let id = self.by_chord.get(&chord.normalized())?;
        self.by_id.get(id)
    }

    /// Returns the existing entry that conflicts with `chord`, if any.
    #[inline]
    pub fn conflict(&self, chord: HotkeyChord) -> Option<&HotkeyEntry> {
        self.lookup_by_chord(chord)
    }

    /// Returns `true` if `chord` is already registered in this table.
    #[inline]
    pub fn has_conflict(&self, chord: HotkeyChord) -> bool {
        self.by_chord.contains_key(&chord.normalized())
    }

    /// Removes all registered entries.
    pub fn clear(&mut self) {
        self.by_id.clear();
        self.by_chord.clear();
        self.by_name.clear();
    }

    /// Iterates over all registered entries in ascending ID order.
    #[inline]
    pub fn iter(&self) -> impl Iterator<Item = &HotkeyEntry> {
        self.by_id.values()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ctrl_shift_esc() {
        let chord = parse_hotkey("Ctrl+Shift+Esc").unwrap();
        assert_eq!(chord.modifiers, MOD_CONTROL | MOD_SHIFT);
        assert_eq!(chord.virtual_key, 0x1B);
        assert!(chord.has_ctrl());
        assert!(chord.has_shift());
        assert!(!chord.has_alt());
        assert!(!chord.has_win());
        assert_eq!(chord.register_modifiers(), MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT);
        assert_eq!(chord.to_string(), "Ctrl+Shift+Esc");
    }

    #[test]
    fn parses_modifier_aliases_and_whitespace() {
        let c1 = parse_hotkey(" control + alt + windows + space ").unwrap();
        let c2 = parse_hotkey("Ctrl+Alt+Super+SPACE").unwrap();
        let c3: HotkeyChord = "WIN+ALT+CTRL+Space".parse().unwrap();
        assert_eq!(c1, c2);
        assert_eq!(c2, c3);
        assert_eq!(c1.modifiers, MOD_CONTROL | MOD_ALT | MOD_WIN);
        assert_eq!(c1.virtual_key, 0x20);
        assert_eq!(c1.to_string(), "Ctrl+Alt+Win+Space");
    }

    #[test]
    fn parses_alphanumeric_function_hex_and_named_keys() {
        assert_eq!(parse_hotkey("Alt+a").unwrap().virtual_key, b'A' as u32);
        assert_eq!(parse_hotkey("Ctrl+9").unwrap().virtual_key, b'9' as u32);
        assert_eq!(parse_hotkey("F1").unwrap().virtual_key, 0x70);
        assert_eq!(parse_hotkey("Shift+F12").unwrap().virtual_key, 0x7B);
        assert_eq!(parse_hotkey("Ctrl+F24").unwrap().virtual_key, 0x87);
        assert_eq!(parse_hotkey("Ctrl+0x42").unwrap().virtual_key, 0x42);
        assert_eq!(parse_hotkey("Alt+0xAB").unwrap().to_string(), "Alt+0xAB");

        let cases = [
            ("Tab", 0x09),
            ("Enter", 0x0D),
            ("Return", 0x0D),
            ("Escape", 0x1B),
            ("Backspace", 0x08),
            ("Delete", 0x2E),
            ("Del", 0x2E),
            ("Insert", 0x2D),
            ("Ins", 0x2D),
            ("Home", 0x24),
            ("End", 0x23),
            ("PageUp", 0x21),
            ("PgUp", 0x21),
            ("PageDown", 0x22),
            ("PgDn", 0x22),
            ("Left", 0x25),
            ("Up", 0x26),
            ("Right", 0x27),
            ("Down", 0x28),
            ("OemTilde", 0xC0),
            ("Backtick", 0xC0),
        ];
        for (name, vk) in cases {
            assert_eq!(parse_virtual_key(name), Some(vk), "failed for {name}");
        }
    }

    #[test]
    fn rejects_invalid_specs() {
        assert_eq!(parse_hotkey(""), Err(HotkeyParseError::Empty));
        assert_eq!(parse_hotkey("   +  "), Err(HotkeyParseError::Empty));
        assert_eq!(parse_hotkey("Ctrl+Shift"), Err(HotkeyParseError::MissingKey));
        assert_eq!(parse_hotkey("Ctrl+A+B"), Err(HotkeyParseError::MultipleKeys));
        assert_eq!(
            parse_hotkey("Ctrl+UnknownKey"),
            Err(HotkeyParseError::UnknownToken("UnknownKey".into()))
        );
        assert_eq!(
            parse_hotkey("Ctrl+F25"),
            Err(HotkeyParseError::UnknownToken("F25".into()))
        );
        assert_eq!(
            parse_hotkey("Ctrl+F0"),
            Err(HotkeyParseError::UnknownToken("F0".into()))
        );
        assert_eq!(
            parse_hotkey("Ctrl+0x00"),
            Err(HotkeyParseError::UnknownToken("0x00".into()))
        );
        assert_eq!(
            parse_hotkey("none"),
            Err(HotkeyParseError::UnknownToken("none".into()))
        );
    }

    #[test]
    fn table_register_lookup_conflict_and_unregister() {
        let mut table = HotkeyTable::new();
        assert!(table.is_empty());

        let chord = parse_hotkey("Ctrl+Shift+Esc").unwrap();
        let id = BASE_HOTKEY_ID + 1;
        table.register(id, "taskmgr", chord).unwrap();
        assert_eq!(table.len(), 1);
        assert!(!table.is_empty());

        assert_eq!(table.lookup(id).unwrap().name, "taskmgr");
        assert_eq!(table.lookup_by_name("TASKMGR").unwrap().id, id);
        assert_eq!(table.lookup_by_chord(chord.with_norepeat()).unwrap().id, id);
        assert!(table.has_conflict(chord));
        assert!(table.has_conflict(chord.with_norepeat()));
        assert_eq!(table.conflict(chord).unwrap().name, "taskmgr");

        assert_eq!(
            table.register(id, "other", parse_hotkey("Alt+X").unwrap()),
            Err(RegisterError::IdAlreadyRegistered { id })
        );
        assert_eq!(
            table.register(id + 1, "TaskMgr", parse_hotkey("Alt+X").unwrap()),
            Err(RegisterError::NameAlreadyRegistered {
                name: "TaskMgr".into(),
                existing_id: id
            })
        );
        assert_eq!(
            table.register(id + 1, "other", chord.with_norepeat()),
            Err(RegisterError::ChordConflict {
                chord: chord.normalized(),
                existing_id: id,
                existing_name: "taskmgr".into()
            })
        );

        let removed = table.unregister(id).unwrap();
        assert_eq!(removed.name, "taskmgr");
        assert!(table.is_empty());
        assert!(!table.has_conflict(chord));
        assert!(table.lookup(id).is_none());
        assert!(table.lookup_by_name("taskmgr").is_none());
        assert!(table.unregister(id).is_none());
    }

    #[test]
    fn table_defaults_and_auto_alloc() {
        let mut table = HotkeyTable::with_defaults();
        assert_eq!(table.len(), DEFAULT_BINDINGS.len());

        let launcher = table.lookup_by_name("launcher").unwrap();
        assert_eq!(launcher.id, BASE_HOTKEY_ID + 1);
        assert_eq!(launcher.chord, parse_hotkey("Alt+Space").unwrap());

        let switcher = table.lookup_by_name("switcher").unwrap();
        assert_eq!(switcher.id, BASE_HOTKEY_ID + 3);
        assert_eq!(switcher.chord, parse_hotkey("Ctrl+Shift+Tab").unwrap());

        let custom_id = table
            .register_auto("custom", parse_hotkey("Win+E").unwrap())
            .unwrap();
        assert_eq!(custom_id, BASE_HOTKEY_ID + 1 + DEFAULT_BINDINGS.len() as i32);

        let removed = table.unregister_by_name("CUSTOM").unwrap();
        assert_eq!(removed.id, custom_id);

        let esc = parse_hotkey("Ctrl+Shift+Esc").unwrap();
        let esc_id = table.register_auto("esc", esc).unwrap();
        assert_eq!(table.unregister_chord(esc.with_norepeat()).unwrap().id, esc_id);

        table.clear();
        assert!(table.is_empty());
    }

    #[test]
    fn roundtrips_display_and_parse() {
        for &(_, spec) in DEFAULT_BINDINGS {
            let chord = parse_hotkey(spec).unwrap();
            let formatted = chord.to_string();
            assert_eq!(parse_hotkey(&formatted).unwrap(), chord);
        }
    }

    #[test]
    fn rejects_invalid_zero_vk_chord_registration() {
        let mut table = HotkeyTable::new();
        assert_eq!(
            table.register(1, "bad", HotkeyChord::new(MOD_CONTROL, 0)),
            Err(RegisterError::InvalidChord)
        );
        assert_eq!(
            table.register_auto("bad", HotkeyChord::new(MOD_ALT, 0)),
            Err(RegisterError::InvalidChord)
        );
    }

    #[test]
    fn iter_yields_entries_in_ascending_id_order() {
        let mut table = HotkeyTable::new();
        table
            .register(30, "c", parse_hotkey("Alt+C").unwrap())
            .unwrap();
        table
            .register(10, "a", parse_hotkey("Alt+A").unwrap())
            .unwrap();
        table
            .register(20, "b", parse_hotkey("Alt+B").unwrap())
            .unwrap();
        let ids: Vec<i32> = table.iter().map(|e| e.id).collect();
        assert_eq!(ids, vec![10, 20, 30]);
    }
}
