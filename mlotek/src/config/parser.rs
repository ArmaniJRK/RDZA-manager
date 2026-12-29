use crate::config::ast::{Config, Section, Value};
use crate::config::error::{ParseError, ParseErrorKind};
use crate::config::token::{Token, TokenKind};
use std::collections::BTreeMap;

pub struct Parser {
    tokens: Vec<Token>,
    position: usize,
}

impl Parser {
    pub fn new(mut tokens: Vec<Token>) -> Self {
        if tokens.is_empty() {
            tokens.push(Token {
                kind: TokenKind::Eof,
                line: 1,
                column: 1,
            });
        } else if !matches!(tokens.last().map(|token| &token.kind), Some(TokenKind::Eof)) {
            let last = tokens.last().unwrap();

            tokens.push(Token {
                kind: TokenKind::Eof,
                line: last.line,
                column: last.column + 1,
            });
        }

        Self {
            tokens,
            position: 0,
        }
    }

    fn current(&self) -> &Token {
        &self.tokens[self.position]
    }

    fn advance(&mut self) -> Token {
        let token = self.current().clone();

        if !matches!(token.kind, TokenKind::Eof) {
            self.position += 1;
        }

        token
    }

    fn error(&self, kind: ParseErrorKind) -> ParseError {
        ParseError {
            kind,
            line: self.current().line,
            column: self.current().column,
        }
    }

    fn skip_newlines(&mut self) {
        while matches!(self.current().kind, TokenKind::Newline) {
            self.advance();
        }
    }

    fn expect_identifier(&mut self) -> Result<String, ParseError> {
        match self.advance() {
            Token {
                kind: TokenKind::Identifier(value),
                ..
            } => Ok(value),
            token => Err(ParseError {
                kind: ParseErrorKind::ExpectedIdentifier,
                line: token.line,
                column: token.column,
            }),
        }
    }

    fn parse_value(&mut self) -> Result<Value, ParseError> {
        let token = self.advance();

        match token.kind {
            TokenKind::String(value) => Ok(Value::String(value)),
            TokenKind::Number(value) => Ok(Value::Number(value)),
            TokenKind::True => Ok(Value::Boolean(true)),
            TokenKind::False => Ok(Value::Boolean(false)),
            TokenKind::LeftBracket => self.parse_list(),
            other => Err(ParseError {
                kind: ParseErrorKind::UnexpectedToken(other),
                line: token.line,
                column: token.column,
            }),
        }
    }

    fn parse_list(&mut self) -> Result<Value, ParseError> {
        let mut values = Vec::new();

        self.skip_newlines();

        if matches!(self.current().kind, TokenKind::RightBracket) {
            self.advance();
            return Ok(Value::List(values));
        }

        loop {
            self.skip_newlines();
            values.push(self.parse_value()?);
            self.skip_newlines();

            match self.current().kind {
                TokenKind::Comma => {
                    self.advance();
                    self.skip_newlines();

                    if matches!(self.current().kind, TokenKind::RightBracket) {
                        self.advance();
                        break;
                    }
                }
                TokenKind::RightBracket => {
                    self.advance();
                    break;
                }
                _ => {
                    return Err(self.error(ParseErrorKind::ExpectedCommaOrRightBracket));
                }
            }
        }

        Ok(Value::List(values))
    }

    fn parse_section(&mut self) -> Result<Section, ParseError> {
        let name = self.expect_identifier()?;

        if !matches!(self.current().kind, TokenKind::LeftBrace) {
            return Err(self.error(ParseErrorKind::UnexpectedToken(self.current().kind.clone())));
        }

        self.advance();

        let mut properties = BTreeMap::new();

        self.skip_newlines();

        while !matches!(self.current().kind, TokenKind::RightBrace | TokenKind::Eof) {
            let key = self.expect_identifier()?;

            if matches!(self.current().kind, TokenKind::Equal) {
                self.advance();
            } else {
                return Err(self.error(ParseErrorKind::ExpectedEqual));
            }

            let value = self.parse_value()?;

            if properties.contains_key(&key) {
                return Err(self.error(ParseErrorKind::DuplicateKey(key)));
            }

            properties.insert(key, value);

            match self.current().kind {
                TokenKind::Newline => self.skip_newlines(),
                TokenKind::RightBrace => {}
                TokenKind::Eof => {
                    return Err(self.error(ParseErrorKind::ExpectedRightBrace));
                }
                _ => {
                    return Err(self.error(ParseErrorKind::ExpectedNewlineOrRightBrace));
                }
            }
        }

        if matches!(self.current().kind, TokenKind::Eof) {
            return Err(self.error(ParseErrorKind::ExpectedRightBrace));
        }

        self.advance();

        Ok(Section { name, properties })
    }

    pub fn parse(mut self) -> Result<Config, ParseError> {
        let mut config = Config::new();

        self.skip_newlines();

        while !matches!(self.current().kind, TokenKind::Eof) {
            let section = self.parse_section()?;
            let name = section.name.clone();

            if config.sections.contains_key(&name) {
                return Err(self.error(ParseErrorKind::DuplicateSection(name)));
            }

            config.sections.insert(name, section);
            self.skip_newlines();
        }

        Ok(config)
    }
}

pub fn parse(tokens: Vec<Token>) -> Result<Config, ParseError> {
    Parser::new(tokens).parse()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::lexer::tokenize;

    fn parse_source(source: &str) -> Result<Config, ParseError> {
        parse(tokenize(source).unwrap())
    }

    #[test]
    fn parses_basic_configuration() {
        let config =
            parse_source("project {\n name = \"Mlotek\"\n version = \"0.1.0\"\n}").unwrap();

        let project = config.section("project").unwrap();

        assert_eq!(
            project.properties.get("name"),
            Some(&Value::String("Mlotek".into()))
        );
    }

    #[test]
    fn parses_boolean_and_number() {
        let config = parse_source("android {\n enabled = false\n min_sdk = 23\n}").unwrap();

        let android = config.section("android").unwrap();

        assert_eq!(
            android.properties.get("enabled"),
            Some(&Value::Boolean(false))
        );
        assert_eq!(
            android.properties.get("min_sdk"),
            Some(&Value::Number("23".into()))
        );
    }

    #[test]
    fn parses_lists() {
        let config =
            parse_source("translations {\n languages = [\"Rust\", \"Python\"]\n}").unwrap();

        assert_eq!(
            config
                .section("translations")
                .unwrap()
                .properties
                .get("languages"),
            Some(&Value::List(vec![
                Value::String("Rust".into()),
                Value::String("Python".into()),
            ]))
        );
    }

    #[test]
    fn rejects_duplicate_keys() {
        let error = parse_source("project {\n name = \"A\"\n name = \"B\"\n}").unwrap_err();

        assert_eq!(error.kind, ParseErrorKind::DuplicateKey("name".into()));
    }

    #[test]
    fn rejects_duplicate_sections() {
        let error =
            parse_source("project {\n name = \"A\"\n}\nproject {\n name = \"B\"\n}").unwrap_err();

        assert_eq!(
            error.kind,
            ParseErrorKind::DuplicateSection("project".into())
        );
    }

    #[test]
    fn rejects_missing_closing_brace() {
        let error = parse_source("project {\n name = \"Mlotek\"").unwrap_err();

        assert_eq!(error.kind, ParseErrorKind::ExpectedRightBrace);
    }

    #[test]
    fn rejects_missing_equal_sign() {
        let error = parse_source("project {\n name \"Mlotek\"\n}").unwrap_err();

        assert_eq!(error.kind, ParseErrorKind::ExpectedEqual);
    }

    #[test]
    fn accepts_empty_section_and_list() {
        let config = parse_source("project {\n}\ntranslations {\n languages = []\n}").unwrap();

        assert!(config.section("project").is_some());
        assert_eq!(
            config
                .section("translations")
                .unwrap()
                .properties
                .get("languages"),
            Some(&Value::List(vec![]))
        );
    }

    #[test]
    fn accepts_empty_file() {
        let config = parse_source("").unwrap();
        assert!(config.sections.is_empty());
    }

    #[test]
    fn rejects_list_without_closing_bracket() {
        let error =
            parse_source("translations {\n languages = [\"Rust\", \"Python\"\n}").unwrap_err();

        assert_eq!(error.kind, ParseErrorKind::ExpectedCommaOrRightBracket);
    }

    #[test]
    fn rejects_missing_comma_in_list() {
        let error =
            parse_source("translations {\n languages = [\"Rust\" \"Python\"]\n}").unwrap_err();

        assert_eq!(error.kind, ParseErrorKind::ExpectedCommaOrRightBracket);
    }

    #[test]
    fn reports_parser_error_position() {
        let error = parse_source("project {\n name \"Mlotek\"\n}").unwrap_err();

        assert_eq!(error.line, 2);
        assert_eq!(error.column, 7);
    }

    #[test]
    fn rejects_unexpected_token_in_section() {
        let error = parse_source("project {\n = \"Mlotek\"\n}").unwrap_err();

        assert_eq!(error.kind, ParseErrorKind::ExpectedIdentifier);
    }
    #[test]
    fn accepts_empty_token_stream() {
        let config = parse(Vec::new()).unwrap();

        assert!(config.sections.is_empty());
    }

    #[test]
    fn accepts_token_stream_without_eof() {
        let tokens = tokenize("").unwrap();
        let tokens_without_eof: Vec<Token> = tokens
            .into_iter()
            .filter(|token| !matches!(token.kind, TokenKind::Eof))
            .collect();

        let config = parse(tokens_without_eof).unwrap();

        assert!(config.sections.is_empty());
    }
    #[test]
    fn parses_nested_lists() {
        let config =
            parse_source("translations {\n languages = [[\"Rust\", \"C\"], [\"Python\"]]\n}")
                .unwrap();

        let languages = config
            .section("translations")
            .unwrap()
            .properties
            .get("languages")
            .unwrap();

        assert_eq!(
            languages,
            &Value::List(vec![
                Value::List(vec![
                    Value::String("Rust".into()),
                    Value::String("C".into()),
                ]),
                Value::List(vec![Value::String("Python".into()),]),
            ])
        );
    }

    #[test]
    fn accepts_trailing_comma_in_list() {
        let config =
            parse_source("translations {\n languages = [\"Rust\", \"Python\",]\n}").unwrap();

        assert!(config.section("translations").is_some());
    }

    #[test]
    fn rejects_double_comma_in_list() {
        let error =
            parse_source("translations {\n languages = [\"Rust\",, \"Python\"]\n}").unwrap_err();

        assert!(matches!(
            error.kind,
            ParseErrorKind::UnexpectedToken(TokenKind::Comma)
        ));
    }

    #[test]
    fn rejects_leading_comma_in_list() {
        let error = parse_source("translations {\n languages = [, \"Rust\"]\n}").unwrap_err();

        assert!(matches!(
            error.kind,
            ParseErrorKind::UnexpectedToken(TokenKind::Comma)
        ));
    }
}
