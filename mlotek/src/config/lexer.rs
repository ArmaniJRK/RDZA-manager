use crate::config::token::{Token, TokenKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LexErrorKind {
    UnexpectedCharacter(char),
    UnterminatedString,
    InvalidEscape(char),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LexError {
    pub kind: LexErrorKind,
    pub line: usize,
    pub column: usize,
}

pub struct Lexer {
    source: Vec<char>,
    position: usize,
    line: usize,
    column: usize,
}

impl Lexer {
    pub fn new(source: &str) -> Self {
        Self {
            source: source.chars().collect(),
            position: 0,
            line: 1,
            column: 1,
        }
    }

    fn peek(&self) -> Option<char> {
        self.source.get(self.position).copied()
    }

    fn advance(&mut self) -> Option<char> {
        let character = self.peek()?;
        self.position += 1;

        if character == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }

        Some(character)
    }

    fn token(&self, kind: TokenKind, line: usize, column: usize) -> Token {
        Token { kind, line, column }
    }

    fn lex_string(&mut self, line: usize, column: usize) -> Result<Token, LexError> {
        self.advance();

        let mut value = String::new();

        loop {
            let character = self.peek().ok_or_else(|| LexError {
                kind: LexErrorKind::UnterminatedString,
                line,
                column,
            })?;

            match character {
                '"' => {
                    self.advance();
                    return Ok(self.token(TokenKind::String(value), line, column));
                }
                '\n' => {
                    return Err(LexError {
                        kind: LexErrorKind::UnterminatedString,
                        line,
                        column,
                    });
                }
                '\\' => {
                    self.advance();

                    let escaped = self.peek().ok_or_else(|| LexError {
                        kind: LexErrorKind::UnterminatedString,
                        line,
                        column,
                    })?;

                    self.advance();

                    match escaped {
                        '"' => value.push('"'),
                        '\\' => value.push('\\'),
                        'n' => value.push('\n'),
                        't' => value.push('\t'),
                        other => {
                            return Err(LexError {
                                kind: LexErrorKind::InvalidEscape(other),
                                line: self.line,
                                column: self.column.saturating_sub(1),
                            });
                        }
                    }
                }
                other => {
                    value.push(other);
                    self.advance();
                }
            }
        }
    }

    fn lex_identifier(&mut self, line: usize, column: usize) -> Token {
        let start = self.position;

        while let Some(character) = self.peek() {
            if character.is_ascii_alphanumeric() || character == '_' || character == '-' {
                self.advance();
            } else {
                break;
            }
        }

        let value: String = self.source[start..self.position].iter().collect();

        let kind = match value.as_str() {
            "true" => TokenKind::True,
            "false" => TokenKind::False,
            _ => TokenKind::Identifier(value),
        };

        self.token(kind, line, column)
    }

    fn lex_number(&mut self, line: usize, column: usize) -> Token {
        let start = self.position;

        while let Some(character) = self.peek() {
            if character.is_ascii_digit() {
                self.advance();
            } else {
                break;
            }
        }

        let value: String = self.source[start..self.position].iter().collect();

        self.token(TokenKind::Number(value), line, column)
    }

    pub fn tokenize(mut self) -> Result<Vec<Token>, LexError> {
        let mut tokens = Vec::new();

        while let Some(character) = self.peek() {
            let line = self.line;
            let column = self.column;

            match character {
                ' ' | '\t' | '\r' => {
                    self.advance();
                }
                '\n' => {
                    self.advance();
                    tokens.push(self.token(TokenKind::Newline, line, column));
                }
                '#' => {
                    while let Some(next) = self.peek() {
                        if next == '\n' {
                            break;
                        }
                        self.advance();
                    }
                }
                '"' => {
                    tokens.push(self.lex_string(line, column)?);
                }
                '{' => {
                    self.advance();
                    tokens.push(self.token(TokenKind::LeftBrace, line, column));
                }
                '}' => {
                    self.advance();
                    tokens.push(self.token(TokenKind::RightBrace, line, column));
                }
                '[' => {
                    self.advance();
                    tokens.push(self.token(TokenKind::LeftBracket, line, column));
                }
                ']' => {
                    self.advance();
                    tokens.push(self.token(TokenKind::RightBracket, line, column));
                }
                '=' => {
                    self.advance();
                    tokens.push(self.token(TokenKind::Equal, line, column));
                }
                ',' => {
                    self.advance();
                    tokens.push(self.token(TokenKind::Comma, line, column));
                }
                character if character.is_ascii_alphabetic() || character == '_' => {
                    tokens.push(self.lex_identifier(line, column));
                }
                character if character.is_ascii_digit() => {
                    tokens.push(self.lex_number(line, column));
                }
                other => {
                    return Err(LexError {
                        kind: LexErrorKind::UnexpectedCharacter(other),
                        line,
                        column,
                    });
                }
            }
        }

        tokens.push(self.token(TokenKind::Eof, self.line, self.column));

        Ok(tokens)
    }
}

pub fn tokenize(source: &str) -> Result<Vec<Token>, LexError> {
    Lexer::new(source).tokenize()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_section_and_assignment_tokens() {
        let tokens = tokenize("project {\n name = \"Mlotek\"\n}").unwrap();

        assert_eq!(tokens[0].kind, TokenKind::Identifier("project".into()));
        assert_eq!(tokens[1].kind, TokenKind::LeftBrace);
        assert_eq!(tokens[3].kind, TokenKind::Identifier("name".into()));
        assert_eq!(tokens[4].kind, TokenKind::Equal);
        assert_eq!(tokens[5].kind, TokenKind::String("Mlotek".into()));
    }

    #[test]
    fn recognizes_boolean_and_number_tokens() {
        let tokens = tokenize("enabled = true\nmin_sdk = 23").unwrap();

        assert!(tokens.iter().any(|t| t.kind == TokenKind::True));
        assert!(tokens
            .iter()
            .any(|t| t.kind == TokenKind::Number("23".into())));
    }

    #[test]
    fn recognizes_lists() {
        let tokens = tokenize("[\"Rust\", \"Python\"]").unwrap();

        assert_eq!(tokens[0].kind, TokenKind::LeftBracket);
        assert_eq!(tokens[1].kind, TokenKind::String("Rust".into()));
        assert_eq!(tokens[2].kind, TokenKind::Comma);
        assert_eq!(tokens[3].kind, TokenKind::String("Python".into()));
        assert_eq!(tokens[4].kind, TokenKind::RightBracket);
    }

    #[test]
    fn ignores_comments() {
        let tokens = tokenize("name = \"Mlotek\" # comment").unwrap();

        assert_eq!(tokens.len(), 4);
        assert_eq!(tokens[2].kind, TokenKind::String("Mlotek".into()));
    }

    #[test]
    fn reports_unexpected_character_position() {
        let error = tokenize("name = @").unwrap_err();

        assert_eq!(error.kind, LexErrorKind::UnexpectedCharacter('@'));
        assert_eq!(error.line, 1);
        assert_eq!(error.column, 8);
    }

    #[test]
    fn reports_unterminated_string() {
        let error = tokenize("name = \"Mlotek").unwrap_err();

        assert_eq!(error.kind, LexErrorKind::UnterminatedString);
    }

    #[test]
    fn handles_escaped_characters() {
        let tokens = tokenize(r#"name = "Mlo\"tek""#).unwrap();

        assert_eq!(tokens[2].kind, TokenKind::String("Mlo\"tek".into()));
    }
}
