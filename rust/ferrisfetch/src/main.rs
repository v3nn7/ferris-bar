use std::env;
use std::ffi::c_void;
use std::io::{self, Write};
use std::mem;
use std::ptr;

// ANSI colors (24-bit truecolor)
const RESET: &str = "\x1b[0m";
const BOLD: &str = "\x1b[1m";
const DIM: &str = "\x1b[2m";
const ORANGE_BRIGHT: &str = "\x1b[38;2;255;95;0m";
const ORANGE_RUST: &str = "\x1b[38;2;224;90;43m";
const EYE_WHITE: &str = "\x1b[1;38;2;255;255;255m";
const LABEL_COLOR: &str = "\x1b[1;38;2;255;120;40m";
const TITLE_USER: &str = "\x1b[1;38;2;255;95;0m";
const TITLE_AT: &str = "\x1b[38;2;180;180;180m";
const TITLE_HOST: &str = "\x1b[1;38;2;255;180;90m";
const SEP_COLOR: &str = "\x1b[38;2;120;70;45m";

// Win32 constants
const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;
const HKEY_LOCAL_MACHINE: isize = 0x8000_0002u32 as isize;
const KEY_READ: u32 = 0x20019;
const ENUM_CURRENT_SETTINGS: u32 = u32::MAX;
const REG_SZ: u32 = 1;
const REG_EXPAND_SZ: u32 = 2;
const REG_DWORD: u32 = 4;

#[repr(C)]
struct MemoryStatusEx {
    dw_length: u32,
    dw_memory_load: u32,
    ull_total_phys: u64,
    ull_avail_phys: u64,
    ull_total_page_file: u64,
    ull_avail_page_file: u64,
    ull_total_virtual: u64,
    ull_avail_virtual: u64,
    ull_avail_extended_virtual: u64,
}

#[repr(C)]
struct DevModeW {
    dm_device_name: [u16; 32],
    dm_spec_version: u16,
    dm_driver_version: u16,
    dm_size: u16,
    dm_driver_extra: u16,
    dm_fields: u32,
    dm_position_x: i32,
    dm_position_y: i32,
    dm_display_orientation: u32,
    dm_display_fixed_output: u32,
    dm_color: i16,
    dm_duplex: i16,
    dm_y_resolution: i16,
    dm_tt_option: i16,
    dm_collate: i16,
    dm_form_name: [u16; 32],
    dm_log_pixels: u16,
    dm_bits_per_pel: u32,
    dm_pels_width: u32,
    dm_pels_height: u32,
    dm_display_flags: u32,
    dm_display_frequency: u32,
    dm_icm_method: u32,
    dm_icm_intent: u32,
    dm_media_type: u32,
    dm_dither_type: u32,
    dm_reserved1: u32,
    dm_reserved2: u32,
    dm_panning_width: u32,
    dm_panning_height: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetStdHandle(n_std_handle: u32) -> *mut c_void;
    fn GetConsoleMode(h_console_handle: *mut c_void, lp_mode: *mut u32) -> i32;
    fn SetConsoleMode(h_console_handle: *mut c_void, dw_mode: u32) -> i32;
    fn GlobalMemoryStatusEx(lp_buffer: *mut MemoryStatusEx) -> i32;
    fn GetDiskFreeSpaceExW(
        lp_directory_name: *const u16,
        lp_free_bytes_available_to_caller: *mut u64,
        lp_total_number_of_bytes: *mut u64,
        lp_total_number_of_free_bytes: *mut u64,
    ) -> i32;
    fn GetTickCount64() -> u64;
    fn GetComputerNameW(lp_buffer: *mut u16, n_size: *mut u32) -> i32;
}

#[link(name = "advapi32")]
extern "system" {
    fn RegOpenKeyExW(
        h_key: isize,
        lp_sub_key: *const u16,
        ul_options: u32,
        sam_desired: u32,
        phk_result: *mut isize,
    ) -> i32;
    fn RegQueryValueExW(
        h_key: isize,
        lp_value_name: *const u16,
        lp_reserved: *mut u32,
        lp_type: *mut u32,
        lp_data: *mut u8,
        lpcb_data: *mut u32,
    ) -> i32;
    fn RegCloseKey(h_key: isize) -> i32;
    fn GetUserNameW(lp_buffer: *mut u16, pcb_buffer: *mut u32) -> i32;
}

#[link(name = "user32")]
extern "system" {
    fn EnumDisplaySettingsW(
        lpsz_device_name: *const u16,
        i_mode_num: u32,
        lp_dev_mode: *mut DevModeW,
    ) -> i32;
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn enable_vt_mode() {
    unsafe {
        let handle = GetStdHandle(STD_OUTPUT_HANDLE);
        if handle.is_null() || handle == (-1isize as *mut c_void) {
            return;
        }
        let mut mode: u32 = 0;
        if GetConsoleMode(handle, &mut mode) != 0 {
            let _ = SetConsoleMode(handle, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING);
        }
    }
}

fn reg_read_string(subkey: &str, value_name: &str) -> Option<String> {
    let subkey_w = to_wide(subkey);
    let val_w = to_wide(value_name);
    let mut hkey: isize = 0;
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            subkey_w.as_ptr(),
            0,
            KEY_READ,
            &mut hkey,
        )
    };
    if status != 0 {
        return None;
    }

    let mut reg_type: u32 = 0;
    let mut size: u32 = 0;
    let status = unsafe {
        RegQueryValueExW(
            hkey,
            val_w.as_ptr(),
            ptr::null_mut(),
            &mut reg_type,
            ptr::null_mut(),
            &mut size,
        )
    };
    if status != 0 || (reg_type != REG_SZ && reg_type != REG_EXPAND_SZ) || size == 0 {
        unsafe { RegCloseKey(hkey) };
        return None;
    }

    let mut buf = vec![0u8; size as usize];
    let status = unsafe {
        RegQueryValueExW(
            hkey,
            val_w.as_ptr(),
            ptr::null_mut(),
            &mut reg_type,
            buf.as_mut_ptr(),
            &mut size,
        )
    };
    unsafe { RegCloseKey(hkey) };
    if status != 0 {
        return None;
    }

    let units: Vec<u16> = buf[..size as usize]
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let end = units.iter().position(|&c| c == 0).unwrap_or(units.len());
    Some(String::from_utf16_lossy(&units[..end]).trim().to_string())
}

fn reg_read_dword(subkey: &str, value_name: &str) -> Option<u32> {
    let subkey_w = to_wide(subkey);
    let val_w = to_wide(value_name);
    let mut hkey: isize = 0;
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            subkey_w.as_ptr(),
            0,
            KEY_READ,
            &mut hkey,
        )
    };
    if status != 0 {
        return None;
    }

    let mut reg_type: u32 = 0;
    let mut val: u32 = 0;
    let mut size: u32 = mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegQueryValueExW(
            hkey,
            val_w.as_ptr(),
            ptr::null_mut(),
            &mut reg_type,
            &mut val as *mut u32 as *mut u8,
            &mut size,
        )
    };
    unsafe { RegCloseKey(hkey) };
    if status == 0 && reg_type == REG_DWORD {
        Some(val)
    } else {
        None
    }
}

fn get_username() -> String {
    let mut buf = [0u16; 257];
    let mut len = buf.len() as u32;
    if unsafe { GetUserNameW(buf.as_mut_ptr(), &mut len) } != 0 && len > 0 {
        let end = (len as usize).saturating_sub(1);
        return String::from_utf16_lossy(&buf[..end]);
    }
    env::var("USERNAME").unwrap_or_else(|_| "user".to_string())
}

fn get_hostname() -> String {
    let mut buf = [0u16; 64];
    let mut len = buf.len() as u32;
    if unsafe { GetComputerNameW(buf.as_mut_ptr(), &mut len) } != 0 && len > 0 {
        return String::from_utf16_lossy(&buf[..len as usize]);
    }
    env::var("COMPUTERNAME").unwrap_or_else(|_| "localhost".to_string())
}

fn get_os_info() -> String {
    const KEY: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let mut product = reg_read_string(KEY, "ProductName").unwrap_or_else(|| "Windows".to_string());
    let display_ver = reg_read_string(KEY, "DisplayVersion").unwrap_or_default();
    let build = reg_read_string(KEY, "CurrentBuildNumber").unwrap_or_default();
    let ubr = reg_read_dword(KEY, "UBR");

    // Windows 11 keeps "Windows 10" in ProductName for compatibility; adjust for build >= 22000.
    if let Ok(build_num) = build.parse::<u32>() {
        if build_num >= 22000 && product.contains("Windows 10") {
            product = product.replace("Windows 10", "Windows 11");
        }
    }

    let mut out = product;
    if !display_ver.is_empty() {
        out.push(' ');
        out.push_str(&display_ver);
    }
    if !build.is_empty() {
        out.push_str(" (Build ");
        out.push_str(&build);
        if let Some(rev) = ubr {
            out.push('.');
            out.push_str(&rev.to_string());
        }
        out.push(')');
    }
    out
}

fn get_cpu_info() -> String {
    const KEY: &str = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0";
    reg_read_string(KEY, "ProcessorNameString")
        .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
        .unwrap_or_else(|| "Unknown CPU".to_string())
}

fn get_ram_info() -> (f64, f64, u32) {
    let mut status: MemoryStatusEx = unsafe { mem::zeroed() };
    status.dw_length = mem::size_of::<MemoryStatusEx>() as u32;
    if unsafe { GlobalMemoryStatusEx(&mut status) } == 0 {
        return (0.0, 0.0, 0);
    }
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    let total = status.ull_total_phys as f64 / GIB;
    let used = (status.ull_total_phys.saturating_sub(status.ull_avail_phys)) as f64 / GIB;
    let pct = if status.ull_total_phys > 0 {
        ((status.ull_total_phys - status.ull_avail_phys) as f64 / status.ull_total_phys as f64
            * 100.0)
            .round() as u32
    } else {
        0
    };
    (used, total, pct)
}

fn get_disk_info(drive: &str) -> (f64, f64, u32) {
    let path_w = to_wide(drive);
    let mut avail: u64 = 0;
    let mut total: u64 = 0;
    let mut free: u64 = 0;
    if unsafe { GetDiskFreeSpaceExW(path_w.as_ptr(), &mut avail, &mut total, &mut free) } == 0 {
        return (0.0, 0.0, 0);
    }
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    let used_bytes = total.saturating_sub(free);
    let total_gib = total as f64 / GIB;
    let used_gib = used_bytes as f64 / GIB;
    let pct = if total > 0 {
        (used_bytes as f64 / total as f64 * 100.0).round() as u32
    } else {
        0
    };
    (used_gib, total_gib, pct)
}

fn format_uptime(ms: u64) -> String {
    let total_secs = ms / 1000;
    let days = total_secs / 86_400;
    let hours = (total_secs % 86_400) / 3_600;
    let mins = (total_secs % 3_600) / 60;
    let secs = total_secs % 60;

    let mut parts = Vec::new();
    if days > 0 {
        parts.push(format!("{days}d"));
    }
    if hours > 0 || days > 0 {
        parts.push(format!("{hours}h"));
    }
    if mins > 0 || hours > 0 || days > 0 {
        parts.push(format!("{mins}m"));
    }
    if parts.is_empty() {
        parts.push(format!("{secs}s"));
    }
    parts.join(" ")
}

fn get_display_info() -> String {
    let mut dm: DevModeW = unsafe { mem::zeroed() };
    dm.dm_size = mem::size_of::<DevModeW>() as u16;
    if unsafe { EnumDisplaySettingsW(ptr::null(), ENUM_CURRENT_SETTINGS, &mut dm) } != 0 {
        if dm.dm_display_frequency > 0 {
            format!(
                "{}x{} @ {}Hz",
                dm.dm_pels_width, dm.dm_pels_height, dm.dm_display_frequency
            )
        } else {
            format!("{}x{}", dm.dm_pels_width, dm.dm_pels_height)
        }
    } else {
        "Unknown".to_string()
    }
}

struct SysInfo {
    user: String,
    host: String,
    os: String,
    shell: String,
    bar: String,
    cpu: String,
    ram_used_gib: f64,
    ram_total_gib: f64,
    ram_pct: u32,
    disk_used_gib: f64,
    disk_total_gib: f64,
    disk_pct: u32,
    uptime_ms: u64,
    uptime: String,
    display: String,
    rust: String,
}

impl SysInfo {
    fn collect() -> Self {
        let (ram_used_gib, ram_total_gib, ram_pct) = get_ram_info();
        let (disk_used_gib, disk_total_gib, disk_pct) = get_disk_info("C:\\");
        let uptime_ms = unsafe { GetTickCount64() };
        Self {
            user: get_username(),
            host: get_hostname(),
            os: get_os_info(),
            shell: "ferris-sh (Rust)".to_string(),
            bar: "FerrisBar v3 + Core Rust v200".to_string(),
            cpu: get_cpu_info(),
            ram_used_gib,
            ram_total_gib,
            ram_pct,
            disk_used_gib,
            disk_total_gib,
            disk_pct,
            uptime_ms,
            uptime: format_uptime(uptime_ms),
            display: get_display_info(),
            rust: "ferris-sh / ferrisfetch native".to_string(),
        }
    }
}

/// Ferris the Rust crab ASCII art made purely out of digits (0, 1, 2, 3, 7, 8, 9) and spaces.
/// Eye rows (indices 5 and 6) have white `00` eyes at specific column ranges.
const FERRIS_ART: &[&str] = &[
    "     123                  321     ",
    "    78982     23332      28987    ",
    "   789 98   238888832   89 987    ",
    "   789012 2388888888832 210987    ",
    "    3890138888888888888310983     ",
    "     38908888008880088880983      ",
    "      380888800888008888083       ",
    "   123890888888888888888098321    ",
    "  78901238888883338888883210987   ",
    " 789 21038888888888888883012 987  ",
    "789   98 238888888888832 89   987 ",
    "78     8  3233333333323  8     87 ",
    "           78  78  87  87         ",
];

/// Compact Ferris art (pure digits 0, 1, 2, 3, 7, 8, 9 and spaces).
const FERRIS_COMPACT: &[&str] = &[
    "  123        321  ",
    " 78 92 2332 29 87 ",
    " 7890138888310987 ",
    "  38988008008983  ",
    " 7890888888880987 ",
    " 78 2388888832 87 ",
    "     78 78 87     ",
];

fn colorize_art_line(line: &str, row: usize, compact: bool, use_color: bool) -> String {
    if !use_color {
        return line.to_string();
    }

    let eye_ranges: &[(usize, usize)] = if compact {
        if row == 3 {
            &[(7, 9), (10, 12)]
        } else {
            &[]
        }
    } else if row == 5 || row == 6 {
        &[(13, 15), (18, 20)]
    } else {
        &[]
    };

    let mut out = String::with_capacity(line.len() + 64);
    let mut current_style = "";
    for (idx, ch) in line.chars().enumerate() {
        if ch == ' ' {
            if !current_style.is_empty() {
                out.push_str(RESET);
                current_style = "";
            }
            out.push(' ');
            continue;
        }
        let is_eye = eye_ranges
            .iter()
            .any(|&(start, end)| idx >= start && idx < end && ch == '0');
        let style = if is_eye {
            EYE_WHITE
        } else if ch == '8' || ch == '9' {
            ORANGE_BRIGHT
        } else {
            ORANGE_RUST
        };
        if style != current_style {
            out.push_str(style);
            current_style = style;
        }
        out.push(ch);
    }
    if !current_style.is_empty() {
        out.push_str(RESET);
    }
    out
}

fn palette_strip(use_color: bool) -> String {
    if !use_color {
        return "### ### ### ### ### ### ### ###".to_string();
    }
    let colors: &[(u8, u8, u8)] = &[
        (255, 95, 0),
        (224, 90, 43),
        (255, 160, 60),
        (255, 210, 90),
        (120, 210, 120),
        (90, 190, 255),
        (180, 130, 255),
        (240, 240, 245),
    ];
    let mut s = String::new();
    for (i, &(r, g, b)) in colors.iter().enumerate() {
        if i > 0 {
            s.push(' ');
        }
        s.push_str(&format!("\x1b[48;2;{r};{g};{b}m   \x1b[0m"));
    }
    s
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

fn render_json(info: &SysInfo) -> String {
    format!(
        concat!(
            "{{\n",
            "  \"user\": \"{}\",\n",
            "  \"host\": \"{}\",\n",
            "  \"os\": \"{}\",\n",
            "  \"shell\": \"{}\",\n",
            "  \"bar\": \"{}\",\n",
            "  \"cpu\": \"{}\",\n",
            "  \"ram_used_gib\": {:.2},\n",
            "  \"ram_total_gib\": {:.2},\n",
            "  \"ram_percent\": {},\n",
            "  \"disk_used_gib\": {:.2},\n",
            "  \"disk_total_gib\": {:.2},\n",
            "  \"disk_percent\": {},\n",
            "  \"uptime_ms\": {},\n",
            "  \"uptime\": \"{}\",\n",
            "  \"display\": \"{}\",\n",
            "  \"rust\": \"{}\"\n",
            "}}"
        ),
        json_escape(&info.user),
        json_escape(&info.host),
        json_escape(&info.os),
        json_escape(&info.shell),
        json_escape(&info.bar),
        json_escape(&info.cpu),
        info.ram_used_gib,
        info.ram_total_gib,
        info.ram_pct,
        info.disk_used_gib,
        info.disk_total_gib,
        info.disk_pct,
        info.uptime_ms,
        json_escape(&info.uptime),
        json_escape(&info.display),
        json_escape(&info.rust),
    )
}

fn render_text(info: &SysInfo, use_color: bool, compact: bool) -> String {
    let title_plain = format!("{}@{}", info.user, info.host);
    let sep_plain = "-".repeat(title_plain.len().max(16));

    let title = if use_color {
        format!("{TITLE_USER}{}{RESET}{TITLE_AT}@{RESET}{TITLE_HOST}{}{RESET}", info.user, info.host)
    } else {
        title_plain
    };
    let sep = if use_color {
        format!("{SEP_COLOR}{sep_plain}{RESET}")
    } else {
        sep_plain
    };

    let fmt_kv = |label: &str, value: &str| -> String {
        if use_color {
            format!("{LABEL_COLOR}{label:<9}{RESET}{value}")
        } else {
            format!("{label:<9}{value}")
        }
    };

    let ram = format!("{:.1} / {:.1} GiB ({}%)", info.ram_used_gib, info.ram_total_gib, info.ram_pct);
    let disk = format!("{:.1} / {:.1} GiB ({}%)", info.disk_used_gib, info.disk_total_gib, info.disk_pct);

    let art = if compact { FERRIS_COMPACT } else { FERRIS_ART };
    let art_width = art.first().map(|l| l.len()).unwrap_or(0);
    let gap = if compact { "  " } else { "   " };

    let right: Vec<String> = if compact {
        vec![
            title,
            sep,
            fmt_kv("OS:", &info.os),
            fmt_kv("CPU:", &info.cpu),
            fmt_kv("RAM:", &ram),
            fmt_kv("Disk:", &disk),
            fmt_kv("Uptime:", &info.uptime),
            palette_strip(use_color),
        ]
    } else {
        vec![
            title,
            sep,
            fmt_kv("OS:", &info.os),
            fmt_kv("Shell:", &info.shell),
            fmt_kv("Bar:", &info.bar),
            fmt_kv("CPU:", &info.cpu),
            fmt_kv("RAM:", &ram),
            fmt_kv("Disk:", &disk),
            fmt_kv("Uptime:", &info.uptime),
            fmt_kv("Display:", &info.display),
            fmt_kv("Rust:", &info.rust),
            String::new(),
            palette_strip(use_color),
        ]
    };

    let _ = (BOLD, DIM); // reserved for future styling

    let rows = art.len().max(right.len());
    let mut out = String::with_capacity(2048);
    for i in 0..rows {
        let left = if i < art.len() {
            colorize_art_line(art[i], i, compact, use_color)
        } else {
            " ".repeat(art_width)
        };
        let r = right.get(i).map(|s| s.as_str()).unwrap_or("");
        if r.is_empty() {
            out.push_str(&left);
        } else {
            out.push_str(&left);
            out.push_str(gap);
            out.push_str(r);
        }
        out.push('\n');
    }
    out
}

fn main() {
    let mut no_color = false;
    let mut compact = false;
    let mut as_json = false;

    for arg in env::args().skip(1) {
        match arg.as_str() {
            "--no-color" => no_color = true,
            "--compact" => compact = true,
            "--json" => as_json = true,
            "-h" | "--help" => {
                println!("ferrisfetch - fast native Rust system info fetcher");
                println!("Usage: ferrisfetch [--no-color] [--compact] [--json]");
                return;
            }
            _ => {}
        }
    }

    if env::var_os("NO_COLOR").is_some() {
        no_color = true;
    }

    let info = SysInfo::collect();
    if as_json {
        let _ = writeln!(io::stdout().lock(), "{}", render_json(&info));
        return;
    }

    let use_color = !no_color;
    if use_color {
        enable_vt_mode();
    }

    let rendered = render_text(&info, use_color, compact);
    let _ = io::stdout().lock().write_all(rendered.as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ferris_art_uses_only_allowed_digits_and_spaces() {
        let allowed = [' ', '0', '1', '2', '3', '7', '8', '9'];
        for (row, line) in FERRIS_ART.iter().enumerate() {
            for ch in line.chars() {
                assert!(
                    allowed.contains(&ch),
                    "row {row} contains disallowed char {ch:?}"
                );
            }
        }
        for (row, line) in FERRIS_COMPACT.iter().enumerate() {
            for ch in line.chars() {
                assert!(
                    allowed.contains(&ch),
                    "compact row {row} contains disallowed char {ch:?}"
                );
            }
        }
    }

    #[test]
    fn ferris_art_lines_have_uniform_width() {
        let w = FERRIS_ART[0].len();
        for (row, line) in FERRIS_ART.iter().enumerate() {
            assert_eq!(line.len(), w, "row {row} width mismatch");
        }
        let cw = FERRIS_COMPACT[0].len();
        for (row, line) in FERRIS_COMPACT.iter().enumerate() {
            assert_eq!(line.len(), cw, "compact row {row} width mismatch");
        }
    }

    #[test]
    fn format_uptime_works() {
        assert_eq!(format_uptime(5_000), "5s");
        assert_eq!(format_uptime(125_000), "2m");
        assert_eq!(format_uptime(3_720_000), "1h 2m");
        assert_eq!(format_uptime(90_060_000), "1d 1h 1m");
    }

    #[test]
    fn json_escape_handles_special_chars() {
        assert_eq!(json_escape("a\"b\\c\n"), "a\\\"b\\\\c\\n");
    }

    #[test]
    fn devmodew_size_is_220() {
        assert_eq!(mem::size_of::<DevModeW>(), 220);
    }

    #[test]
    fn render_modes_produce_expected_content() {
        let info = SysInfo::collect();
        let plain = render_text(&info, false, false);
        assert!(!plain.contains("\x1b["));
        assert!(plain.contains("ferris-sh (Rust)"));
        assert!(plain.contains("FerrisBar v3 + Core Rust v200"));

        let compact = render_text(&info, false, true);
        assert!(compact.contains("OS:"));
        assert!(compact.contains("RAM:"));

        let json = render_json(&info);
        assert!(json.starts_with('{') && json.ends_with('}'));
        assert!(json.contains("\"shell\": \"ferris-sh (Rust)\""));
    }
}
