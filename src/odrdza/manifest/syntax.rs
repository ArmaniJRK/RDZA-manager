use super::lexer::{tokenize, Token, TokenKind};

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    String(String),
    Number(String),
    Bool(bool),
    Ident(String),
    List(Vec<Value>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Assignment {
    pub key: String,
    pub value: Value,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub name: String,
    pub assignments: Vec<Assignment>,
    pub children: Vec<Block>,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    pub blocks: Vec<Block>,
}

struct Parser {
    tokens: Vec<Token>,
    position: usize,
}

impl Parser {
    fn current(&self) -> &Token {
        &self.tokens[self.position]
    }

    fn advance(&mut self) -> Token {
        let token = self.tokens[self.position].clone();
        if !matches!(token.kind, TokenKind::Eof) {
            self.position += 1;
        }
        token
    }

    fn skip_newlines(&mut self) {
        while matches!(self.current().kind, TokenKind::Newline) {
            self.advance();
        }
    }

    fn error(&self, message: &str) -> String {
        let token = self.current();
        format!("{message} at line {}, column {}", token.line, token.column)
    }

    fn expect(&mut self, expected: TokenKind, message: &str) -> Result<(), String> {
        if self.current().kind == expected {
            self.advance();
            Ok(())
        } else {
            Err(self.error(message))
        }
    }

    fn parse_document(&mut self) -> Result<Document, String> {
        let mut blocks = Vec::new();
        self.skip_newlines();

        while !matches!(self.current().kind, TokenKind::Eof) {
            blocks.push(self.parse_block()?);
            self.skip_newlines();
        }

        Ok(Document { blocks })
    }

    fn parse_block(&mut self) -> Result<Block, String> {
        let token = self.advance();

        let name = match token.kind {
            TokenKind::Ident(name) => name,
            _ => return Err(self.error("expected block name")),
        };

        self.skip_newlines();
        self.expect(TokenKind::LBrace, "expected '{' after block name")?;
        self.skip_newlines();

        let mut assignments = Vec::new();
        let mut children = Vec::new();

        while !matches!(self.current().kind, TokenKind::RBrace | TokenKind::Eof) {
            let mut lookahead = self.position + 1;
            while self
                .tokens
                .get(lookahead)
                .is_some_and(|token| matches!(&token.kind, TokenKind::Newline))
            {
                lookahead += 1;
            }
            let is_child = matches!(&self.current().kind, TokenKind::Ident(_))
                && self
                    .tokens
                    .get(lookahead)
                    .is_some_and(|token| matches!(&token.kind, TokenKind::LBrace));

            if is_child {
                children.push(self.parse_block()?);
            } else {
                assignments.push(self.parse_assignment()?);
            }
            self.skip_newlines();
        }

        self.expect(TokenKind::RBrace, "expected '}' to close block")?;

        Ok(Block {
            name,
            assignments,
            children,
            line: token.line,
        })
    }

    fn parse_assignment(&mut self) -> Result<Assignment, String> {
        let token = self.advance();

        let key = match token.kind {
            TokenKind::Ident(key) => key,
            _ => return Err(self.error("expected property name")),
        };

        self.expect(TokenKind::Equal, "expected '=' after property name")?;
        let value = self.parse_value()?;

        match self.current().kind {
            TokenKind::Newline | TokenKind::RBrace | TokenKind::Eof => {}
            TokenKind::Comma => {
                self.advance();
            }
            _ => return Err(self.error("expected end of line or '}' after value")),
        }

        Ok(Assignment {
            key,
            value,
            line: token.line,
        })
    }

    fn parse_value(&mut self) -> Result<Value, String> {
        let token = self.advance();

        match token.kind {
            TokenKind::String(value) => Ok(Value::String(value)),
            TokenKind::Number(value) => Ok(Value::Number(value)),
            TokenKind::True => Ok(Value::Bool(true)),
            TokenKind::False => Ok(Value::Bool(false)),
            TokenKind::Ident(value) => Ok(Value::Ident(value)),
            TokenKind::LBracket => self.parse_list(),
            _ => Err(format!(
                "expected a value at line {}, column {}",
                token.line, token.column
            )),
        }
    }

    fn parse_list(&mut self) -> Result<Value, String> {
        let mut values = Vec::new();
        self.skip_newlines();

        if matches!(self.current().kind, TokenKind::RBracket) {
            self.advance();
            return Ok(Value::List(values));
        }

        loop {
            values.push(self.parse_value()?);
            self.skip_newlines();

            match self.current().kind {
                TokenKind::Comma => {
                    self.advance();
                    self.skip_newlines();

                    if matches!(self.current().kind, TokenKind::RBracket) {
                        break;
                    }
                }
                TokenKind::RBracket => break,
                _ => return Err(self.error("expected ',' or ']' in list")),
            }
        }

        self.expect(TokenKind::RBracket, "expected ']' to close list")?;
        Ok(Value::List(values))
    }
}

pub fn parse(source: &str) -> Result<Document, String> {
    let tokens = tokenize(source)?;
    let mut parser = Parser {
        tokens,
        position: 0,
    };

    parser.parse_document()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rdza_blocks_and_values() {
        let document = parse(
            r#"
project {
    name = "cola"
    version = "2026"
    enabled = true
    count = 2
    tags = ["rust", "native"]
}
"#,
        )
        .unwrap();

        assert_eq!(document.blocks.len(), 1);
        assert_eq!(document.blocks[0].name, "project");
        assert_eq!(document.blocks[0].assignments.len(), 5);
    }

    #[test]
    fn parses_empty_lists() {
        let document = parse("sources {\n    rust = []\n}").unwrap();
        assert_eq!(document.blocks[0].assignments[0].value, Value::List(vec![]));
    }

    #[test]
    fn rejects_missing_block_closing_brace() {
        assert!(parse("project {\nname = \"cola\"\n").is_err());
    }

    #[test]
    fn rejects_duplicate_syntax_separator() {
        assert!(parse("project {\nname \"cola\"\n}").is_err());
    }

    #[test]
    fn rejects_unknown_characters() {
        assert!(parse("project {\nname = @\n}").is_err());
    }
}
