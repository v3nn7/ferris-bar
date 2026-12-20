//! Safe, fast Preview Pane content loader.
//!
//! Reads at most `max_bytes` from a file so huge files never stall the UI,
//! classifies UTF-8 text vs binary, counts lines, summarizes directories,
//! and extracts PNG/BMP/JPEG dimensions directly from file headers with
//! zero external crates.

use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

/// Default maximum bytes to read when generating a preview.
pub const DEFAULT_MAX_PREVIEW_BYTES: usize = 64 * 1024;

/// Maximum directory entries scanned when summarizing a folder.
pub const MAX_DIR_ENTRIES: usize = 10_000;

/// Maximum initial allocation hint for the read buffer.
const MAX_INITIAL_BUF_CAP: usize = 1024 * 1024;

/// High-level classification for a loaded preview.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewKind {
    Text,
    Binary,
    ImageInfo,
    DirSummary,
    TooLarge,
    Error,
}

/// Image format and pixel dimensions parsed from a file header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageDims {
    pub format: &'static str,
    pub width: u32,
    pub height: u32,
}

/// Summary statistics for a directory preview.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirStats {
    pub file_count: usize,
    pub dir_count: usize,
    pub other_count: usize,
    pub total_bytes_sampled: u64,
    pub truncated: bool,
}

/// Result returned by [`load_preview`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewData {
    pub kind: PreviewKind,
    pub path: String,
    pub file_size: u64,
    pub bytes_read: usize,
    pub truncated: bool,
    pub text: String,
    pub line_count: usize,
    pub image_dims: Option<ImageDims>,
    pub dir_stats: Option<DirStats>,
    pub error: Option<String>,
}

impl PreviewData {
    fn error(path: &str, msg: String) -> Self {
        Self {
            kind: PreviewKind::Error,
            path: path.to_string(),
            file_size: 0,
            bytes_read: 0,
            truncated: false,
            text: String::new(),
            line_count: 0,
            image_dims: None,
            dir_stats: None,
            error: Some(msg),
        }
    }
}

/// Load a bounded preview for `path`, reading at most `max_bytes` from files.
pub fn load_preview(path: &str, max_bytes: usize) -> PreviewData {
    let p = Path::new(path);
    let meta = match fs::metadata(p) {
        Ok(m) => m,
        Err(e) => return PreviewData::error(path, e.to_string()),
    };

    if meta.is_dir() {
        return load_dir_summary(path, p);
    }

    let file_size = meta.len();

    if max_bytes == 0 {
        if file_size > 0 {
            return PreviewData {
                kind: PreviewKind::TooLarge,
                path: path.to_string(),
                file_size,
                bytes_read: 0,
                truncated: true,
                text: format!("File too large for preview ({})", format_size(file_size)),
                line_count: 0,
                image_dims: None,
                dir_stats: None,
                error: None,
            };
        }
        return PreviewData {
            kind: PreviewKind::Text,
            path: path.to_string(),
            file_size: 0,
            bytes_read: 0,
            truncated: false,
            text: String::new(),
            line_count: 0,
            image_dims: None,
            dir_stats: None,
            error: None,
        };
    }

    let file = match File::open(p) {
        Ok(f) => f,
        Err(e) => return PreviewData::error(path, e.to_string()),
    };

    let cap = (file_size.min(max_bytes as u64) as usize).min(MAX_INITIAL_BUF_CAP);
    let mut buf = Vec::with_capacity(cap);
    if let Err(e) = file.take(max_bytes as u64).read_to_end(&mut buf) {
        return PreviewData::error(path, e.to_string());
    }

    let bytes_read = buf.len();
    let truncated = file_size > bytes_read as u64;

    if let Some(dims) = parse_image_dims(&buf) {
        let text = format!(
            "{} image: {}x{} px ({})",
            dims.format,
            dims.width,
            dims.height,
            format_size(file_size)
        );
        return PreviewData {
            kind: PreviewKind::ImageInfo,
            path: path.to_string(),
            file_size,
            bytes_read,
            truncated,
            text,
            line_count: 0,
            image_dims: Some(dims),
            dir_stats: None,
            error: None,
        };
    }

    if let Some(text) = decode_text_if_valid(&buf, truncated) {
        let line_count = count_lines(&text);
        return PreviewData {
            kind: PreviewKind::Text,
            path: path.to_string(),
            file_size,
            bytes_read,
            truncated,
            text,
            line_count,
            image_dims: None,
            dir_stats: None,
            error: None,
        };
    }

    let suffix = if truncated { " (truncated)" } else { "" };
    PreviewData {
        kind: PreviewKind::Binary,
        path: path.to_string(),
        file_size,
        bytes_read,
        truncated,
        text: format!("Binary file: {}{}", format_size(file_size), suffix),
        line_count: 0,
        image_dims: None,
        dir_stats: None,
        error: None,
    }
}

fn load_dir_summary(path: &str, p: &Path) -> PreviewData {
    let entries = match fs::read_dir(p) {
        Ok(rd) => rd,
        Err(e) => return PreviewData::error(path, e.to_string()),
    };

    let mut file_count = 0usize;
    let mut dir_count = 0usize;
    let mut other_count = 0usize;
    let mut total_bytes_sampled = 0u64;
    let mut truncated = false;
    let mut seen = 0usize;

    for entry_res in entries {
        if seen >= MAX_DIR_ENTRIES {
            truncated = true;
            break;
        }
        seen += 1;
        let Ok(entry) = entry_res else {
            other_count += 1;
            continue;
        };
        match entry.file_type() {
            Ok(ft) if ft.is_dir() => dir_count += 1,
            Ok(ft) if ft.is_file() => {
                file_count += 1;
                if let Ok(m) = entry.metadata() {
                    total_bytes_sampled = total_bytes_sampled.saturating_add(m.len());
                }
            }
            Ok(_) => other_count += 1,
            Err(_) => other_count += 1,
        }
    }

    let suffix = if truncated { "+" } else { "" };
    let text = format!(
        "Folder: {}{} files, {} folders ({} sampled)",
        file_count,
        suffix,
        dir_count,
        format_size(total_bytes_sampled)
    );

    PreviewData {
        kind: PreviewKind::DirSummary,
        path: path.to_string(),
        file_size: total_bytes_sampled,
        bytes_read: 0,
        truncated,
        text,
        line_count: 0,
        image_dims: None,
        dir_stats: Some(DirStats {
            file_count,
            dir_count,
            other_count,
            total_bytes_sampled,
            truncated,
        }),
        error: None,
    }
}

/// Returns `Some(String)` if `bytes` looks like UTF-8 text, or `None` if binary.
///
/// When `truncated` is true, an incomplete multi-byte UTF-8 sequence at the very
/// end of the buffer is trimmed rather than misclassifying the file as binary.
fn decode_text_if_valid(bytes: &[u8], truncated: bool) -> Option<String> {
    if bytes.is_empty() {
        return Some(String::new());
    }
    if bytes.contains(&0) {
        return None;
    }

    let valid_slice = match std::str::from_utf8(bytes) {
        Ok(s) => s,
        Err(e) => {
            if truncated && e.error_len().is_none() {
                std::str::from_utf8(&bytes[..e.valid_up_to()]).ok()?
            } else {
                return None;
            }
        }
    };

    if is_mostly_control_bytes(valid_slice.as_bytes()) {
        return None;
    }

    Some(valid_slice.to_string())
}

fn is_mostly_control_bytes(bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return false;
    }
    let control_count = bytes
        .iter()
        .filter(|&&b| b < 0x20 && b != b'\n' && b != b'\r' && b != b'\t')
        .count();
    // Treat as binary if more than 10% of bytes are non-whitespace control chars.
    control_count.saturating_mul(10) > bytes.len()
}

/// Count logical lines in `text` using standard `\n` / `\r\n` splitting.
pub fn count_lines(text: &str) -> usize {
    if text.is_empty() {
        0
    } else {
        text.lines().count()
    }
}

/// Format a byte count into a short human-readable string.
pub fn format_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = 1024 * KB;
    const GB: u64 = 1024 * MB;

    if bytes < KB {
        format!("{} B", bytes)
    } else if bytes < MB {
        format!("{:.1} KB", bytes as f64 / KB as f64)
    } else if bytes < GB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else {
        format!("{:.2} GB", bytes as f64 / GB as f64)
    }
}

/// Extract image dimensions from raw PNG, BMP, or JPEG header bytes.
pub fn parse_image_dims(bytes: &[u8]) -> Option<ImageDims> {
    parse_png_dims(bytes)
        .or_else(|| parse_bmp_dims(bytes))
        .or_else(|| parse_jpeg_dims(bytes))
}

fn parse_png_dims(bytes: &[u8]) -> Option<ImageDims> {
    const PNG_SIG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    if bytes.len() < 24 || bytes[..8] != PNG_SIG {
        return None;
    }
    let chunk_len = u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    if chunk_len < 13 || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    if width == 0 || height == 0 {
        return None;
    }
    Some(ImageDims {
        format: "PNG",
        width,
        height,
    })
}

fn parse_bmp_dims(bytes: &[u8]) -> Option<ImageDims> {
    if bytes.len() < 22 || bytes[0] != b'B' || bytes[1] != b'M' {
        return None;
    }
    let dib_size = u32::from_le_bytes([bytes[14], bytes[15], bytes[16], bytes[17]]);
    if dib_size == 12 {
        // BITMAPCOREHEADER (OS/2 1.x)
        let width = u16::from_le_bytes([bytes[18], bytes[19]]) as u32;
        let height = u16::from_le_bytes([bytes[20], bytes[21]]) as u32;
        if width == 0 || height == 0 {
            return None;
        }
        return Some(ImageDims {
            format: "BMP",
            width,
            height,
        });
    }
    if dib_size >= 40 && bytes.len() >= 26 {
        // BITMAPINFOHEADER and later (V4, V5, etc.)
        let raw_w = i32::from_le_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]);
        let raw_h = i32::from_le_bytes([bytes[22], bytes[23], bytes[24], bytes[25]]);
        if raw_w <= 0 || raw_h == 0 {
            return None;
        }
        let width = raw_w as u32;
        let height = raw_h.unsigned_abs();
        return Some(ImageDims {
            format: "BMP",
            width,
            height,
        });
    }
    None
}

fn parse_jpeg_dims(bytes: &[u8]) -> Option<ImageDims> {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return None;
    }
    let mut i = 2usize;
    while i < bytes.len() {
        // Skip any fill 0xFF bytes before marker code.
        if bytes[i] != 0xFF {
            return None;
        }
        while i < bytes.len() && bytes[i] == 0xFF {
            i += 1;
        }
        if i >= bytes.len() {
            return None;
        }
        let marker = bytes[i];
        i += 1;

        match marker {
            // Standalone markers without a length field.
            0x00 | 0x01 | 0xD0..=0xD8 => continue,
            // EOI or SOS (image scan data follows; dimensions should have appeared earlier).
            0xD9 | 0xDA => return None,
            _ => {}
        }

        if i + 2 > bytes.len() {
            return None;
        }
        let seg_len = u16::from_be_bytes([bytes[i], bytes[i + 1]]) as usize;
        if seg_len < 2 || i + seg_len > bytes.len() {
            return None;
        }

        // Start Of Frame markers (baseline, progressive, etc.).
        if matches!(
            marker,
            0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF
        ) {
            if seg_len < 7 || i + 7 > bytes.len() {
                return None;
            }
            let height = u16::from_be_bytes([bytes[i + 3], bytes[i + 4]]) as u32;
            let width = u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]) as u32;
            if width == 0 || height == 0 {
                return None;
            }
            return Some(ImageDims {
                format: "JPEG",
                width,
                height,
            });
        }

        i += seg_len;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            let id = COUNTER.fetch_add(1, Ordering::Relaxed);
            let ts = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let dir = std::env::temp_dir().join(format!(
                "ferris_preview_test_{}_{}_{}",
                label, ts, id
            ));
            fs::create_dir_all(&dir).expect("create temp dir");
            Self(dir)
        }

        fn write_file(&self, name: &str, data: &[u8]) -> PathBuf {
            let path = self.0.join(name);
            fs::write(&path, data).expect("write temp file");
            path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn make_png_header(width: u32, height: u32) -> Vec<u8> {
        let mut v = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        v.extend_from_slice(&13u32.to_be_bytes());
        v.extend_from_slice(b"IHDR");
        v.extend_from_slice(&width.to_be_bytes());
        v.extend_from_slice(&height.to_be_bytes());
        v.extend_from_slice(&[8, 6, 0, 0, 0]);
        v
    }

    fn make_bmp_v3(width: i32, height: i32) -> Vec<u8> {
        let mut v = vec![b'B', b'M'];
        v.extend_from_slice(&54u32.to_le_bytes()); // total size
        v.extend_from_slice(&0u32.to_le_bytes()); // reserved
        v.extend_from_slice(&54u32.to_le_bytes()); // pixel offset
        v.extend_from_slice(&40u32.to_le_bytes()); // BITMAPINFOHEADER
        v.extend_from_slice(&width.to_le_bytes());
        v.extend_from_slice(&height.to_le_bytes());
        v.resize(54, 0);
        v
    }

    fn make_bmp_core(width: u16, height: u16) -> Vec<u8> {
        let mut v = vec![b'B', b'M'];
        v.extend_from_slice(&26u32.to_le_bytes());
        v.extend_from_slice(&0u32.to_le_bytes());
        v.extend_from_slice(&26u32.to_le_bytes());
        v.extend_from_slice(&12u32.to_le_bytes()); // BITMAPCOREHEADER
        v.extend_from_slice(&width.to_le_bytes());
        v.extend_from_slice(&height.to_le_bytes());
        v.resize(26, 0);
        v
    }

    fn make_jpeg(marker: u8, width: u16, height: u16) -> Vec<u8> {
        let mut v = vec![0xFF, 0xD8]; // SOI
        // APP0 segment (length 16)
        v.extend_from_slice(&[0xFF, 0xE0, 0x00, 0x10]);
        v.extend_from_slice(&[0u8; 14]);
        // SOF segment (length 11 = 2 + 1 + 2 + 2 + 1 + 3)
        v.extend_from_slice(&[0xFF, marker, 0x00, 0x0B, 8]);
        v.extend_from_slice(&height.to_be_bytes());
        v.extend_from_slice(&width.to_be_bytes());
        v.extend_from_slice(&[1, 1, 0x11, 0]);
        v.extend_from_slice(&[0xFF, 0xD9]); // EOI
        v
    }

    #[test]
    fn missing_file_returns_error() {
        let p = load_preview("Z:\\definitely_missing_ferris_preview_file_12345.txt", 1024);
        assert_eq!(p.kind, PreviewKind::Error);
        assert!(p.error.is_some());
    }

    #[test]
    fn empty_file_is_text_zero_lines() {
        let td = TempDir::new("empty");
        let path = td.write_file("empty.txt", b"");
        let p = load_preview(path.to_str().unwrap(), 1024);
        assert_eq!(p.kind, PreviewKind::Text);
        assert_eq!(p.line_count, 0);
        assert_eq!(p.bytes_read, 0);
        assert!(!p.truncated);
    }

    #[test]
    fn utf8_text_counts_lines() {
        let td = TempDir::new("text");
        let path = td.write_file("notes.txt", "line 1\nline 2\r\nline 3\n".as_bytes());
        let p = load_preview(path.to_str().unwrap(), 1024);
        assert_eq!(p.kind, PreviewKind::Text);
        assert_eq!(p.line_count, 3);
        assert!(!p.truncated);
        assert!(p.text.contains("line 2"));
    }

    #[test]
    fn respects_max_bytes_and_handles_split_utf8() {
        let td = TempDir::new("trunc");
        // "abc" (3 bytes) + 'é' (2 bytes: 0xC3, 0xA9) + "def"
        let path = td.write_file("utf8.txt", "abcédef".as_bytes());
        let p = load_preview(path.to_str().unwrap(), 4);
        assert_eq!(p.kind, PreviewKind::Text);
        assert!(p.truncated);
        assert_eq!(p.bytes_read, 4);
        assert_eq!(p.text, "abc");
        assert_eq!(p.line_count, 1);
    }

    #[test]
    fn zero_max_bytes_on_nonempty_is_too_large() {
        let td = TempDir::new("toolarge");
        let path = td.write_file("big.txt", b"hello world");
        let p = load_preview(path.to_str().unwrap(), 0);
        assert_eq!(p.kind, PreviewKind::TooLarge);
        assert!(p.truncated);
        assert_eq!(p.bytes_read, 0);
        assert_eq!(p.file_size, 11);
    }

    #[test]
    fn detects_binary_null_and_invalid_utf8() {
        let td = TempDir::new("bin");
        let null_path = td.write_file("null.bin", b"abc\0def");
        let p1 = load_preview(null_path.to_str().unwrap(), 1024);
        assert_eq!(p1.kind, PreviewKind::Binary);

        let bad_utf8 = td.write_file("bad.bin", &[0x80, 0xFF, 0xFE, 0x81]);
        let p2 = load_preview(bad_utf8.to_str().unwrap(), 1024);
        assert_eq!(p2.kind, PreviewKind::Binary);
    }

    #[test]
    fn detects_binary_control_bytes() {
        let td = TempDir::new("ctrl");
        let mut data = vec![0x01u8; 20];
        data.extend_from_slice(b"hello");
        let path = td.write_file("ctrl.bin", &data);
        let p = load_preview(path.to_str().unwrap(), 1024);
        assert_eq!(p.kind, PreviewKind::Binary);
    }

    #[test]
    fn parses_png_dims() {
        let td = TempDir::new("png");
        let path = td.write_file("img.png", &make_png_header(1920, 1080));
        let p = load_preview(path.to_str().unwrap(), 64);
        assert_eq!(p.kind, PreviewKind::ImageInfo);
        assert_eq!(
            p.image_dims,
            Some(ImageDims {
                format: "PNG",
                width: 1920,
                height: 1080
            })
        );
    }

    #[test]
    fn parses_bmp_v3_and_core_dims() {
        let td = TempDir::new("bmp");
        let p_v3 = td.write_file("topdown.bmp", &make_bmp_v3(640, -480));
        let r1 = load_preview(p_v3.to_str().unwrap(), 64);
        assert_eq!(r1.kind, PreviewKind::ImageInfo);
        assert_eq!(
            r1.image_dims,
            Some(ImageDims {
                format: "BMP",
                width: 640,
                height: 480
            })
        );

        let p_core = td.write_file("core.bmp", &make_bmp_core(320, 200));
        let r2 = load_preview(p_core.to_str().unwrap(), 64);
        assert_eq!(r2.kind, PreviewKind::ImageInfo);
        assert_eq!(
            r2.image_dims,
            Some(ImageDims {
                format: "BMP",
                width: 320,
                height: 200
            })
        );
    }

    #[test]
    fn parses_jpeg_sof0_and_sof2_dims() {
        let td = TempDir::new("jpg");
        let p0 = td.write_file("base.jpg", &make_jpeg(0xC0, 800, 600));
        let r0 = load_preview(p0.to_str().unwrap(), 128);
        assert_eq!(r0.kind, PreviewKind::ImageInfo);
        assert_eq!(
            r0.image_dims,
            Some(ImageDims {
                format: "JPEG",
                width: 800,
                height: 600
            })
        );

        let p2 = td.write_file("prog.jpg", &make_jpeg(0xC2, 1024, 768));
        let r2 = load_preview(p2.to_str().unwrap(), 128);
        assert_eq!(r2.kind, PreviewKind::ImageInfo);
        assert_eq!(
            r2.image_dims,
            Some(ImageDims {
                format: "JPEG",
                width: 1024,
                height: 768
            })
        );
    }

    #[test]
    fn malformed_image_headers_do_not_panic() {
        assert_eq!(parse_image_dims(&[]), None);
        assert_eq!(parse_image_dims(&[0x89, b'P', b'N', b'G']), None);
        assert_eq!(parse_image_dims(&[b'B', b'M', 0, 0]), None);
        assert_eq!(parse_image_dims(&[0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x01]), None);
        assert_eq!(parse_image_dims(&[0xFF, 0xD8, 0xFF, 0xD9]), None);
    }

    #[test]
    fn summarizes_directory() {
        let td = TempDir::new("dir");
        td.write_file("a.txt", b"hello");
        td.write_file("b.txt", b"world!");
        fs::create_dir(td.0.join("sub")).expect("create subdir");

        let p = load_preview(td.0.to_str().unwrap(), 1024);
        assert_eq!(p.kind, PreviewKind::DirSummary);
        let stats = p.dir_stats.expect("dir stats");
        assert_eq!(stats.file_count, 2);
        assert_eq!(stats.dir_count, 1);
        assert_eq!(stats.total_bytes_sampled, 11);
        assert!(!stats.truncated);
    }
}
