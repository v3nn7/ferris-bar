use std::io::{self, BufRead, Write};

/// Reads a single line of input after printing and flushing `prompt`.
///
/// On an interactive Windows console, enables raw key-event reading with
/// history navigation (Up/Down) and line editing (Left/Right/Home/End/
/// Backspace/Delete/Ctrl+C/Ctrl+D/Ctrl+L). When stdin is piped/redirected
/// (or on non-Windows targets), falls back cleanly to standard `read_line`.
pub fn read_line(prompt: &str, history: &[String]) -> Option<String> {
    #[cfg(windows)]
    {
        if let Some(result) = win::try_read_interactive(prompt, history) {
            return result;
        }
    }

    let _ = history;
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KeyAction {
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    Backspace,
    Delete,
    Enter,
    CtrlC,
    CtrlD,
    CtrlL,
    Char(char),
}

#[derive(Debug, PartialEq, Eq)]
enum KeyOutcome {
    Continue,
    Redraw,
    ClearAndRedraw,
    Submit(String),
    CancelLine,
    Eof,
}

struct LineEditor<'a> {
    buf: Vec<char>,
    cursor: usize,
    history: &'a [String],
    hist_idx: Option<usize>,
    draft: String,
}

impl<'a> LineEditor<'a> {
    fn new(history: &'a [String]) -> Self {
        Self {
            buf: Vec::new(),
            cursor: 0,
            history,
            hist_idx: None,
            draft: String::new(),
        }
    }

    fn set_buffer(&mut self, text: &str) {
        self.buf = text.chars().collect();
        self.cursor = self.buf.len();
    }

    fn handle_key(&mut self, action: KeyAction) -> KeyOutcome {
        match action {
            KeyAction::Enter => KeyOutcome::Submit(self.buf.iter().collect()),
            KeyAction::CtrlC => KeyOutcome::CancelLine,
            KeyAction::CtrlD => {
                if self.buf.is_empty() {
                    KeyOutcome::Eof
                } else if self.cursor < self.buf.len() {
                    self.buf.remove(self.cursor);
                    KeyOutcome::Redraw
                } else {
                    KeyOutcome::Continue
                }
            }
            KeyAction::CtrlL => KeyOutcome::ClearAndRedraw,
            KeyAction::Up => {
                if self.history.is_empty() {
                    return KeyOutcome::Continue;
                }
                let next_idx = match self.hist_idx {
                    None => {
                        self.draft = self.buf.iter().collect();
                        self.history.len() - 1
                    }
                    Some(0) => 0,
                    Some(i) => i - 1,
                };
                self.hist_idx = Some(next_idx);
                let entry = self.history[next_idx].clone();
                self.set_buffer(&entry);
                KeyOutcome::Redraw
            }
            KeyAction::Down => {
                let Some(idx) = self.hist_idx else {
                    return KeyOutcome::Continue;
                };
                if idx + 1 < self.history.len() {
                    let next_idx = idx + 1;
                    self.hist_idx = Some(next_idx);
                    let entry = self.history[next_idx].clone();
                    self.set_buffer(&entry);
                } else {
                    self.hist_idx = None;
                    let draft = std::mem::take(&mut self.draft);
                    self.set_buffer(&draft);
                }
                KeyOutcome::Redraw
            }
            KeyAction::Left => {
                if self.cursor > 0 {
                    self.cursor -= 1;
                    KeyOutcome::Redraw
                } else {
                    KeyOutcome::Continue
                }
            }
            KeyAction::Right => {
                if self.cursor < self.buf.len() {
                    self.cursor += 1;
                    KeyOutcome::Redraw
                } else {
                    KeyOutcome::Continue
                }
            }
            KeyAction::Home => {
                if self.cursor != 0 {
                    self.cursor = 0;
                    KeyOutcome::Redraw
                } else {
                    KeyOutcome::Continue
                }
            }
            KeyAction::End => {
                if self.cursor != self.buf.len() {
                    self.cursor = self.buf.len();
                    KeyOutcome::Redraw
                } else {
                    KeyOutcome::Continue
                }
            }
            KeyAction::Backspace => {
                if self.cursor > 0 {
                    self.cursor -= 1;
                    self.buf.remove(self.cursor);
                    KeyOutcome::Redraw
                } else {
                    KeyOutcome::Continue
                }
            }
            KeyAction::Delete => {
                if self.cursor < self.buf.len() {
                    self.buf.remove(self.cursor);
                    KeyOutcome::Redraw
                } else {
                    KeyOutcome::Continue
                }
            }
            KeyAction::Char(c) => {
                self.buf.insert(self.cursor, c);
                self.cursor += 1;
                KeyOutcome::Redraw
            }
        }
    }

    fn format_redraw(&self, prompt: &str) -> String {
        let line: String = self.buf.iter().collect();
        let mut out = format!("\r{}{}\x1b[K", prompt, line);
        let tail = self.buf.len().saturating_sub(self.cursor);
        if tail > 0 {
            out.push_str(&format!("\x1b[{}D", tail));
        }
        out
    }
}

#[cfg(windows)]
mod win {
    use super::{KeyAction, KeyOutcome, LineEditor};
    use std::ffi::c_void;
    use std::io::{self, Write};

    const STD_INPUT_HANDLE: u32 = -10i32 as u32;
    const INVALID_HANDLE_VALUE: *mut c_void = -1isize as *mut c_void;

    const ENABLE_PROCESSED_INPUT: u32 = 0x0001;
    const ENABLE_LINE_INPUT: u32 = 0x0002;
    const ENABLE_ECHO_INPUT: u32 = 0x0004;

    const KEY_EVENT: u16 = 0x0001;

    const RIGHT_CTRL_PRESSED: u32 = 0x0004;
    const LEFT_CTRL_PRESSED: u32 = 0x0008;

    const VK_BACK: u16 = 0x08;
    const VK_RETURN: u16 = 0x0D;
    const VK_END: u16 = 0x23;
    const VK_HOME: u16 = 0x24;
    const VK_LEFT: u16 = 0x25;
    const VK_UP: u16 = 0x26;
    const VK_RIGHT: u16 = 0x27;
    const VK_DOWN: u16 = 0x28;
    const VK_DELETE: u16 = 0x2E;

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub(super) struct KeyEventRecord {
        pub b_key_down: i32,
        pub w_repeat_count: u16,
        pub w_virtual_key_code: u16,
        pub w_virtual_scan_code: u16,
        pub unicode_char: u16,
        pub dw_control_key_state: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub(super) union InputEvent {
        pub key_event: KeyEventRecord,
        pub _padding: [u8; 16],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub(super) struct InputRecord {
        pub event_type: u16,
        pub event: InputEvent,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetStdHandle(n_std_handle: u32) -> *mut c_void;
        fn GetConsoleMode(h_console_handle: *mut c_void, lp_mode: *mut u32) -> i32;
        fn SetConsoleMode(h_console_handle: *mut c_void, dw_mode: u32) -> i32;
        fn ReadConsoleInputW(
            h_console_input: *mut c_void,
            lp_buffer: *mut InputRecord,
            n_length: u32,
            lp_number_of_events_read: *mut u32,
        ) -> i32;
    }

    struct ConsoleModeGuard {
        handle: *mut c_void,
        orig_mode: u32,
    }

    impl Drop for ConsoleModeGuard {
        fn drop(&mut self) {
            unsafe {
                SetConsoleMode(self.handle, self.orig_mode);
            }
        }
    }

    fn write_stdout(s: &str) {
        let stdout = io::stdout();
        let mut lock = stdout.lock();
        let _ = lock.write_all(s.as_bytes());
        let _ = lock.flush();
    }

    fn translate_key(ke: KeyEventRecord, high_surrogate: &mut Option<u16>) -> Option<KeyAction> {
        let ctrl = ke.dw_control_key_state & (LEFT_CTRL_PRESSED | RIGHT_CTRL_PRESSED) != 0;
        let code = ke.unicode_char;

        // Handle UTF-16 surrogate pairs for non-BMP characters (e.g. emoji).
        if (0xD800..=0xDBFF).contains(&code) {
            *high_surrogate = Some(code);
            return None;
        }
        if (0xDC00..=0xDFFF).contains(&code) {
            if let Some(hi) = high_surrogate.take() {
                let cp = 0x10000 + (((hi as u32 - 0xD800) << 10) | (code as u32 - 0xDC00));
                if let Some(ch) = char::from_u32(cp) {
                    return Some(KeyAction::Char(ch));
                }
            }
            return None;
        }
        *high_surrogate = None;

        if code == 0x03 || (ctrl && ke.w_virtual_key_code == b'C' as u16) {
            return Some(KeyAction::CtrlC);
        }
        if code == 0x04 || (ctrl && ke.w_virtual_key_code == b'D' as u16) {
            return Some(KeyAction::CtrlD);
        }
        if code == 0x0C || (ctrl && ke.w_virtual_key_code == b'L' as u16) {
            return Some(KeyAction::CtrlL);
        }

        match ke.w_virtual_key_code {
            VK_UP => return Some(KeyAction::Up),
            VK_DOWN => return Some(KeyAction::Down),
            VK_LEFT => return Some(KeyAction::Left),
            VK_RIGHT => return Some(KeyAction::Right),
            VK_HOME => return Some(KeyAction::Home),
            VK_END => return Some(KeyAction::End),
            VK_BACK => return Some(KeyAction::Backspace),
            VK_DELETE => return Some(KeyAction::Delete),
            VK_RETURN => return Some(KeyAction::Enter),
            _ => {}
        }

        if code == b'\r' as u16 || code == b'\n' as u16 {
            return Some(KeyAction::Enter);
        }
        if code == 0x08 {
            return Some(KeyAction::Backspace);
        }
        if code >= 0x20 && code != 0x7F {
            if let Some(ch) = char::from_u32(code as u32) {
                return Some(KeyAction::Char(ch));
            }
        }
        None
    }

    /// Attempts to read a line interactively from the Windows console.
    /// Returns `None` if stdin is not a console (caller should fall back to `read_line_with`).
    pub fn try_read_interactive(prompt: &str, history: &[String]) -> Option<Option<String>> {
        let handle = unsafe { GetStdHandle(STD_INPUT_HANDLE) };
        if handle.is_null() || handle == INVALID_HANDLE_VALUE {
            return None;
        }

        let mut orig_mode: u32 = 0;
        if unsafe { GetConsoleMode(handle, &mut orig_mode) } == 0 {
            return None;
        }

        let raw_mode =
            orig_mode & !(ENABLE_LINE_INPUT | ENABLE_ECHO_INPUT | ENABLE_PROCESSED_INPUT);
        if unsafe { SetConsoleMode(handle, raw_mode) } == 0 {
            return None;
        }
        let _guard = ConsoleModeGuard { handle, orig_mode };

        if !prompt.is_empty() {
            write_stdout(prompt);
        }

        let mut editor = LineEditor::new(history);
        let mut high_surrogate: Option<u16> = None;

        loop {
            let mut record = InputRecord {
                event_type: 0,
                event: InputEvent { _padding: [0; 16] },
            };
            let mut read_count: u32 = 0;
            let ok = unsafe { ReadConsoleInputW(handle, &mut record, 1, &mut read_count) };
            if ok == 0 || read_count == 0 {
                return Some(None);
            }
            if record.event_type != KEY_EVENT {
                continue;
            }
            let ke = unsafe { record.event.key_event };
            if ke.b_key_down == 0 {
                continue;
            }

            let repeats = ke.w_repeat_count.max(1);
            for _ in 0..repeats {
                let Some(action) = translate_key(ke, &mut high_surrogate) else {
                    continue;
                };
                match editor.handle_key(action) {
                    KeyOutcome::Continue => {}
                    KeyOutcome::Redraw => {
                        write_stdout(&editor.format_redraw(prompt));
                    }
                    KeyOutcome::ClearAndRedraw => {
                        write_stdout(&format!("\x1b[2J\x1b[H{}", editor.format_redraw(prompt)));
                    }
                    KeyOutcome::Submit(line) => {
                        write_stdout("\r\n");
                        return Some(Some(line));
                    }
                    KeyOutcome::CancelLine => {
                        write_stdout("^C\r\n");
                        return Some(Some(String::new()));
                    }
                    KeyOutcome::Eof => {
                        write_stdout("\r\n");
                        return Some(None);
                    }
                }
            }
        }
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

    #[test]
    fn history_up_down_preserves_draft() {
        let hist = vec!["first".to_string(), "second".to_string()];
        let mut ed = LineEditor::new(&hist);
        for c in "draft".chars() {
            ed.handle_key(KeyAction::Char(c));
        }

        assert_eq!(ed.handle_key(KeyAction::Up), KeyOutcome::Redraw);
        assert_eq!(ed.buf.iter().collect::<String>(), "second");

        assert_eq!(ed.handle_key(KeyAction::Up), KeyOutcome::Redraw);
        assert_eq!(ed.buf.iter().collect::<String>(), "first");

        // Clamped at oldest entry
        assert_eq!(ed.handle_key(KeyAction::Up), KeyOutcome::Redraw);
        assert_eq!(ed.buf.iter().collect::<String>(), "first");

        assert_eq!(ed.handle_key(KeyAction::Down), KeyOutcome::Redraw);
        assert_eq!(ed.buf.iter().collect::<String>(), "second");

        assert_eq!(ed.handle_key(KeyAction::Down), KeyOutcome::Redraw);
        assert_eq!(ed.buf.iter().collect::<String>(), "draft");

        assert_eq!(ed.handle_key(KeyAction::Down), KeyOutcome::Continue);
    }

    #[test]
    fn cursor_editing_and_redraw_formatting() {
        let mut ed = LineEditor::new(&[]);
        for c in "ac".chars() {
            ed.handle_key(KeyAction::Char(c));
        }
        ed.handle_key(KeyAction::Left);
        ed.handle_key(KeyAction::Char('b'));
        assert_eq!(ed.buf.iter().collect::<String>(), "abc");
        assert_eq!(ed.format_redraw("> "), "\r> abc\x1b[K\x1b[1D");

        ed.handle_key(KeyAction::Home);
        assert_eq!(ed.cursor, 0);
        assert_eq!(ed.format_redraw("> "), "\r> abc\x1b[K\x1b[3D");

        ed.handle_key(KeyAction::Delete);
        assert_eq!(ed.buf.iter().collect::<String>(), "bc");

        ed.handle_key(KeyAction::End);
        ed.handle_key(KeyAction::Backspace);
        assert_eq!(ed.handle_key(KeyAction::Enter), KeyOutcome::Submit("b".to_string()));
    }

    #[test]
    fn ctrl_keys_behave_as_expected() {
        let mut ed = LineEditor::new(&[]);
        assert_eq!(ed.handle_key(KeyAction::CtrlD), KeyOutcome::Eof);
        assert_eq!(ed.handle_key(KeyAction::CtrlC), KeyOutcome::CancelLine);
        assert_eq!(ed.handle_key(KeyAction::CtrlL), KeyOutcome::ClearAndRedraw);

        ed.handle_key(KeyAction::Char('x'));
        assert_eq!(ed.handle_key(KeyAction::CtrlC), KeyOutcome::CancelLine);
    }

    #[cfg(windows)]
    #[test]
    fn win32_input_record_layout_matches_abi() {
        assert_eq!(std::mem::size_of::<win::KeyEventRecord>(), 16);
        assert_eq!(std::mem::size_of::<win::InputRecord>(), 20);
    }
}
