//! Pure clipboard state and Windows `CF_HDROP` (`DROPFILES`) UTF-16LE codec.
//!
//! Std-only, edition 2021. No Win32 FFI calls are performed here; this module
//! manages in-memory copy/cut state and encodes/decodes the 20-byte `DROPFILES`
//! header followed by a double-NUL-terminated UTF-16LE path list.

use std::path::PathBuf;

/// Size in bytes of the Win32 `DROPFILES` header.
pub const DROPFILES_HEADER_LEN: usize = 20;

/// Clipboard transfer mode for staged file paths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipMode {
    Copy,
    Cut,
}

/// In-memory file clipboard holding staged paths and their copy/cut mode.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileClipboard {
    paths: Vec<PathBuf>,
    mode: Option<ClipMode>,
}

impl FileClipboard {
    /// Creates an empty clipboard.
    pub fn new() -> Self {
        Self::default()
    }

    /// Stages `paths` with the given `mode`.
    ///
    /// Staging an empty list clears the clipboard so `is_cut()` never reports
    /// a stale cut operation with no paths.
    pub fn set(&mut self, mode: ClipMode, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            self.clear();
        } else {
            self.paths = paths;
            self.mode = Some(mode);
        }
    }

    /// Clears all staged paths and resets the mode to `None`.
    pub fn clear(&mut self) {
        self.paths.clear();
        self.mode = None;
    }

    /// Returns `true` if the clipboard holds non-empty paths marked as `Cut`.
    pub fn is_cut(&self) -> bool {
        self.mode == Some(ClipMode::Cut) && !self.paths.is_empty()
    }

    /// Returns `true` if the clipboard holds non-empty paths marked as `Copy`.
    pub fn is_copy(&self) -> bool {
        self.mode == Some(ClipMode::Copy) && !self.paths.is_empty()
    }

    /// Returns the active clipboard mode, if non-empty.
    pub fn mode(&self) -> Option<ClipMode> {
        self.mode
    }

    /// Returns the staged paths.
    pub fn paths(&self) -> &[PathBuf] {
        &self.paths
    }

    /// Returns `true` if no paths are staged.
    pub fn is_empty(&self) -> bool {
        self.paths.is_empty()
    }

    /// Returns the number of staged paths.
    pub fn len(&self) -> usize {
        self.paths.len()
    }
}

/// Encodes `paths` as a Windows `DROPFILES` buffer (`CF_HDROP`, `fWide = 1`).
///
/// Format:
/// - Bytes `0..4`: `pFiles: u32 = 20` (little-endian offset to the file list)
/// - Bytes `4..8`: `pt.x: i32 = 0`
/// - Bytes `8..12`: `pt.y: i32 = 0`
/// - Bytes `12..16`: `fNC: i32 = 0`
/// - Bytes `16..20`: `fWide: i32 = 1` (UTF-16LE)
/// - Bytes `20..`: each non-empty path in UTF-16LE terminated by `0x0000`,
///   followed by a final `0x0000` terminator (double-NUL).
///
/// Empty paths are skipped because a bare NUL would prematurely terminate the
/// list. An empty input still produces a valid 24-byte empty `DROPFILES` block.
pub fn encode_hdrop_utf16(paths: &[PathBuf]) -> Vec<u8> {
    let mut out = Vec::with_capacity(DROPFILES_HEADER_LEN + 4);
    out.extend_from_slice(&(DROPFILES_HEADER_LEN as u32).to_le_bytes()); // pFiles
    out.extend_from_slice(&0i32.to_le_bytes()); // pt.x
    out.extend_from_slice(&0i32.to_le_bytes()); // pt.y
    out.extend_from_slice(&0i32.to_le_bytes()); // fNC
    out.extend_from_slice(&1i32.to_le_bytes()); // fWide = TRUE

    let mut wrote_any = false;
    for path in paths {
        let units = os_str_to_utf16(path.as_os_str());
        if units.is_empty() {
            continue;
        }
        for u in units {
            out.extend_from_slice(&u.to_le_bytes());
        }
        out.extend_from_slice(&0u16.to_le_bytes()); // per-path NUL
        wrote_any = true;
    }

    if !wrote_any {
        out.extend_from_slice(&0u16.to_le_bytes()); // empty list first NUL
    }
    out.extend_from_slice(&0u16.to_le_bytes()); // final double-NUL terminator
    out
}

/// Decodes a Windows `DROPFILES` UTF-16LE (`fWide != 0`) buffer into paths.
///
/// Returns `None` if:
/// - the buffer is shorter than 20 bytes,
/// - `fWide` is `0` (ANSI `DROPFILES` is not supported here),
/// - `pFiles` is out of bounds (`< 20` or `> bytes.len()`), or
/// - the payload is truncated before the terminating double-NUL.
pub fn decode_hdrop_utf16(bytes: &[u8]) -> Option<Vec<PathBuf>> {
    if bytes.len() < DROPFILES_HEADER_LEN {
        return None;
    }

    let p_files = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
    let f_wide = u32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    if f_wide == 0 || p_files < DROPFILES_HEADER_LEN || p_files > bytes.len() {
        return None;
    }

    let payload = &bytes[p_files..];
    let mut paths = Vec::new();
    let mut current: Vec<u16> = Vec::new();

    let mut iter = payload.chunks_exact(2);
    for chunk in &mut iter {
        let unit = u16::from_le_bytes([chunk[0], chunk[1]]);
        if unit == 0 {
            if current.is_empty() {
                // Reached list terminator. For an empty list encoded as
                // `[0, 0, 0, 0]`, the first NUL ends the empty list here.
                return Some(paths);
            }
            paths.push(utf16_to_pathbuf(&current));
            current.clear();
        } else {
            current.push(unit);
        }
    }

    // Reached EOF without seeing a terminating NUL for the list.
    None
}

#[cfg(windows)]
fn os_str_to_utf16(s: &std::ffi::OsStr) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    s.encode_wide().collect()
}

#[cfg(not(windows))]
fn os_str_to_utf16(s: &std::ffi::OsStr) -> Vec<u16> {
    s.to_string_lossy().encode_utf16().collect()
}

#[cfg(windows)]
fn utf16_to_pathbuf(units: &[u16]) -> PathBuf {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    PathBuf::from(OsString::from_wide(units))
}

#[cfg(not(windows))]
fn utf16_to_pathbuf(units: &[u16]) -> PathBuf {
    PathBuf::from(String::from_utf16_lossy(units))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipboard_default_is_empty() {
        let clip = FileClipboard::new();
        assert!(clip.is_empty());
        assert_eq!(clip.len(), 0);
        assert!(!clip.is_cut());
        assert!(!clip.is_copy());
        assert_eq!(clip.mode(), None);
        assert!(clip.paths().is_empty());
    }

    #[test]
    fn clipboard_set_copy_and_cut_and_clear() {
        let mut clip = FileClipboard::new();
        let a = PathBuf::from(r"C:\alpha\one.txt");
        let b = PathBuf::from(r"C:\beta\two.rs");

        clip.set(ClipMode::Copy, vec![a.clone(), b.clone()]);
        assert_eq!(clip.mode(), Some(ClipMode::Copy));
        assert!(clip.is_copy());
        assert!(!clip.is_cut());
        assert_eq!(clip.len(), 2);
        assert_eq!(clip.paths(), &[a.clone(), b.clone()]);

        clip.set(ClipMode::Cut, vec![b.clone()]);
        assert_eq!(clip.mode(), Some(ClipMode::Cut));
        assert!(clip.is_cut());
        assert!(!clip.is_copy());
        assert_eq!(clip.len(), 1);
        assert_eq!(clip.paths(), &[b]);

        clip.clear();
        assert!(clip.is_empty());
        assert!(!clip.is_cut());
        assert!(!clip.is_copy());
        assert_eq!(clip.mode(), None);
        assert!(clip.paths().is_empty());
    }

    #[test]
    fn clipboard_set_empty_clears_previous_cut() {
        let mut clip = FileClipboard::new();
        clip.set(ClipMode::Cut, vec![PathBuf::from(r"C:\temp\a.txt")]);
        assert!(clip.is_cut());

        clip.set(ClipMode::Cut, Vec::new());
        assert!(clip.is_empty());
        assert!(!clip.is_cut());
        assert_eq!(clip.mode(), None);
    }

    #[test]
    fn hdrop_header_layout_matches_dropfiles_spec() {
        let buf = encode_hdrop_utf16(&[PathBuf::from("a")]);
        assert_eq!(u32::from_le_bytes(buf[0..4].try_into().unwrap()), 20);
        assert_eq!(i32::from_le_bytes(buf[4..8].try_into().unwrap()), 0);
        assert_eq!(i32::from_le_bytes(buf[8..12].try_into().unwrap()), 0);
        assert_eq!(i32::from_le_bytes(buf[12..16].try_into().unwrap()), 0);
        assert_eq!(i32::from_le_bytes(buf[16..20].try_into().unwrap()), 1);
        // 'a' (2 bytes) + NUL (2 bytes) + final NUL (2 bytes)
        assert_eq!(&buf[20..], &[b'a', 0, 0, 0, 0, 0]);
    }

    #[test]
    fn hdrop_roundtrip_multiple_unicode_paths() {
        let paths = vec![
            PathBuf::from(r"C:\Users\demo\notes.txt"),
            PathBuf::from(r"C:\Projects\ferris_files\src\main.rs"),
            PathBuf::from(r"D:\日本語\café_🦀.md"),
        ];
        let encoded = encode_hdrop_utf16(&paths);
        let decoded = decode_hdrop_utf16(&encoded).expect("valid DROPFILES payload");
        assert_eq!(decoded, paths);
    }

    #[test]
    fn hdrop_empty_roundtrip() {
        let encoded = encode_hdrop_utf16(&[]);
        assert_eq!(encoded.len(), DROPFILES_HEADER_LEN + 4);
        assert_eq!(&encoded[DROPFILES_HEADER_LEN..], &[0, 0, 0, 0]);
        assert_eq!(decode_hdrop_utf16(&encoded), Some(Vec::new()));
    }

    #[test]
    fn hdrop_skips_empty_paths() {
        let paths = vec![
            PathBuf::from(""),
            PathBuf::from(r"C:\keep.txt"),
            PathBuf::from(""),
        ];
        let encoded = encode_hdrop_utf16(&paths);
        assert_eq!(
            decode_hdrop_utf16(&encoded),
            Some(vec![PathBuf::from(r"C:\keep.txt")])
        );
    }

    #[test]
    fn hdrop_decode_supports_custom_pfiles_offset() {
        let mut buf = Vec::new();
        buf.extend_from_slice(&28u32.to_le_bytes()); // pFiles = 28
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&1u32.to_le_bytes()); // fWide = 1
        buf.extend_from_slice(&[0xAA; 8]); // extra header padding
        for u in "hi".encode_utf16() {
            buf.extend_from_slice(&u.to_le_bytes());
        }
        buf.extend_from_slice(&[0, 0, 0, 0]);
        assert_eq!(decode_hdrop_utf16(&buf), Some(vec![PathBuf::from("hi")]));
    }

    #[test]
    fn hdrop_decode_rejects_invalid_buffers() {
        // Too short
        assert_eq!(decode_hdrop_utf16(&[0u8; 19]), None);

        // fWide == 0 (ANSI)
        let mut ansi = encode_hdrop_utf16(&[PathBuf::from("x")]);
        ansi[16..20].copy_from_slice(&0u32.to_le_bytes());
        assert_eq!(decode_hdrop_utf16(&ansi), None);

        // pFiles < 20
        let mut small_offset = encode_hdrop_utf16(&[PathBuf::from("x")]);
        small_offset[0..4].copy_from_slice(&16u32.to_le_bytes());
        assert_eq!(decode_hdrop_utf16(&small_offset), None);

        // pFiles > len
        let mut huge_offset = encode_hdrop_utf16(&[PathBuf::from("x")]);
        huge_offset[0..4].copy_from_slice(&999u32.to_le_bytes());
        assert_eq!(decode_hdrop_utf16(&huge_offset), None);

        // Truncated before double-NUL
        let full = encode_hdrop_utf16(&[PathBuf::from("abc")]);
        assert_eq!(decode_hdrop_utf16(&full[..full.len() - 2]), None);
    }
}
