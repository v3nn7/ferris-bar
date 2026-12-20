use std::f64::consts;

const MAX_DEPTH: usize = 64;
const MAX_EXACT_INT: f64 = 9_007_199_254_740_992.0; // 2^53

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OutputFormat {
    Decimal,
    Hex,
    Bin,
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Num(f64),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Caret,
    LParen,
    RParen,
}

pub fn try_run(argv: &[String]) -> Option<i32> {
    let cmd = argv.first()?.as_str();
    if cmd != "calc" && cmd != "=" {
        return None;
    }

    let (fmt, expr) = match parse_args(&argv[1..]) {
        Ok(Some(v)) => v,
        Ok(None) => {
            print_usage();
            return Some(0);
        }
        Err(msg) => {
            eprintln!("calc: {msg}");
            return Some(1);
        }
    };

    if expr.trim().is_empty() {
        eprintln!("calc: missing expression (try `calc --help`)");
        return Some(1);
    }

    match eval_expr(&expr) {
        Ok(val) => match format_result(val, fmt) {
            Ok(out) => {
                println!("{out}");
                Some(0)
            }
            Err(msg) => {
                eprintln!("calc: {msg}");
                Some(1)
            }
        },
        Err(msg) => {
            eprintln!("calc: {msg}");
            Some(1)
        }
    }
}

fn print_usage() {
    println!("usage: calc [--hex|--bin] <expr>");
    println!("       = [--hex|--bin] <expr>");
    println!("ops:   + - * / % ^ ( )  unary -/+");
    println!("const: pi e");
    println!("funcs: sqrt abs sin cos");
}

fn parse_args(args: &[String]) -> Result<Option<(OutputFormat, String)>, String> {
    let mut fmt = OutputFormat::Decimal;
    let mut expr_parts = Vec::new();
    let mut end_of_flags = false;

    for arg in args {
        if !end_of_flags {
            match arg.as_str() {
                "-h" | "--help" => return Ok(None),
                "--hex" => {
                    fmt = OutputFormat::Hex;
                    continue;
                }
                "--bin" => {
                    fmt = OutputFormat::Bin;
                    continue;
                }
                "--" => {
                    end_of_flags = true;
                    continue;
                }
                _ => {}
            }
        }
        expr_parts.push(arg.as_str());
    }

    Ok(Some((fmt, expr_parts.join(" "))))
}

fn tokenize(input: &str) -> Result<Vec<Token>, String> {
    let bytes = input.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;

    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }

        match b {
            b'+' => {
                tokens.push(Token::Plus);
                i += 1;
            }
            b'-' => {
                tokens.push(Token::Minus);
                i += 1;
            }
            b'*' => {
                tokens.push(Token::Star);
                i += 1;
            }
            b'/' => {
                tokens.push(Token::Slash);
                i += 1;
            }
            b'%' => {
                tokens.push(Token::Percent);
                i += 1;
            }
            b'^' => {
                tokens.push(Token::Caret);
                i += 1;
            }
            b'(' => {
                tokens.push(Token::LParen);
                i += 1;
            }
            b')' => {
                tokens.push(Token::RParen);
                i += 1;
            }
            b'0'..=b'9' | b'.' => {
                let (num, next) = read_number(input, i)?;
                tokens.push(Token::Num(num));
                i = next;
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                tokens.push(Token::Ident(input[start..i].to_ascii_lowercase()));
            }
            _ => {
                let ch = input[i..].chars().next().unwrap_or('?');
                return Err(format!("unexpected character '{ch}' at position {i}"));
            }
        }
    }

    Ok(tokens)
}

fn read_number(input: &str, start: usize) -> Result<(f64, usize), String> {
    let bytes = input.as_bytes();
    let mut i = start;

    // Optional base-prefixed integer literals: 0x, 0b, 0o.
    if bytes[i] == b'0' && i + 1 < bytes.len() {
        let radix = match bytes[i + 1] {
            b'x' | b'X' => Some(16),
            b'b' | b'B' => Some(2),
            b'o' | b'O' => Some(8),
            _ => None,
        };
        if let Some(radix) = radix {
            i += 2;
            let digits_start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let raw: String = input[digits_start..i]
                .chars()
                .filter(|c| *c != '_')
                .collect();
            if raw.is_empty() {
                return Err(format!("invalid literal at position {start}"));
            }
            let val = u64::from_str_radix(&raw, radix)
                .map_err(|_| format!("invalid base-{radix} literal '{}'", &input[start..i]))?;
            return Ok((val as f64, i));
        }
    }

    let mut seen_dot = false;
    while i < bytes.len() {
        match bytes[i] {
            b'0'..=b'9' => i += 1,
            b'.' if !seen_dot => {
                seen_dot = true;
                i += 1;
            }
            _ => break,
        }
    }

    // Optional scientific notation if followed by an optional sign and digit(s).
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        let mut j = i + 1;
        if j < bytes.len() && (bytes[j] == b'+' || bytes[j] == b'-') {
            j += 1;
        }
        if j < bytes.len() && bytes[j].is_ascii_digit() {
            i = j;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
        }
    }

    let slice = &input[start..i];
    if slice == "." {
        return Err(format!("invalid number '.' at position {start}"));
    }
    let val = slice
        .parse::<f64>()
        .map_err(|_| format!("invalid number '{slice}'"))?;
    if !val.is_finite() {
        return Err(format!("number overflow '{slice}'"));
    }
    Ok((val, i))
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    depth: usize,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            pos: 0,
            depth: 0,
        }
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Token> {
        let tok = self.tokens.get(self.pos).cloned();
        if tok.is_some() {
            self.pos += 1;
        }
        tok
    }

    fn enter_depth(&mut self) -> Result<(), String> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(format!("expression nested too deeply (max {MAX_DEPTH})"));
        }
        Ok(())
    }

    fn exit_depth(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    fn parse_expr(&mut self) -> Result<f64, String> {
        self.parse_add_sub()
    }

    fn parse_add_sub(&mut self) -> Result<f64, String> {
        let mut left = self.parse_mul_div()?;
        loop {
            match self.peek() {
                Some(Token::Plus) => {
                    self.next();
                    let right = self.parse_mul_div()?;
                    left = ensure_finite(left + right)?;
                }
                Some(Token::Minus) => {
                    self.next();
                    let right = self.parse_mul_div()?;
                    left = ensure_finite(left - right)?;
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_mul_div(&mut self) -> Result<f64, String> {
        let mut left = self.parse_unary()?;
        loop {
            match self.peek() {
                Some(Token::Star) => {
                    self.next();
                    let right = self.parse_unary()?;
                    left = ensure_finite(left * right)?;
                }
                Some(Token::Slash) => {
                    self.next();
                    let right = self.parse_unary()?;
                    if right == 0.0 {
                        return Err("division by zero".to_string());
                    }
                    left = ensure_finite(left / right)?;
                }
                Some(Token::Percent) => {
                    self.next();
                    let right = self.parse_unary()?;
                    if right == 0.0 {
                        return Err("modulo by zero".to_string());
                    }
                    left = ensure_finite(left % right)?;
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<f64, String> {
        match self.peek() {
            Some(Token::Plus) => {
                self.enter_depth()?;
                self.next();
                let v = self.parse_unary();
                self.exit_depth();
                v
            }
            Some(Token::Minus) => {
                self.enter_depth()?;
                self.next();
                let v = self.parse_unary();
                self.exit_depth();
                v.map(|x| ensure_finite(-x))?
            }
            _ => self.parse_power(),
        }
    }

    fn parse_power(&mut self) -> Result<f64, String> {
        let base = self.parse_primary()?;
        if matches!(self.peek(), Some(Token::Caret)) {
            self.enter_depth()?;
            self.next();
            let exp = self.parse_unary();
            self.exit_depth();
            let exp = exp?;
            let res = base.powf(exp);
            return ensure_finite(res);
        }
        Ok(base)
    }

    fn parse_primary(&mut self) -> Result<f64, String> {
        match self.next() {
            Some(Token::Num(n)) => ensure_finite(n),
            Some(Token::LParen) => {
                self.enter_depth()?;
                let val = self.parse_expr();
                self.exit_depth();
                let val = val?;
                match self.next() {
                    Some(Token::RParen) => Ok(val),
                    _ => Err("missing closing ')'".to_string()),
                }
            }
            Some(Token::Ident(name)) => {
                if matches!(self.peek(), Some(Token::LParen)) {
                    self.next(); // consume '('
                    self.enter_depth()?;
                    let arg = self.parse_expr();
                    self.exit_depth();
                    let arg = arg?;
                    match self.next() {
                        Some(Token::RParen) => apply_func(&name, arg),
                        _ => Err(format!("missing closing ')' after {name}(...")),
                    }
                } else {
                    match name.as_str() {
                        "pi" => Ok(consts::PI),
                        "e" => Ok(consts::E),
                        "sqrt" | "abs" | "sin" | "cos" => {
                            Err(format!("function '{name}' requires parentheses"))
                        }
                        _ => Err(format!("unknown identifier '{name}'")),
                    }
                }
            }
            Some(tok) => Err(format!("unexpected token '{tok:?}'")),
            None => Err("unexpected end of expression".to_string()),
        }
    }
}

fn apply_func(name: &str, arg: f64) -> Result<f64, String> {
    let val = match name {
        "sqrt" => {
            if arg < 0.0 {
                return Err("domain error: sqrt of negative number".to_string());
            }
            arg.sqrt()
        }
        "abs" => arg.abs(),
        "sin" => arg.sin(),
        "cos" => arg.cos(),
        _ => return Err(format!("unknown function '{name}'")),
    };
    ensure_finite(val)
}

fn ensure_finite(val: f64) -> Result<f64, String> {
    if val.is_nan() {
        return Err("math error: result is NaN".to_string());
    }
    if !val.is_finite() {
        return Err("math error: overflow".to_string());
    }
    Ok(if val == 0.0 { 0.0 } else { val })
}

fn eval_expr(input: &str) -> Result<f64, String> {
    let tokens = tokenize(input)?;
    if tokens.is_empty() {
        return Err("empty expression".to_string());
    }
    let mut parser = Parser::new(tokens);
    let val = parser.parse_expr()?;
    if let Some(extra) = parser.peek() {
        return Err(format!("unexpected trailing token '{extra:?}'"));
    }
    ensure_finite(val)
}

fn exact_i64(val: f64) -> Option<i64> {
    if !val.is_finite() || val.abs() >= MAX_EXACT_INT {
        return None;
    }
    let rounded = val.round();
    if (val - rounded).abs() == 0.0 {
        Some(rounded as i64)
    } else {
        None
    }
}

fn format_result(val: f64, fmt: OutputFormat) -> Result<String, String> {
    let val = ensure_finite(val)?;
    match fmt {
        OutputFormat::Hex => {
            let n = exact_i64(val).ok_or_else(|| "--hex requires an integer result".to_string())?;
            if n < 0 {
                Ok(format!("-0x{:x}", (n as i128).unsigned_abs()))
            } else {
                Ok(format!("0x{n:x}"))
            }
        }
        OutputFormat::Bin => {
            let n = exact_i64(val).ok_or_else(|| "--bin requires an integer result".to_string())?;
            if n < 0 {
                Ok(format!("-0b{:b}", (n as i128).unsigned_abs()))
            } else {
                Ok(format!("0b{n:b}"))
            }
        }
        OutputFormat::Decimal => {
            if let Some(n) = exact_i64(val) {
                return Ok(n.to_string());
            }
            if val.abs() >= 1e-9 && val.abs() < 1e15 {
                let s = format!("{val:.10}");
                let trimmed = s.trim_end_matches('0').trim_end_matches('.');
                Ok(if trimmed == "-0" || trimmed.is_empty() {
                    "0".to_string()
                } else {
                    trimmed.to_string()
                })
            } else {
                Ok(format!("{val:e}"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|x| (*x).to_string()).collect()
    }

    #[test]
    fn try_run_ignores_other_commands() {
        assert_eq!(try_run(&s(&[])), None);
        assert_eq!(try_run(&s(&["ls", "-la"])), None);
    }

    #[test]
    fn try_run_handles_calc_and_equals() {
        assert_eq!(try_run(&s(&["calc", "(2+3)*sqrt(16)"])), Some(0));
        assert_eq!(try_run(&s(&["=", "2", "+", "3"])), Some(0));
        assert_eq!(try_run(&s(&["calc", "--hex", "255"])), Some(0));
        assert_eq!(try_run(&s(&["calc", "--bin", "10"])), Some(0));
        assert_eq!(try_run(&s(&["calc", "--help"])), Some(0));
        assert_eq!(try_run(&s(&["calc", "1/0"])), Some(1));
        assert_eq!(try_run(&s(&["calc", "--hex", "1.5"])), Some(1));
        assert_eq!(try_run(&s(&["calc"])), Some(1));
    }

    #[test]
    fn basic_arithmetic_and_precedence() {
        assert_eq!(eval_expr("1 + 2 * 3").unwrap(), 7.0);
        assert_eq!(eval_expr("(1 + 2) * 3").unwrap(), 9.0);
        assert_eq!(eval_expr("10 - 3 - 2").unwrap(), 5.0);
        assert_eq!(eval_expr("20 / 4 / 2").unwrap(), 2.5);
        assert_eq!(eval_expr("10 % 3").unwrap(), 1.0);
        assert_eq!(eval_expr("2^3^2").unwrap(), 512.0);
    }

    #[test]
    fn unary_operators() {
        assert_eq!(eval_expr("-5").unwrap(), -5.0);
        assert_eq!(eval_expr("--5").unwrap(), 5.0);
        assert_eq!(eval_expr("+5").unwrap(), 5.0);
        assert_eq!(eval_expr("-2^2").unwrap(), -4.0);
        assert_eq!(eval_expr("(-2)^2").unwrap(), 4.0);
        assert_eq!(eval_expr("2^-1").unwrap(), 0.5);
        assert_eq!(eval_expr("-(3 + 4)").unwrap(), -7.0);
    }

    #[test]
    fn constants_and_functions() {
        assert!((eval_expr("pi").unwrap() - consts::PI).abs() < 1e-12);
        assert!((eval_expr("PI").unwrap() - consts::PI).abs() < 1e-12);
        assert!((eval_expr("e").unwrap() - consts::E).abs() < 1e-12);
        assert_eq!(eval_expr("sqrt(16)").unwrap(), 4.0);
        assert_eq!(eval_expr("abs(-42.5)").unwrap(), 42.5);
        assert!(eval_expr("sin(0)").unwrap().abs() < 1e-12);
        assert!((eval_expr("sin(pi/2)").unwrap() - 1.0).abs() < 1e-12);
        assert!((eval_expr("cos(0)").unwrap() - 1.0).abs() < 1e-12);
        assert!((eval_expr("cos(pi)").unwrap() + 1.0).abs() < 1e-12);
        assert_eq!(eval_expr("(2+3)*sqrt(16)").unwrap(), 20.0);
    }

    #[test]
    fn number_formats_and_scientific_notation() {
        assert_eq!(eval_expr(".5 + 1.5").unwrap(), 2.0);
        assert_eq!(eval_expr("1e3 + 2.5e2").unwrap(), 1250.0);
        assert_eq!(eval_expr("5e-1").unwrap(), 0.5);
        assert_eq!(eval_expr("0xff").unwrap(), 255.0);
        assert_eq!(eval_expr("0b1010").unwrap(), 10.0);
        assert_eq!(eval_expr("0o17").unwrap(), 15.0);
    }

    #[test]
    fn hex_bin_and_decimal_formatting() {
        assert_eq!(format_result(255.0, OutputFormat::Hex).unwrap(), "0xff");
        assert_eq!(format_result(-16.0, OutputFormat::Hex).unwrap(), "-0x10");
        assert_eq!(format_result(10.0, OutputFormat::Bin).unwrap(), "0b1010");
        assert_eq!(format_result(-5.0, OutputFormat::Bin).unwrap(), "-0b101");
        assert_eq!(format_result(-0.0, OutputFormat::Decimal).unwrap(), "0");
        assert_eq!(format_result(0.1 + 0.2, OutputFormat::Decimal).unwrap(), "0.3");
        assert!(format_result(1.5, OutputFormat::Hex).is_err());
        assert!(format_result(1.5, OutputFormat::Bin).is_err());
    }

    #[test]
    fn errors_and_safety_guards() {
        assert!(eval_expr("").is_err());
        assert!(eval_expr("1 / 0").unwrap_err().contains("division by zero"));
        assert!(eval_expr("1 % 0").unwrap_err().contains("modulo by zero"));
        assert!(eval_expr("sqrt(-1)").unwrap_err().contains("negative"));
        assert!(eval_expr("(-1)^0.5").unwrap_err().contains("NaN"));
        assert!(eval_expr("10^400").unwrap_err().contains("overflow"));
        assert!(eval_expr("(1+2").is_err());
        assert!(eval_expr("1+2)").is_err());
        assert!(eval_expr("sqrt").is_err());
        assert!(eval_expr("foo(1)").is_err());
        assert!(eval_expr("1 @ 2").is_err());
        assert!(eval_expr(".").is_err());
    }

    #[test]
    fn depth_limit_prevents_stack_overflow() {
        let deep = format!("{}1{}", "(".repeat(MAX_DEPTH + 10), ")".repeat(MAX_DEPTH + 10));
        let err = eval_expr(&deep).unwrap_err();
        assert!(err.contains("nested too deeply"), "got: {err}");

        let ok = format!("{}1{}", "(".repeat(MAX_DEPTH - 1), ")".repeat(MAX_DEPTH - 1));
        assert_eq!(eval_expr(&ok).unwrap(), 1.0);
    }

    #[test]
    fn parse_args_flags_and_negative_expr() {
        let (fmt, expr) = parse_args(&s(&["--hex", "255"])).unwrap().unwrap();
        assert_eq!(fmt, OutputFormat::Hex);
        assert_eq!(expr, "255");

        let (fmt, expr) = parse_args(&s(&["-5", "+", "2"])).unwrap().unwrap();
        assert_eq!(fmt, OutputFormat::Decimal);
        assert_eq!(expr, "-5 + 2");

        let (fmt, expr) = parse_args(&s(&["10", "--bin"])).unwrap().unwrap();
        assert_eq!(fmt, OutputFormat::Bin);
        assert_eq!(expr, "10");

        assert!(parse_args(&s(&["--help"])).unwrap().is_none());
    }
}
