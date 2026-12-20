use std::env;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::process;

const SPI_GETDESKWALLPAPER: u32 = 0x0073;
const SPI_SETDESKWALLPAPER: u32 = 0x0014;
const SPIF_UPDATEINIFILE: u32 = 0x0001;
const SPIF_SENDCHANGE: u32 = 0x0002;
const WALLPAPER_BUF_LEN: usize = 1024;

#[link(name = "user32")]
extern "system" {
    fn SystemParametersInfoW(
        ui_action: u32,
        ui_param: u32,
        pv_param: *mut core::ffi::c_void,
        f_win_ini: u32,
    ) -> i32;
}

#[derive(Debug, PartialEq, Eq)]
enum Command {
    Get,
    Set(String),
    Clear,
}

fn parse_args<I, S>(args: I) -> Result<Command, String>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let args: Vec<String> = args.into_iter().map(Into::into).collect();
    match args.first().map(String::as_str) {
        Some("get") if args.len() == 1 => Ok(Command::Get),
        Some("set") if args.len() == 2 => Ok(Command::Set(args[1].clone())),
        Some("clear") if args.len() == 1 => Ok(Command::Clear),
        Some("set") => Err("usage: ferris-wall set <absolute-path>".to_string()),
        Some("get") | Some("clear") => Err("unexpected extra arguments".to_string()),
        _ => Err("usage: ferris-wall <get | set <path> | clear>".to_string()),
    }
}

fn to_wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn from_wide_null(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

fn validate_wallpaper_path(path: &str) -> Result<(), String> {
    if path.is_empty() {
        return Err("path cannot be empty".to_string());
    }
    let p = Path::new(path);
    if !p.is_absolute() {
        return Err(format!("path must be absolute: {path}"));
    }
    if !p.exists() {
        return Err(format!("file does not exist: {path}"));
    }
    if !p.is_file() {
        return Err(format!("path is not a file: {path}"));
    }
    Ok(())
}

fn get_wallpaper() -> Result<String, String> {
    let mut buf = vec![0u16; WALLPAPER_BUF_LEN];
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buf.len() as u32,
            buf.as_mut_ptr().cast(),
            0,
        )
    };
    if ok == 0 {
        return Err(format!(
            "SystemParametersInfoW(SPI_GETDESKWALLPAPER) failed: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(from_wide_null(&buf))
}

fn set_wallpaper_raw(path: &str) -> Result<(), String> {
    let mut wide = to_wide_null(path);
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            wide.as_mut_ptr().cast(),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
    };
    if ok == 0 {
        return Err(format!(
            "SystemParametersInfoW(SPI_SETDESKWALLPAPER) failed: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

fn run(cmd: Command) -> Result<Option<String>, String> {
    match cmd {
        Command::Get => get_wallpaper().map(Some),
        Command::Set(path) => {
            validate_wallpaper_path(&path)?;
            set_wallpaper_raw(&path)?;
            Ok(None)
        }
        Command::Clear => {
            set_wallpaper_raw("")?;
            Ok(None)
        }
    }
}

fn main() {
    let result = parse_args(env::args().skip(1)).and_then(run);
    match result {
        Ok(Some(output)) => println!("{output}"),
        Ok(None) => {}
        Err(err) => {
            eprintln!("error: {err}");
            process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_subcommands() {
        assert_eq!(parse_args(["get"]), Ok(Command::Get));
        assert_eq!(parse_args(["clear"]), Ok(Command::Clear));
        assert_eq!(
            parse_args(["set", r"C:\Windows\Web\Wallpaper\img0.jpg"]),
            Ok(Command::Set(r"C:\Windows\Web\Wallpaper\img0.jpg".to_string()))
        );
        assert!(parse_args(Vec::<String>::new()).is_err());
        assert!(parse_args(["set"]).is_err());
        assert!(parse_args(["get", "extra"]).is_err());
        assert!(parse_args(["clear", "extra"]).is_err());
        assert!(parse_args(["unknown"]).is_err());
    }

    #[test]
    fn wide_roundtrip() {
        let s = r"C:\Users\test\壁纸\wall.png";
        let wide = to_wide_null(s);
        assert_eq!(wide.last(), Some(&0));
        assert_eq!(from_wide_null(&wide), s);
        assert_eq!(from_wide_null(&[0, 65, 66]), "");
    }

    #[test]
    fn validate_paths() {
        assert!(validate_wallpaper_path("").is_err());
        assert!(validate_wallpaper_path("relative.png").is_err());
        assert!(validate_wallpaper_path(r"C:\definitely\nonexistent_ferris_wall_file.png").is_err());
        let exe = env::current_exe().unwrap();
        assert!(validate_wallpaper_path(exe.to_str().unwrap()).is_ok());
        if let Some(dir) = exe.parent() {
            assert!(validate_wallpaper_path(dir.to_str().unwrap()).is_err());
        }
    }

    #[test]
    fn get_wallpaper_succeeds_without_modifying() {
        let res = get_wallpaper();
        assert!(res.is_ok(), "get_wallpaper failed: {res:?}");
    }
}
