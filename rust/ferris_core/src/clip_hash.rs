//! Zero-dependency clipboard content hashing and PNG cache pruning helpers.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

#[inline]
fn fnv1a_update(mut hash: u64, data: &[u8]) -> u64 {
    for &byte in data {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

/// Computes the 64-bit FNV-1a hash of `data`.
pub fn fnv1a_64(data: &[u8]) -> u64 {
    fnv1a_update(FNV_OFFSET_BASIS, data)
}

/// Computes a fast, deterministic, allocation-free fingerprint combining
/// image dimensions, byte length, and raw pixel/content bytes.
pub fn content_fingerprint(width: u32, height: u32, data: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv1a_update(hash, &width.to_le_bytes());
    hash = fnv1a_update(hash, &height.to_le_bytes());
    hash = fnv1a_update(hash, &(data.len() as u64).to_le_bytes());
    fnv1a_update(hash, data)
}

/// Formats the cache filename for a clipboard PNG entry.
pub fn clip_cache_filename(hash: u64, width: u32, height: u32) -> String {
    format!("clip_{hash:016x}_{width}x{height}.png")
}

fn is_clip_png_name(name: &str) -> bool {
    name.starts_with("clip_") && name.ends_with(".png")
}

/// Removes the oldest `clip_*.png` files in `dir` beyond `max_files`.
///
/// Non-matching files and subdirectories are ignored. Returns the number of
/// files successfully removed (0 if `dir` cannot be read or is within limit).
pub fn prune_cache_dir(dir: &Path, max_files: usize) -> usize {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return 0,
    };

    let mut files: Vec<(SystemTime, String, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let name = match entry.file_name().into_string() {
            Ok(name) if is_clip_png_name(&name) => name,
            _ => continue,
        };
        let meta = match entry.metadata() {
            Ok(meta) if meta.is_file() => meta,
            _ => continue,
        };
        let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        files.push((modified, name, entry.path()));
    }

    if files.len() <= max_files {
        return 0;
    }

    files.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let excess = files.len() - max_files;

    let mut removed = 0;
    for (_, _, path) in files.into_iter().take(excess) {
        if fs::remove_file(path).is_ok() {
            removed += 1;
        }
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;
    use std::time::{Duration, UNIX_EPOCH};

    fn make_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "ferris_clip_hash_{label}_{}_{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn fnv1a_64_known_vectors() {
        assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a_64(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a_64(b"foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn content_fingerprint_deterministic_and_sensitive() {
        let bytes = [1u8, 2, 3, 4, 5, 6, 7, 8];
        let a = content_fingerprint(2, 4, &bytes);
        let b = content_fingerprint(2, 4, &bytes);
        assert_eq!(a, b);
        assert_ne!(a, content_fingerprint(4, 2, &bytes));
        assert_ne!(a, content_fingerprint(2, 4, &[1, 2, 3, 4, 5, 6, 7, 9]));
        assert_ne!(
            content_fingerprint(0, 0, &[]),
            content_fingerprint(1, 0, &[])
        );
    }

    #[test]
    fn clip_cache_filename_format() {
        assert_eq!(
            clip_cache_filename(0x00ab_cdef, 1920, 1080),
            "clip_0000000000abcdef_1920x1080.png"
        );
        assert_eq!(
            clip_cache_filename(u64::MAX, 1, 2),
            "clip_ffffffffffffffff_1x2.png"
        );
    }

    #[test]
    fn prune_cache_dir_removes_oldest_and_ignores_others() {
        let dir = make_temp_dir("oldest");
        let keep_other = dir.join("other.png");
        let keep_txt = dir.join("clip_notes.txt");
        let keep_subdir = dir.join("clip_sub.png");
        fs::write(&keep_other, b"x").unwrap();
        fs::write(&keep_txt, b"y").unwrap();
        fs::create_dir_all(&keep_subdir).unwrap();

        let names = [
            "clip_0000000000000001_1x1.png",
            "clip_0000000000000002_1x1.png",
            "clip_0000000000000003_1x1.png",
            "clip_0000000000000004_1x1.png",
            "clip_0000000000000005_1x1.png",
        ];
        for (i, name) in names.iter().enumerate() {
            if i > 0 {
                thread::sleep(Duration::from_millis(20));
            }
            fs::write(dir.join(name), b"png").unwrap();
        }

        let removed = prune_cache_dir(&dir, 2);
        assert_eq!(removed, 3);
        assert!(!dir.join(names[0]).exists());
        assert!(!dir.join(names[1]).exists());
        assert!(!dir.join(names[2]).exists());
        assert!(dir.join(names[3]).exists());
        assert!(dir.join(names[4]).exists());
        assert!(keep_other.exists());
        assert!(keep_txt.exists());
        assert!(keep_subdir.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn prune_cache_dir_missing_and_under_limit() {
        let missing = make_temp_dir("missing");
        let _ = fs::remove_dir_all(&missing);
        assert_eq!(prune_cache_dir(&missing, 2), 0);

        let dir = make_temp_dir("under");
        fs::write(dir.join("clip_0000000000000001_1x1.png"), b"a").unwrap();
        assert_eq!(prune_cache_dir(&dir, 2), 0);
        assert_eq!(prune_cache_dir(&dir, 1), 0);
        assert!(dir.join("clip_0000000000000001_1x1.png").exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn prune_cache_dir_zero_max_removes_all_matching() {
        let dir = make_temp_dir("zero");
        let keep = dir.join("keep.png");
        fs::write(&keep, b"k").unwrap();
        fs::write(dir.join("clip_0000000000000001_1x1.png"), b"a").unwrap();
        fs::write(dir.join("clip_0000000000000002_2x2.png"), b"b").unwrap();

        assert_eq!(prune_cache_dir(&dir, 0), 2);
        assert!(keep.exists());
        assert!(!dir.join("clip_0000000000000001_1x1.png").exists());
        assert!(!dir.join("clip_0000000000000002_2x2.png").exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
