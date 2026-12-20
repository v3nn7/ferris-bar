//! Shell lexer for `ferris_sh`.
//!
//! Converts a command line string into a sequence of [`Token`]s, supporting
//! single quotes, double quotes with backslash escapes, unquoted backslash
//! escapes, `#` comments at word boundaries, and shell operators.

/// A single lexical token produced from shell input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    Word(String),
    Pipe,
    Semi,
    AndAnd,
    OrOr,
    RedirectOut,
    RedirectAppend,
    RedirectIn,
    RedirectErr,
}

/// Tokenize a shell command string into a vector of [`Token`]s.
///
/// Returns an `Err` if the input contains an unclosed quote or a dangling
/// trailing backslash.
pub fn tokenize(input: &str) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    let mut chars = input.chars().peekable();
    let mut current = String::new();
    let mut in_word = false;

    let flush_word = |tokens: &mut Vec<Token>, current: &mut String, in_word: &mut bool| {
        if *in_word {
            tokens.push(Token::Word(std::mem::take(current)));
            *in_word = false;
        }
    };

    while let Some(ch) = chars.next() {
        match ch {
            // Whitespace terminates the current word.
            c if c.is_whitespace() => {
                flush_word(&mut tokens, &mut current, &mut in_word);
            }

            // `#` begins a comment to end of line when at a word boundary.
            '#' if !in_word => {
                for next in chars.by_ref() {
                    if next == '\n' {
                        break;
                    }
                }
            }

            // Single-quoted literal segment (no escapes inside).
            '\'' => {
                in_word = true;
                let mut closed = false;
                for next in chars.by_ref() {
                    if next == '\'' {
                        closed = true;
                        break;
                    }
                    current.push(next);
                }
                if !closed {
                    return Err("unclosed single quote".to_string());
                }
            }

            // Double-quoted segment with backslash escapes.
            '"' => {
                in_word = true;
                let mut closed = false;
                while let Some(next) = chars.next() {
                    match next {
                        '"' => {
                            closed = true;
                            break;
                        }
                        '\\' => match chars.next() {
                            Some('\n') => {
                                // Line continuation inside double quotes.
                            }
                            Some(esc @ ('"' | '\\' | '$' | '`')) => {
                                current.push(esc);
                            }
                            Some(other) => {
                                current.push('\\');
                                current.push(other);
                            }
                            None => {
                                return Err("trailing backslash in double quotes".to_string());
                            }
                        },
                        other => current.push(other),
                    }
                }
                if !closed {
                    return Err("unclosed double quote".to_string());
                }
            }

            // Unquoted backslash: preserve Windows path separators (e.g. .\target\release\rbs.exe).
            '\\' => match chars.next() {
                Some('\n') => {
                    // Line continuation outside quotes.
                }
                Some(esc @ (' ' | '\t' | '"' | '\'' | '\\' | '|' | '&' | ';' | '<' | '>' | '$' | '(' | ')' | '`')) => {
                    in_word = true;
                    current.push(esc);
                }
                Some(other) => {
                    in_word = true;
                    current.push('\\');
                    current.push(other);
                }
                None => {
                    in_word = true;
                    current.push('\\');
                }
            },

            // Pipe or logical OR.
            '|' => {
                flush_word(&mut tokens, &mut current, &mut in_word);
                if chars.peek() == Some(&'|') {
                    chars.next();
                    tokens.push(Token::OrOr);
                } else {
                    tokens.push(Token::Pipe);
                }
            }

            // Command separator.
            ';' => {
                flush_word(&mut tokens, &mut current, &mut in_word);
                tokens.push(Token::Semi);
            }

            // Logical AND (`&&`); lone `&` stays part of a word.
            '&' => {
                if chars.peek() == Some(&'&') {
                    flush_word(&mut tokens, &mut current, &mut in_word);
                    chars.next();
                    tokens.push(Token::AndAnd);
                } else {
                    in_word = true;
                    current.push('&');
                }
            }

            // Output redirection (`>` or `>>`).
            '>' => {
                flush_word(&mut tokens, &mut current, &mut in_word);
                if chars.peek() == Some(&'>') {
                    chars.next();
                    tokens.push(Token::RedirectAppend);
                } else {
                    tokens.push(Token::RedirectOut);
                }
            }

            // Input redirection.
            '<' => {
                flush_word(&mut tokens, &mut current, &mut in_word);
                tokens.push(Token::RedirectIn);
            }

            // Stderr redirection (`2>`) at a word boundary (not `2>>`).
            '2' if !in_word => {
                let mut lookahead = chars.clone();
                if lookahead.next() == Some('>') && lookahead.peek() != Some(&'>') {
                    chars.next(); // consume '>'
                    tokens.push(Token::RedirectErr);
                } else {
                    in_word = true;
                    current.push('2');
                }
            }

            // Regular word character.
            other => {
                in_word = true;
                current.push(other);
            }
        }
    }

    flush_word(&mut tokens, &mut current, &mut in_word);
    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(s: &str) -> Token {
        Token::Word(s.to_string())
    }

    #[test]
    fn empty_and_whitespace() {
        assert_eq!(tokenize(""), Ok(vec![]));
        assert_eq!(tokenize("   \t\r\n  "), Ok(vec![]));
    }

    #[test]
    fn simple_words() {
        assert_eq!(
            tokenize("echo hello   world"),
            Ok(vec![w("echo"), w("hello"), w("world")])
        );
        assert_eq!(
            tokenize("  ls\t-la\n"),
            Ok(vec![w("ls"), w("-la")])
        );
    }

    #[test]
    fn single_quotes_are_literal() {
        assert_eq!(
            tokenize("echo 'hello world'"),
            Ok(vec![w("echo"), w("hello world")])
        );
        assert_eq!(
            tokenize("'a|b;c&&d||e>f<g#h\\i'"),
            Ok(vec![w("a|b;c&&d||e>f<g#h\\i")])
        );
        assert_eq!(tokenize("''"), Ok(vec![w("")]));
    }

    #[test]
    fn double_quotes_and_escapes() {
        assert_eq!(
            tokenize(r#"echo "hello world""#),
            Ok(vec![w("echo"), w("hello world")])
        );
        assert_eq!(tokenize(r#""""#), Ok(vec![w("")]));
        assert_eq!(
            tokenize(r#""a\"b\\c\$d\`e""#),
            Ok(vec![w(r#"a"b\c$d`e"#)])
        );
        assert_eq!(
            tokenize(r#""\n\t\a""#),
            Ok(vec![w(r"\n\t\a")])
        );
        assert_eq!(
            tokenize("\"line\\\ncont\""),
            Ok(vec![w("linecont")])
        );
    }

    #[test]
    fn unquoted_escapes() {
        assert_eq!(
            tokenize(r"echo hello\ world"),
            Ok(vec![w("echo"), w("hello world")])
        );
        assert_eq!(tokenize(r"a\|b"), Ok(vec![w("a|b")]));
        assert_eq!(tokenize("foo\\\nbar"), Ok(vec![w("foobar")]));
        assert_eq!(tokenize(r"\'"), Ok(vec![w("'")]));
        assert_eq!(tokenize(r#"\""#), Ok(vec![w("\"")]));
    }

    #[test]
    fn adjacent_segments_join_into_one_word() {
        assert_eq!(
            tokenize(r#"foo"bar"'baz'"#),
            Ok(vec![w("foobarbaz")])
        );
        assert_eq!(tokenize(r#"""''"#), Ok(vec![w("")]));
        assert_eq!(tokenize(r#"""foo"#), Ok(vec![w("foo")]));
    }

    #[test]
    fn operators_with_and_without_spaces() {
        assert_eq!(
            tokenize("a | b ; c && d || e > f >> g < h 2> i"),
            Ok(vec![
                w("a"),
                Token::Pipe,
                w("b"),
                Token::Semi,
                w("c"),
                Token::AndAnd,
                w("d"),
                Token::OrOr,
                w("e"),
                Token::RedirectOut,
                w("f"),
                Token::RedirectAppend,
                w("g"),
                Token::RedirectIn,
                w("h"),
                Token::RedirectErr,
                w("i"),
            ])
        );
        assert_eq!(
            tokenize("a|b;c&&d||e>f>>g<h"),
            Ok(vec![
                w("a"),
                Token::Pipe,
                w("b"),
                Token::Semi,
                w("c"),
                Token::AndAnd,
                w("d"),
                Token::OrOr,
                w("e"),
                Token::RedirectOut,
                w("f"),
                Token::RedirectAppend,
                w("g"),
                Token::RedirectIn,
                w("h"),
            ])
        );
    }

    #[test]
    fn stderr_redirect_boundaries() {
        assert_eq!(
            tokenize("cmd 2>err.txt"),
            Ok(vec![w("cmd"), Token::RedirectErr, w("err.txt")])
        );
        assert_eq!(
            tokenize("foo2>bar"),
            Ok(vec![w("foo2"), Token::RedirectOut, w("bar")])
        );
        assert_eq!(
            tokenize("cmd 2>>err.txt"),
            Ok(vec![w("cmd"), w("2"), Token::RedirectAppend, w("err.txt")])
        );
        assert_eq!(tokenize("echo 2"), Ok(vec![w("echo"), w("2")]));
    }

    #[test]
    fn single_ampersand_in_word() {
        assert_eq!(
            tokenize("curl http://x?a=1&b=2"),
            Ok(vec![w("curl"), w("http://x?a=1&b=2")])
        );
    }

    #[test]
    fn comments() {
        assert_eq!(tokenize("# just a comment"), Ok(vec![]));
        assert_eq!(
            tokenize("echo hi # trailing comment"),
            Ok(vec![w("echo"), w("hi")])
        );
        assert_eq!(
            tokenize("echo hi # comment\necho bye"),
            Ok(vec![w("echo"), w("hi"), w("echo"), w("bye")])
        );
        assert_eq!(
            tokenize("a; # after semi"),
            Ok(vec![w("a"), Token::Semi])
        );
        assert_eq!(tokenize("foo#bar"), Ok(vec![w("foo#bar")]));
        assert_eq!(
            tokenize(r##"echo "#notcomment" '#also'"##),
            Ok(vec![w("echo"), w("#notcomment"), w("#also")])
        );
    }

    #[test]
    fn errors() {
        assert!(tokenize("'unclosed").is_err());
        assert!(tokenize("\"unclosed").is_err());
        assert!(tokenize("\"trailing\\").is_err());
        assert_eq!(tokenize("trailing\\"), Ok(vec![w("trailing\\")]));
        assert_eq!(
            tokenize(r".\target\release\rbs.exe"),
            Ok(vec![w(r".\target\release\rbs.exe")])
        );
    }
}
