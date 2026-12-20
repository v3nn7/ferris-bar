//! Built-in `json` command with a zero-dependency recursive-descent RFC 8259 parser,
//! pretty-printer (respecting `NO_COLOR`), minifier, and dot-path getter.

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use crate::color;

const MAX_DEPTH: usize = 128;

/// Parsed JSON value preserving object key insertion order and exact number text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

/// Parse error with 1-based line and column coordinates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonError {
    pub message: String,
    pub line: usize,
    pub col: usize,
}

impl std::fmt::Display for JsonError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "JSON error at line {}, col {}: {}", self.line, self.col, self.message)
    }
}

impl std::error::Error for JsonError {}

/// Parse a JSON document into a [`Json`] value with recursion-depth limiting.
pub fn parse(input: &str) -> Result<Json, JsonError> {
    let trimmed = input.strip_prefix('\u{feff}').unwrap_or(input);
    let mut parser = Parser::new(trimmed);
    parser.skip_ws();
    let value = parser.parse_value(0)?;
    parser.skip_ws();
    if let Some(ch) = parser.peek() {
        return Err(parser.err(format!("unexpected trailing character '{}'", escape_preview(ch))));
    }
    Ok(value)
}

/// Look up a value by path such as `"memory.used"`, `"0.name"`, or `"items[1].id"`.
pub fn get_path<'a>(root: &'a Json, path: &str) -> Option<&'a Json> {
    let segments = parse_path(path)?;
    let mut current = root;
    for seg in segments {
        match (current, seg) {
            (Json::Object(entries), PathSeg::Key(k)) => {
                current = entries.iter().find(|(ek, _)| ek == &k).map(|(_, v)| v)?;
            }
            (Json::Array(items), PathSeg::Index(i)) => {
                current = items.get(i)?;
            }
            (Json::Array(items), PathSeg::Key(k)) => {
                let i = k.parse::<usize>().ok()?;
                current = items.get(i)?;
            }
            _ => return None,
        }
    }
    Some(current)
}

/// Format a [`Json`] value with 2-space indentation, optionally colored with ANSI escapes.
/// When `use_color` is true, colors follow `crate::color::enabled()` (respecting `NO_COLOR`).
pub fn pretty_print(value: &Json, use_color: bool) -> String {
    let mut out = String::new();
    let paint_on = use_color && color::enabled();
    write_pretty(value, 0, paint_on, &mut out);
    out
}

/// Format a [`Json`] value compactly with no extra whitespace or ANSI escapes.
pub fn minify(value: &Json) -> String {
    let mut out = String::new();
    write_minified(value, &mut out);
    out
}

/// Execute the built-in `json` command if `argv[0] == "json"`.
///
/// Supported forms:
/// - `json pretty [file]` (reads stdin when omitted or `-`)
/// - `json minify [file]` (reads stdin when omitted or `-`)
/// - `json get <path> [file]` (reads stdin when omitted or `-`)
pub fn try_run(cwd: &Path, argv: &[String]) -> Option<i32> {
    if argv.first().map(String::as_str) != Some("json") {
        return None;
    }

    let mut out = io::stdout().lock();
    let mut err = io::stderr().lock();
    Some(run_inner(cwd, &argv[1..], &mut out, &mut err))
}

fn run_inner(cwd: &Path, args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let Some(sub) = args.first().map(String::as_str) else {
        let _ = writeln!(err, "{}", usage());
        return 2;
    };

    match sub {
        "-h" | "--help" | "help" => {
            let _ = writeln!(out, "{}", usage());
            0
        }
        "pretty" => {
            if args.len() > 2 {
                let _ = writeln!(err, "json pretty: expected at most 1 file argument");
                return 2;
            }
            let input = match read_source(cwd, args.get(1).map(String::as_str)) {
                Ok(s) => s,
                Err(e) => {
                    let _ = writeln!(err, "json: {e}");
                    return 1;
                }
            };
            let value = match parse(&input) {
                Ok(v) => v,
                Err(e) => {
                    let _ = writeln!(err, "json: {e}");
                    return 1;
                }
            };
            let formatted = pretty_print(&value, true);
            let _ = writeln!(out, "{formatted}");
            0
        }
        "minify" => {
            if args.len() > 2 {
                let _ = writeln!(err, "json minify: expected at most 1 file argument");
                return 2;
            }
            let input = match read_source(cwd, args.get(1).map(String::as_str)) {
                Ok(s) => s,
                Err(e) => {
                    let _ = writeln!(err, "json: {e}");
                    return 1;
                }
            };
            let value = match parse(&input) {
                Ok(v) => v,
                Err(e) => {
                    let _ = writeln!(err, "json: {e}");
                    return 1;
                }
            };
            let formatted = minify(&value);
            let _ = writeln!(out, "{formatted}");
            0
        }
        "get" => {
            let Some(path) = args.get(1).map(String::as_str) else {
                let _ = writeln!(err, "json get: missing <path> argument\n{}", usage());
                return 2;
            };
            if args.len() > 3 {
                let _ = writeln!(err, "json get: expected at most 1 file argument");
                return 2;
            }
            let input = match read_source(cwd, args.get(2).map(String::as_str)) {
                Ok(s) => s,
                Err(e) => {
                    let _ = writeln!(err, "json: {e}");
                    return 1;
                }
            };
            let value = match parse(&input) {
                Ok(v) => v,
                Err(e) => {
                    let _ = writeln!(err, "json: {e}");
                    return 1;
                }
            };
            match get_path(&value, path) {
                Some(Json::String(s)) => {
                    let _ = writeln!(out, "{s}");
                    0
                }
                Some(found) => {
                    let formatted = pretty_print(found, true);
                    let _ = writeln!(out, "{formatted}");
                    0
                }
                None => {
                    let _ = writeln!(err, "json get: path '{path}' not found");
                    1
                }
            }
        }
        other => {
            let _ = writeln!(err, "json: unknown subcommand '{other}'\n{}", usage());
            2
        }
    }
}

fn usage() -> &'static str {
    "Usage:\n  json pretty [file]       Pretty-print JSON from file or stdin\n  json minify [file]       Minify JSON from file or stdin\n  json get <path> [file]   Extract value at dot/bracket path (e.g. 0.name, memory.used)"
}

fn read_source(cwd: &Path, file: Option<&str>) -> io::Result<String> {
    match file {
        None | Some("-") => {
            let mut buf = String::new();
            io::stdin().lock().read_to_string(&mut buf)?;
            Ok(buf)
        }
        Some(path_str) => {
            let path = Path::new(path_str);
            let full: PathBuf = if path.is_absolute() {
                path.to_path_buf()
            } else {
                cwd.join(path)
            };
            fs::read_to_string(full)
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum PathSeg {
    Key(String),
    Index(usize),
}

fn parse_path(path: &str) -> Option<Vec<PathSeg>> {
    if path.is_empty() {
        return Some(Vec::new());
    }
    let path = path.strip_prefix('.').unwrap_or(path);
    if path.is_empty() {
        return Some(Vec::new());
    }

    let mut segs = Vec::new();
    let mut chars = path.chars().peekable();
    let mut buf = String::new();

    while let Some(ch) = chars.next() {
        match ch {
            '.' => {
                if !buf.is_empty() {
                    segs.push(PathSeg::Key(std::mem::take(&mut buf)));
                } else if segs.is_empty() {
                    return None;
                }
            }
            '[' => {
                if !buf.is_empty() {
                    segs.push(PathSeg::Key(std::mem::take(&mut buf)));
                }
                let mut idx_str = String::new();
                let mut closed = false;
                for c in chars.by_ref() {
                    if c == ']' {
                        closed = true;
                        break;
                    }
                    idx_str.push(c);
                }
                if !closed || idx_str.is_empty() {
                    return None;
                }
                let idx = idx_str.parse::<usize>().ok()?;
                segs.push(PathSeg::Index(idx));
            }
            '\\' => {
                let next = chars.next()?;
                buf.push(next);
            }
            other => buf.push(other),
        }
    }

    if !buf.is_empty() {
        segs.push(PathSeg::Key(buf));
    }

    Some(segs)
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
    line: usize,
    col: usize,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
            line: 1,
            col: 1,
        }
    }

    fn err(&self, message: impl Into<String>) -> JsonError {
        JsonError {
            message: message.into(),
            line: self.line,
            col: self.col,
        }
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn peek_byte(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn rest(&self) -> &'a str {
        // SAFETY: `pos` always stays on a UTF-8 char boundary.
        std::str::from_utf8(&self.bytes[self.pos..]).unwrap_or("")
    }

    fn bump_byte(&mut self) -> Option<u8> {
        let b = *self.bytes.get(self.pos)?;
        self.pos += 1;
        if b == b'\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(b)
    }

    fn bump_char(&mut self) -> Option<char> {
        let ch = self.rest().chars().next()?;
        self.pos += ch.len_utf8();
        if ch == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(ch)
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek_byte() {
            match b {
                b' ' | b'\t' | b'\r' | b'\n' => {
                    self.bump_byte();
                }
                _ => break,
            }
        }
    }

    fn expect_literal(&mut self, lit: &[u8]) -> Result<(), JsonError> {
        for &expected in lit {
            match self.peek_byte() {
                Some(actual) if actual == expected => {
                    self.bump_byte();
                }
                Some(actual) => {
                    return Err(self.err(format!(
                        "expected '{}', found '{}'",
                        expected as char,
                        escape_preview(actual as char)
                    )));
                }
                None => {
                    return Err(self.err(format!(
                        "unexpected end of input while parsing '{}'",
                        String::from_utf8_lossy(lit)
                    )));
                }
            }
        }
        Ok(())
    }

    fn parse_value(&mut self, depth: usize) -> Result<Json, JsonError> {
        if depth > MAX_DEPTH {
            return Err(self.err(format!("maximum nesting depth ({MAX_DEPTH}) exceeded")));
        }
        self.skip_ws();
        match self.peek_byte() {
            Some(b'n') => {
                self.expect_literal(b"null")?;
                Ok(Json::Null)
            }
            Some(b't') => {
                self.expect_literal(b"true")?;
                Ok(Json::Bool(true))
            }
            Some(b'f') => {
                self.expect_literal(b"false")?;
                Ok(Json::Bool(false))
            }
            Some(b'"') => self.parse_string().map(Json::String),
            Some(b'[') => self.parse_array(depth + 1),
            Some(b'{') => self.parse_object(depth + 1),
            Some(b'-') | Some(b'0'..=b'9') => self.parse_number().map(Json::Number),
            Some(_) => {
                let ch = self.peek().unwrap_or('?');
                Err(self.err(format!("unexpected character '{}'", escape_preview(ch))))
            }
            None => Err(self.err("unexpected end of input")),
        }
    }

    fn parse_array(&mut self, depth: usize) -> Result<Json, JsonError> {
        self.bump_byte(); // '['
        self.skip_ws();
        let mut items = Vec::new();
        if self.peek_byte() == Some(b']') {
            self.bump_byte();
            return Ok(Json::Array(items));
        }
        loop {
            let val = self.parse_value(depth)?;
            items.push(val);
            self.skip_ws();
            match self.peek_byte() {
                Some(b',') => {
                    self.bump_byte();
                    self.skip_ws();
                }
                Some(b']') => {
                    self.bump_byte();
                    return Ok(Json::Array(items));
                }
                Some(_) => {
                    let ch = self.peek().unwrap_or('?');
                    return Err(self.err(format!(
                        "expected ',' or ']', found '{}'",
                        escape_preview(ch)
                    )));
                }
                None => return Err(self.err("unterminated array")),
            }
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<Json, JsonError> {
        self.bump_byte(); // '{'
        self.skip_ws();
        let mut entries = Vec::new();
        if self.peek_byte() == Some(b'}') {
            self.bump_byte();
            return Ok(Json::Object(entries));
        }
        loop {
            self.skip_ws();
            if self.peek_byte() != Some(b'"') {
                return Err(self.err("expected string key in object"));
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek_byte() != Some(b':') {
                return Err(self.err("expected ':' after object key"));
            }
            self.bump_byte();
            let val = self.parse_value(depth)?;
            entries.push((key, val));
            self.skip_ws();
            match self.peek_byte() {
                Some(b',') => {
                    self.bump_byte();
                    self.skip_ws();
                }
                Some(b'}') => {
                    self.bump_byte();
                    return Ok(Json::Object(entries));
                }
                Some(_) => {
                    let ch = self.peek().unwrap_or('?');
                    return Err(self.err(format!(
                        "expected ',' or '}}', found '{}'",
                        escape_preview(ch)
                    )));
                }
                None => return Err(self.err("unterminated object")),
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, JsonError> {
        self.bump_byte(); // opening '"'
        let mut out = String::new();
        loop {
            let Some(ch) = self.bump_char() else {
                return Err(self.err("unterminated string"));
            };
            match ch {
                '"' => return Ok(out),
                '\\' => {
                    let Some(esc) = self.bump_char() else {
                        return Err(self.err("unterminated escape sequence"));
                    };
                    match esc {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        '/' => out.push('/'),
                        'b' => out.push('\u{0008}'),
                        'f' => out.push('\u{000C}'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        'u' => {
                            let code = self.parse_hex4()?;
                            if (0xD800..=0xDBFF).contains(&code) {
                                // High surrogate: must be followed by \uXXXX low surrogate.
                                if self.bump_byte() != Some(b'\\') || self.bump_byte() != Some(b'u')
                                {
                                    return Err(self.err("unpaired UTF-16 high surrogate"));
                                }
                                let low = self.parse_hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return Err(self.err("invalid UTF-16 low surrogate"));
                                }
                                let combined = 0x10000
                                    + (((code as u32 - 0xD800) << 10) | (low as u32 - 0xDC00));
                                let scalar = char::from_u32(combined)
                                    .ok_or_else(|| self.err("invalid Unicode scalar value"))?;
                                out.push(scalar);
                            } else if (0xDC00..=0xDFFF).contains(&code) {
                                return Err(self.err("unpaired UTF-16 low surrogate"));
                            } else {
                                let scalar = char::from_u32(code as u32)
                                    .ok_or_else(|| self.err("invalid Unicode scalar value"))?;
                                out.push(scalar);
                            }
                        }
                        other => {
                            return Err(
                                self.err(format!("invalid escape sequence '\\{other}'"))
                            );
                        }
                    }
                }
                c if (c as u32) < 0x20 => {
                    return Err(
                        self.err(format!("unescaped control character U+{:04X}", c as u32))
                    );
                }
                other => out.push(other),
            }
        }
    }

    fn parse_hex4(&mut self) -> Result<u16, JsonError> {
        let mut val: u16 = 0;
        for _ in 0..4 {
            let Some(b) = self.bump_byte() else {
                return Err(self.err("incomplete \\uXXXX escape sequence"));
            };
            let digit = match b {
                b'0'..=b'9' => (b - b'0') as u16,
                b'a'..=b'f' => (b - b'a' + 10) as u16,
                b'A'..=b'F' => (b - b'A' + 10) as u16,
                _ => {
                    return Err(self.err(format!(
                        "invalid hex digit '{}' in \\uXXXX escape",
                        escape_preview(b as char)
                    )));
                }
            };
            val = (val << 4) | digit;
        }
        Ok(val)
    }

    fn parse_number(&mut self) -> Result<String, JsonError> {
        let start = self.pos;
        if self.peek_byte() == Some(b'-') {
            self.bump_byte();
        }
        match self.peek_byte() {
            Some(b'0') => {
                self.bump_byte();
            }
            Some(b'1'..=b'9') => {
                while matches!(self.peek_byte(), Some(b'0'..=b'9')) {
                    self.bump_byte();
                }
            }
            _ => return Err(self.err("invalid number")),
        }
        if self.peek_byte() == Some(b'.') {
            self.bump_byte();
            let mut digits = 0;
            while matches!(self.peek_byte(), Some(b'0'..=b'9')) {
                self.bump_byte();
                digits += 1;
            }
            if digits == 0 {
                return Err(self.err("expected digit after decimal point"));
            }
        }
        if matches!(self.peek_byte(), Some(b'e' | b'E')) {
            self.bump_byte();
            if matches!(self.peek_byte(), Some(b'+' | b'-')) {
                self.bump_byte();
            }
            let mut digits = 0;
            while matches!(self.peek_byte(), Some(b'0'..=b'9')) {
                self.bump_byte();
                digits += 1;
            }
            if digits == 0 {
                return Err(self.err("expected digit in exponent"));
            }
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| self.err("invalid UTF-8 in number"))?;
        Ok(s.to_owned())
    }
}

fn escape_preview(ch: char) -> String {
    if ch.is_control() {
        format!("\\u{{{:x}}}", ch as u32)
    } else {
        ch.to_string()
    }
}

fn write_escaped_string(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000C}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            other => out.push(other),
        }
    }
    out.push('"');
}

fn write_indent(depth: usize, out: &mut String) {
    for _ in 0..depth {
        out.push_str("  ");
    }
}

fn maybe_paint(paint_on: bool, f: fn(&str) -> String, s: &str) -> String {
    if paint_on {
        f(s)
    } else {
        s.to_owned()
    }
}

fn write_pretty(value: &Json, depth: usize, paint_on: bool, out: &mut String) {
    match value {
        Json::Null => out.push_str(&maybe_paint(paint_on, color::dim, "null")),
        Json::Bool(b) => {
            let text = if *b { "true" } else { "false" };
            out.push_str(&maybe_paint(paint_on, color::rust, text));
        }
        Json::Number(n) => out.push_str(&maybe_paint(paint_on, color::yellow, n)),
        Json::String(s) => {
            let mut quoted = String::with_capacity(s.len() + 2);
            write_escaped_string(s, &mut quoted);
            out.push_str(&maybe_paint(paint_on, color::green, &quoted));
        }
        Json::Array(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push_str("[\n");
            for (i, item) in items.iter().enumerate() {
                write_indent(depth + 1, out);
                write_pretty(item, depth + 1, paint_on, out);
                if i + 1 < items.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            write_indent(depth, out);
            out.push(']');
        }
        Json::Object(entries) => {
            if entries.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push_str("{\n");
            for (i, (k, v)) in entries.iter().enumerate() {
                write_indent(depth + 1, out);
                let mut quoted_key = String::with_capacity(k.len() + 2);
                write_escaped_string(k, &mut quoted_key);
                out.push_str(&maybe_paint(paint_on, color::cyan, &quoted_key));
                out.push_str(": ");
                write_pretty(v, depth + 1, paint_on, out);
                if i + 1 < entries.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            write_indent(depth, out);
            out.push('}');
        }
    }
}

fn write_minified(value: &Json, out: &mut String) {
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Json::Number(n) => out.push_str(n),
        Json::String(s) => write_escaped_string(s, out),
        Json::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_minified(item, out);
            }
            out.push(']');
        }
        Json::Object(entries) => {
            out.push('{');
            for (i, (k, v)) in entries.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_escaped_string(k, out);
                out.push(':');
                write_minified(v, out);
            }
            out.push('}');
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_file(name: &str, contents: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("ferris_sh_json_{name}_{nanos}.json"));
        fs::write(&path, contents).unwrap();
        path
    }

    #[test]
    fn parses_all_json_types_and_preserves_order() {
        let src = r#"{
            "z": null,
            "b": true,
            "f": false,
            "n": -12.34e+5,
            "s": "hello\n\"world\" \u0041 \uD83D\uDE00",
            "a": [0, 1, {}]
        }"#;
        let val = parse(src).unwrap();
        let Json::Object(entries) = &val else {
            panic!("expected object");
        };
        assert_eq!(entries[0].0, "z");
        assert_eq!(entries[0].1, Json::Null);
        assert_eq!(entries[1].1, Json::Bool(true));
        assert_eq!(entries[2].1, Json::Bool(false));
        assert_eq!(entries[3].1, Json::Number("-12.34e+5".to_owned()));
        assert_eq!(
            entries[4].1,
            Json::String("hello\n\"world\" A 😀".to_owned())
        );
        assert_eq!(
            entries[5].1,
            Json::Array(vec![
                Json::Number("0".to_owned()),
                Json::Number("1".to_owned()),
                Json::Object(vec![]),
            ])
        );
    }

    #[test]
    fn rejects_invalid_json_safely() {
        assert!(parse("").is_err());
        assert!(parse("{\"a\":}").is_err());
        assert!(parse("[1, 2,]").is_err());
        assert!(parse("{\"a\": 1,}").is_err());
        assert!(parse("01").is_err());
        assert!(parse("1.").is_err());
        assert!(parse("1e").is_err());
        assert!(parse("\"unterminated").is_err());
        assert!(parse("\"bad\\x\"").is_err());
        assert!(parse("\"\n\"").is_err());
        assert!(parse("\"\\uD800\"").is_err());
        assert!(parse("\"\\uDC00\"").is_err());
        assert!(parse("true false").is_err());
    }

    #[test]
    fn strips_utf8_bom() {
        let val = parse("\u{feff}{\"ok\":true}").unwrap();
        assert_eq!(get_path(&val, "ok"), Some(&Json::Bool(true)));
    }

    #[test]
    fn enforces_max_nesting_depth() {
        let deep = format!("{}{}", "[".repeat(MAX_DEPTH + 2), "]".repeat(MAX_DEPTH + 2));
        let err = parse(&deep).unwrap_err();
        assert!(err.message.contains("maximum nesting depth"));
    }

    #[test]
    fn error_reports_line_and_col() {
        let err = parse("{\n  \"a\": @\n}").unwrap_err();
        assert_eq!(err.line, 2);
        assert_eq!(err.col, 8);
    }

    #[test]
    fn pretty_and_minify_roundtrip() {
        let src = r#"{"memory":{"used":128,"total":512},"empty":{},"list":[],"ok":true}"#;
        let val = parse(src).unwrap();
        let pretty = pretty_print(&val, false);
        let expected = "\
{
  \"memory\": {
    \"used\": 128,
    \"total\": 512
  },
  \"empty\": {},
  \"list\": [],
  \"ok\": true
}";
        assert_eq!(pretty, expected);
        assert_eq!(minify(&val), src);
        assert_eq!(parse(&pretty).unwrap(), val);
        assert_eq!(parse(&minify(&val)).unwrap(), val);
    }

    #[test]
    fn pretty_print_respects_no_color_flag() {
        let val = parse(r#"{"k":"v","n":1,"b":true,"z":null}"#).unwrap();
        let mut out = String::new();
        write_pretty(&val, 0, false, &mut out);
        assert!(!out.contains("\x1b["));

        let mut colored = String::new();
        write_pretty(&val, 0, true, &mut colored);
        // When NO_COLOR is unset during tests, colored output carries ANSI codes.
        if color::enabled() {
            assert!(colored.contains("\x1b["));
        } else {
            assert!(!colored.contains("\x1b["));
        }
    }

    #[test]
    fn escapes_control_chars_on_output() {
        let val = Json::String("a\nb\tc\u{0007}\"\\".to_owned());
        assert_eq!(minify(&val), "\"a\\nb\\tc\\u0007\\\"\\\\\"");
        assert_eq!(parse(&minify(&val)).unwrap(), val);
    }

    #[test]
    fn get_path_handles_dot_index_and_brackets() {
        let val = parse(r#"[{"name":"alpha"},{"name":"beta"}]"#).unwrap();
        assert_eq!(
            get_path(&val, "0.name"),
            Some(&Json::String("alpha".to_owned()))
        );
        assert_eq!(
            get_path(&val, "[1].name"),
            Some(&Json::String("beta".to_owned()))
        );
        assert_eq!(get_path(&val, "2.name"), None);
        assert_eq!(get_path(&val, "0.missing"), None);

        let obj = parse(r#"{"memory":{"used":42,"free":8}}"#).unwrap();
        assert_eq!(
            get_path(&obj, "memory.used"),
            Some(&Json::Number("42".to_owned()))
        );
        assert_eq!(get_path(&obj, ""), Some(&obj));
        assert_eq!(get_path(&obj, "memory[0]"), None);
    }

    #[test]
    fn try_run_ignores_other_commands() {
        let argv = vec!["echo".to_owned(), "hi".to_owned()];
        assert_eq!(try_run(Path::new("."), &argv), None);
    }

    #[test]
    fn run_inner_supports_pretty_minify_and_get_on_file() {
        let path = temp_file(
            "cmd",
            r#"{"memory":{"used":256},"items":[{"name":"ferris"}]}"#,
        );
        let path_str = path.to_string_lossy().into_owned();
        let cwd = Path::new(".");

        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = run_inner(
            cwd,
            &["minify".to_owned(), path_str.clone()],
            &mut out,
            &mut err,
        );
        assert_eq!(code, 0);
        assert_eq!(
            String::from_utf8(out).unwrap().trim(),
            r#"{"memory":{"used":256},"items":[{"name":"ferris"}]}"#
        );
        assert!(err.is_empty());

        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = run_inner(
            cwd,
            &["get".to_owned(), "items.0.name".to_owned(), path_str.clone()],
            &mut out,
            &mut err,
        );
        assert_eq!(code, 0);
        assert_eq!(String::from_utf8(out).unwrap().trim(), "ferris");
        assert!(err.is_empty());

        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = run_inner(
            cwd,
            &["get".to_owned(), "memory.missing".to_owned(), path_str.clone()],
            &mut out,
            &mut err,
        );
        assert_eq!(code, 1);
        assert!(String::from_utf8(err).unwrap().contains("not found"));

        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = run_inner(cwd, &["pretty".to_owned(), path_str], &mut out, &mut err);
        assert_eq!(code, 0);
        let pretty_out = String::from_utf8(out).unwrap();
        assert!(pretty_out.contains("256"));
        assert!(pretty_out.contains("ferris"));
        assert!(err.is_empty());

        let mut out = Vec::new();
        let mut err = Vec::new();
        assert_eq!(run_inner(cwd, &[], &mut out, &mut err), 2);
        assert_eq!(run_inner(cwd, &["bogus".to_owned()], &mut out, &mut err), 2);
        assert_eq!(run_inner(cwd, &["get".to_owned()], &mut out, &mut err), 2);
        assert_eq!(run_inner(cwd, &["--help".to_owned()], &mut out, &mut err), 0);

        let _ = fs::remove_file(&path);
    }
}
