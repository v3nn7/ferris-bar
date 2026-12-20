use std::env;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream};
use std::process;
use std::thread;
use std::time::{Duration, Instant};

#[cfg(windows)]
#[link(name = "iphlpapi")]
extern "system" {
    fn GetAdaptersInfo(adapter_info: *mut u8, size_pointer: *mut u32) -> u32;
    fn GetIfTable(if_table: *mut u8, size_pointer: *mut u32, order: i32) -> u32;
}

const ERROR_SUCCESS: u32 = 0;
const ERROR_BUFFER_OVERFLOW: u32 = 111;
const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
const ERROR_NO_DATA: u32 = 232;

const MAX_ADAPTER_NAME_LENGTH: usize = 256;
const MAX_ADAPTER_DESCRIPTION_LENGTH: usize = 128;
const MAX_ADAPTER_ADDRESS_LENGTH: usize = 8;

const MAX_INTERFACE_NAME_LEN: usize = 256;
const MAXLEN_PHYSADDR: usize = 8;
const MAXLEN_IFDESCR: usize = 256;

const IF_TYPE_OTHER: u32 = 1;
const IF_TYPE_ETHERNET_CSMACD: u32 = 6;
const IF_TYPE_PPP: u32 = 23;
const IF_TYPE_SOFTWARE_LOOPBACK: u32 = 24;
const IF_TYPE_SLIP: u32 = 28;
const IF_TYPE_IEEE80211: u32 = 71;
const IF_TYPE_TUNNEL: u32 = 131;
const IF_TYPE_IEEE1394: u32 = 144;

const IF_OPER_STATUS_CONNECTED: u32 = 4;

#[repr(C)]
#[derive(Clone, Copy)]
struct IpAddressString {
    string: [u8; 16],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct IpAddrString {
    next: *mut IpAddrString,
    ip_address: IpAddressString,
    ip_mask: IpAddressString,
    context: u32,
}

#[repr(C)]
struct IpAdapterInfo {
    next: *mut IpAdapterInfo,
    combo_index: u32,
    adapter_name: [u8; MAX_ADAPTER_NAME_LENGTH + 4],
    description: [u8; MAX_ADAPTER_DESCRIPTION_LENGTH + 4],
    address_length: u32,
    address: [u8; MAX_ADAPTER_ADDRESS_LENGTH],
    index: u32,
    adapter_type: u32,
    dhcp_enabled: u32,
    current_ip_address: *mut IpAddrString,
    ip_address_list: IpAddrString,
    gateway_list: IpAddrString,
    dhcp_server: IpAddrString,
    have_wins: i32,
    primary_wins_server: IpAddrString,
    secondary_wins_server: IpAddrString,
    lease_obtained: i64,
    lease_expires: i64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct MibIfRow {
    wsz_name: [u16; MAX_INTERFACE_NAME_LEN],
    dw_index: u32,
    dw_type: u32,
    dw_mtu: u32,
    dw_speed: u32,
    dw_phys_addr_len: u32,
    b_phys_addr: [u8; MAXLEN_PHYSADDR],
    dw_admin_status: u32,
    dw_oper_status: u32,
    dw_last_change: u32,
    dw_in_octets: u32,
    dw_in_ucast_pkts: u32,
    dw_in_nucast_pkts: u32,
    dw_in_discards: u32,
    dw_in_errors: u32,
    dw_in_unknown_protos: u32,
    dw_out_octets: u32,
    dw_out_ucast_pkts: u32,
    dw_out_nucast_pkts: u32,
    dw_out_discards: u32,
    dw_out_errors: u32,
    dw_out_qlen: u32,
    dw_descr_len: u32,
    b_descr: [u8; MAXLEN_IFDESCR],
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct AdapterInfo {
    name: String,
    adapter_type: String,
    ipv4: String,
    gateway: String,
}

#[derive(Debug, Clone)]
struct SpeedSample {
    rx_bytes_per_sec: f64,
    tx_bytes_per_sec: f64,
    sample_ms: u64,
}

#[derive(Debug, Clone)]
struct StatusResult {
    online: bool,
    host: String,
    port: u16,
    rtt_ms: Option<f64>,
    error: Option<String>,
}

fn c_bytes_to_string(buf: &[u8]) -> String {
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..end]).trim().to_string()
}

fn adapter_type_name(t: u32) -> String {
    match t {
        IF_TYPE_OTHER => "Other".to_string(),
        IF_TYPE_ETHERNET_CSMACD => "Ethernet".to_string(),
        IF_TYPE_PPP => "PPP".to_string(),
        IF_TYPE_SOFTWARE_LOOPBACK => "Loopback".to_string(),
        IF_TYPE_SLIP => "SLIP".to_string(),
        IF_TYPE_IEEE80211 => "Wi-Fi".to_string(),
        IF_TYPE_TUNNEL => "Tunnel".to_string(),
        IF_TYPE_IEEE1394 => "IEEE1394".to_string(),
        other => format!("Type({other})"),
    }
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

fn format_rate(bytes_per_sec: f64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    const KB: f64 = 1024.0;
    if bytes_per_sec >= MB {
        format!("{:.2} MB/s", bytes_per_sec / MB)
    } else {
        format!("{:.2} KB/s", bytes_per_sec / KB)
    }
}

#[cfg(windows)]
fn get_adapters() -> Result<Vec<AdapterInfo>, String> {
    let mut buf_len: u32 = 0;
    let ret = unsafe { GetAdaptersInfo(std::ptr::null_mut(), &mut buf_len) };
    if ret == ERROR_NO_DATA {
        return Ok(Vec::new());
    }
    if ret != ERROR_BUFFER_OVERFLOW && ret != ERROR_SUCCESS {
        return Err(format!("GetAdaptersInfo sizing failed with code {ret}"));
    }

    let mut buffer = vec![0u8; buf_len as usize];
    let ret = unsafe { GetAdaptersInfo(buffer.as_mut_ptr(), &mut buf_len) };
    if ret == ERROR_NO_DATA {
        return Ok(Vec::new());
    }
    if ret != ERROR_SUCCESS {
        return Err(format!("GetAdaptersInfo failed with code {ret}"));
    }

    let mut adapters = Vec::new();
    let mut ptr = buffer.as_ptr() as *const IpAdapterInfo;
    while !ptr.is_null() {
        let info = unsafe { &*ptr };
        let ipv4 = c_bytes_to_string(&info.ip_address_list.ip_address.string);
        let gateway = c_bytes_to_string(&info.gateway_list.ip_address.string);
        let is_active = !ipv4.is_empty() && ipv4 != "0.0.0.0";
        if is_active && info.adapter_type != IF_TYPE_SOFTWARE_LOOPBACK {
            adapters.push(AdapterInfo {
                name: c_bytes_to_string(&info.description),
                adapter_type: adapter_type_name(info.adapter_type),
                ipv4,
                gateway: if gateway.is_empty() || gateway == "0.0.0.0" {
                    "-".to_string()
                } else {
                    gateway
                },
            });
        }
        ptr = info.next;
    }

    Ok(adapters)
}

#[cfg(windows)]
fn read_if_counters() -> Result<Vec<(u32, u32, u32)>, String> {
    let mut buf_len: u32 = 0;
    let ret = unsafe { GetIfTable(std::ptr::null_mut(), &mut buf_len, 0) };
    if ret != ERROR_INSUFFICIENT_BUFFER && ret != ERROR_BUFFER_OVERFLOW && ret != ERROR_SUCCESS {
        return Err(format!("GetIfTable sizing failed with code {ret}"));
    }

    let mut buffer = vec![0u8; (buf_len as usize).saturating_add(4096)];
    buf_len = buffer.len() as u32;
    let ret = unsafe { GetIfTable(buffer.as_mut_ptr(), &mut buf_len, 0) };
    if ret != ERROR_SUCCESS {
        return Err(format!("GetIfTable failed with code {ret}"));
    }

    let count = u32::from_ne_bytes([buffer[0], buffer[1], buffer[2], buffer[3]]) as usize;
    let row_size = std::mem::size_of::<MibIfRow>();
    let base = unsafe { buffer.as_ptr().add(4) as *const MibIfRow };

    let mut counters = Vec::with_capacity(count);
    for i in 0..count {
        let offset = 4 + (i + 1) * row_size;
        if offset > buffer.len() {
            break;
        }
        let row = unsafe { &*base.add(i) };
        if row.dw_type != IF_TYPE_SOFTWARE_LOOPBACK && row.dw_oper_status >= IF_OPER_STATUS_CONNECTED
        {
            counters.push((row.dw_index, row.dw_in_octets, row.dw_out_octets));
        }
    }

    Ok(counters)
}

fn measure_speed(interval_ms: u64) -> Result<SpeedSample, String> {
    let s1 = read_if_counters()?;
    let start = Instant::now();
    thread::sleep(Duration::from_millis(interval_ms));
    let s2 = read_if_counters()?;
    let elapsed = start.elapsed();
    let elapsed_secs = elapsed.as_secs_f64().max(0.001);

    let mut rx_delta: u64 = 0;
    let mut tx_delta: u64 = 0;

    for &(idx2, in2, out2) in &s2 {
        if let Some(&(_, in1, out1)) = s1.iter().find(|&&(idx1, _, _)| idx1 == idx2) {
            rx_delta += in2.wrapping_sub(in1) as u64;
            tx_delta += out2.wrapping_sub(out1) as u64;
        }
    }

    Ok(SpeedSample {
        rx_bytes_per_sec: rx_delta as f64 / elapsed_secs,
        tx_bytes_per_sec: tx_delta as f64 / elapsed_secs,
        sample_ms: elapsed.as_millis() as u64,
    })
}

fn check_status(host: Ipv4Addr, port: u16, timeout_ms: u64) -> StatusResult {
    let addr = SocketAddr::new(IpAddr::V4(host), port);
    let start = Instant::now();
    match TcpStream::connect_timeout(&addr, Duration::from_millis(timeout_ms)) {
        Ok(_stream) => {
            let rtt_ms = start.elapsed().as_secs_f64() * 1000.0;
            StatusResult {
                online: true,
                host: host.to_string(),
                port,
                rtt_ms: Some(rtt_ms),
                error: None,
            }
        }
        Err(e) => StatusResult {
            online: false,
            host: host.to_string(),
            port,
            rtt_ms: None,
            error: Some(e.to_string()),
        },
    }
}

fn print_info(adapters: &[AdapterInfo], json: bool) {
    if json {
        let mut out = String::from("[");
        for (i, a) in adapters.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"name\":\"{}\",\"type\":\"{}\",\"ipv4\":\"{}\",\"gateway\":\"{}\"}}",
                json_escape(&a.name),
                json_escape(&a.adapter_type),
                json_escape(&a.ipv4),
                json_escape(&a.gateway),
            ));
        }
        out.push(']');
        println!("{out}");
    } else if adapters.is_empty() {
        println!("No active adapters found.");
    } else {
        for a in adapters {
            println!(
                "{} | {} | IPv4: {} | Gateway: {}",
                a.name, a.adapter_type, a.ipv4, a.gateway
            );
        }
    }
}

fn print_speed(sample: &SpeedSample, json: bool) {
    let rx_fmt = format_rate(sample.rx_bytes_per_sec);
    let tx_fmt = format_rate(sample.tx_bytes_per_sec);
    if json {
        println!(
            "{{\"rx_bytes_per_sec\":{:.2},\"tx_bytes_per_sec\":{:.2},\"rx_kbps\":{:.2},\"tx_kbps\":{:.2},\"rx\":\"{}\",\"tx\":\"{}\",\"sample_ms\":{}}}",
            sample.rx_bytes_per_sec,
            sample.tx_bytes_per_sec,
            sample.rx_bytes_per_sec / 1024.0,
            sample.tx_bytes_per_sec / 1024.0,
            json_escape(&rx_fmt),
            json_escape(&tx_fmt),
            sample.sample_ms
        );
    } else {
        println!("RX: {} | TX: {} ({}ms)", rx_fmt, tx_fmt, sample.sample_ms);
    }
}

fn print_status(status: &StatusResult, json: bool) {
    if json {
        let rtt_str = match status.rtt_ms {
            Some(ms) => format!("{ms:.2}"),
            None => "null".to_string(),
        };
        let err_str = match &status.error {
            Some(e) => format!("\"{}\"", json_escape(e)),
            None => "null".to_string(),
        };
        println!(
            "{{\"online\":{},\"host\":\"{}\",\"port\":{},\"rtt_ms\":{},\"error\":{}}}",
            status.online,
            json_escape(&status.host),
            status.port,
            rtt_str,
            err_str
        );
    } else if status.online {
        println!(
            "online ({}:{}, {:.2} ms)",
            status.host,
            status.port,
            status.rtt_ms.unwrap_or(0.0)
        );
    } else {
        println!(
            "offline ({}:{}, {})",
            status.host,
            status.port,
            status.error.as_deref().unwrap_or("unreachable")
        );
    }
}

fn print_usage() {
    println!("Usage: ferris-net <info|speed|status> [--json]");
    println!("  info    List active network adapters, type, IPv4, and gateway");
    println!("  speed   Measure 500ms RX/TX throughput delta via GetIfTable");
    println!("  status  Check connectivity to 1.1.1.1:443 (1500ms timeout) and RTT");
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut json = false;
    let mut cmd: Option<&str> = None;

    for arg in &args {
        match arg.as_str() {
            "--json" => json = true,
            "-h" | "--help" => {
                print_usage();
                return;
            }
            s if s.starts_with('-') => {
                eprintln!("Unknown flag: {s}");
                print_usage();
                process::exit(1);
            }
            s => {
                if cmd.is_none() {
                    cmd = Some(s);
                } else {
                    eprintln!("Unexpected argument: {s}");
                    print_usage();
                    process::exit(1);
                }
            }
        }
    }

    match cmd {
        Some("info") => match get_adapters() {
            Ok(adapters) => print_info(&adapters, json),
            Err(e) => {
                eprintln!("Error: {e}");
                process::exit(1);
            }
        },
        Some("speed") => match measure_speed(500) {
            Ok(sample) => print_speed(&sample, json),
            Err(e) => {
                eprintln!("Error: {e}");
                process::exit(1);
            }
        },
        Some("status") => {
            let status = check_status(Ipv4Addr::new(1, 1, 1, 1), 443, 1500);
            print_status(&status, json);
        }
        Some(other) => {
            eprintln!("Unknown subcommand: {other}");
            print_usage();
            process::exit(1);
        }
        None => {
            print_usage();
            process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn win32_struct_sizes_match_x64_abi() {
        if cfg!(target_pointer_width = "64") {
            assert_eq!(std::mem::size_of::<IpAddrString>(), 48);
            assert_eq!(std::mem::size_of::<IpAdapterInfo>(), 704);
        }
        assert_eq!(std::mem::size_of::<MibIfRow>(), 860);
    }

    #[test]
    fn format_rate_switches_units() {
        assert_eq!(format_rate(512.0), "0.50 KB/s");
        assert_eq!(format_rate(1024.0 * 1024.0 * 2.5), "2.50 MB/s");
    }

    #[test]
    fn adapter_types_mapped() {
        assert_eq!(adapter_type_name(IF_TYPE_ETHERNET_CSMACD), "Ethernet");
        assert_eq!(adapter_type_name(IF_TYPE_IEEE80211), "Wi-Fi");
        assert_eq!(adapter_type_name(IF_TYPE_SOFTWARE_LOOPBACK), "Loopback");
    }

    #[test]
    fn json_escape_handles_special_chars() {
        assert_eq!(json_escape("a\"b\\c\n"), "a\\\"b\\\\c\\n");
    }

    #[test]
    fn get_adapters_and_counters_succeed() {
        let adapters = get_adapters().expect("GetAdaptersInfo should succeed");
        let _ = adapters;
        let counters = read_if_counters().expect("GetIfTable should succeed");
        let _ = counters;
    }
}
