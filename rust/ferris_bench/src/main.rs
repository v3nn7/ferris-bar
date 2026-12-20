//! `ferris-bench` — native diagnostics & microbenchmark CLI for `ferris_core.dll`.
//!
//! Zero external crates: the DLL is loaded at runtime with `LoadLibraryW` /
//! `GetProcAddress`, so the bench verifies the *shipped* binary, not a
//! statically linked copy.
//!
//! Usage: `ferris-bench [path\to\ferris_core.dll] [iterations]`

use std::ffi::c_void;
use std::hint::black_box;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

// ---------------------------------------------------------------------------
// Win32 (kernel32) — minimal hand-written bindings
// ---------------------------------------------------------------------------

type Hmodule = *mut c_void;
type FarProc = *const c_void;

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryW(name: *const u16) -> Hmodule;
    fn GetProcAddress(module: Hmodule, name: *const u8) -> FarProc;
    fn FreeLibrary(module: Hmodule) -> i32;
    fn GetLastError() -> u32;
    fn GetStdHandle(n: u32) -> *mut c_void;
    fn GetConsoleMode(h: *mut c_void, mode: *mut u32) -> i32;
    fn SetConsoleMode(h: *mut c_void, mode: u32) -> i32;
    fn SetConsoleOutputCP(cp: u32) -> i32;
}

const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;

// ---------------------------------------------------------------------------
// ferris_core ABI (must match rust/ferris_core/src, ABI v200)
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Default, Debug, Clone, Copy)]
struct MemStats {
    total_bytes: u64,
    avail_bytes: u64,
    used_bytes: u64,
    load_percent: u32,
}

#[repr(C)]
#[derive(Default, Debug, Clone, Copy)]
struct DiskStats {
    free_bytes_available: u64,
    total_bytes: u64,
    total_free_bytes: u64,
}

type FnVersion = unsafe extern "C" fn() -> u32;
type FnMemStats = unsafe extern "C" fn(*mut MemStats) -> i32;
type FnUptime = unsafe extern "C" fn() -> u64;
type FnDiskSpace = unsafe extern "C" fn(*const u8, usize, *mut DiskStats) -> i32;
type FnMathEval = unsafe extern "C" fn(*const u8, usize, *mut f64) -> i32;
type FnMathEvalStr = unsafe extern "C" fn(*const u8, usize, *mut u8, usize) -> i32;
type FnContrast = unsafe extern "C" fn(u32, u32) -> f64;
type FnFuzzy = unsafe extern "C" fn(*const u8, usize, *const u8, usize) -> i32;
type FnFnv = unsafe extern "C" fn(*const u8, usize) -> u64;

/// Owned DLL handle; freed on drop.
struct Library(Hmodule);

impl Library {
    fn load(path: &PathBuf) -> Result<Self, String> {
        let wide: Vec<u16> = path
            .as_os_str()
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        // SAFETY: `wide` is a valid NUL-terminated UTF-16 string.
        let h = unsafe { LoadLibraryW(wide.as_ptr()) };
        if h.is_null() {
            // SAFETY: trivially safe Win32 call.
            Err(format!("LoadLibraryW failed (GetLastError = {})", unsafe { GetLastError() }))
        } else {
            Ok(Self(h))
        }
    }

    /// Resolves `name` and transmutes it to fn-pointer type `T`.
    ///
    /// # Safety
    /// `T` must be the exact `extern "C"` signature of the export.
    unsafe fn sym<T: Copy>(&self, name: &str) -> Result<T, String> {
        assert_eq!(std::mem::size_of::<T>(), std::mem::size_of::<FarProc>());
        let cname: Vec<u8> = name.bytes().chain(std::iter::once(0)).collect();
        let p = GetProcAddress(self.0, cname.as_ptr());
        if p.is_null() {
            Err(format!("missing export `{name}`"))
        } else {
            Ok(std::mem::transmute_copy::<FarProc, T>(&p))
        }
    }
}

impl Drop for Library {
    fn drop(&mut self) {
        // SAFETY: handle came from LoadLibraryW and is freed exactly once.
        unsafe { FreeLibrary(self.0) };
    }
}

struct Core {
    version: FnVersion,
    mem_stats: FnMemStats,
    uptime: FnUptime,
    disk_space: FnDiskSpace,
    math_eval: FnMathEval,
    math_eval_str: FnMathEvalStr,
    contrast: FnContrast,
    fuzzy: FnFuzzy,
    fnv: FnFnv,
}

impl Core {
    fn resolve(lib: &Library) -> Result<Self, String> {
        // SAFETY: signatures transcribed from ferris_core/src/lib.rs + fuzzy.rs.
        unsafe {
            Ok(Self {
                version: lib.sym("ferris_core_version")?,
                mem_stats: lib.sym("ferris_mem_stats")?,
                uptime: lib.sym("ferris_uptime_seconds")?,
                disk_space: lib.sym("ferris_disk_space")?,
                math_eval: lib.sym("ferris_math_eval")?,
                math_eval_str: lib.sym("ferris_math_eval_str")?,
                contrast: lib.sym("ferris_theme_contrast_ratio")?,
                fuzzy: lib.sym("ferris_fuzzy_score")?,
                fnv: lib.sym("ferris_fnv1a64")?,
            })
        }
    }
}

// ---------------------------------------------------------------------------
// Pretty output
// ---------------------------------------------------------------------------

struct Style {
    on: bool,
}

impl Style {
    fn paint(&self, code: &str, s: &str) -> String {
        if self.on {
            format!("\x1b[{code}m{s}\x1b[0m")
        } else {
            s.to_string()
        }
    }
    /// Rust orange (#DEA584 / ferris #F74C00 family).
    fn orange(&self, s: &str) -> String {
        self.paint("38;2;247;76;0;1", s)
    }
    fn peach(&self, s: &str) -> String {
        self.paint("38;2;222;165;132", s)
    }
    fn dim(&self, s: &str) -> String {
        self.paint("2", s)
    }
    fn ok(&self, s: &str) -> String {
        self.paint("38;2;130;200;110;1", s)
    }
    fn bad(&self, s: &str) -> String {
        self.paint("38;2;240;80;80;1", s)
    }
}

fn enable_vt() -> bool {
    if std::env::var_os("NO_COLOR").is_some() {
        return false;
    }
    // SAFETY: plain Win32 console calls with valid out-pointers.
    unsafe {
        SetConsoleOutputCP(65001);
        let h = GetStdHandle(STD_OUTPUT_HANDLE);
        let mut mode = 0u32;
        if GetConsoleMode(h, &mut mode) == 0 {
            // Redirected (pipe/file): still emit ANSI, terminals downstream
            // (Windows Terminal, pwsh) render it fine.
            return true;
        }
        SetConsoleMode(h, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING) != 0 || true
    }
}

fn gib(b: u64) -> String {
    format!("{:.2} GiB", b as f64 / (1u64 << 30) as f64)
}

fn fmt_uptime(s: u64) -> String {
    format!("{}d {:02}h {:02}m {:02}s", s / 86400, (s / 3600) % 24, (s / 60) % 60, s % 60)
}

fn group(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

// ---------------------------------------------------------------------------
// Benchmarks
// ---------------------------------------------------------------------------

struct BenchResult {
    name: &'static str,
    input: String,
    iters: u64,
    ns_per_op: f64,
    checksum: i64,
}

fn bench<F: FnMut() -> i64>(name: &'static str, input: String, iters: u64, mut f: F) -> BenchResult {
    // Warm-up (≈5 %, at least 1k) to settle caches / branch predictors.
    let mut checksum = 0i64;
    for _ in 0..(iters / 20).max(1000) {
        checksum = checksum.wrapping_add(black_box(f()));
    }
    let start = Instant::now();
    for _ in 0..iters {
        checksum = checksum.wrapping_add(black_box(f()));
    }
    let elapsed = start.elapsed();
    BenchResult {
        name,
        input,
        iters,
        ns_per_op: elapsed.as_nanos() as f64 / iters as f64,
        checksum,
    }
}

// ---------------------------------------------------------------------------
// main
// ---------------------------------------------------------------------------

fn default_dll() -> PathBuf {
    // Prefer a DLL next to the exe, else the canonical install path.
    if let Ok(exe) = std::env::current_exe() {
        let p = exe.with_file_name("ferris_core.dll");
        if p.exists() {
            return p;
        }
    }
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default();
    home.join(".config").join("ferris-bar").join("ferris_core.dll")
}

fn main() -> ExitCode {
    let st = Style { on: enable_vt() };
    let mut args = std::env::args().skip(1);
    let dll = args.next().map(PathBuf::from).unwrap_or_else(default_dll);
    let iters: u64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(100_000);

    println!();
    println!("  {}  {}", st.orange("🦀 ferris-bench"), st.dim(concat!("v", env!("CARGO_PKG_VERSION"))));
    println!("  {} {}", st.dim("dll:"), dll.display());

    let lib = match Library::load(&dll) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("  {} {e}", st.bad("✗"));
            return ExitCode::from(2);
        }
    };
    let core = match Core::resolve(&lib) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("  {} {e}", st.bad("✗"));
            return ExitCode::from(3);
        }
    };
    println!("  {} all 9 exports resolved\n", st.ok("✓"));

    let mut failures = 0u32;
    let mut check = |label: &str, ok: bool, value: String| {
        let mark = if ok { st.ok("✓") } else { failures += 1; st.bad("✗") };
        println!("  {mark} {:<28} {}", st.peach(label), value);
    };

    // --- Diagnostics -------------------------------------------------------
    println!("  {}", st.orange("── Diagnostics ─────────────────────────────────────────────"));
    // SAFETY (all calls below): signatures match ABI v200; buffers/out-ptrs
    // are valid locals sized as documented.
    unsafe {
        let v = (core.version)();
        check("ferris_core_version", v == 200, format!("{v} (expected 200)"));

        let mut m = MemStats::default();
        let rc = (core.mem_stats)(&mut m);
        check(
            "ferris_mem_stats",
            rc == 0 && m.total_bytes > 0,
            format!(
                "{} used / {} total ({} free, load {}%)",
                gib(m.used_bytes),
                gib(m.total_bytes),
                gib(m.avail_bytes),
                m.load_percent
            ),
        );

        let up = (core.uptime)();
        check("ferris_uptime_seconds", up > 0, format!("{} ({}s)", fmt_uptime(up), group(up)));

        let path = "C:\\";
        let mut d = DiskStats::default();
        let rc = (core.disk_space)(path.as_ptr(), path.len(), &mut d);
        let used = d.total_bytes.saturating_sub(d.total_free_bytes);
        let pct = if d.total_bytes > 0 { used as f64 * 100.0 / d.total_bytes as f64 } else { 0.0 };
        check(
            "ferris_disk_space(\"C:\\\")",
            rc == 0 && d.total_bytes > 0,
            format!("{} used / {} ({pct:.1}%), {} free", gib(used), gib(d.total_bytes), gib(d.free_bytes_available)),
        );

        let expr = "= (2+3)*sqrt(16)";
        let mut buf = [0u8; 64];
        let n = (core.math_eval_str)(expr.as_ptr(), expr.len(), buf.as_mut_ptr(), buf.len());
        let text = if n >= 0 && (n as usize) < buf.len() {
            String::from_utf8_lossy(&buf[..n as usize]).into_owned()
        } else {
            format!("<err {n}>")
        };
        check("ferris_math_eval_str", text == "20", format!("{expr:?} → {text}"));

        let mut val = 0f64;
        let rc = (core.math_eval)(expr.as_ptr(), expr.len(), &mut val);
        check("ferris_math_eval", rc == 0 && (val - 20.0).abs() < 1e-9, format!("{expr:?} → {val}"));

        let bw = (core.contrast)(0x000000, 0xFFFFFF);
        let theme = (core.contrast)(0xF74C00, 0x1E1E2E);
        check(
            "ferris_theme_contrast_ratio",
            (bw - 21.0).abs() < 0.01 && theme > 1.0,
            format!("#000/#FFF = {bw:.2}:1, #F74C00/#1E1E2E = {theme:.2}:1"),
        );

        let h = (core.fnv)(b"".as_ptr(), 0);
        check("ferris_fnv1a64(\"\")", h == 0xcbf2_9ce4_8422_2325, format!("0x{h:016x} (FNV offset basis)"));

        let s = (core.fuzzy)(b"ff".as_ptr(), 2, b"Firefox".as_ptr(), 7);
        check("ferris_fuzzy_score", s > 0, format!("\"ff\" ~ \"Firefox\" = {s}"));
    }

    // --- Benchmarks --------------------------------------------------------
    println!();
    println!("  {}", st.orange(&format!("── Microbenchmarks ({} iterations) ─────────────────────────", group(iters))));

    let fz_q = "vsc";
    let fz_c = "Visual Studio Code - Insiders";
    let fnv_data = "C:\\Program Files\\Microsoft VS Code\\Code.exe|window-title-clipboard-entry";
    let math_e = "= (2+3)*sqrt(16) + 2^10 / 4";

    let results = vec![
        bench("ferris_fuzzy_score", format!("{fz_q:?} ~ {fz_c:?}"), iters, || unsafe {
            (core.fuzzy)(black_box(fz_q.as_ptr()), fz_q.len(), black_box(fz_c.as_ptr()), fz_c.len()) as i64
        }),
        bench("ferris_fnv1a64", format!("{} bytes", fnv_data.len()), iters, || unsafe {
            (core.fnv)(black_box(fnv_data.as_ptr()), fnv_data.len()) as i64
        }),
        bench("ferris_math_eval", format!("{math_e:?}"), iters, || unsafe {
            let mut v = 0f64;
            let rc = (core.math_eval)(black_box(math_e.as_ptr()), math_e.len(), &mut v);
            rc as i64 + v as i64
        }),
    ];

    let line = "─".repeat(22);
    let sep = format!(
        "  ├{}┼{}┼{}┼{}┤",
        line,
        "─".repeat(12),
        "─".repeat(16),
        "─".repeat(14)
    );
    println!("  ┌{}┬{}┬{}┬{}┐", line, "─".repeat(12), "─".repeat(16), "─".repeat(14));
    println!(
        "  │ {} │ {} │ {} │ {} │",
        st.orange(&format!("{:<20}", "export")),
        st.orange(&format!("{:>10}", "ns/op")),
        st.orange(&format!("{:>14}", "ops/sec")),
        st.orange(&format!("{:>12}", "iterations"))
    );
    println!("{sep}");
    for r in &results {
        let ops = if r.ns_per_op > 0.0 { 1e9 / r.ns_per_op } else { 0.0 };
        println!(
            "  │ {} │ {} │ {} │ {} │",
            st.peach(&format!("{:<20}", r.name)),
            format!("{:>10.1}", r.ns_per_op),
            st.orange(&format!("{:>14}", group(ops as u64))),
            format!("{:>12}", group(r.iters))
        );
    }
    println!("  └{}┴{}┴{}┴{}┘", line, "─".repeat(12), "─".repeat(16), "─".repeat(14));
    for r in &results {
        println!("  {} {:<20} {}  {}", st.dim("·"), r.name, st.dim(&r.input), st.dim(&format!("chk={}", r.checksum)));
    }

    println!();
    drop(lib);
    if failures == 0 {
        println!("  {} all checks passed\n", st.ok("✓"));
        ExitCode::SUCCESS
    } else {
        println!("  {} {failures} check(s) failed\n", st.bad("✗"));
        ExitCode::from(1)
    }
}
