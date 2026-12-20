//! Safe recursive-descent math expression parser and evaluator for Launcher `=` queries.
//!
//! Zero external crates (`std` only). Supports `+`, `-`, `*`, `/`, `%`, `^`, parentheses,
//! unary `+`/`-`, constants `pi` and `e`, and functions `sqrt`, `abs`, `sin`, `cos`.
//!
//! Hardened against division/modulo by zero, NaN/Inf propagation, deep recursion,
//! oversized inputs, and arbitrary Unicode strings. Never panics.

use std::error::Error;
use std::f64::consts::{E, PI};
use std::fmt;

/// Maximum permitted recursive descent nesting depth.
pub const MAX_RECURSION_DEPTH: usize = 64;

/// Maximum permitted input length in bytes.
pub const MAX_INPUT_LEN: usize = 512;

/// Errors returned by [`eval`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MathError {
    Empty,
    InputTooLong,
    DepthExceeded,
    UnexpectedChar(char, usize),
    UnexpectedToken(usize),
    ExpectedClosingParen(usize),
    UnknownIdentifier(String),
    DivisionByZero,
    ModuloByZero,
    InvalidDomain,
    NonFinite,
    TrailingInput(usize),
}

impl fmt::Display for MathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MathError::Empty => write!(f, "empty expression"),
            MathError::InputTooLong => write!(f, "expression exceeds maximum length"),
            MathError::DepthExceeded => write!(f, "expression nesting depth exceeded"),
            MathError::UnexpectedChar(c, pos) => {
                write!(f, "unexpected character '{}' at byte {}", c, pos)
            }
            MathError::UnexpectedToken(pos) => write!(f, "unexpected token at byte {}", pos),
            MathError::ExpectedClosingParen(pos) => {
                write!(f, "expected ')' at byte {}", pos)
            }
            MathError::UnknownIdentifier(name) => write!(f, "unknown identifier '{}'", name),
            MathError::DivisionByZero => write!(f, "division by zero"),
            MathError::ModuloByZero => write!(f, "modulo by zero"),
            MathError::InvalidDomain => write!(f, "value outside function domain"),
            MathError::NonFinite => write!(f, "result is not finite"),
            MathError::TrailingInput(pos) => write!(f, "unexpected trailing input at byte {}", pos),
        }
    }
}

impl Error for MathError {}

/// Evaluates a math expression string and returns the finite result.
///
/// A single leading `=` (after whitespace) is stripped automatically so both
/// `"=2+2"` and `"2+2"` are accepted.
pub fn eval(input: &str) -> Result<f64, MathError> {
    if input.len() > MAX_INPUT_LEN {
        return Err(MathError::InputTooLong);
    }

    let trimmed = input.trim();
    let expr = trimmed
        .strip_prefix('=')
        .map(str::trim)
        .unwrap_or(trimmed);

    if expr.is_empty() {
        return Err(MathError::Empty);
    }

    let mut parser = Parser::new(expr);
    let value = parser.parse_add()?;
    parser.skip_ws();
    if !parser.is_eof() {
        return Err(MathError::TrailingInput(parser.pos));
    }

    normalize_finite(value)
}

/// Convenience wrapper around [`eval`] returning `Option<f64>`.
pub fn eval_opt(input: &str) -> Option<f64> {
    eval(input).ok()
}

/// Formats a finite `f64` for display in the Launcher (clean integers, no trailing zeros).
/// Returns `None` if `value` is NaN or infinite.
pub fn format_result(value: f64) -> Option<String> {
    if !value.is_finite() {
        return None;
    }
    let v = if value == 0.0 { 0.0 } else { value };
    if v.abs() < 1e15 && (v - v.round()).abs() < 1e-12 {
        return Some(format!("{}", v.round() as i64));
    }
    let raw = format!("{:.10}", v);
    let trimmed = raw.trim_end_matches('0').trim_end_matches('.');
    if trimmed.is_empty() || trimmed == "-0" {
        Some("0".to_string())
    } else {
        Some(trimmed.to_string())
    }
}

fn normalize_finite(value: f64) -> Result<f64, MathError> {
    if !value.is_finite() {
        return Err(MathError::NonFinite);
    }
    if value == 0.0 {
        Ok(0.0)
    } else {
        Ok(value)
    }
}

struct Parser<'a> {
    input: &'a str,
    pos: usize,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            input,
            pos: 0,
            depth: 0,
        }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.input.len()
    }

    fn peek_char(&self) -> Option<char> {
        self.input[self.pos..].chars().next()
    }

    fn next_char(&mut self) -> Option<char> {
        let ch = self.peek_char()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    fn skip_ws(&mut self) {
        while let Some(ch) = self.peek_char() {
            if ch.is_whitespace() {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn enter(&mut self) -> Result<(), MathError> {
        self.depth = self.depth.saturating_add(1);
        if self.depth > MAX_RECURSION_DEPTH {
            return Err(MathError::DepthExceeded);
        }
        Ok(())
    }

    fn leave(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    /// add := mul (('+' | '-') mul)*
    fn parse_add(&mut self) -> Result<f64, MathError> {
        let mut lhs = self.parse_mul()?;
        loop {
            self.skip_ws();
            match self.peek_char() {
                Some('+') => {
                    self.next_char();
                    let rhs = self.parse_mul()?;
                    lhs = normalize_finite(lhs + rhs)?;
                }
                Some('-') => {
                    self.next_char();
                    let rhs = self.parse_mul()?;
                    lhs = normalize_finite(lhs - rhs)?;
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    /// mul := unary (('*' | '/' | '%') unary)*
    fn parse_mul(&mut self) -> Result<f64, MathError> {
        let mut lhs = self.parse_unary()?;
        loop {
            self.skip_ws();
            match self.peek_char() {
                Some('*') => {
                    self.next_char();
                    let rhs = self.parse_unary()?;
                    lhs = normalize_finite(lhs * rhs)?;
                }
                Some('/') => {
                    self.next_char();
                    let rhs = self.parse_unary()?;
                    if rhs == 0.0 {
                        return Err(MathError::DivisionByZero);
                    }
                    lhs = normalize_finite(lhs / rhs)?;
                }
                Some('%') => {
                    self.next_char();
                    let rhs = self.parse_unary()?;
                    if rhs == 0.0 {
                        return Err(MathError::ModuloByZero);
                    }
                    lhs = normalize_finite(lhs % rhs)?;
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    /// unary := ('+' | '-') unary | pow
    fn parse_unary(&mut self) -> Result<f64, MathError> {
        self.skip_ws();
        match self.peek_char() {
            Some('+') => {
                self.next_char();
                self.enter()?;
                let res = self.parse_unary();
                self.leave();
                normalize_finite(res?)
            }
            Some('-') => {
                self.next_char();
                self.enter()?;
                let res = self.parse_unary();
                self.leave();
                normalize_finite(-res?)
            }
            _ => self.parse_pow(),
        }
    }

    /// pow := primary ('^' unary)?  (right-associative; binds tighter than unary `-`)
    fn parse_pow(&mut self) -> Result<f64, MathError> {
        let base = self.parse_primary()?;
        self.skip_ws();
        if self.peek_char() == Some('^') {
            self.next_char();
            self.enter()?;
            let exp_res = self.parse_unary();
            self.leave();
            let exp = exp_res?;
            let result = base.powf(exp);
            if !result.is_finite() {
                if base < 0.0 && exp.fract() != 0.0 {
                    return Err(MathError::InvalidDomain);
                }
                return Err(MathError::NonFinite);
            }
            Ok(if result == 0.0 { 0.0 } else { result })
        } else {
            Ok(base)
        }
    }

    /// primary := number | '(' add ')' | constant | func '(' add ')'
    fn parse_primary(&mut self) -> Result<f64, MathError> {
        self.skip_ws();
        let start = self.pos;
        let ch = match self.peek_char() {
            Some(c) => c,
            None => return Err(MathError::UnexpectedToken(start)),
        };

        if ch == '(' {
            self.next_char();
            self.enter()?;
            let inner = self.parse_add();
            self.leave();
            let val = inner?;
            self.skip_ws();
            if self.peek_char() == Some(')') {
                self.next_char();
                return Ok(val);
            }
            return Err(MathError::ExpectedClosingParen(self.pos));
        }

        if ch.is_ascii_digit() || ch == '.' {
            return self.parse_number();
        }

        if ch.is_ascii_alphabetic() || ch == '_' {
            return self.parse_ident();
        }

        Err(MathError::UnexpectedChar(ch, start))
    }

    fn parse_number(&mut self) -> Result<f64, MathError> {
        let start = self.pos;
        let mut saw_digit = false;
        let mut saw_dot = false;

        while let Some(ch) = self.peek_char() {
            if ch.is_ascii_digit() {
                saw_digit = true;
                self.pos += 1;
            } else if ch == '.' && !saw_dot {
                saw_dot = true;
                self.pos += 1;
            } else {
                break;
            }
        }

        if !saw_digit {
            return Err(MathError::UnexpectedChar('.', start));
        }

        // Optional scientific notation exponent: e/E [+-]? digits
        if matches!(self.peek_char(), Some('e') | Some('E')) {
            let exp_start = self.pos;
            self.pos += 1;
            if matches!(self.peek_char(), Some('+') | Some('-')) {
                self.pos += 1;
            }
            let mut saw_exp_digit = false;
            while let Some(ch) = self.peek_char() {
                if ch.is_ascii_digit() {
                    saw_exp_digit = true;
                    self.pos += 1;
                } else {
                    break;
                }
            }
            if !saw_exp_digit {
                // Rewind so `e` isn't silently swallowed as an incomplete exponent
                self.pos = exp_start;
            }
        }

        let slice = &self.input[start..self.pos];
        let val = slice
            .parse::<f64>()
            .map_err(|_| MathError::UnexpectedToken(start))?;
        normalize_finite(val)
    }

    fn parse_ident(&mut self) -> Result<f64, MathError> {
        let start = self.pos;
        while let Some(ch) = self.peek_char() {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                self.pos += 1;
            } else {
                break;
            }
        }

        let raw = &self.input[start..self.pos];
        let name = raw.to_ascii_lowercase();

        // Constants
        match name.as_str() {
            "pi" => return Ok(PI),
            "e" => return Ok(E),
            _ => {}
        }

        // Functions require '(' arg ')'
        match name.as_str() {
            "sqrt" | "abs" | "sin" | "cos" => {
                self.skip_ws();
                if self.peek_char() != Some('(') {
                    return Err(MathError::UnexpectedToken(self.pos));
                }
                self.next_char();
                self.enter()?;
                let arg_res = self.parse_add();
                self.leave();
                let arg = arg_res?;
                self.skip_ws();
                if self.peek_char() != Some(')') {
                    return Err(MathError::ExpectedClosingParen(self.pos));
                }
                self.next_char();

                let result = match name.as_str() {
                    "sqrt" => {
                        if arg < 0.0 {
                            return Err(MathError::InvalidDomain);
                        }
                        arg.sqrt()
                    }
                    "abs" => arg.abs(),
                    "sin" => arg.sin(),
                    "cos" => arg.cos(),
                    _ => unreachable!(),
                };
                normalize_finite(result)
            }
            _ => Err(MathError::UnknownIdentifier(raw.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_approx(expr: &str, expected: f64) {
        let got = eval(expr).unwrap_or_else(|e| panic!("eval({:?}) failed: {}", expr, e));
        let diff = (got - expected).abs();
        assert!(
            diff < 1e-9,
            "eval({:?}): got {}, expected {} (diff {})",
            expr,
            got,
            expected,
            diff
        );
    }

    #[test]
    fn basic_arithmetic_and_precedence() {
        assert_approx("1 + 2", 3.0);
        assert_approx("=1 + 2", 3.0);
        assert_approx("  =  10 - 3 * 2 ", 4.0);
        assert_approx("(10 - 3) * 2", 14.0);
        assert_approx("20 / 4 + 3", 8.0);
        assert_approx("17 % 5", 2.0);
        assert_approx("2.5 * 4", 10.0);
        assert_approx(".5 + .25", 0.75);
        assert_approx("1e3 + 2.5e-1", 1000.25);
    }

    #[test]
    fn unary_and_power() {
        assert_approx("-5", -5.0);
        assert_approx("+5", 5.0);
        assert_approx("--7", 7.0);
        assert_approx("-2^2", -4.0);
        assert_approx("(-2)^2", 4.0);
        assert_approx("2^3^2", 512.0);
        assert_approx("2^-3", 0.125);
        assert_approx("0^0", 1.0);
    }

    #[test]
    fn constants_and_functions() {
        assert_approx("pi", PI);
        assert_approx("PI * 2", 2.0 * PI);
        assert_approx("e", E);
        assert_approx("E ^ 2", E * E);
        assert_approx("sqrt(16)", 4.0);
        assert_approx("SQRT(2)", 2.0_f64.sqrt());
        assert_approx("abs(-42.5)", 42.5);
        assert_approx("abs(0)", 0.0);
        assert_approx("sin(0)", 0.0);
        assert_approx("sin(pi / 2)", 1.0);
        assert_approx("cos(0)", 1.0);
        assert_approx("cos(pi)", -1.0);
        assert_approx("sqrt(abs(-9)) + cos(0)", 4.0);
    }

    #[test]
    fn safety_div_mod_domain_nonfinite() {
        assert_eq!(eval("1 / 0"), Err(MathError::DivisionByZero));
        assert_eq!(eval("1 / (5 - 5)"), Err(MathError::DivisionByZero));
        assert_eq!(eval("5 % 0"), Err(MathError::ModuloByZero));
        assert_eq!(eval("sqrt(-1)"), Err(MathError::InvalidDomain));
        assert_eq!(eval("(-2)^0.5"), Err(MathError::InvalidDomain));
        assert_eq!(eval("1e309"), Err(MathError::NonFinite));
        assert_eq!(eval("10^400"), Err(MathError::NonFinite));
        assert_eq!(eval("1e308 * 10"), Err(MathError::NonFinite));
        assert_eq!(eval("0^-1"), Err(MathError::NonFinite));
        assert_eq!(eval_opt("1/0"), None);
    }

    #[test]
    fn safety_deep_recursion_and_input_limits() {
        let deep_parens = "(".repeat(MAX_RECURSION_DEPTH + 10)
            + "1"
            + &")".repeat(MAX_RECURSION_DEPTH + 10);
        assert_eq!(eval(&deep_parens), Err(MathError::DepthExceeded));

        let deep_unary = "-".repeat(MAX_RECURSION_DEPTH + 5) + "1";
        assert_eq!(eval(&deep_unary), Err(MathError::DepthExceeded));

        let deep_pow = "2^".repeat(MAX_RECURSION_DEPTH + 5) + "1";
        assert_eq!(eval(&deep_pow), Err(MathError::DepthExceeded));

        let too_long = "1+".repeat(MAX_INPUT_LEN);
        assert_eq!(eval(&too_long), Err(MathError::InputTooLong));
    }

    #[test]
    fn safety_arbitrary_and_unicode_input() {
        assert_eq!(eval(""), Err(MathError::Empty));
        assert_eq!(eval("   "), Err(MathError::Empty));
        assert_eq!(eval("="), Err(MathError::Empty));
        assert!(eval("==2").is_err());
        assert!(eval("foo(1)").is_err());
        assert!(eval("sqrt 4").is_err());
        assert!(eval("sqrt(4").is_err());
        assert!(eval("(1 + 2").is_err());
        assert!(eval("1 + 2)").is_err());
        assert!(eval("1 2").is_err());
        assert!(eval(".").is_err());
        assert!(eval("1 +").is_err());
        assert!(eval("🚀 + 1").is_err());
        assert!(eval("żółć").is_err());
        assert!(eval("1 + \0").is_err());
    }

    #[test]
    fn negative_zero_and_formatting() {
        let v = eval("-0").unwrap();
        assert!(v.is_sign_positive());
        assert_eq!(format_result(4.0), Some("4".to_string()));
        assert_eq!(format_result(-0.0), Some("0".to_string()));
        assert_eq!(format_result(3.5), Some("3.5".to_string()));
        assert_eq!(format_result(f64::NAN), None);
        assert_eq!(format_result(f64::INFINITY), None);
    }
}
