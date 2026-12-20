//! Pure Rust (std-only) ZIP Central Directory and Local File Header parser.
//!
//! Zero external crates. Supports standard ZIP archives (Central Directory
//! with EOCD lookup and optional archive comment), ZIP64 extended fields and
//! ZIP64 EOCD locator/record, and a Local File Header sequential fallback for
//! truncated/streaming archives that lack a Central Directory.

use std::fmt;

/// Local File Header signature (`PK\x03\x04`).
const SIG_LOCAL_FILE_HEADER: u32 = 0x0403_4b50;
/// Central Directory File Header signature (`PK\x01\x02`).
const SIG_CENTRAL_DIR_HEADER: u32 = 0x0201_4b50;
/// End of Central Directory (EOCD) signature (`PK\x05\x06`).
const SIG_EOCD: u32 = 0x0605_4b50;
/// ZIP64 End of Central Directory record signature (`PK\x06\x06`).
const SIG_ZIP64_EOCD: u32 = 0x0606_4b50;
/// ZIP64 End of Central Directory locator signature (`PK\x06\x07`).
const SIG_ZIP64_EOCD_LOCATOR: u32 = 0x0706_4b50;

/// Fixed byte lengths of ZIP headers.
const LOCAL_HEADER_FIXED_LEN: usize = 30;
const CENTRAL_DIR_FIXED_LEN: usize = 46;
const EOCD_FIXED_LEN: usize = 22;
const ZIP64_EOCD_LOCATOR_LEN: usize = 20;
const ZIP64_EOCD_FIXED_LEN: usize = 56;
const MAX_EOCD_COMMENT_LEN: usize = u16::MAX as usize;

/// Extra field header ID for ZIP64 extended information.
const EXTRA_ZIP64_ID: u16 = 0x0001;

/// Metadata for a single entry inside a ZIP archive.
#[derive(Debug, Clone, PartialEq)]
pub struct ZipEntry {
    /// Entry path/name inside the archive (decoded as UTF-8 lossy if needed).
    pub name: String,
    /// Uncompressed size in bytes.
    pub uncompressed_size: u64,
    /// Compressed size in bytes.
    pub compressed_size: u64,
    /// Compression ratio as savings fraction: `1.0 - (compressed / uncompressed)`.
    /// Returns `0.0` when `uncompressed_size == 0`.
    pub ratio: f64,
    /// `true` if the entry represents a directory.
    pub is_dir: bool,
    /// Raw ZIP compression method (0 = Store, 8 = Deflate, etc.).
    pub compression_method: u16,
    /// CRC-32 checksum recorded in the header.
    pub crc32: u32,
    /// MS-DOS last modification time field.
    pub last_mod_time: u16,
    /// MS-DOS last modification date field.
    pub last_mod_date: u16,
    /// Byte offset of the corresponding Local File Header in the archive.
    pub local_header_offset: u64,
}

/// Errors returned while parsing a ZIP archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ZipError {
    /// Input byte slice is empty.
    EmptyInput,
    /// Input is too short to contain any valid ZIP header.
    TooShort,
    /// Expected more bytes than available at `offset`.
    Truncated {
        context: &'static str,
        offset: usize,
        needed: usize,
        available: usize,
    },
    /// Header signature did not match the expected magic bytes.
    BadSignature {
        expected: u32,
        found: u32,
        offset: usize,
    },
    /// Structural or consistency error in archive metadata.
    InvalidFormat(&'static str),
    /// Arithmetic overflow while computing offsets or lengths.
    Overflow(&'static str),
}

impl fmt::Display for ZipError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ZipError::EmptyInput => write!(f, "ZIP input is empty"),
            ZipError::TooShort => write!(f, "ZIP input is too short to contain a valid header"),
            ZipError::Truncated {
                context,
                offset,
                needed,
                available,
            } => write!(
                f,
                "truncated ZIP {context} at offset {offset}: needed {needed} bytes, found {available}"
            ),
            ZipError::BadSignature {
                expected,
                found,
                offset,
            } => write!(
                f,
                "bad ZIP signature at offset {offset}: expected 0x{expected:08x}, found 0x{found:08x}"
            ),
            ZipError::InvalidFormat(msg) => write!(f, "invalid ZIP format: {msg}"),
            ZipError::Overflow(msg) => write!(f, "arithmetic overflow in ZIP metadata: {msg}"),
        }
    }
}

impl std::error::Error for ZipError {}

/// Compute compression savings ratio `1.0 - (compressed / uncompressed)`.
/// Returns `0.0` when `uncompressed == 0`.
pub fn compression_ratio(uncompressed: u64, compressed: u64) -> f64 {
    if uncompressed == 0 {
        0.0
    } else {
        1.0 - (compressed as f64 / uncompressed as f64)
    }
}

/// List all entries in a ZIP archive from raw bytes.
///
/// Prefers parsing the Central Directory (via EOCD, including ZIP64 support).
/// If no valid EOCD record is found, falls back to sequential Local File Header
/// scanning so truncated/streaming archives can still be inspected.
pub fn list_zip_entries(bytes: &[u8]) -> Result<Vec<ZipEntry>, ZipError> {
    if bytes.is_empty() {
        return Err(ZipError::EmptyInput);
    }
    if bytes.len() < EOCD_FIXED_LEN {
        // Might still be a tiny header-only stream? No, local header fixed len is 30.
        return Err(ZipError::TooShort);
    }

    match parse_central_directory(bytes) {
        Ok(entries) => Ok(entries),
        Err(cd_err) => {
            if let Ok(entries) = parse_local_headers(bytes) {
                if !entries.is_empty() {
                    return Ok(entries);
                }
            }
            Err(cd_err)
        }
    }
}

/// Parse entries strictly from the ZIP Central Directory (with ZIP64 support).
pub fn parse_central_directory(bytes: &[u8]) -> Result<Vec<ZipEntry>, ZipError> {
    if bytes.is_empty() {
        return Err(ZipError::EmptyInput);
    }
    if bytes.len() < EOCD_FIXED_LEN {
        return Err(ZipError::TooShort);
    }

    let eocd_pos = find_eocd(bytes)?;
    let mut total_entries = read_u16_le(bytes, eocd_pos + 10)? as u64;
    let mut cd_size = read_u32_le(bytes, eocd_pos + 12)? as u64;
    let mut cd_offset = read_u32_le(bytes, eocd_pos + 16)? as u64;

    // Check for ZIP64 EOCD Locator immediately preceding the classic EOCD.
    let needs_zip64 = total_entries == u16::MAX as u64
        || cd_size == u32::MAX as u64
        || cd_offset == u32::MAX as u64;

    if needs_zip64 {
        if eocd_pos >= ZIP64_EOCD_LOCATOR_LEN {
            let loc_pos = eocd_pos - ZIP64_EOCD_LOCATOR_LEN;
            if read_u32_le(bytes, loc_pos)? == SIG_ZIP64_EOCD_LOCATOR {
                let z64_offset = usize::try_from(read_u64_le(bytes, loc_pos + 8)?)
                    .map_err(|_| ZipError::Overflow("zip64 eocd offset"))?;
                ensure_slice(bytes, z64_offset, ZIP64_EOCD_FIXED_LEN, "zip64 EOCD")?;
                let sig = read_u32_le(bytes, z64_offset)?;
                if sig != SIG_ZIP64_EOCD {
                    return Err(ZipError::BadSignature {
                        expected: SIG_ZIP64_EOCD,
                        found: sig,
                        offset: z64_offset,
                    });
                }
                total_entries = read_u64_le(bytes, z64_offset + 32)?;
                cd_size = read_u64_le(bytes, z64_offset + 40)?;
                cd_offset = read_u64_le(bytes, z64_offset + 48)?;
            }
        }
    }

    let mut pos =
        usize::try_from(cd_offset).map_err(|_| ZipError::Overflow("central directory offset"))?;
    let cd_size_usize =
        usize::try_from(cd_size).map_err(|_| ZipError::Overflow("central directory size"))?;
    let cd_end = pos
        .checked_add(cd_size_usize)
        .ok_or(ZipError::Overflow("central directory end"))?;
    if cd_end > bytes.len() {
        return Err(ZipError::Truncated {
            context: "central directory",
            offset: pos,
            needed: cd_size_usize,
            available: bytes.len().saturating_sub(pos),
        });
    }

    let cap = usize::try_from(total_entries).unwrap_or(0).min(1_048_576);
    let mut entries = Vec::with_capacity(cap);

    for _ in 0..total_entries {
        if pos >= cd_end {
            return Err(ZipError::InvalidFormat(
                "central directory ended before declared entry count",
            ));
        }
        ensure_slice(bytes, pos, CENTRAL_DIR_FIXED_LEN, "central dir header")?;
        let sig = read_u32_le(bytes, pos)?;
        if sig != SIG_CENTRAL_DIR_HEADER {
            return Err(ZipError::BadSignature {
                expected: SIG_CENTRAL_DIR_HEADER,
                found: sig,
                offset: pos,
            });
        }

        let compression_method = read_u16_le(bytes, pos + 10)?;
        let last_mod_time = read_u16_le(bytes, pos + 12)?;
        let last_mod_date = read_u16_le(bytes, pos + 14)?;
        let crc32 = read_u32_le(bytes, pos + 16)?;
        let mut compressed_size = read_u32_le(bytes, pos + 20)? as u64;
        let mut uncompressed_size = read_u32_le(bytes, pos + 24)? as u64;
        let name_len = read_u16_le(bytes, pos + 28)? as usize;
        let extra_len = read_u16_le(bytes, pos + 30)? as usize;
        let comment_len = read_u16_le(bytes, pos + 32)? as usize;
        let external_attrs = read_u32_le(bytes, pos + 38)?;
        let mut local_header_offset = read_u32_le(bytes, pos + 42)? as u64;

        let name_start = pos
            .checked_add(CENTRAL_DIR_FIXED_LEN)
            .ok_or(ZipError::Overflow("cd name start"))?;
        let extra_start = name_start
            .checked_add(name_len)
            .ok_or(ZipError::Overflow("cd extra start"))?;
        let comment_start = extra_start
            .checked_add(extra_len)
            .ok_or(ZipError::Overflow("cd comment start"))?;
        let next_pos = comment_start
            .checked_add(comment_len)
            .ok_or(ZipError::Overflow("cd next header"))?;

        if next_pos > cd_end {
            return Err(ZipError::Truncated {
                context: "central dir entry",
                offset: pos,
                needed: next_pos - pos,
                available: cd_end.saturating_sub(pos),
            });
        }

        let name = String::from_utf8_lossy(&bytes[name_start..extra_start]).into_owned();
        let extra = &bytes[extra_start..comment_start];

        if compressed_size == u32::MAX as u64
            || uncompressed_size == u32::MAX as u64
            || local_header_offset == u32::MAX as u64
        {
            apply_zip64_extra(
                extra,
                &mut uncompressed_size,
                &mut compressed_size,
                &mut local_header_offset,
            )?;
        }

        let is_dir = is_directory_entry(&name, external_attrs);
        let ratio = compression_ratio(uncompressed_size, compressed_size);

        entries.push(ZipEntry {
            name,
            uncompressed_size,
            compressed_size,
            ratio,
            is_dir,
            compression_method,
            crc32,
            last_mod_time,
            last_mod_date,
            local_header_offset,
        });

        pos = next_pos;
    }

    Ok(entries)
}

/// Parse entries sequentially from Local File Headers starting at offset 0.
///
/// Useful as a fallback for streaming or truncated ZIP archives without an EOCD.
pub fn parse_local_headers(bytes: &[u8]) -> Result<Vec<ZipEntry>, ZipError> {
    if bytes.is_empty() {
        return Err(ZipError::EmptyInput);
    }
    if bytes.len() < LOCAL_HEADER_FIXED_LEN {
        return Err(ZipError::TooShort);
    }

    let mut pos = 0usize;
    let mut entries = Vec::new();

    while pos + 4 <= bytes.len() {
        let sig = read_u32_le(bytes, pos)?;
        if sig != SIG_LOCAL_FILE_HEADER {
            // Reached Central Directory, EOCD, or trailing data.
            break;
        }
        ensure_slice(bytes, pos, LOCAL_HEADER_FIXED_LEN, "local file header")?;

        let compression_method = read_u16_le(bytes, pos + 8)?;
        let last_mod_time = read_u16_le(bytes, pos + 10)?;
        let last_mod_date = read_u16_le(bytes, pos + 12)?;
        let crc32 = read_u32_le(bytes, pos + 14)?;
        let mut compressed_size = read_u32_le(bytes, pos + 18)? as u64;
        let mut uncompressed_size = read_u32_le(bytes, pos + 22)? as u64;
        let name_len = read_u16_le(bytes, pos + 26)? as usize;
        let extra_len = read_u16_le(bytes, pos + 28)? as usize;

        let name_start = pos
            .checked_add(LOCAL_HEADER_FIXED_LEN)
            .ok_or(ZipError::Overflow("lfh name start"))?;
        let extra_start = name_start
            .checked_add(name_len)
            .ok_or(ZipError::Overflow("lfh extra start"))?;
        let data_start = extra_start
            .checked_add(extra_len)
            .ok_or(ZipError::Overflow("lfh data start"))?;

        if data_start > bytes.len() {
            return Err(ZipError::Truncated {
                context: "local file header variable fields",
                offset: pos,
                needed: data_start - pos,
                available: bytes.len().saturating_sub(pos),
            });
        }

        let name = String::from_utf8_lossy(&bytes[name_start..extra_start]).into_owned();
        let extra = &bytes[extra_start..data_start];
        let mut dummy_offset = pos as u64;

        if compressed_size == u32::MAX as u64 || uncompressed_size == u32::MAX as u64 {
            apply_zip64_extra(
                extra,
                &mut uncompressed_size,
                &mut compressed_size,
                &mut dummy_offset,
            )?;
        }

        let is_dir = name.ends_with('/') || name.ends_with('\\');
        let ratio = compression_ratio(uncompressed_size, compressed_size);

        entries.push(ZipEntry {
            name,
            uncompressed_size,
            compressed_size,
            ratio,
            is_dir,
            compression_method,
            crc32,
            last_mod_time,
            last_mod_date,
            local_header_offset: pos as u64,
        });

        let comp_usize =
            usize::try_from(compressed_size).map_err(|_| ZipError::Overflow("lfh data size"))?;
        let next_pos = data_start
            .checked_add(comp_usize)
            .ok_or(ZipError::Overflow("lfh next header"))?;
        if next_pos > bytes.len() {
            // Keep what we parsed if the final entry's payload was truncated.
            break;
        }
        pos = next_pos;
    }

    if entries.is_empty() && bytes.len() >= 4 && read_u32_le(bytes, 0)? != SIG_LOCAL_FILE_HEADER {
        return Err(ZipError::BadSignature {
            expected: SIG_LOCAL_FILE_HEADER,
            found: read_u32_le(bytes, 0)?,
            offset: 0,
        });
    }

    Ok(entries)
}

/// Locate the End of Central Directory (EOCD) record by scanning backwards.
fn find_eocd(bytes: &[u8]) -> Result<usize, ZipError> {
    let min_pos = bytes.len().saturating_sub(EOCD_FIXED_LEN + MAX_EOCD_COMMENT_LEN);
    let mut i = bytes.len() - EOCD_FIXED_LEN;
    loop {
        if read_u32_le(bytes, i)? == SIG_EOCD {
            let comment_len = read_u16_le(bytes, i + 20)? as usize;
            if i + EOCD_FIXED_LEN + comment_len == bytes.len() {
                return Ok(i);
            }
        }
        if i == min_pos {
            break;
        }
        i -= 1;
    }
    Err(ZipError::InvalidFormat("EOCD record not found"))
}

/// Apply ZIP64 extended information extra field (`0x0001`) values when the
/// corresponding 32-bit header field is `0xFFFF_FFFF`.
fn apply_zip64_extra(
    extra: &[u8],
    uncompressed_size: &mut u64,
    compressed_size: &mut u64,
    local_header_offset: &mut u64,
) -> Result<(), ZipError> {
    let mut off = 0usize;
    while off + 4 <= extra.len() {
        let header_id = read_u16_le(extra, off)?;
        let data_size = read_u16_le(extra, off + 2)? as usize;
        let field_start = off + 4;
        let field_end = field_start
            .checked_add(data_size)
            .ok_or(ZipError::Overflow("zip64 extra end"))?;
        if field_end > extra.len() {
            return Err(ZipError::Truncated {
                context: "zip64 extra field",
                offset: off,
                needed: data_size,
                available: extra.len().saturating_sub(field_start),
            });
        }

        if header_id == EXTRA_ZIP64_ID {
            let mut cursor = field_start;
            if *uncompressed_size == u32::MAX as u64 {
                ensure_slice(extra, cursor, 8, "zip64 uncompressed size")?;
                *uncompressed_size = read_u64_le(extra, cursor)?;
                cursor += 8;
            }
            if *compressed_size == u32::MAX as u64 {
                ensure_slice(extra, cursor, 8, "zip64 compressed size")?;
                *compressed_size = read_u64_le(extra, cursor)?;
                cursor += 8;
            }
            if *local_header_offset == u32::MAX as u64 && cursor + 8 <= field_end {
                *local_header_offset = read_u64_le(extra, cursor)?;
            }
            return Ok(());
        }

        off = field_end;
    }
    Ok(())
}

/// Determine whether a Central Directory entry represents a directory.
fn is_directory_entry(name: &str, external_attrs: u32) -> bool {
    if name.ends_with('/') || name.ends_with('\\') {
        return true;
    }
    // MS-DOS directory attribute bit (0x10) in the low byte.
    if (external_attrs & 0x10) != 0 {
        return true;
    }
    // Unix S_IFDIR (0o040000) in the high 16 bits.
    let unix_mode = external_attrs >> 16;
    (unix_mode & 0o170000) == 0o040000
}

fn ensure_slice(
    bytes: &[u8],
    offset: usize,
    len: usize,
    context: &'static str,
) -> Result<(), ZipError> {
    let end = offset
        .checked_add(len)
        .ok_or(ZipError::Overflow("slice end"))?;
    if end > bytes.len() {
        return Err(ZipError::Truncated {
            context,
            offset,
            needed: len,
            available: bytes.len().saturating_sub(offset),
        });
    }
    Ok(())
}

fn read_u16_le(bytes: &[u8], offset: usize) -> Result<u16, ZipError> {
    ensure_slice(bytes, offset, 2, "u16")?;
    Ok(u16::from_le_bytes([bytes[offset], bytes[offset + 1]]))
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, ZipError> {
    ensure_slice(bytes, offset, 4, "u32")?;
    Ok(u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ]))
}

fn read_u64_le(bytes: &[u8], offset: usize) -> Result<u64, ZipError> {
    ensure_slice(bytes, offset, 8, "u64")?;
    Ok(u64::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
        bytes[offset + 4],
        bytes[offset + 5],
        bytes[offset + 6],
        bytes[offset + 7],
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestEntrySpec<'a> {
        name: &'a [u8],
        payload: &'a [u8],
        uncompressed_size: u32,
        compressed_size: u32,
        method: u16,
        crc32: u32,
        external_attrs: u32,
        extra: &'a [u8],
        cd_offset_override: Option<u32>,
    }

    impl<'a> TestEntrySpec<'a> {
        fn file(name: &'a [u8], payload: &'a [u8]) -> Self {
            Self {
                name,
                payload,
                uncompressed_size: payload.len() as u32,
                compressed_size: payload.len() as u32,
                method: 0,
                crc32: 0x1234_5678,
                external_attrs: 0,
                extra: &[],
                cd_offset_override: None,
            }
        }

        fn dir(name: &'a [u8], external_attrs: u32) -> Self {
            Self {
                name,
                payload: &[],
                uncompressed_size: 0,
                compressed_size: 0,
                method: 0,
                crc32: 0,
                external_attrs,
                extra: &[],
                cd_offset_override: None,
            }
        }
    }

    fn build_zip(specs: &[TestEntrySpec<'_>], comment: &[u8], include_eocd: bool) -> Vec<u8> {
        let mut out = Vec::new();
        let mut cd = Vec::new();

        for spec in specs {
            let local_offset = out.len() as u32;

            // Local File Header
            out.extend_from_slice(&SIG_LOCAL_FILE_HEADER.to_le_bytes());
            out.extend_from_slice(&20u16.to_le_bytes()); // version needed
            out.extend_from_slice(&0u16.to_le_bytes()); // flags
            out.extend_from_slice(&spec.method.to_le_bytes());
            out.extend_from_slice(&0x5432u16.to_le_bytes()); // mod time
            out.extend_from_slice(&0x58a1u16.to_le_bytes()); // mod date
            out.extend_from_slice(&spec.crc32.to_le_bytes());
            out.extend_from_slice(&spec.compressed_size.to_le_bytes());
            out.extend_from_slice(&spec.uncompressed_size.to_le_bytes());
            out.extend_from_slice(&(spec.name.len() as u16).to_le_bytes());
            out.extend_from_slice(&(spec.extra.len() as u16).to_le_bytes());
            out.extend_from_slice(spec.name);
            out.extend_from_slice(spec.extra);
            out.extend_from_slice(spec.payload);

            // Central Directory File Header
            cd.extend_from_slice(&SIG_CENTRAL_DIR_HEADER.to_le_bytes());
            cd.extend_from_slice(&20u16.to_le_bytes()); // version made by
            cd.extend_from_slice(&20u16.to_le_bytes()); // version needed
            cd.extend_from_slice(&0u16.to_le_bytes()); // flags
            cd.extend_from_slice(&spec.method.to_le_bytes());
            cd.extend_from_slice(&0x5432u16.to_le_bytes()); // mod time
            cd.extend_from_slice(&0x58a1u16.to_le_bytes()); // mod date
            cd.extend_from_slice(&spec.crc32.to_le_bytes());
            cd.extend_from_slice(&spec.compressed_size.to_le_bytes());
            cd.extend_from_slice(&spec.uncompressed_size.to_le_bytes());
            cd.extend_from_slice(&(spec.name.len() as u16).to_le_bytes());
            cd.extend_from_slice(&(spec.extra.len() as u16).to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes()); // comment len
            cd.extend_from_slice(&0u16.to_le_bytes()); // disk number start
            cd.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
            cd.extend_from_slice(&spec.external_attrs.to_le_bytes());
            let off = spec.cd_offset_override.unwrap_or(local_offset);
            cd.extend_from_slice(&off.to_le_bytes());
            cd.extend_from_slice(spec.name);
            cd.extend_from_slice(spec.extra);
        }

        if include_eocd {
            let cd_offset = out.len() as u32;
            let cd_size = cd.len() as u32;
            out.extend_from_slice(&cd);

            out.extend_from_slice(&SIG_EOCD.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes()); // disk no
            out.extend_from_slice(&0u16.to_le_bytes()); // cd start disk
            out.extend_from_slice(&(specs.len() as u16).to_le_bytes());
            out.extend_from_slice(&(specs.len() as u16).to_le_bytes());
            out.extend_from_slice(&cd_size.to_le_bytes());
            out.extend_from_slice(&cd_offset.to_le_bytes());
            out.extend_from_slice(&(comment.len() as u16).to_le_bytes());
            out.extend_from_slice(comment);
        }

        out
    }

    #[test]
    fn parses_empty_valid_archive() {
        let zip = build_zip(&[], b"", true);
        let entries = list_zip_entries(&zip).unwrap();
        assert!(entries.is_empty());
    }

    #[test]
    fn parses_files_and_ratios() {
        let zip = build_zip(
            &[
                TestEntrySpec::file(b"hello.txt", b"hello world"),
                TestEntrySpec {
                    name: b"docs/readme.md",
                    payload: &[0u8; 25],
                    uncompressed_size: 100,
                    compressed_size: 25,
                    method: 8,
                    crc32: 0xdead_beef,
                    external_attrs: 0,
                    extra: &[],
                    cd_offset_override: None,
                },
            ],
            b"archive comment",
            true,
        );

        let entries = list_zip_entries(&zip).unwrap();
        assert_eq!(entries.len(), 2);

        assert_eq!(entries[0].name, "hello.txt");
        assert_eq!(entries[0].uncompressed_size, 11);
        assert_eq!(entries[0].compressed_size, 11);
        assert!((entries[0].ratio - 0.0).abs() < 1e-9);
        assert!(!entries[0].is_dir);
        assert_eq!(entries[0].compression_method, 0);
        assert_eq!(entries[0].local_header_offset, 0);

        assert_eq!(entries[1].name, "docs/readme.md");
        assert_eq!(entries[1].uncompressed_size, 100);
        assert_eq!(entries[1].compressed_size, 25);
        assert!((entries[1].ratio - 0.75).abs() < 1e-9);
        assert!(!entries[1].is_dir);
        assert_eq!(entries[1].compression_method, 8);
        assert_eq!(entries[1].crc32, 0xdead_beef);
    }

    #[test]
    fn detects_directories_via_slash_dos_and_unix_attrs() {
        let unix_dir_attr = 0o040755u32 << 16;
        let dos_dir_attr = 0x10u32;
        let zip = build_zip(
            &[
                TestEntrySpec::dir(b"folder/", 0),
                TestEntrySpec::dir(b"dos_dir", dos_dir_attr),
                TestEntrySpec::dir(b"unix_dir", unix_dir_attr),
                TestEntrySpec::file(b"empty.txt", b""),
            ],
            b"",
            true,
        );

        let entries = list_zip_entries(&zip).unwrap();
        assert_eq!(entries.len(), 4);
        assert!(entries[0].is_dir);
        assert!(entries[1].is_dir);
        assert!(entries[2].is_dir);
        assert!(!entries[3].is_dir);
        assert_eq!(entries[3].ratio, 0.0);
    }

    #[test]
    fn falls_back_to_local_headers_without_eocd() {
        let zip = build_zip(
            &[
                TestEntrySpec::file(b"a.bin", b"1234"),
                TestEntrySpec::dir(b"sub/", 0),
                TestEntrySpec::file(b"sub/b.bin", b"567890"),
            ],
            b"",
            false,
        );

        let entries = list_zip_entries(&zip).unwrap();
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].name, "a.bin");
        assert_eq!(entries[0].uncompressed_size, 4);
        assert!(entries[1].is_dir);
        assert_eq!(entries[2].name, "sub/b.bin");
        assert_eq!(entries[2].compressed_size, 6);
    }

    #[test]
    fn parses_zip64_extra_field_sizes_and_offset() {
        let mut extra = Vec::new();
        extra.extend_from_slice(&EXTRA_ZIP64_ID.to_le_bytes());
        extra.extend_from_slice(&24u16.to_le_bytes());
        extra.extend_from_slice(&5_000_000_000u64.to_le_bytes()); // uncompressed
        extra.extend_from_slice(&1_250_000_000u64.to_le_bytes()); // compressed
        extra.extend_from_slice(&4_500_000_000u64.to_le_bytes()); // local offset

        let zip = build_zip(
            &[TestEntrySpec {
                name: b"huge.iso",
                payload: b"",
                uncompressed_size: u32::MAX,
                compressed_size: u32::MAX,
                method: 8,
                crc32: 0x0102_0304,
                external_attrs: 0,
                extra: &extra,
                cd_offset_override: Some(u32::MAX),
            }],
            b"",
            true,
        );

        let entries = parse_central_directory(&zip).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "huge.iso");
        assert_eq!(entries[0].uncompressed_size, 5_000_000_000);
        assert_eq!(entries[0].compressed_size, 1_250_000_000);
        assert_eq!(entries[0].local_header_offset, 4_500_000_000);
        assert!((entries[0].ratio - 0.75).abs() < 1e-9);
    }

    #[test]
    fn handles_non_utf8_filename_lossily() {
        let zip = build_zip(&[TestEntrySpec::file(b"caf\xff.txt", b"ok")], b"", true);
        let entries = list_zip_entries(&zip).unwrap();
        assert_eq!(entries.len(), 1);
        assert!(entries[0].name.starts_with("caf"));
        assert!(entries[0].name.ends_with(".txt"));
        assert!(entries[0].name.contains('\u{FFFD}'));
    }

    #[test]
    fn rejects_empty_too_short_and_garbage() {
        assert_eq!(list_zip_entries(&[]), Err(ZipError::EmptyInput));
        assert_eq!(list_zip_entries(&[0u8; 10]), Err(ZipError::TooShort));
        assert!(list_zip_entries(&[0xAAu8; 64]).is_err());
    }
}
