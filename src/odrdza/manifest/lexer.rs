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
            tokens.push(Token { kind, line, column });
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
                let current = chars[i];

                if current == '"' {
                    i += 1;
                    column += 1;
                    closed = true;
                    break;
                }

                if current == '\n' {
                    return Err(format!(
                        "unterminated string at line {start_line}, column {start_column}"
                    ));
                }

                if current == '\\' {
                    i += 1;
                    column += 1;

                    let escaped = chars.get(i).copied().ok_or_else(|| {
                        format!("incomplete escape at line {line}, column {column}")
                    })?;

                    match escaped {
                        '"' => value.push('"'),
                        '\\' => value.push('\\'),
                        'n' => value.push('\n'),
                        'r' => value.push('\r'),
                        't' => value.push('\t'),
                        other => {
                            return Err(format!(
                                "unsupported escape '\\{other}' at line {line}, column {column}"
                            ));
                        }
                    }

                    i += 1;
                    column += 1;
                    continue;
                }

                value.push(current);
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

        if c.is_ascii_digit() || (c == '-' && chars.get(i + 1).is_some_and(char::is_ascii_digit)) {
            let start = i;

            if c == '-' {
                i += 1;
                column += 1;
            }

            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
                column += 1;
            }

            let number: String = chars[start..i].iter().collect();
            if number.parse::<f64>().is_err() {
                return Err(format!(
                    "invalid numeric literal '{number}' at line {start_line}, column {start_column}"
                ));
            }

            tokens.push(Token {
                kind: TokenKind::Number(number),
                line: start_line,
                column: start_column,
            });
            continue;
        }

        if c.is_ascii_alphabetic() || c == '_' {
            let start = i;

            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric() || chars[i] == '_' || chars[i] == '-')
            {
                i += 1;
                column += 1;
            }

            let ident: String = chars[start..i].iter().collect();

            let kind = match ident.as_str() {
                "true" => TokenKind::True,
                "false" => TokenKind::False,
                _ => TokenKind::Ident(ident),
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
    fn tokenizes_blocks_assignments_and_lists() {
        let tokens =
            tokenize("project {\nname = \"cola\"\nactive = true\nitems = [\"a\", \"b\"]\n}")
                .unwrap();

        assert!(tokens.iter().any(|t| t.kind == TokenKind::LBrace));
        assert!(tokens.iter().any(|t| t.kind == TokenKind::RBrace));
        assert!(tokens.iter().any(|t| t.kind == TokenKind::Equal));
        assert!(tokens.iter().any(|t| t.kind == TokenKind::True));
    }

    #[test]
    fn tokenizes_comments() {
        let tokens =
            tokenize("# comment\nproject { // inline comment\nname = \"cola\"\n}").unwrap();
        assert!(tokens
            .iter()
            .any(|t| { t.kind == TokenKind::Ident("project".into()) }));
    }

    #[test]
    fn decodes_string_escapes() {
        let tokens = tokenize(r#"value = "a\nb\t\"c\"""#).unwrap();

        assert!(tokens
            .iter()
            .any(|t| { t.kind == TokenKind::String("a\nb\t\"c\"".into()) }));
    }

    #[test]
    fn rejects_unterminated_string() {
        assert!(tokenize("name = \"cola").is_err());
    }

    #[test]
    fn rejects_unknown_escape() {
        assert!(tokenize(r#"name = "\q""#).is_err());
    }

    #[test]
    fn rejects_malformed_numeric_literal() {
        assert!(tokenize("value = 1.2.3").is_err());
    }

    #[test]
    fn accepts_integer_and_decimal_literals() {
        assert!(tokenize("integer = -12\ndecimal = 3.14").is_ok());
    }

}
