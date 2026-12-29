#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    Ident(String),
    String(String),
    Number(String),
    True,
    False,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Equal,
    Comma,
    Newline,
    Eof,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub line: usize,
    pub column: usize,
}

pub fn tokenize(source: &str) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = source.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    let mut line = 1;
    let mut column = 1;

    while i < chars.len() {
        let c = chars[i];

        if c == ' ' || c == '\t' || c == '\r' {
            i += 1;
            column += 1;
            continue;
        }

        if c == '\n' {
            tokens.push(Token {
                kind: TokenKind::Newline,
                line,
                column,
            });
            i += 1;
            line += 1;
            column = 1;
            continue;
        }

        if c == '#' || (c == '/' && chars.get(i + 1) == Some(&'/')) {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
                column += 1;
            }
            continue;
        }

        let start_line = line;
        let start_column = column;

        let simple = match c {
            '{' => Some(TokenKind::LBrace),
            '}' => Some(TokenKind::RBrace),
            '[' => Some(TokenKind::LBracket),
            ']' => Some(TokenKind::RBracket),
            '=' => Some(TokenKind::Equal),
            ',' => Some(TokenKind::Comma),
            _ => None,
        };
        if let Some(kind) = simple {
            tokens.push(Token {
                kind,
                line: start_line,
                column: start_column,
            });
            i += 1;
            column += 1;
            continue;
        }

        if c == '"' {
            i += 1;
            column += 1;
            let mut value = String::new();
            let mut closed = false;
            while i < chars.len() {
                let ch = chars[i];
                if ch == '"' {
                    closed = true;
                    i += 1;
                    column += 1;
                    break;
                }
                if ch == '\n' {
                    return Err(format!(
                        "unterminated string at line {start_line}, column {start_column}"
                    ));
                }
                if ch == '\\' {
                    let esc = chars.get(i + 1).copied().ok_or_else(|| {
                        format!("unterminated escape at line {line}, column {column}")
                    })?;
                    value.push(match esc {
                        'n' => '\n',
                        't' => '\t',
                        'r' => '\r',
                        '"' => '"',
                        '\\' => '\\',
                        other => {
                            return Err(format!(
                                "unknown escape \\{other} at line {line}, column {column}"
                            ))
                        }
                    });
                    i += 2;
                    column += 2;
                    continue;
                }
                value.push(ch);
                i += 1;
                column += 1;
            }
            if !closed {
                return Err(format!(
                    "unterminated string at line {start_line}, column {start_column}"
                ));
            }
            tokens.push(Token {
                kind: TokenKind::String(value),
                line: start_line,
                column: start_column,
            });
            continue;
        }

        if c.is_ascii_digit() || (c == '-' && chars.get(i + 1).is_some_and(|n| n.is_ascii_digit()))
        {
            let mut value = String::new();
            if c == '-' {
                value.push(c);
                i += 1;
                column += 1;
            }
            let mut seen_dot = false;
            while i < chars.len() {
                let ch = chars[i];
                if ch.is_ascii_digit() {
                    value.push(ch);
                    i += 1;
                    column += 1;
                } else if ch == '.' && !seen_dot {
                    seen_dot = true;
                    value.push(ch);
                    i += 1;
                    column += 1;
                } else {
                    break;
                }
            }
            tokens.push(Token {
                kind: TokenKind::Number(value),
                line: start_line,
                column: start_column,
            });
            continue;
        }

        if c.is_ascii_alphabetic() || c == '_' {
            let mut value = String::new();
            while i < chars.len() {
                let ch = chars[i];
                if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || ch == '.' {
                    value.push(ch);
                    i += 1;
                    column += 1;
                } else {
                    break;
                }
            }
            let kind = match value.as_str() {
                "true" => TokenKind::True,
                "false" => TokenKind::False,
                _ => TokenKind::Ident(value),
            };
            tokens.push(Token {
                kind,
                line: start_line,
                column: start_column,
            });
            continue;
        }

        return Err(format!(
            "unexpected character '{c}' at line {line}, column {column}"
        ));
    }

    tokens.push(Token {
        kind: TokenKind::Eof,
        line,
        column,
    });
    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenizes_block() {
        let tokens = tokenize("package {\n name = \"x\"\n}\n").unwrap();
        let kinds: Vec<&TokenKind> = tokens.iter().map(|t| &t.kind).collect();
        assert_eq!(
            kinds,
            vec![
                &TokenKind::Ident("package".into()),
                &TokenKind::LBrace,
                &TokenKind::Newline,
                &TokenKind::Ident("name".into()),
                &TokenKind::Equal,
                &TokenKind::String("x".into()),
                &TokenKind::Newline,
                &TokenKind::RBrace,
                &TokenKind::Newline,
                &TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn skips_comments_and_reads_bool_number() {
        let tokens = tokenize("# komentarz\nprivate = false // tez\nport = 8080\n").unwrap();
        assert!(tokens.iter().any(|t| t.kind == TokenKind::False));
        assert!(tokens
            .iter()
            .any(|t| t.kind == TokenKind::Number("8080".into())));
    }

    #[test]
    fn rejects_unterminated_string() {
        assert!(tokenize("name = \"x\n").is_err());
    }
}
