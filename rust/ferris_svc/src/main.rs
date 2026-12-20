use std::env;
use std::ffi::c_void;
use std::fmt::Write as _;
use std::io;
use std::process::ExitCode;
use std::ptr;

type ScHandleRaw = *mut c_void;

const SC_MANAGER_ENUMERATE_SERVICE: u32 = 0x0004;
const SC_ENUM_PROCESS_INFO: u32 = 0;
const SERVICE_WIN32: u32 = 0x0000_0030;
const SERVICE_STATE_ALL: u32 = 0x0000_0003;
const ERROR_MORE_DATA: i32 = 234;

const SERVICE_STOPPED: u32 = 1;
const SERVICE_START_PENDING: u32 = 2;
const SERVICE_STOP_PENDING: u32 = 3;
const SERVICE_RUNNING: u32 = 4;
const SERVICE_CONTINUE_PENDING: u32 = 5;
const SERVICE_PAUSE_PENDING: u32 = 6;
const SERVICE_PAUSED: u32 = 7;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct ServiceStatusProcess {
    dw_service_type: u32,
    dw_current_state: u32,
    dw_controls_accepted: u32,
    dw_win32_exit_code: u32,
    dw_service_specific_exit_code: u32,
    dw_check_point: u32,
    dw_wait_hint: u32,
    dw_process_id: u32,
    dw_service_flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct EnumServiceStatusProcessW {
    lp_service_name: *mut u16,
    lp_display_name: *mut u16,
    service_status_process: ServiceStatusProcess,
}

#[cfg(windows)]
#[link(name = "advapi32")]
extern "system" {
    fn OpenSCManagerW(
        lp_machine_name: *const u16,
        lp_database_name: *const u16,
        dw_desired_access: u32,
    ) -> ScHandleRaw;

    fn CloseServiceHandle(h_sc_object: ScHandleRaw) -> i32;

    fn EnumServicesStatusExW(
        h_sc_manager: ScHandleRaw,
        info_level: u32,
        dw_service_type: u32,
        dw_service_state: u32,
        lp_services: *mut u8,
        cb_buf_size: u32,
        pcb_bytes_needed: *mut u32,
        lp_services_returned: *mut u32,
        lp_resume_handle: *mut u32,
        psz_group_name: *const u16,
    ) -> i32;
}

/// RAII guard for a Win32 SC_HANDLE.
struct ScHandle(ScHandleRaw);

impl ScHandle {
    #[cfg(windows)]
    fn open_scm(desired_access: u32) -> Result<Self, String> {
        let handle = unsafe { OpenSCManagerW(ptr::null(), ptr::null(), desired_access) };
        if handle.is_null() {
            Err(format!("OpenSCManagerW failed: {}", io::Error::last_os_error()))
        } else {
            Ok(Self(handle))
        }
    }

    fn as_raw(&self) -> ScHandleRaw {
        self.0
    }
}

impl Drop for ScHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            #[cfg(windows)]
            unsafe {
                let _ = CloseServiceHandle(self.0);
            }
            self.0 = ptr::null_mut();
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ServiceInfo {
    name: String,
    display_name: String,
    state_code: u32,
    pid: u32,
    service_type: u32,
}

impl ServiceInfo {
    fn state(&self) -> &'static str {
        state_name(self.state_code)
    }

    fn is_running(&self) -> bool {
        self.state_code == SERVICE_RUNNING
    }
}

fn state_name(code: u32) -> &'static str {
    match code {
        SERVICE_STOPPED => "STOPPED",
        SERVICE_START_PENDING => "START_PENDING",
        SERVICE_STOP_PENDING => "STOP_PENDING",
        SERVICE_RUNNING => "RUNNING",
        SERVICE_CONTINUE_PENDING => "CONTINUE_PENDING",
        SERVICE_PAUSE_PENDING => "PAUSE_PENDING",
        SERVICE_PAUSED => "PAUSED",
        _ => "UNKNOWN",
    }
}

fn service_type_name(service_type: u32) -> &'static str {
    match service_type & 0xFF {
        0x01 => "KERNEL_DRIVER",
        0x02 => "FILE_SYSTEM_DRIVER",
        0x10 => "WIN32_OWN_PROCESS",
        0x20 => "WIN32_SHARE_PROCESS",
        0x30 => "WIN32",
        0x50 => "USER_OWN_PROCESS",
        0x60 => "USER_SHARE_PROCESS",
        _ => "OTHER",
    }
}

unsafe fn wide_ptr_to_string(ptr: *const u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while *ptr.add(len) != 0 {
        len += 1;
    }
    let slice = std::slice::from_raw_parts(ptr, len);
    String::from_utf16_lossy(slice)
}

#[cfg(windows)]
fn enumerate_services() -> Result<Vec<ServiceInfo>, String> {
    let scm = ScHandle::open_scm(SC_MANAGER_ENUMERATE_SERVICE)?;
    let mut bytes_needed: u32 = 0;
    let mut services_returned: u32 = 0;
    let mut resume_handle: u32 = 0;

    // Initial size probe.
    let ok = unsafe {
        EnumServicesStatusExW(
            scm.as_raw(),
            SC_ENUM_PROCESS_INFO,
            SERVICE_WIN32,
            SERVICE_STATE_ALL,
            ptr::null_mut(),
            0,
            &mut bytes_needed,
            &mut services_returned,
            &mut resume_handle,
            ptr::null(),
        )
    };
    if ok == 0 {
        let err = io::Error::last_os_error();
        if err.raw_os_error() != Some(ERROR_MORE_DATA) {
            return Err(format!("EnumServicesStatusExW size probe failed: {err}"));
        }
    }

    // Use Vec<u64> to guarantee 8-byte alignment for ENUM_SERVICE_STATUS_PROCESSW.
    let mut buf_len = (bytes_needed as usize).max(4096) + 4096;
    let mut buf: Vec<u64> = vec![0; (buf_len + 7) / 8];
    let mut results = Vec::new();
    resume_handle = 0;

    loop {
        bytes_needed = 0;
        services_returned = 0;
        let cap_bytes = (buf.len() * 8) as u32;
        let ok = unsafe {
            EnumServicesStatusExW(
                scm.as_raw(),
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32,
                SERVICE_STATE_ALL,
                buf.as_mut_ptr() as *mut u8,
                cap_bytes,
                &mut bytes_needed,
                &mut services_returned,
                &mut resume_handle,
                ptr::null(),
            )
        };

        let entries = unsafe {
            std::slice::from_raw_parts(
                buf.as_ptr() as *const EnumServiceStatusProcessW,
                services_returned as usize,
            )
        };
        for entry in entries {
            let name = unsafe { wide_ptr_to_string(entry.lp_service_name) };
            let display_name = unsafe { wide_ptr_to_string(entry.lp_display_name) };
            results.push(ServiceInfo {
                name,
                display_name,
                state_code: entry.service_status_process.dw_current_state,
                pid: entry.service_status_process.dw_process_id,
                service_type: entry.service_status_process.dw_service_type,
            });
        }

        if ok != 0 {
            break;
        }

        let err = io::Error::last_os_error();
        if err.raw_os_error() != Some(ERROR_MORE_DATA) {
            return Err(format!("EnumServicesStatusExW failed: {err}"));
        }

        if (bytes_needed as usize) > buf_len {
            buf_len = bytes_needed as usize + 4096;
            buf.resize((buf_len + 7) / 8, 0);
        }
    }

    results.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));
    Ok(results)
}

#[cfg(not(windows))]
fn enumerate_services() -> Result<Vec<ServiceInfo>, String> {
    Err("ferris-svc only supports Windows".to_string())
}

fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 2);
    out.push('"');
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn format_json(services: &[ServiceInfo]) -> String {
    let mut out = String::from("[");
    for (i, s) in services.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(
            out,
            "{{\"name\":{},\"display_name\":{},\"state\":{},\"pid\":{},\"service_type\":{}}}",
            json_escape(&s.name),
            json_escape(&s.display_name),
            json_escape(s.state()),
            s.pid,
            s.service_type,
        );
    }
    out.push(']');
    out
}

fn format_table(services: &[ServiceInfo]) -> String {
    let mut out = String::new();
    for s in services {
        let pid_str = if s.pid == 0 {
            "-".to_string()
        } else {
            s.pid.to_string()
        };
        let _ = writeln!(
            out,
            "{:<16} {:>6}  {:<32}  {}",
            s.state(),
            pid_str,
            s.name,
            s.display_name
        );
    }
    out
}

fn format_status(s: &ServiceInfo) -> String {
    format!(
        "Name:         {}\nDisplay Name: {}\nState:        {}\nPID:          {}\nType:         {}\n",
        s.name,
        s.display_name,
        s.state(),
        s.pid,
        service_type_name(s.service_type),
    )
}

fn find_service<'a>(services: &'a [ServiceInfo], name: &str) -> Option<&'a ServiceInfo> {
    services.iter().find(|s| s.name.eq_ignore_ascii_case(name))
}

fn filter_running(services: Vec<ServiceInfo>) -> Vec<ServiceInfo> {
    services.into_iter().filter(ServiceInfo::is_running).collect()
}

fn print_usage() {
    println!(
        "Usage:\n  ferris-svc list [--json]\n  ferris-svc running [--json]\n  ferris-svc status <name>"
    );
}

fn run(args: &[String]) -> Result<(), String> {
    let cmd = args.first().map(String::as_str).unwrap_or("list");
    match cmd {
        "-h" | "--help" | "help" => {
            print_usage();
            Ok(())
        }
        "list" => {
            let json = match args.get(1).map(String::as_str) {
                None => false,
                Some("--json") => true,
                Some(other) => return Err(format!("unknown flag for list: {other}")),
            };
            let services = enumerate_services()?;
            if json {
                println!("{}", format_json(&services));
            } else {
                print!("{}", format_table(&services));
            }
            Ok(())
        }
        "running" => {
            let json = match args.get(1).map(String::as_str) {
                None => false,
                Some("--json") => true,
                Some(other) => return Err(format!("unknown flag for running: {other}")),
            };
            let services = filter_running(enumerate_services()?);
            if json {
                println!("{}", format_json(&services));
            } else {
                print!("{}", format_table(&services));
            }
            Ok(())
        }
        "status" => {
            let name = args
                .get(1)
                .ok_or_else(|| "missing service name for status".to_string())?;
            let services = enumerate_services()?;
            match find_service(&services, name) {
                Some(s) => {
                    print!("{}", format_status(s));
                    Ok(())
                }
                None => Err(format!("service not found: {name}")),
            }
        }
        other => Err(format!("unknown command: {other}")),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("error: {msg}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_services() -> Vec<ServiceInfo> {
        vec![
            ServiceInfo {
                name: "Spooler".to_string(),
                display_name: "Print Spooler".to_string(),
                state_code: SERVICE_RUNNING,
                pid: 1234,
                service_type: 0x10,
            },
            ServiceInfo {
                name: "wuauserv".to_string(),
                display_name: "Windows \"Update\"\tService".to_string(),
                state_code: SERVICE_STOPPED,
                pid: 0,
                service_type: 0x20,
            },
        ]
    }

    #[test]
    fn state_name_maps_known_and_unknown_codes() {
        assert_eq!(state_name(SERVICE_STOPPED), "STOPPED");
        assert_eq!(state_name(SERVICE_START_PENDING), "START_PENDING");
        assert_eq!(state_name(SERVICE_STOP_PENDING), "STOP_PENDING");
        assert_eq!(state_name(SERVICE_RUNNING), "RUNNING");
        assert_eq!(state_name(SERVICE_CONTINUE_PENDING), "CONTINUE_PENDING");
        assert_eq!(state_name(SERVICE_PAUSE_PENDING), "PAUSE_PENDING");
        assert_eq!(state_name(SERVICE_PAUSED), "PAUSED");
        assert_eq!(state_name(999), "UNKNOWN");
    }

    #[test]
    fn json_escape_handles_special_chars() {
        assert_eq!(json_escape("a\"b\\c\nd\re\tf\x01"), "\"a\\\"b\\\\c\\nd\\re\\tf\\u0001\"");
    }

    #[test]
    fn format_json_outputs_valid_array() {
        let json = format_json(&sample_services());
        assert_eq!(
            json,
            "[{\"name\":\"Spooler\",\"display_name\":\"Print Spooler\",\"state\":\"RUNNING\",\"pid\":1234,\"service_type\":16},{\"name\":\"wuauserv\",\"display_name\":\"Windows \\\"Update\\\"\\tService\",\"state\":\"STOPPED\",\"pid\":0,\"service_type\":32}]"
        );
    }

    #[test]
    fn filter_running_keeps_only_running_services() {
        let running = filter_running(sample_services());
        assert_eq!(running.len(), 1);
        assert_eq!(running[0].name, "Spooler");
    }

    #[test]
    fn find_service_is_case_insensitive() {
        let services = sample_services();
        assert_eq!(find_service(&services, "spooler").unwrap().name, "Spooler");
        assert!(find_service(&services, "nonexistent").is_none());
    }

    #[test]
    fn format_table_uses_dash_for_zero_pid() {
        let table = format_table(&sample_services());
        assert!(table.contains("RUNNING"));
        assert!(table.contains("1234"));
        assert!(table.contains("STOPPED"));
        assert!(table.contains(" - "));
    }

    #[test]
    fn format_status_includes_key_fields() {
        let status = format_status(&sample_services()[0]);
        assert!(status.contains("Name:         Spooler"));
        assert!(status.contains("Display Name: Print Spooler"));
        assert!(status.contains("State:        RUNNING"));
        assert!(status.contains("PID:          1234"));
        assert!(status.contains("Type:         WIN32_OWN_PROCESS"));
    }

    #[test]
    fn wide_ptr_to_string_decodes_utf16_and_handles_null() {
        assert_eq!(unsafe { wide_ptr_to_string(ptr::null()) }, "");
        let wide: Vec<u16> = "Spooler".encode_utf16().chain(std::iter::once(0)).collect();
        assert_eq!(unsafe { wide_ptr_to_string(wide.as_ptr()) }, "Spooler");
    }

    #[test]
    fn sc_handle_null_drop_is_safe() {
        let handle = ScHandle(ptr::null_mut());
        assert!(handle.as_raw().is_null());
        drop(handle);
    }

    #[cfg(windows)]
    #[test]
    fn enumerate_services_returns_non_empty_list() {
        let services = enumerate_services().expect("SCM enumeration should succeed");
        assert!(!services.is_empty(), "expected at least one Win32 service");
    }
}
