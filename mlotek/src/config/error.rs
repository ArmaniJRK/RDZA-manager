use crate::config::token::TokenKind;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseErrorKind {
    UnexpectedToken(TokenKind),
    ExpectedIdentifier,
    ExpectedEqual,
    ExpectedValue,
    ExpectedCommaOrRightBracket,
    ExpectedNewlineOrRightBrace,
    ExpectedRightBrace,
    DuplicateSection(String),
    DuplicateKey(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub kind: ParseErrorKind,
    pub line: usize,
    pub column: usize,
}
