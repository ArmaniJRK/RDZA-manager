use super::lexer::{tokenize, Token, TokenKind};

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    String(String),
    Number(String),
    Bool(bool),
    Ident(String),
    List(Vec<Value>),
}

impl Value {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(s) | Value::Ident(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_list(&self) -> Option<&[Value]> {
        match self {
            Value::List(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_string_list(&self) -> Option<Vec<String>> {
        self.as_list().map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
    }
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

impl Block {
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.assignments
            .iter()
            .find(|a| a.key == key)
            .map(|a| &a.value)
    }

    pub fn child(&self, name: &str) -> Option<&Block> {
        self.children.iter().find(|b| b.name == name)
    }

    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Block> + 'a {
        self.children.iter().filter(move |b| b.name == name)
    }

    pub fn get_str(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(Value::as_str)
    }

    pub fn get_bool(&self, key: &str) -> Option<bool> {
        self.get(key).and_then(Value::as_bool)
    }

    pub fn get_string_list(&self, key: &str) -> Option<Vec<String>> {
        self.get(key).and_then(Value::as_string_list)
    }

    /// Ustawia klucz, zachowując kolejność; nowy dopisuje na końcu.
    pub fn set(&mut self, key: &str, value: Value) {
        if let Some(existing) = self.assignments.iter_mut().find(|a| a.key == key) {
            existing.value = value;
        } else {
            self.assignments.push(Assignment {
                key: key.to_string(),
                value,
                line: 0,
            });
        }
    }

    pub fn remove(&mut self, key: &str) -> Option<Value> {
        let index = self.assignments.iter().position(|a| a.key == key)?;
        Some(self.assignments.remove(index).value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    pub blocks: Vec<Block>,
}

impl Document {
    pub fn block(&self, name: &str) -> Option<&Block> {
        self.blocks.iter().find(|b| b.name == name)
    }

    pub fn blocks_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Block> + 'a {
        self.blocks.iter().filter(move |b| b.name == name)
    }

    pub fn block_mut(&mut self, name: &str) -> Option<&mut Block> {
        self.blocks.iter_mut().find(|b| b.name == name)
    }

    /// Zwraca blok o tej nazwie, tworząc go na końcu dokumentu, gdy brak.
    pub fn ensure_block(&mut self, name: &str) -> &mut Block {
        if !self.blocks.iter().any(|b| b.name == name) {
            self.blocks.push(Block {
                name: name.to_string(),
                assignments: Vec::new(),
                children: Vec::new(),
                line: 0,
            });
        }
        self.block_mut(name).unwrap()
    }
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

    fn expect(&mut self, kind: TokenKind, message: &str) -> Result<Token, String> {
        if self.current().kind == kind {
            Ok(self.advance())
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

        let mut assignments = Vec::new();
        let mut children = Vec::new();
        loop {
            self.skip_newlines();
            match &self.current().kind {
                TokenKind::RBrace => break,
                TokenKind::Eof => return Err(self.error("expected '}' to close block")),
                TokenKind::Ident(_) => {
                    // Identyfikator + '{' to blok zagnieżdżony,
                    // identyfikator + '=' to przypisanie.
                    let next = self.tokens.get(self.position + 1);
                    if matches!(next.map(|t| &t.kind), Some(TokenKind::LBrace)) {
                        children.push(self.parse_block()?);
                    } else {
                        assignments.push(self.parse_assignment()?);
                    }
                }
                _ => return Err(self.error("expected property name or nested block")),
            }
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

    const SAMPLE: &str = r#"
# manifest pakietu
package {
    name = "my-app"
    version = "1.0.0"
    private = false
    keywords = ["rust", "cli"]
}

dependencies {
    some-library = "^1.2"
}

requirements {
    tools = ["git", "cargo"]
    nested {
        level = 2
    }
}
"#;

    #[test]
    fn parses_manifest_like_document() {
        let doc = parse(SAMPLE).unwrap();
        let package = doc.block("package").unwrap();
        assert_eq!(package.get("name").unwrap().as_str(), Some("my-app"));
        assert_eq!(package.get("private").unwrap().as_bool(), Some(false));
        assert_eq!(
            package.get("keywords").unwrap().as_string_list(),
            Some(vec!["rust".to_string(), "cli".to_string()])
        );
        let deps = doc.block("dependencies").unwrap();
        assert_eq!(deps.get("some-library").unwrap().as_str(), Some("^1.2"));
        let nested = doc.block("requirements").unwrap().child("nested").unwrap();
        assert_eq!(nested.get("level"), Some(&Value::Number("2".to_string())));
    }

    #[test]
    fn rejects_unclosed_block() {
        assert!(parse("package {\n name = \"x\"\n").is_err());
    }

    #[test]
    fn rejects_missing_equal() {
        assert!(parse("package {\n name \"x\"\n}\n").is_err());
    }

    #[test]
    fn empty_document_is_empty() {
        assert_eq!(parse("\n# tylko komentarz\n").unwrap().blocks.len(), 0);
    }
}
