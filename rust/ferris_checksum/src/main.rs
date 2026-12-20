use std::env;
use std::fs::File;
use std::io::{self, ErrorKind, Read};
use std::process;
use std::time::Instant;

const BUF_SIZE: usize = 256 * 1024;

// IEEE 802.3 CRC32 (reflected polynomial 0xEDB88320) with slicing-by-8 tables.
const CRC32_POLY: u32 = 0xEDB8_8320;
const CRC32_TABLES: [[u32; 256]; 8] = build_crc32_tables();

const fn build_crc32_tables() -> [[u32; 256]; 8] {
    let mut tables = [[0u32; 256]; 8];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut j = 0;
        while j < 8 {
            if (c & 1) != 0 {
                c = (c >> 1) ^ CRC32_POLY;
            } else {
                c >>= 1;
            }
            j += 1;
        }
        tables[0][i] = c;
        i += 1;
    }
    let mut t = 1;
    while t < 8 {
        let mut i = 0;
        while i < 256 {
            let prev = tables[t - 1][i];
            tables[t][i] = (prev >> 8) ^ tables[0][(prev & 0xFF) as usize];
            i += 1;
        }
        t += 1;
    }
    tables
}

struct Crc32 {
    state: u32,
}

impl Crc32 {
    #[inline]
    fn new() -> Self {
        Self { state: !0u32 }
    }

    #[inline]
    fn update(&mut self, data: &[u8]) {
        let mut crc = self.state;
        let mut chunks = data.chunks_exact(8);
        for chunk in &mut chunks {
            let lo = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) ^ crc;
            let hi = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
            crc = CRC32_TABLES[7][(lo & 0xFF) as usize]
                ^ CRC32_TABLES[6][((lo >> 8) & 0xFF) as usize]
                ^ CRC32_TABLES[5][((lo >> 16) & 0xFF) as usize]
                ^ CRC32_TABLES[4][((lo >> 24) & 0xFF) as usize]
                ^ CRC32_TABLES[3][(hi & 0xFF) as usize]
                ^ CRC32_TABLES[2][((hi >> 8) & 0xFF) as usize]
                ^ CRC32_TABLES[1][((hi >> 16) & 0xFF) as usize]
                ^ CRC32_TABLES[0][((hi >> 24) & 0xFF) as usize];
        }
        for &b in chunks.remainder() {
            crc = CRC32_TABLES[0][((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
        }
        self.state = crc;
    }

    #[inline]
    fn finalize(self) -> u32 {
        !self.state
    }
}

// FNV-1a 64-bit.
const FNV64_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV64_PRIME: u64 = 0x0100_0000_01b3;

struct Fnv1a64 {
    state: u64,
}

impl Fnv1a64 {
    #[inline]
    fn new() -> Self {
        Self {
            state: FNV64_OFFSET,
        }
    }

    #[inline]
    fn update(&mut self, data: &[u8]) {
        let mut h = self.state;
        for &b in data {
            h ^= b as u64;
            h = h.wrapping_mul(FNV64_PRIME);
        }
        self.state = h;
    }

    #[inline]
    fn finalize(self) -> u64 {
        self.state
    }
}

// SHA-256 (FIPS 180-4).
const SHA256_H0: [u32; 8] = [
    0x6a09_e667, 0xbb67_ae85, 0x3c6e_f372, 0xa54f_f53a,
    0x510e_527f, 0x9b05_688c, 0x1f83_d9ab, 0x5be0_cd19,
];

const SHA256_K: [u32; 64] = [
    0x428a_2f98, 0x7137_4491, 0xb5c0_fbcf, 0xe9b5_dba5, 0x3956_c25b, 0x59f1_11f1, 0x923f_82a4, 0xab1c_5ed5,
    0xd807_aa98, 0x1283_5b01, 0x2431_85be, 0x550c_7dc3, 0x72be_5d74, 0x80de_b1fe, 0x9bdc_06a7, 0xc19b_f174,
    0xe49b_69c1, 0xefbe_4786, 0x0fc1_9dc6, 0x240c_a1cc, 0x2de9_2c6f, 0x4a74_84aa, 0x5cb0_a9dc, 0x76f9_88da,
    0x983e_5152, 0xa831_c66d, 0xb003_27c8, 0xbf59_7fc7, 0xc6e0_0bf3, 0xd5a7_9147, 0x06ca_6351, 0x1429_2967,
    0x27b7_0a85, 0x2e1b_2138, 0x4d2c_6dfc, 0x5338_0d13, 0x650a_7354, 0x766a_0abb, 0x81c2_c92e, 0x9272_2c85,
    0xa2bf_e8a1, 0xa81a_664b, 0xc24b_8b70, 0xc76c_51a3, 0xd192_e819, 0xd699_0624, 0xf40e_3585, 0x106a_a070,
    0x19a4_c116, 0x1e37_6c08, 0x2748_774c, 0x34b0_bcb5, 0x391c_0cb3, 0x4ed8_aa4a, 0x5b9c_ca4f, 0x682e_6ff3,
    0x748f_82ee, 0x78a5_636f, 0x84c8_7814, 0x8cc7_0208, 0x90be_fffa, 0xa450_6ceb, 0xbef9_a3f7, 0xc671_78f2,
];

struct Sha256 {
    state: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_len: u64,
}

impl Sha256 {
    #[inline]
    fn new() -> Self {
        Self {
            state: SHA256_H0,
            buf: [0u8; 64],
            buf_len: 0,
            total_len: 0,
        }
    }

    fn update(&mut self, mut data: &[u8]) {
        self.total_len = self.total_len.wrapping_add(data.len() as u64);

        if self.buf_len > 0 {
            let need = 64 - self.buf_len;
            if data.len() < need {
                self.buf[self.buf_len..self.buf_len + data.len()].copy_from_slice(data);
                self.buf_len += data.len();
                return;
            }
            self.buf[self.buf_len..64].copy_from_slice(&data[..need]);
            Self::compress(&mut self.state, &self.buf);
            self.buf_len = 0;
            data = &data[need..];
        }

        while data.len() >= 64 {
            let block: &[u8; 64] = data[..64].try_into().unwrap();
            Self::compress(&mut self.state, block);
            data = &data[64..];
        }

        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    fn finalize(mut self) -> [u8; 32] {
        let bit_len = self.total_len.wrapping_mul(8);

        self.buf[self.buf_len] = 0x80;
        self.buf_len += 1;

        if self.buf_len > 56 {
            self.buf[self.buf_len..64].fill(0);
            Self::compress(&mut self.state, &self.buf);
            self.buf_len = 0;
        }

        self.buf[self.buf_len..56].fill(0);
        self.buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
        Self::compress(&mut self.state, &self.buf);

        let mut out = [0u8; 32];
        for (i, word) in self.state.iter().enumerate() {
            out[i * 4..(i + 1) * 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }

    #[inline]
    fn compress(state: &mut [u32; 8], block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            let o = i * 4;
            w[i] = u32::from_be_bytes([block[o], block[o + 1], block[o + 2], block[o + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;

        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }
}

struct HashResult {
    bytes: u64,
    crc32: u32,
    fnv1a64: u64,
    sha256: [u8; 32],
    elapsed_ms: f64,
    throughput_mb_s: f64,
}

fn hash_reader<R: Read>(reader: &mut R) -> io::Result<HashResult> {
    let mut crc32 = Crc32::new();
    let mut fnv1a = Fnv1a64::new();
    let mut sha256 = Sha256::new();
    let mut buf = vec![0u8; BUF_SIZE];
    let mut total_bytes: u64 = 0;

    let start = Instant::now();
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                let slice = &buf[..n];
                crc32.update(slice);
                fnv1a.update(slice);
                sha256.update(slice);
                total_bytes += n as u64;
            }
            Err(ref e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    let elapsed = start.elapsed();
    let elapsed_s = elapsed.as_secs_f64();
    let elapsed_ms = elapsed_s * 1000.0;
    let throughput_mb_s = if elapsed_s > 0.0 {
        (total_bytes as f64 / (1024.0 * 1024.0)) / elapsed_s
    } else {
        0.0
    };

    Ok(HashResult {
        bytes: total_bytes,
        crc32: crc32.finalize(),
        fnv1a64: fnv1a.finalize(),
        sha256: sha256.finalize(),
        elapsed_ms,
        throughput_mb_s,
    })
}

fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0F) as usize] as char);
    }
    out
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn format_output(path: &str, res: &HashResult, json: bool) -> String {
    let sha_hex = hex_lower(&res.sha256);
    if json {
        format!(
            "{{\"path\":\"{}\",\"bytes\":{},\"crc32\":\"{:08x}\",\"fnv1a64\":\"{:016x}\",\"sha256\":\"{}\",\"elapsed_ms\":{:.3},\"throughput_mb_s\":{:.2}}}",
            json_escape(path),
            res.bytes,
            res.crc32,
            res.fnv1a64,
            sha_hex,
            res.elapsed_ms,
            res.throughput_mb_s
        )
    } else {
        format!(
            "file: {}\nsize: {} bytes\ncrc32: {:08x} (0x{:08X})\nfnv1a64: {:016x}\nsha256: {}\nelapsed: {:.3} ms ({:.2} MB/s)",
            path, res.bytes, res.crc32, res.crc32, res.fnv1a64, sha_hex, res.elapsed_ms, res.throughput_mb_s
        )
    }
}

fn main() {
    let mut path: Option<String> = None;
    let mut json = false;

    for arg in env::args().skip(1) {
        if arg == "--json" {
            json = true;
        } else if arg == "-h" || arg == "--help" {
            println!("Usage: ferris-checksum <path> [--json]");
            return;
        } else if arg.starts_with('-') {
            eprintln!("error: unknown option '{}'\nUsage: ferris-checksum <path> [--json]", arg);
            process::exit(1);
        } else if path.is_none() {
            path = Some(arg);
        } else {
            eprintln!("error: unexpected argument '{}'\nUsage: ferris-checksum <path> [--json]", arg);
            process::exit(1);
        }
    }

    let path = match path {
        Some(p) => p,
        None => {
            eprintln!("Usage: ferris-checksum <path> [--json]");
            process::exit(1);
        }
    };

    let mut file = match File::open(&path) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("error: failed to open '{}': {}", path, e);
            process::exit(1);
        }
    };

    match hash_reader(&mut file) {
        Ok(res) => println!("{}", format_output(&path, &res, json)),
        Err(e) => {
            eprintln!("error: failed to read '{}': {}", path, e);
            process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn sha256_hex(data: &[u8]) -> String {
        let mut h = Sha256::new();
        h.update(data);
        hex_lower(&h.finalize())
    }

    fn crc32_val(data: &[u8]) -> u32 {
        let mut h = Crc32::new();
        h.update(data);
        h.finalize()
    }

    fn fnv1a_val(data: &[u8]) -> u64 {
        let mut h = Fnv1a64::new();
        h.update(data);
        h.finalize()
    }

    #[test]
    fn sha256_nist_empty() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn sha256_nist_abc() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn sha256_nist_448bit() {
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn crc32_standard_vector() {
        assert_eq!(crc32_val(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn crc32_empty_and_chunked() {
        assert_eq!(crc32_val(b""), 0x0000_0000);
        let mut h = Crc32::new();
        h.update(b"1234");
        h.update(b"56789");
        assert_eq!(h.finalize(), 0xCBF4_3926);
    }

    #[test]
    fn fnv1a64_vectors() {
        assert_eq!(fnv1a_val(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a_val(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a_val(b"foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn streaming_multi_chunk_consistency() {
        let data = vec![0x5Au8; BUF_SIZE * 2 + 137];
        let mut cursor = Cursor::new(&data);
        let res = hash_reader(&mut cursor).unwrap();
        assert_eq!(res.bytes, data.len() as u64);
        assert_eq!(res.crc32, crc32_val(&data));
        assert_eq!(res.fnv1a64, fnv1a_val(&data));
        assert_eq!(hex_lower(&res.sha256), sha256_hex(&data));
    }

    #[test]
    fn json_format_escapes_windows_path() {
        let res = hash_reader(&mut Cursor::new(b"123456789")).unwrap();
        let out = format_output(r"C:\tmp\test.bin", &res, true);
        assert!(out.contains(r#""path":"C:\\tmp\\test.bin""#));
        assert!(out.contains(r#""bytes":9"#));
        assert!(out.contains(r#""crc32":"cbf43926""#));
        assert!(out.contains(r#""elapsed_ms":"#));
        assert!(out.contains(r#""throughput_mb_s":"#));
    }
}
