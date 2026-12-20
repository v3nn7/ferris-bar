//! ferris-hash: native integrity & checksum CLI for FerrisShell (std only).
//!
//! Usage:
//!   ferris-hash file <path>      FNV-1a 64, CRC32, size, timing
//!   ferris-hash verify-shell     OK/MISSING table for deployed FerrisShell files

use std::env;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

const BUF_SIZE: usize = 256 * 1024;

const SHELL_FILES: &[&str] = &[
    "FerrisBar.exe",
    "ferris_core.dll",
    "ferris.png",
    "config.ini",
    "telemetry.env",
];

// ---------------------------------------------------------------- FNV-1a 64

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Clone, Copy)]
struct Fnv1a64(u64);

impl Fnv1a64 {
    fn new() -> Self {
        Fnv1a64(FNV_OFFSET)
    }
    #[inline]
    fn update(&mut self, data: &[u8]) {
        let mut h = self.0;
        for &b in data {
            h ^= b as u64;
            h = h.wrapping_mul(FNV_PRIME);
        }
        self.0 = h;
    }
    fn finish(&self) -> u64 {
        self.0
    }
}

// ---------------------------------------------------------------- CRC32 (IEEE, slicing-by-8)

const CRC_POLY: u32 = 0xEDB8_8320;

const fn make_crc_tables() -> [[u32; 256]; 8] {
    let mut t = [[0u32; 256]; 8];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { (c >> 1) ^ CRC_POLY } else { c >> 1 };
            k += 1;
        }
        t[0][i] = c;
        i += 1;
    }
    let mut i = 0;
    while i < 256 {
        let mut s = 1;
        while s < 8 {
            let prev = t[s - 1][i];
            t[s][i] = (prev >> 8) ^ t[0][(prev & 0xFF) as usize];
            s += 1;
        }
        i += 1;
    }
    t
}

static CRC_TABLES: [[u32; 256]; 8] = make_crc_tables();

#[derive(Clone, Copy)]
struct Crc32(u32);

impl Crc32 {
    fn new() -> Self {
        Crc32(0xFFFF_FFFF)
    }
    #[inline]
    fn update(&mut self, data: &[u8]) {
        let t = &CRC_TABLES;
        let mut c = self.0;
        let mut chunks = data.chunks_exact(8);
        for ch in &mut chunks {
            let lo = c ^ u32::from_le_bytes([ch[0], ch[1], ch[2], ch[3]]);
            let hi = u32::from_le_bytes([ch[4], ch[5], ch[6], ch[7]]);
            c = t[7][(lo & 0xFF) as usize]
                ^ t[6][((lo >> 8) & 0xFF) as usize]
                ^ t[5][((lo >> 16) & 0xFF) as usize]
                ^ t[4][(lo >> 24) as usize]
                ^ t[3][(hi & 0xFF) as usize]
                ^ t[2][((hi >> 8) & 0xFF) as usize]
                ^ t[1][((hi >> 16) & 0xFF) as usize]
                ^ t[0][(hi >> 24) as usize];
        }
        for &b in chunks.remainder() {
            c = (c >> 8) ^ t[0][((c ^ b as u32) & 0xFF) as usize];
        }
        self.0 = c;
    }
    fn finish(&self) -> u32 {
        self.0 ^ 0xFFFF_FFFF
    }
}

// ---------------------------------------------------------------- streaming digest

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Digest {
    size: u64,
    fnv: u64,
    crc: u32,
}

/// Streams any reader through both hashers using the caller-provided buffer (constant memory).
fn digest_reader<R: Read>(mut r: R, buf: &mut [u8]) -> io::Result<Digest> {
    let mut fnv = Fnv1a64::new();
    let mut crc = Crc32::new();
    let mut size: u64 = 0;
    loop {
        let n = match r.read(buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        let chunk = &buf[..n];
        fnv.update(chunk);
        crc.update(chunk);
        size += n as u64;
    }
    Ok(Digest { size, fnv: fnv.finish(), crc: crc.finish() })
}

fn digest_file(path: &Path, buf: &mut [u8]) -> io::Result<(Digest, Duration)> {
    let start = Instant::now();
    let f = File::open(path)?;
    let d = digest_reader(f, buf)?;
    Ok((d, start.elapsed()))
}

// ---------------------------------------------------------------- formatting

fn human_size(n: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    if n < 1024 {
        return format!("{} B", n);
    }
    let mut v = n as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    format!("{:.2} {}", v, UNITS[u])
}

fn throughput(bytes: u64, d: Duration) -> String {
    let secs = d.as_secs_f64();
    if bytes == 0 || secs < 1e-9 || !secs.is_finite() {
        return "n/a".to_string();
    }
    let rate = bytes as f64 / secs;
    if !rate.is_finite() || rate >= u64::MAX as f64 {
        return "n/a".to_string();
    }
    format!("{}/s", human_size(rate as u64))
}

// ---------------------------------------------------------------- commands

fn cmd_file(path: &str) -> ExitCode {
    let p = Path::new(path);
    let mut buf = vec![0u8; BUF_SIZE];
    match digest_file(p, &mut buf) {
        Ok((d, el)) => {
            println!("file      : {}", p.display());
            println!("size      : {} bytes ({})", d.size, human_size(d.size));
            println!("fnv1a64   : {:016x}", d.fnv);
            println!("crc32     : {:08x}", d.crc);
            println!("time      : {:.3} ms", el.as_secs_f64() * 1000.0);
            println!("throughput: {}", throughput(d.size, el));
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("ferris-hash: cannot read '{}': {}", p.display(), e);
            ExitCode::from(2)
        }
    }
}

fn shell_dir() -> PathBuf {
    if let Ok(d) = env::var("FERRIS_BAR_DIR") {
        return PathBuf::from(d);
    }
    let home = env::var("USERPROFILE")
        .or_else(|_| env::var("HOME"))
        .unwrap_or_else(|_| r"C:\Users\v3nn7".to_string());
    PathBuf::from(home).join(".config").join("ferris-bar")
}

fn cmd_verify_shell() -> ExitCode {
    let dir = shell_dir();
    println!("FerrisShell integrity check: {}", dir.display());
    println!(
        "{:<18} {:<8} {:>12}  {:<16}  {:<8}  {:>9}",
        "FILE", "STATUS", "SIZE", "FNV1A64", "CRC32", "TIME(ms)"
    );
    println!("{}", "-".repeat(80));
    let total_start = Instant::now();
    let mut buf = vec![0u8; BUF_SIZE];
    let (mut ok, mut missing, mut total_bytes) = (0u32, 0u32, 0u64);
    for name in SHELL_FILES {
        let p = dir.join(name);
        match digest_file(&p, &mut buf) {
            Ok((d, el)) => {
                ok += 1;
                total_bytes += d.size;
                println!(
                    "{:<18} {:<8} {:>12}  {:016x}  {:08x}  {:>9.3}",
                    name, "OK", d.size, d.fnv, d.crc, el.as_secs_f64() * 1000.0
                );
            }
            Err(e) => {
                missing += 1;
                let status = if e.kind() == io::ErrorKind::NotFound { "MISSING" } else { "ERROR" };
                println!(
                    "{:<18} {:<8} {:>12}  {:<16}  {:<8}  {:>9}",
                    name, status, "-", "-", "-", "-"
                );
            }
        }
    }
    println!("{}", "-".repeat(80));
    println!(
        "{} OK, {} missing/error, {} hashed in {:.3} ms",
        ok,
        missing,
        human_size(total_bytes),
        total_start.elapsed().as_secs_f64() * 1000.0
    );
    if missing == 0 { ExitCode::SUCCESS } else { ExitCode::from(1) }
}

fn usage() {
    eprintln!("ferris-hash {} - FerrisShell integrity & checksum tool", env!("CARGO_PKG_VERSION"));
    eprintln!("usage:");
    eprintln!("  ferris-hash file <path>     FNV-1a 64, CRC32, size and timing");
    eprintln!("  ferris-hash verify-shell    check deployed FerrisShell files (OK/MISSING table)");
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("file") => match args.get(1) {
            Some(p) => cmd_file(p),
            None => {
                usage();
                ExitCode::from(64)
            }
        },
        Some("verify-shell") => cmd_verify_shell(),
        Some("-h") | Some("--help") | Some("help") => {
            usage();
            ExitCode::SUCCESS
        }
        _ => {
            usage();
            ExitCode::from(64)
        }
    }
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    fn crc(data: &[u8]) -> u32 {
        let mut c = Crc32::new();
        c.update(data);
        c.finish()
    }
    fn fnv(data: &[u8]) -> u64 {
        let mut h = Fnv1a64::new();
        h.update(data);
        h.finish()
    }
    fn crc_bitwise(data: &[u8]) -> u32 {
        let mut c = 0xFFFF_FFFFu32;
        for &b in data {
            c ^= b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { (c >> 1) ^ CRC_POLY } else { c >> 1 };
            }
        }
        !c
    }

    #[test]
    fn crc32_standard_check_vector() {
        assert_eq!(crc(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn crc32_empty_and_known() {
        assert_eq!(crc(b""), 0);
        assert_eq!(crc(b"The quick brown fox jumps over the lazy dog"), 0x414F_A339);
    }

    #[test]
    fn crc32_slicing_matches_bitwise() {
        let data: Vec<u8> = (0..10_007u32).map(|i| (i.wrapping_mul(31) ^ (i >> 3)) as u8).collect();
        for len in [0, 1, 7, 8, 9, 15, 16, 17, 1000, data.len()] {
            assert_eq!(crc(&data[..len]), crc_bitwise(&data[..len]), "len {}", len);
        }
    }

    #[test]
    fn fnv1a64_known_vectors() {
        assert_eq!(fnv(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv(b"foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn crc32_zero_and_ff_vectors() {
        for len in [0, 1, 7, 8, 9, 15, 16, 17, 64, 256] {
            let zeros = vec![0x00u8; len];
            let ones = vec![0xFFu8; len];
            assert_eq!(crc(&zeros), crc_bitwise(&zeros), "0x00 len {}", len);
            assert_eq!(crc(&ones), crc_bitwise(&ones), "0xFF len {}", len);
        }
    }

    #[test]
    fn incremental_equals_oneshot() {
        let data: Vec<u8> = (0..5000u32).map(|i| i as u8).collect();
        let expected_crc = crc(&data);
        let expected_fnv = fnv(&data);
        for chunk_size in (1..=9).chain(std::iter::once(333)) {
            let (mut c, mut f) = (Crc32::new(), Fnv1a64::new());
            for part in data.chunks(chunk_size) {
                c.update(part);
                f.update(part);
            }
            assert_eq!(c.finish(), expected_crc, "crc chunk_size {}", chunk_size);
            assert_eq!(f.finish(), expected_fnv, "fnv chunk_size {}", chunk_size);
        }
        // finish() must not mutate state: calling update() after finish() continues the stream.
        let (mut c, mut f) = (Crc32::new(), Fnv1a64::new());
        c.update(&data[..100]);
        f.update(&data[..100]);
        let _ = (c.finish(), f.finish());
        c.update(&data[100..]);
        f.update(&data[100..]);
        assert_eq!(c.finish(), expected_crc);
        assert_eq!(f.finish(), expected_fnv);
    }

    #[test]
    fn streaming_reader_larger_than_buffer() {
        let data: Vec<u8> = (0..(BUF_SIZE * 3 + 123)).map(|i| (i * 7) as u8).collect();
        let mut buf = vec![0u8; BUF_SIZE];
        let d = digest_reader(io::Cursor::new(&data), &mut buf).unwrap();
        assert_eq!(d.size, data.len() as u64);
        assert_eq!(d.crc, crc(&data));
        assert_eq!(d.fnv, fnv(&data));
    }

    #[test]
    fn digest_file_roundtrip_and_missing() {
        let p = env::temp_dir().join(format!("ferris_hash_test_{}.bin", std::process::id()));
        std::fs::write(&p, b"123456789").unwrap();
        let mut buf = vec![0u8; BUF_SIZE];
        let (d, _) = digest_file(&p, &mut buf).unwrap();
        std::fs::remove_file(&p).ok();
        assert_eq!(d, Digest { size: 9, fnv: fnv(b"123456789"), crc: 0xCBF4_3926 });
        let err = digest_file(&p, &mut buf).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn throughput_guards_tiny_duration() {
        assert_eq!(throughput(0, Duration::from_secs(1)), "n/a");
        assert_eq!(throughput(1024, Duration::ZERO), "n/a");
        assert_eq!(throughput(u64::MAX, Duration::from_nanos(1)), "n/a");
        assert_eq!(throughput(1024, Duration::from_secs(1)), "1.00 KiB/s");
    }

    #[test]
    fn human_size_formatting() {
        assert_eq!(human_size(0), "0 B");
        assert_eq!(human_size(1023), "1023 B");
        assert_eq!(human_size(1024), "1.00 KiB");
        assert_eq!(human_size(1536 * 1024), "1.50 MiB");
    }
}
