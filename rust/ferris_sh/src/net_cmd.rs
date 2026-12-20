//! Built-in zero-dependency network probe commands: `tcpping` and `resolve`.

use std::net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

use crate::color;

const DEFAULT_PORT: u16 = 443;
const DEFAULT_COUNT: u32 = 4;
const DEFAULT_TIMEOUT: Duration = Duration::from_millis(1500);
const PROBE_INTERVAL: Duration = Duration::from_millis(200);

/// Dispatch `tcpping` or `resolve` if `argv[0]` matches.
///
/// Returns `None` when the command is not handled by this module.
pub fn try_run(argv: &[String]) -> Option<i32> {
    let cmd = argv.first()?.as_str();
    match cmd {
        "tcpping" => Some(cmd_tcpping(&argv[1..])),
        "resolve" => Some(cmd_resolve(&argv[1..])),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct TcpPingArgs {
    host: String,
    port: u16,
    count: u32,
    timeout: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct RttStats {
    min_ms: f64,
    avg_ms: f64,
    max_ms: f64,
}

/// Parse a `host`, `host:port`, `[ipv6]`, `[ipv6]:port`, or bare `ipv6` target.
fn parse_host_port(raw: &str, default_port: u16) -> Result<(String, u16), String> {
    let s = raw.trim();
    if s.is_empty() {
        return Err("host cannot be empty".to_owned());
    }

    // Bracketed IPv6: [::1] or [::1]:443
    if let Some(rest) = s.strip_prefix('[') {
        let close = rest
            .find(']')
            .ok_or_else(|| format!("unclosed '[' in host '{s}'"))?;
        let host = &rest[..close];
        if host.is_empty() {
            return Err(format!("empty IPv6 host in '{s}'"));
        }
        let after = &rest[close + 1..];
        if after.is_empty() {
            return Ok((host.to_owned(), default_port));
        }
        let port_str = after
            .strip_prefix(':')
            .ok_or_else(|| format!("invalid suffix '{after}' in '{s}'"))?;
        let port = parse_port(port_str)?;
        return Ok((host.to_owned(), port));
    }

    // If multiple colons exist without brackets, treat as a bare IPv6 literal.
    if s.matches(':').count() > 1 {
        if s.parse::<std::net::Ipv6Addr>().is_ok() {
            return Ok((s.to_owned(), default_port));
        }
        return Err(format!("invalid IPv6 host '{s}' (try [{s}]:port)"));
    }

    // Single colon: host:port
    if let Some((host, port_str)) = s.rsplit_once(':') {
        if host.is_empty() {
            return Err(format!("missing host in '{s}'"));
        }
        let port = parse_port(port_str)?;
        return Ok((host.to_owned(), port));
    }

    Ok((s.to_owned(), default_port))
}

fn parse_port(port_str: &str) -> Result<u16, String> {
    if port_str.is_empty() {
        return Err("port cannot be empty".to_owned());
    }
    let port: u16 = port_str
        .parse()
        .map_err(|_| format!("invalid port '{port_str}' (expected 1..=65535)"))?;
    if port == 0 {
        return Err("port must be in 1..=65535".to_owned());
    }
    Ok(port)
}

fn parse_tcpping_args(args: &[String]) -> Result<TcpPingArgs, String> {
    if args.is_empty() {
        return Err("usage: tcpping <host[:port]> [count]".to_owned());
    }
    if args.len() > 2 {
        return Err("usage: tcpping <host[:port]> [count]".to_owned());
    }

    let (host, port) = parse_host_port(&args[0], DEFAULT_PORT)?;
    let count = if let Some(c_str) = args.get(1) {
        let c: u32 = c_str
            .parse()
            .map_err(|_| format!("invalid count '{c_str}' (expected positive integer)"))?;
        if c == 0 {
            return Err("count must be at least 1".to_owned());
        }
        c
    } else {
        DEFAULT_COUNT
    };

    Ok(TcpPingArgs {
        host,
        port,
        count,
        timeout: DEFAULT_TIMEOUT,
    })
}

fn parse_resolve_args(args: &[String]) -> Result<String, String> {
    if args.len() != 1 {
        return Err("usage: resolve <host>".to_owned());
    }
    let (host, _port) = parse_host_port(&args[0], 0)?;
    Ok(host)
}

fn resolve_ips(host: &str) -> Result<Vec<IpAddr>, String> {
    let addrs = (host, 0u16)
        .to_socket_addrs()
        .map_err(|e| format!("could not resolve '{host}': {e}"))?;

    let mut unique = Vec::new();
    for sa in addrs {
        let ip = sa.ip();
        if !unique.contains(&ip) {
            unique.push(ip);
        }
    }

    if unique.is_empty() {
        return Err(format!("no addresses found for '{host}'"));
    }
    Ok(unique)
}

fn resolve_target(host: &str, port: u16) -> Result<SocketAddr, String> {
    let mut addrs = (host, port)
        .to_socket_addrs()
        .map_err(|e| format!("could not resolve '{host}:{port}': {e}"))?;
    addrs
        .next()
        .ok_or_else(|| format!("no addresses found for '{host}:{port}'"))
}

fn compute_rtt_stats(samples_ms: &[f64]) -> Option<RttStats> {
    if samples_ms.is_empty() {
        return None;
    }
    let mut min_ms = f64::INFINITY;
    let mut max_ms = f64::NEG_INFINITY;
    let mut sum = 0.0;
    for &s in samples_ms {
        if s < min_ms {
            min_ms = s;
        }
        if s > max_ms {
            max_ms = s;
        }
        sum += s;
    }
    Some(RttStats {
        min_ms,
        avg_ms: sum / (samples_ms.len() as f64),
        max_ms,
    })
}

fn format_display_target(host: &str, port: u16) -> String {
    if host.contains(':') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    }
}

fn cmd_tcpping(args: &[String]) -> i32 {
    let cfg = match parse_tcpping_args(args) {
        Ok(c) => c,
        Err(msg) => {
            eprintln!("tcpping: {msg}");
            return 2;
        }
    };

    let target_label = format_display_target(&cfg.host, cfg.port);
    let addr = match resolve_target(&cfg.host, cfg.port) {
        Ok(a) => a,
        Err(msg) => {
            eprintln!("tcpping: {msg}");
            return 1;
        }
    };

    println!(
        "{} {} ({}) count={} timeout={}ms",
        color::rust("tcpping"),
        target_label,
        color::dim(&addr.to_string()),
        cfg.count,
        cfg.timeout.as_millis()
    );

    let mut samples_ms = Vec::with_capacity(cfg.count as usize);
    for seq in 1..=cfg.count {
        let start = Instant::now();
        match TcpStream::connect_timeout(&addr, cfg.timeout) {
            Ok(stream) => {
                let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
                drop(stream);
                samples_ms.push(elapsed_ms);
                println!(
                    "  seq={seq} {} {} {:.2} ms",
                    color::green("connected"),
                    addr,
                    elapsed_ms
                );
            }
            Err(err) => {
                let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
                println!(
                    "  seq={seq} {} {} ({err}) {:.2} ms",
                    color::red("failed"),
                    addr,
                    elapsed_ms
                );
            }
        }

        if seq < cfg.count {
            std::thread::sleep(PROBE_INTERVAL);
        }
    }

    let ok_count = samples_ms.len() as u32;
    let lost = cfg.count - ok_count;
    let loss_pct = (lost as f64 / cfg.count as f64) * 100.0;

    println!(
        "--- {} summary: {} sent, {} succeeded, {} failed ({:.1}% loss) ---",
        target_label, cfg.count, ok_count, lost, loss_pct
    );

    if let Some(stats) = compute_rtt_stats(&samples_ms) {
        println!(
            "  rtt min/avg/max = {:.2} / {:.2} / {:.2} ms",
            stats.min_ms, stats.avg_ms, stats.max_ms
        );
        0
    } else {
        1
    }
}

fn cmd_resolve(args: &[String]) -> i32 {
    let host = match parse_resolve_args(args) {
        Ok(h) => h,
        Err(msg) => {
            eprintln!("resolve: {msg}");
            return 2;
        }
    };

    match resolve_ips(&host) {
        Ok(ips) => {
            println!("{} {}", color::rust(&host), color::dim(&format!("({} addr)", ips.len())));
            for ip in ips {
                let family = if ip.is_ipv4() { "IPv4" } else { "IPv6" };
                println!("  {} {}", color::cyan(family), ip);
            }
            0
        }
        Err(msg) => {
            eprintln!("resolve: {msg}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(val: &str) -> String {
        val.to_owned()
    }

    #[test]
    fn parse_host_port_variants() {
        assert_eq!(parse_host_port("example.com", 443).unwrap(), (s("example.com"), 443));
        assert_eq!(parse_host_port("example.com:80", 443).unwrap(), (s("example.com"), 80));
        assert_eq!(parse_host_port("127.0.0.1:8080", 443).unwrap(), (s("127.0.0.1"), 8080));
        assert_eq!(parse_host_port("[::1]", 443).unwrap(), (s("::1"), 443));
        assert_eq!(parse_host_port("[::1]:8443", 443).unwrap(), (s("::1"), 8443));
        assert_eq!(parse_host_port("::1", 443).unwrap(), (s("::1"), 443));
        assert_eq!(parse_host_port("  localhost:22  ", 443).unwrap(), (s("localhost"), 22));
    }

    #[test]
    fn parse_host_port_rejects_invalid() {
        assert!(parse_host_port("", 443).is_err());
        assert!(parse_host_port("   ", 443).is_err());
        assert!(parse_host_port(":443", 443).is_err());
        assert!(parse_host_port("example.com:", 443).is_err());
        assert!(parse_host_port("example.com:0", 443).is_err());
        assert!(parse_host_port("example.com:70000", 443).is_err());
        assert!(parse_host_port("example.com:abc", 443).is_err());
        assert!(parse_host_port("[::1", 443).is_err());
        assert!(parse_host_port("[]:443", 443).is_err());
        assert!(parse_host_port("[::1]extra", 443).is_err());
        assert!(parse_host_port("[::1]:0", 443).is_err());
    }

    #[test]
    fn parse_tcpping_args_defaults_and_overrides() {
        let cfg = parse_tcpping_args(&[s("example.com")]).unwrap();
        assert_eq!(
            cfg,
            TcpPingArgs {
                host: s("example.com"),
                port: 443,
                count: 4,
                timeout: Duration::from_millis(1500),
            }
        );

        let cfg2 = parse_tcpping_args(&[s("127.0.0.1:8080"), s("6")]).unwrap();
        assert_eq!(cfg2.host, "127.0.0.1");
        assert_eq!(cfg2.port, 8080);
        assert_eq!(cfg2.count, 6);
        assert_eq!(cfg2.timeout, Duration::from_millis(1500));
    }

    #[test]
    fn parse_tcpping_args_rejects_invalid() {
        assert!(parse_tcpping_args(&[]).is_err());
        assert!(parse_tcpping_args(&[s("a"), s("2"), s("extra")]).is_err());
        assert!(parse_tcpping_args(&[s("example.com"), s("0")]).is_err());
        assert!(parse_tcpping_args(&[s("example.com"), s("-1")]).is_err());
        assert!(parse_tcpping_args(&[s("example.com"), s("xyz")]).is_err());
    }

    #[test]
    fn parse_resolve_args_validation() {
        assert_eq!(parse_resolve_args(&[s("localhost")]).unwrap(), "localhost");
        assert_eq!(parse_resolve_args(&[s("[::1]:443")]).unwrap(), "::1");
        assert!(parse_resolve_args(&[]).is_err());
        assert!(parse_resolve_args(&[s("a"), s("b")]).is_err());
    }

    #[test]
    fn compute_rtt_stats_works() {
        assert_eq!(compute_rtt_stats(&[]), None);
        let stats = compute_rtt_stats(&[10.0, 20.0, 30.0]).unwrap();
        assert!((stats.min_ms - 10.0).abs() < 1e-9);
        assert!((stats.avg_ms - 20.0).abs() < 1e-9);
        assert!((stats.max_ms - 30.0).abs() < 1e-9);
    }

    #[test]
    fn try_run_dispatch_and_usage_errors() {
        assert_eq!(try_run(&[]), None);
        assert_eq!(try_run(&[s("ls")]), None);
        assert_eq!(try_run(&[s("tcpping")]), Some(2));
        assert_eq!(try_run(&[s("resolve")]), Some(2));
        assert_eq!(try_run(&[s("resolve"), s("127.0.0.1")]), Some(0));
    }

    #[test]
    fn format_display_target_brackets_ipv6() {
        assert_eq!(format_display_target("example.com", 443), "example.com:443");
        assert_eq!(format_display_target("::1", 443), "[::1]:443");
    }
}
