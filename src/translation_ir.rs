//! Typed intermediate representation and the first executable source adapter.
//!
//! Current vertical slice: a deliberately restricted, typed Python function subset
//! to Rust. Unsupported Python syntax is rejected rather than approximated.
use std::{collections::BTreeMap, fs, path::Path};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Type {
    I64,
    Bool,
}
impl Type {
    fn parse(name: &str) -> Result<Self, String> {
        match name.trim() {
            "int" => Ok(Self::I64),
            "bool" => Ok(Self::Bool),
            other => Err(format!(
                "unsupported Python type annotation '{other}'; supported types: int, bool"
            )),
        }
    }
    fn rust(self) -> &'static str {
        match self {
            Self::I64 => "i64",
            Self::Bool => "bool",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BinaryOp {
    Add,
    Sub,
    Mul,
}
impl BinaryOp {
    fn rust(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Sub => "-",
            Self::Mul => "*",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Expr {
    Integer(i64),
    Boolean(bool),
    Name(String),
    Neg(Box<Expr>),
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Conditional {
        condition: Box<Expr>,
        then_value: Box<Expr>,
        else_value: Box<Expr>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Parameter {
    name: String,
    ty: Type,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Function {
    name: String,
    params: Vec<Parameter>,
    return_type: Type,
    body: Expr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Integer(i64),
    Ident(String),
    Plus,
    Minus,
    Star,
    LeftParen,
    RightParen,
}

fn valid_ident(value: &str) -> bool {
    const RUST_KEYWORDS: &[&str] = &[
        "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn",
        "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref",
        "return", "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe",
        "use", "where", "while", "async", "await", "dyn",
    ];
    let mut chars = value.chars();
    matches!(chars.next(), Some(c) if c == '_' || c.is_ascii_alphabetic())
        && chars.all(|c| c == '_' || c.is_ascii_alphanumeric())
        && !RUST_KEYWORDS.contains(&value)
}

fn tokenize(input: &str) -> Result<Vec<Token>, String> {
    let mut chars = input.chars().peekable();
    let mut tokens = Vec::new();
    while let Some(ch) = chars.next() {
        match ch {
            ' ' | '\t' | '\r' => {}
            '+' => tokens.push(Token::Plus),
            '-' => tokens.push(Token::Minus),
            '*' => tokens.push(Token::Star),
            '(' => tokens.push(Token::LeftParen),
            ')' => tokens.push(Token::RightParen),
            '0'..='9' => {
                let mut value = ch.to_string();
                while matches!(chars.peek(), Some(c) if c.is_ascii_digit()) {
                    value.push(chars.next().unwrap());
                }
                let number = value
                    .parse::<i64>()
                    .map_err(|_| format!("integer literal is outside the i64 range: {value}"))?;
                tokens.push(Token::Integer(number));
            }
            '_' | 'a'..='z' | 'A'..='Z' => {
                let mut name = ch.to_string();
                while matches!(chars.peek(), Some(c) if c.is_ascii_alphanumeric() || *c == '_') {
                    name.push(chars.next().unwrap());
                }
                match name.as_str() {
                    "True" => tokens.push(Token::Ident("true".into())),
                    "False" => tokens.push(Token::Ident("false".into())),
                    _ => tokens.push(Token::Ident(name)),
                }
            }
            _ => return Err(format!("unsupported character in expression: {ch:?}")),
        }
    }
    Ok(tokens)
}

struct ExprParser {
    tokens: Vec<Token>,
    cursor: usize,
}
impl ExprParser {
    fn new(input: &str) -> Result<Self, String> {
        Ok(Self {
            tokens: tokenize(input)?,
            cursor: 0,
        })
    }
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.cursor)
    }
    fn take(&mut self) -> Option<Token> {
        let value = self.tokens.get(self.cursor).cloned();
        if value.is_some() {
            self.cursor += 1;
        }
        value
    }
    fn parse_atom(&mut self) -> Result<Expr, String> {
        match self.take() {
            Some(Token::Integer(value)) => Ok(Expr::Integer(value)),
            Some(Token::Ident(name)) if name == "true" => Ok(Expr::Boolean(true)),
            Some(Token::Ident(name)) if name == "false" => Ok(Expr::Boolean(false)),
            Some(Token::Ident(name)) => Ok(Expr::Name(name)),
            Some(Token::Minus) => Ok(Expr::Neg(Box::new(self.parse_atom()?))),
            Some(Token::LeftParen) => {
                let value = self.parse_expr(0)?;
                if self.take() != Some(Token::RightParen) {
                    return Err("missing closing ')' in expression".into());
                }
                Ok(value)
            }
            Some(other) => Err(format!("expected a value, found {other:?}")),
            None => Err("expected an expression, found end of input".into()),
        }
    }
    fn parse_expr(&mut self, min_precedence: u8) -> Result<Expr, String> {
        let mut left = self.parse_atom()?;
        loop {
            let (op, precedence) = match self.peek() {
                Some(Token::Plus) => (BinaryOp::Add, 1),
                Some(Token::Minus) => (BinaryOp::Sub, 1),
                Some(Token::Star) => (BinaryOp::Mul, 2),
                _ => break,
            };
            if precedence < min_precedence {
                break;
            }
            self.take();
            let right = self.parse_expr(precedence + 1)?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }
    fn finish(mut self) -> Result<Expr, String> {
        let expr = self.parse_expr(0)?;
        if self.cursor != self.tokens.len() {
            return Err(format!(
                "unexpected token after expression: {:?}",
                self.peek()
            ));
        }
        Ok(expr)
    }
}

fn parse_function(source: &str) -> Result<Function, String> {
    let lines: Vec<&str> = source
        .lines()
        .map(str::trim_end)
        .filter(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#'))
        .collect();
    if lines.len() < 2 {
        return Err("Python subset requires one typed function and a supported body".into());
    }
    let header = lines[0].trim();
    let signature = header
        .strip_prefix("def ")
        .ok_or("expected a Python function definition beginning with 'def '")?;
    let (name, rest) = signature
        .split_once('(')
        .ok_or("invalid function signature: missing '('")?;
    let name = name.trim();
    if !valid_ident(name) {
        return Err(format!("invalid Python function name '{name}'"));
    }
    let (params_text, return_text) = rest
        .split_once(") -> ")
        .ok_or("explicit return annotation is required, e.g. def add(a: int) -> int:")?;
    let return_text = return_text
        .strip_suffix(':')
        .ok_or("function header must end with ':'")?;
    let return_type = Type::parse(return_text)?;
    let mut params = Vec::new();
    let mut known = BTreeMap::new();
    if !params_text.trim().is_empty() {
        for part in params_text.split(',') {
            let (param_name, param_type) = part
                .split_once(':')
                .ok_or_else(|| format!("parameter '{part}' needs an explicit type annotation"))?;
            let param_name = param_name.trim();
            if !valid_ident(param_name) {
                return Err(format!("invalid parameter name '{param_name}'"));
            }
            let ty = Type::parse(param_type)?;
            if known.insert(param_name.to_string(), ty).is_some() {
                return Err(format!("duplicate parameter '{param_name}'"));
            }
            params.push(Parameter {
                name: param_name.into(),
                ty,
            });
        }
    }
    let body = if lines.len() == 2 {
        let body_line = lines[1];
        if !body_line.starts_with("    ") {
            return Err("function body must use four spaces of indentation".into());
        }
        let expression = body_line
            .trim()
            .strip_prefix("return ")
            .ok_or("supported function bodies require a single 'return <expression>' statement")?;
        ExprParser::new(expression)?.finish()?
    } else if lines.len() == 5 {
        let condition_text = lines[1]
            .strip_prefix("    if ")
            .and_then(|line| line.strip_suffix(':'))
            .ok_or("conditional form must be: four spaces, 'if <bool expression>:'")?;
        let then_text = lines[2]
            .strip_prefix("        return ")
            .ok_or("the 'if' branch must contain an eight-space-indented return")?;
        if lines[3] != "    else:" {
            return Err("conditional form requires an aligned 'else:' branch".into());
        }
        let else_text = lines[4]
            .strip_prefix("        return ")
            .ok_or("the 'else' branch must contain an eight-space-indented return")?;
        Expr::Conditional {
            condition: Box::new(ExprParser::new(condition_text)?.finish()?),
            then_value: Box::new(ExprParser::new(then_text)?.finish()?),
            else_value: Box::new(ExprParser::new(else_text)?.finish()?),
        }
    } else {
        return Err("Python subset requires one typed function and a supported body".into());
    };
    let actual = infer_type(&body, &known)?;
    if actual != return_type {
        return Err(format!(
            "return type mismatch: expression is {}, function declares {}",
            actual.rust(),
            return_type.rust()
        ));
    }
    Ok(Function {
        name: name.into(),
        params,
        return_type,
        body,
    })
}

fn infer_type(expr: &Expr, params: &BTreeMap<String, Type>) -> Result<Type, String> {
    match expr {
        Expr::Integer(_) => Ok(Type::I64),
        Expr::Boolean(_) => Ok(Type::Bool),
        Expr::Name(name) => params
            .get(name)
            .copied()
            .ok_or_else(|| format!("unknown variable '{name}'")),
        Expr::Neg(value) => {
            let ty = infer_type(value, params)?;
            if ty != Type::I64 {
                return Err("unary minus is supported only for int values".into());
            }
            Ok(ty)
        }
        Expr::Binary { left, right, .. } => {
            let lhs = infer_type(left, params)?;
            let rhs = infer_type(right, params)?;
            if lhs != rhs || lhs != Type::I64 {
                return Err(
                    "arithmetic operators currently require int operands on both sides".into(),
                );
            }
            Ok(Type::I64)
        }
        Expr::Conditional {
            condition,
            then_value,
            else_value,
        } => {
            if infer_type(condition, params)? != Type::Bool {
                return Err("if condition must have bool type".into());
            }
            let then_type = infer_type(then_value, params)?;
            let else_type = infer_type(else_value, params)?;
            if then_type != else_type {
                return Err("if/else branches must return the same type".into());
            }
            Ok(then_type)
        }
    }
}

fn emit_expr(expr: &Expr) -> String {
    match expr {
        Expr::Integer(value) => value.to_string(),
        Expr::Boolean(value) => value.to_string(),
        Expr::Name(name) => name.clone(),
        Expr::Neg(value) => format!("(-{})", emit_expr(value)),
        Expr::Binary { op, left, right } => {
            format!("({} {} {})", emit_expr(left), op.rust(), emit_expr(right))
        }
        Expr::Conditional {
            condition,
            then_value,
            else_value,
        } => format!(
            "if {} {{ {} }} else {{ {} }}",
            emit_expr(condition),
            emit_expr(then_value),
            emit_expr(else_value)
        ),
    }
}

fn emit_rust(function: &Function) -> String {
    let params = function
        .params
        .iter()
        .map(|p| format!("{}: {}", p.name, p.ty.rust()))
        .collect::<Vec<_>>()
        .join(", ");
    format!("// Generated by COLA python2rust experimental adapter. Review before use.\npub fn {}({}) -> {} {{\n    {}\n}}\n", function.name, params, function.return_type.rust(), emit_expr(&function.body))
}

pub fn python_to_rust(source: &str) -> Result<String, String> {
    let function = parse_function(source)?;
    Ok(emit_rust(&function))
}

pub fn translate_file(input: &Path, output: Option<&Path>) -> Result<(), String> {
    let source =
        fs::read_to_string(input).map_err(|e| format!("cannot read {}: {e}", input.display()))?;
    let translated = python_to_rust(&source)?;
    if let Some(output) = output {
        if output.exists() {
            return Err(format!(
                "refusing to overwrite existing output {}",
                output.display()
            ));
        }
        fs::write(output, translated)
            .map_err(|e| format!("cannot write {}: {e}", output.display()))?;
        println!("Generated Rust source: {}", output.display());
    } else {
        print!("{translated}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_typed_python_arithmetic_function() {
        let input = "def add(a: int, b: int) -> int:\n    return a + b * 2\n";
        let output = python_to_rust(input).unwrap();
        assert!(output.contains("pub fn add(a: i64, b: i64) -> i64"));
        assert!(output.contains("(a + (b * 2))"));
    }

    #[test]
    fn translates_boolean_identity_function() {
        let output = python_to_rust("def ready(value: bool) -> bool:\n    return value\n").unwrap();
        assert!(output.contains("pub fn ready(value: bool) -> bool"));
    }

    #[test]
    fn translates_if_else_with_typed_return_branches() {
        let input = "def choose(flag: bool, left: int, right: int) -> int:\n    if flag:\n        return left\n    else:\n        return right\n";
        let output = python_to_rust(input).unwrap();
        assert!(output.contains("if flag { left } else { right }"));
    }

    #[test]
    fn rejects_if_else_with_mismatched_branch_types() {
        let input = "def choose(flag: bool, value: int) -> int:\n    if flag:\n        return value\n    else:\n        return True\n";
        assert!(python_to_rust(input)
            .unwrap_err()
            .contains("if/else branches must return the same type"));
    }

    #[test]
    fn rejects_non_boolean_if_conditions() {
        let input = "def choose(flag: int, left: int, right: int) -> int:\n    if flag:\n        return left\n    else:\n        return right\n";
        assert!(python_to_rust(input)
            .unwrap_err()
            .contains("if condition must have bool type"));
    }

    #[test]
    fn rejects_untyped_parameters_and_unsupported_statements() {
        assert!(python_to_rust("def add(a, b):\n    return a + b\n")
            .unwrap_err()
            .contains("return annotation"));
        assert!(python_to_rust("def add(a: int) -> int:\n    x = a + 1\n")
            .unwrap_err()
            .contains("single 'return"));
    }

    #[test]
    fn rejects_semantic_type_mismatch_and_unknown_names() {
        assert!(python_to_rust("def bad(a: bool) -> int:\n    return a\n")
            .unwrap_err()
            .contains("return type mismatch"));
        assert!(
            python_to_rust("def bad(a: int) -> int:\n    return missing + a\n")
                .unwrap_err()
                .contains("unknown variable")
        );
    }

    #[test]
    fn rejects_trailing_expression_tokens() {
        assert!(python_to_rust("def bad(a: int) -> int:\n    return a 3\n").is_err());
    }

    #[test]
    fn rejects_names_that_would_be_rust_keywords() {
        assert!(
            python_to_rust("def match(value: int) -> int:\n    return value\n")
                .unwrap_err()
                .contains("invalid Python function name")
        );
    }
}
