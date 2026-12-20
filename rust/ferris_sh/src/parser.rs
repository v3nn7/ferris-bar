//! Shell command parser for `ferris-sh`.
//!
//! Converts a slice of [`crate::lexer::Token`] values into a structured
//! [`CommandList`] AST supporting pipelines, list operators (`;`, `&&`, `||`),
//! leading environment assignments (`KEY=VAL cmd`), and I/O redirections.

use crate::lexer::Token;

/// Control operator separating consecutive pipelines in a [`CommandList`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListOp {
    /// `;` — execute the next pipeline unconditionally.
    Always,
    /// `&&` — execute the next pipeline only if the previous exited with 0.
    And,
    /// `||` — execute the next pipeline only if the previous exited non-zero.
    Or,
}

/// A single I/O redirection attached to a [`SimpleCmd`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Redirect {
    pub target: String,
    pub append: bool,
    pub stderr: bool,
    pub stdin: bool,
}

/// A single simple command with optional leading env assignments and redirections.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimpleCmd {
    pub argv: Vec<String>,
    pub env: Vec<(String, String)>,
    pub redirects: Vec<Redirect>,
}

impl SimpleCmd {
    fn is_empty(&self) -> bool {
        self.argv.is_empty() && self.env.is_empty() && self.redirects.is_empty()
    }
}

/// A sequence of simple commands connected by pipes (`|`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pipeline {
    pub cmds: Vec<SimpleCmd>,
}

/// A sequence of pipelines separated by optional [`ListOp`] operators.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandList {
    pub items: Vec<(Pipeline, Option<ListOp>)>,
}

/// Parse a slice of lexer tokens into a [`CommandList`].
pub fn parse(tokens: &[Token]) -> Result<CommandList, String> {
    if tokens.is_empty() {
        return Ok(CommandList { items: Vec::new() });
    }

    let mut pos = 0;
    let mut items: Vec<(Pipeline, Option<ListOp>)> = Vec::new();

    while pos < tokens.len() {
        let pipeline = parse_pipeline(tokens, &mut pos)?;

        let op = if pos < tokens.len() {
            match &tokens[pos] {
                Token::Semi => {
                    pos += 1;
                    Some(ListOp::Always)
                }
                Token::AndAnd => {
                    pos += 1;
                    if pos >= tokens.len() {
                        return Err("unexpected end of input after '&&'".to_string());
                    }
                    Some(ListOp::And)
                }
                Token::OrOr => {
                    pos += 1;
                    if pos >= tokens.len() {
                        return Err("unexpected end of input after '||'".to_string());
                    }
                    Some(ListOp::Or)
                }
                other => {
                    return Err(format!("unexpected token: {:?}", other));
                }
            }
        } else {
            None
        };

        items.push((pipeline, op));
    }

    Ok(CommandList { items })
}

fn parse_pipeline(tokens: &[Token], pos: &mut usize) -> Result<Pipeline, String> {
    let mut cmds = Vec::new();

    loop {
        let cmd = parse_simple_cmd(tokens, pos)?;
        if cmd.is_empty() {
            return Err(format!(
                "expected command near {}",
                describe_token(tokens.get(*pos))
            ));
        }
        cmds.push(cmd);

        if matches!(tokens.get(*pos), Some(Token::Pipe)) {
            *pos += 1;
            if *pos >= tokens.len() {
                return Err("unexpected end of input after '|'".to_string());
            }
        } else {
            break;
        }
    }

    Ok(Pipeline { cmds })
}

fn parse_simple_cmd(tokens: &[Token], pos: &mut usize) -> Result<SimpleCmd, String> {
    let mut argv = Vec::new();
    let mut env = Vec::new();
    let mut redirects = Vec::new();

    while *pos < tokens.len() {
        match &tokens[*pos] {
            Token::Word(w) => {
                if argv.is_empty() {
                    if let Some((k, v)) = split_env_assignment(w) {
                        env.push((k.to_string(), v.to_string()));
                        *pos += 1;
                        continue;
                    }
                }
                argv.push(w.clone());
                *pos += 1;
            }
            Token::RedirectOut => {
                *pos += 1;
                let target = expect_redirect_target(tokens, pos, ">")?;
                redirects.push(Redirect {
                    target,
                    append: false,
                    stderr: false,
                    stdin: false,
                });
            }
            Token::RedirectAppend => {
                *pos += 1;
                let target = expect_redirect_target(tokens, pos, ">>")?;
                redirects.push(Redirect {
                    target,
                    append: true,
                    stderr: false,
                    stdin: false,
                });
            }
            Token::RedirectIn => {
                *pos += 1;
                let target = expect_redirect_target(tokens, pos, "<")?;
                redirects.push(Redirect {
                    target,
                    append: false,
                    stderr: false,
                    stdin: true,
                });
            }
            Token::RedirectErr => {
                *pos += 1;
                let target = expect_redirect_target(tokens, pos, "2>")?;
                redirects.push(Redirect {
                    target,
                    append: false,
                    stderr: true,
                    stdin: false,
                });
            }
            Token::Pipe | Token::Semi | Token::AndAnd | Token::OrOr => break,
        }
    }

    Ok(SimpleCmd {
        argv,
        env,
        redirects,
    })
}

fn expect_redirect_target(
    tokens: &[Token],
    pos: &mut usize,
    op: &str,
) -> Result<String, String> {
    match tokens.get(*pos) {
        Some(Token::Word(target)) => {
            *pos += 1;
            Ok(target.clone())
        }
        other => Err(format!(
            "expected filename after '{}', found {}",
            op,
            describe_token(other)
        )),
    }
}

/// Splits a word of the form `NAME=VALUE` where `NAME` is a valid shell identifier.
fn split_env_assignment(word: &str) -> Option<(&str, &str)> {
    let eq_idx = word.find('=')?;
    if eq_idx == 0 {
        return None;
    }
    let name = &word[..eq_idx];
    let mut chars = name.chars();
    let first = chars.next()?;
    if !(first.is_ascii_alphabetic() || first == '_') {
        return None;
    }
    if !chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    Some((name, &word[eq_idx + 1..]))
}

fn describe_token(tok: Option<&Token>) -> &'static str {
    match tok {
        None => "end of input",
        Some(Token::Word(_)) => "word",
        Some(Token::Pipe) => "'|'",
        Some(Token::Semi) => "';'",
        Some(Token::AndAnd) => "'&&'",
        Some(Token::OrOr) => "'||'",
        Some(Token::RedirectOut) => "'>'",
        Some(Token::RedirectAppend) => "'>>'",
        Some(Token::RedirectIn) => "'<'",
        Some(Token::RedirectErr) => "'2>'",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(s: &str) -> Token {
        Token::Word(s.to_string())
    }

    #[test]
    fn parse_empty_tokens() {
        let list = parse(&[]).unwrap();
        assert!(list.items.is_empty());
    }

    #[test]
    fn parse_single_command() {
        let list = parse(&[w("echo"), w("hello"), w("world")]).unwrap();
        assert_eq!(list.items.len(), 1);
        let (pl, op) = &list.items[0];
        assert_eq!(*op, None);
        assert_eq!(pl.cmds.len(), 1);
        assert_eq!(pl.cmds[0].argv, vec!["echo", "hello", "world"]);
        assert!(pl.cmds[0].env.is_empty());
        assert!(pl.cmds[0].redirects.is_empty());
    }

    #[test]
    fn parse_env_assignments_only_before_argv() {
        let tokens = vec![
            w("FOO=bar"),
            w("EMPTY="),
            w("_X1=a=b"),
            w("env"),
            w("BAZ=qux"),
            w("1BAD=val"),
        ];
        let list = parse(&tokens).unwrap();
        let cmd = &list.items[0].0.cmds[0];
        assert_eq!(
            cmd.env,
            vec![
                ("FOO".to_string(), "bar".to_string()),
                ("EMPTY".to_string(), "".to_string()),
                ("_X1".to_string(), "a=b".to_string()),
            ]
        );
        assert_eq!(cmd.argv, vec!["env", "BAZ=qux", "1BAD=val"]);
    }

    #[test]
    fn parse_env_only_command() {
        let list = parse(&[w("FOO=123")]).unwrap();
        assert_eq!(list.items.len(), 1);
        let cmd = &list.items[0].0.cmds[0];
        assert!(cmd.argv.is_empty());
        assert_eq!(cmd.env, vec![("FOO".to_string(), "123".to_string())]);
    }

    #[test]
    fn parse_invalid_identifier_is_argv() {
        let list = parse(&[w("=val"), w("arg")]).unwrap();
        let cmd = &list.items[0].0.cmds[0];
        assert!(cmd.env.is_empty());
        assert_eq!(cmd.argv, vec!["=val", "arg"]);
    }

    #[test]
    fn parse_pipeline() {
        let tokens = vec![
            w("cat"),
            w("a.txt"),
            Token::Pipe,
            w("grep"),
            w("foo"),
            Token::Pipe,
            w("wc"),
            w("-l"),
        ];
        let list = parse(&tokens).unwrap();
        assert_eq!(list.items.len(), 1);
        let (pl, op) = &list.items[0];
        assert_eq!(*op, None);
        assert_eq!(pl.cmds.len(), 3);
        assert_eq!(pl.cmds[0].argv, vec!["cat", "a.txt"]);
        assert_eq!(pl.cmds[1].argv, vec!["grep", "foo"]);
        assert_eq!(pl.cmds[2].argv, vec!["wc", "-l"]);
    }

    #[test]
    fn parse_list_operators() {
        let tokens = vec![
            w("a"),
            Token::Semi,
            w("b"),
            Token::AndAnd,
            w("c"),
            Token::OrOr,
            w("d"),
            Token::Semi,
        ];
        let list = parse(&tokens).unwrap();
        assert_eq!(list.items.len(), 4);
        assert_eq!(list.items[0].0.cmds[0].argv, vec!["a"]);
        assert_eq!(list.items[0].1, Some(ListOp::Always));
        assert_eq!(list.items[1].0.cmds[0].argv, vec!["b"]);
        assert_eq!(list.items[1].1, Some(ListOp::And));
        assert_eq!(list.items[2].0.cmds[0].argv, vec!["c"]);
        assert_eq!(list.items[2].1, Some(ListOp::Or));
        assert_eq!(list.items[3].0.cmds[0].argv, vec!["d"]);
        assert_eq!(list.items[3].1, Some(ListOp::Always));
    }

    #[test]
    fn parse_all_redirects() {
        let tokens = vec![
            Token::RedirectIn,
            w("in.txt"),
            w("cmd"),
            Token::RedirectOut,
            w("out.txt"),
            w("arg1"),
            Token::RedirectAppend,
            w("app.txt"),
            Token::RedirectErr,
            w("err.txt"),
        ];
        let list = parse(&tokens).unwrap();
        let cmd = &list.items[0].0.cmds[0];
        assert_eq!(cmd.argv, vec!["cmd", "arg1"]);
        assert_eq!(
            cmd.redirects,
            vec![
                Redirect {
                    target: "in.txt".to_string(),
                    append: false,
                    stderr: false,
                    stdin: true,
                },
                Redirect {
                    target: "out.txt".to_string(),
                    append: false,
                    stderr: false,
                    stdin: false,
                },
                Redirect {
                    target: "app.txt".to_string(),
                    append: true,
                    stderr: false,
                    stdin: false,
                },
                Redirect {
                    target: "err.txt".to_string(),
                    append: false,
                    stderr: true,
                    stdin: false,
                },
            ]
        );
    }

    #[test]
    fn parse_redirect_only_command() {
        let list = parse(&[Token::RedirectOut, w("empty.txt")]).unwrap();
        let cmd = &list.items[0].0.cmds[0];
        assert!(cmd.argv.is_empty());
        assert!(cmd.env.is_empty());
        assert_eq!(cmd.redirects.len(), 1);
        assert_eq!(cmd.redirects[0].target, "empty.txt");
    }

    #[test]
    fn parse_syntax_errors() {
        assert!(parse(&[Token::Pipe]).is_err());
        assert!(parse(&[Token::Semi]).is_err());
        assert!(parse(&[Token::AndAnd]).is_err());
        assert!(parse(&[Token::OrOr]).is_err());
        assert!(parse(&[w("a"), Token::Pipe]).is_err());
        assert!(parse(&[w("a"), Token::AndAnd]).is_err());
        assert!(parse(&[w("a"), Token::OrOr]).is_err());
        assert!(parse(&[w("a"), Token::Pipe, Token::Pipe, w("b")]).is_err());
        assert!(parse(&[w("a"), Token::AndAnd, Token::OrOr, w("b")]).is_err());
        assert!(parse(&[w("a"), Token::Semi, Token::Semi, w("b")]).is_err());
        assert!(parse(&[w("a"), Token::RedirectOut]).is_err());
        assert!(parse(&[w("a"), Token::RedirectAppend, Token::Pipe]).is_err());
        assert!(parse(&[w("a"), Token::RedirectIn, Token::Semi]).is_err());
        assert!(parse(&[w("a"), Token::RedirectErr]).is_err());
    }
}
