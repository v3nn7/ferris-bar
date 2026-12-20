use std::io::{self, BufRead, Write};

/// Reads a single line of input after printing and flushing `prompt`.
///
/// Returns `None` on EOF (0 bytes read) or read error. Trailing `\r` and `\n`
/// line endings are stripped while preserving all other whitespace and content.
/// Uses standard I/O without modifying console mode flags so both piped `stdin`
/// and interactive Windows Terminal sessions work cleanly.
pub fn read_line(prompt: &str, _history: &[String]) -> Option<String> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = stdin.lock();
    let mut writer = stdout.lock();
    read_line_with(prompt, &mut reader, &mut writer)
}

fn read_line_with<R: BufRead, W: Write>(
    prompt: &str,
    reader: &mut R,
    writer: &mut W,
) -> Option<String> {
    if !prompt.is_empty() {
        let _ = writer.write_all(prompt.as_bytes());
    }
    let _ = writer.flush();

    let mut buf = String::new();
    match reader.read_line(&mut buf) {
        Ok(0) | Err(_) => None,
        Ok(_) => {
            trim_line_ending(&mut buf);
            Some(buf)
        }
    }
}

fn trim_line_ending(buf: &mut String) {
    while buf.ends_with('\n') || buf.ends_with('\r') {
        buf.pop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, ErrorKind};

    struct FailReader;

    impl io::Read for FailReader {
        fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::new(ErrorKind::BrokenPipe, "pipe closed"))
        }
    }

    impl BufRead for FailReader {
        fn fill_buf(&mut self) -> io::Result<&[u8]> {
            Err(io::Error::new(ErrorKind::BrokenPipe, "pipe closed"))
        }

        fn consume(&mut self, _amt: usize) {}
    }

    #[test]
    fn reads_lf_and_writes_prompt() {
        let mut reader = Cursor::new(b"echo hello\n");
        let mut writer = Vec::new();
        let line = read_line_with("ferris> ", &mut reader, &mut writer);
        assert_eq!(line.as_deref(), Some("echo hello"));
        assert_eq!(String::from_utf8(writer).unwrap(), "ferris> ");
    }

    #[test]
    fn trims_crlf_and_preserves_spaces() {
        let mut reader = Cursor::new(b"  ls -la  \r\n");
        let mut writer = Vec::new();
        let line = read_line_with("> ", &mut reader, &mut writer);
        assert_eq!(line.as_deref(), Some("  ls -la  "));
    }

    #[test]
    fn returns_empty_string_for_blank_line() {
        let mut reader = Cursor::new(b"\r\n");
        let mut writer = Vec::new();
        let line = read_line_with("", &mut reader, &mut writer);
        assert_eq!(line.as_deref(), Some(""));
        assert!(writer.is_empty());
    }

    #[test]
    fn returns_line_without_trailing_newline_then_eof() {
        let mut reader = Cursor::new(b"pwd");
        let mut writer = Vec::new();
        assert_eq!(
            read_line_with("> ", &mut reader, &mut writer).as_deref(),
            Some("pwd")
        );
        assert_eq!(read_line_with("> ", &mut reader, &mut writer), None);
    }

    #[test]
    fn returns_none_on_eof() {
        let mut reader = Cursor::new(b"");
        let mut writer = Vec::new();
        assert_eq!(read_line_with("> ", &mut reader, &mut writer), None);
    }

    #[test]
    fn returns_none_on_read_error() {
        let mut reader = FailReader;
        let mut writer = Vec::new();
        assert_eq!(read_line_with("> ", &mut reader, &mut writer), None);
    }

    #[test]
    fn reads_multiple_lines_and_unicode() {
        let mut reader = Cursor::new("echo café\nferris 🦀\r\n".as_bytes());
        let mut writer = Vec::new();
        assert_eq!(
            read_line_with("> ", &mut reader, &mut writer).as_deref(),
            Some("echo café")
        );
        assert_eq!(
            read_line_with("> ", &mut reader, &mut writer).as_deref(),
            Some("ferris 🦀")
        );
        assert_eq!(read_line_with("> ", &mut reader, &mut writer), None);
    }

    #[test]
    fn trims_only_trailing_line_endings() {
        let mut s = "a\rb\r\n\n".to_string();
        trim_line_ending(&mut s);
        assert_eq!(s, "a\rb");
    }
}
