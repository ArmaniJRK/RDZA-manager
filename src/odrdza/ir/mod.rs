//! Wspólny Intermediate Representation dla języków OdRdza.
//! Model niezależny od składni C, Rust, Python, Node.js i Kotlin.

use super::language::LanguageId;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SourceLocation {
    pub file: String,
    pub line: u32,
    pub column: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IrModule {
    pub name: String,
    pub source_language: LanguageId,
    pub imports: Vec<IrImport>,
    pub functions: Vec<IrFunction>,
    pub types: Vec<IrTypeDeclaration>,
    pub body: Vec<IrStatement>,
    pub unsupported: Vec<UnsupportedFeature>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IrImport {
    pub path: String,
    pub alias: Option<String>,
    pub symbols: Vec<String>,
    pub location: SourceLocation,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IrFunction {
    pub name: String,
    pub parameters: Vec<IrParameter>,
    pub return_type: IrType,
    pub body: Vec<IrStatement>,
    pub is_public: bool,
    pub is_async: bool,
    pub location: SourceLocation,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IrParameter {
    pub name: String,
    pub parameter_type: IrType,
    pub mutable: bool,
    pub default_value: Option<IrExpression>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IrTypeDeclaration {
    pub name: String,
    pub kind: IrDeclaredType,
    pub is_public: bool,
    pub location: SourceLocation,
}

#[derive(Debug, Clone, PartialEq)]
pub enum IrDeclaredType {
    Structure(Vec<IrField>),
    Enumeration(Vec<IrVariant>),
    Alias(IrType),
}

#[derive(Debug, Clone, PartialEq)]
pub struct IrField {
    pub name: String,
    pub field_type: IrType,
    pub mutable: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IrVariant {
    pub name: String,
    pub fields: Vec<IrType>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum IrType {
    Void,
    Bool,
    Integer {
        signed: bool,
        bits: u16,
    },
    Float {
        bits: u16,
    },
    Character,
    String,
    Array(Box<IrType>),
    Optional(Box<IrType>),
    Function {
        parameters: Vec<IrType>,
        return_type: Box<IrType>,
    },
    Named(String),
    Any,
    Unknown,
}

#[derive(Debug, Clone, PartialEq)]
pub enum IrStatement {
    Variable {
        name: String,
        variable_type: IrType,
        value: Option<IrExpression>,
        mutable: bool,
        location: SourceLocation,
    },
    Assignment {
        target: IrExpression,
        value: IrExpression,
        location: SourceLocation,
    },
    Expression(IrExpression),
    Return(Option<IrExpression>),
    If {
        condition: IrExpression,
        then_body: Vec<IrStatement>,
        else_body: Vec<IrStatement>,
    },
    While {
        condition: IrExpression,
        body: Vec<IrStatement>,
    },
    For {
        variable: String,
        iterator: IrExpression,
        body: Vec<IrStatement>,
    },
    Block(Vec<IrStatement>),
    Break,
    Continue,
    Unsupported(UnsupportedFeature),
}

#[derive(Debug, Clone, PartialEq)]
pub enum IrExpression {
    Boolean(bool),
    Integer(i128),
    Float(f64),
    String(String),
    Character(char),
    Null,
    Variable(String),
    Array(Vec<IrExpression>),
    Unary {
        operator: UnaryOperator,
        operand: Box<IrExpression>,
    },
    Binary {
        operator: BinaryOperator,
        left: Box<IrExpression>,
        right: Box<IrExpression>,
    },
    Call {
        function: Box<IrExpression>,
        arguments: Vec<IrExpression>,
    },
    Member {
        object: Box<IrExpression>,
        member: String,
    },
    Index {
        object: Box<IrExpression>,
        index: Box<IrExpression>,
    },
    Cast {
        value: Box<IrExpression>,
        target_type: IrType,
    },
    Conditional {
        condition: Box<IrExpression>,
        then_value: Box<IrExpression>,
        else_value: Box<IrExpression>,
    },
    Unsupported(UnsupportedFeature),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOperator {
    Negate,
    Not,
    BitwiseNot,
    Reference,
    Dereference,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOperator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    LogicalAnd,
    LogicalOr,
    BitwiseAnd,
    BitwiseOr,
    BitwiseXor,
    ShiftLeft,
    ShiftRight,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsupportedFeature {
    pub feature: String,
    pub reason: String,
    pub location: SourceLocation,
}

impl IrModule {
    pub fn new(name: impl Into<String>, source_language: LanguageId) -> Self {
        Self {
            name: name.into(),
            source_language,
            imports: Vec::new(),
            functions: Vec::new(),
            types: Vec::new(),
            body: Vec::new(),
            unsupported: Vec::new(),
        }
    }

    pub fn is_fully_supported(&self) -> bool {
        self.unsupported.is_empty() && !self.contains_unsupported_statement()
    }

    fn contains_unsupported_statement(&self) -> bool {
        fn inspect(statements: &[IrStatement]) -> bool {
            statements.iter().any(|statement| match statement {
                IrStatement::Unsupported(_) => true,
                IrStatement::Block(body)
                | IrStatement::While { body, .. }
                | IrStatement::For { body, .. } => inspect(body),
                IrStatement::If {
                    then_body,
                    else_body,
                    ..
                } => inspect(then_body) || inspect(else_body),
                IrStatement::Variable { value, .. } => {
                    value.as_ref().is_some_and(expression_unsupported)
                }
                IrStatement::Assignment { target, value, .. } => {
                    expression_unsupported(target) || expression_unsupported(value)
                }
                IrStatement::Expression(expression) => expression_unsupported(expression),
                IrStatement::Return(value) => value.as_ref().is_some_and(expression_unsupported),
                _ => false,
            })
        }

        fn expression_unsupported(expression: &IrExpression) -> bool {
            match expression {
                IrExpression::Unsupported(_) => true,
                IrExpression::Array(items) => items.iter().any(expression_unsupported),
                IrExpression::Unary { operand, .. } => expression_unsupported(operand),
                IrExpression::Binary { left, right, .. } => {
                    expression_unsupported(left) || expression_unsupported(right)
                }
                IrExpression::Call {
                    function,
                    arguments,
                } => {
                    expression_unsupported(function) || arguments.iter().any(expression_unsupported)
                }
                IrExpression::Member { object, .. } => expression_unsupported(object),
                IrExpression::Index { object, index } => {
                    expression_unsupported(object) || expression_unsupported(index)
                }
                IrExpression::Cast { value, .. } => expression_unsupported(value),
                IrExpression::Conditional {
                    condition,
                    then_value,
                    else_value,
                } => {
                    expression_unsupported(condition)
                        || expression_unsupported(then_value)
                        || expression_unsupported(else_value)
                }
                _ => false,
            }
        }

        inspect(&self.body)
            || self
                .functions
                .iter()
                .any(|function| inspect(&function.body))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_empty_module_for_each_language() {
        for language in [
            LanguageId::C,
            LanguageId::Rust,
            LanguageId::Python,
            LanguageId::NodeJs,
            LanguageId::Kotlin,
        ] {
            let module = IrModule::new("test", language);
            assert_eq!(module.source_language, language);
            assert!(module.is_fully_supported());
        }
    }

    #[test]
    fn represents_function_with_typed_parameters() {
        let function = IrFunction {
            name: "sum".into(),
            parameters: vec![
                IrParameter {
                    name: "left".into(),
                    parameter_type: IrType::Integer {
                        signed: true,
                        bits: 32,
                    },
                    mutable: false,
                    default_value: None,
                },
                IrParameter {
                    name: "right".into(),
                    parameter_type: IrType::Integer {
                        signed: true,
                        bits: 32,
                    },
                    mutable: false,
                    default_value: None,
                },
            ],
            return_type: IrType::Integer {
                signed: true,
                bits: 32,
            },
            body: Vec::new(),
            is_public: true,
            is_async: false,
            location: SourceLocation::default(),
        };

        assert_eq!(function.parameters.len(), 2);
        assert_eq!(
            function.return_type,
            IrType::Integer {
                signed: true,
                bits: 32,
            }
        );
    }

    #[test]
    fn detects_unsupported_nested_expression() {
        let mut module = IrModule::new("test", LanguageId::Python);

        module
            .body
            .push(IrStatement::Return(Some(IrExpression::Binary {
                operator: BinaryOperator::Add,
                left: Box::new(IrExpression::Integer(1)),
                right: Box::new(IrExpression::Unsupported(UnsupportedFeature {
                    feature: "dynamic_eval".into(),
                    reason: "not yet translatable".into(),
                    location: SourceLocation::default(),
                })),
            })));

        assert!(!module.is_fully_supported());
    }

    #[test]
    fn detects_unsupported_function_body() {
        let mut module = IrModule::new("test", LanguageId::Rust);

        module.functions.push(IrFunction {
            name: "example".into(),
            parameters: Vec::new(),
            return_type: IrType::Void,
            body: vec![IrStatement::Unsupported(UnsupportedFeature {
                feature: "macro_expansion".into(),
                reason: "requires macro frontend".into(),
                location: SourceLocation::default(),
            })],
            is_public: false,
            is_async: false,
            location: SourceLocation::default(),
        });

        assert!(!module.is_fully_supported());
    }
}

mod validator;
pub use validator::{validate_module, IrDiagnostic};

mod semantic;
pub use semantic::validate_semantics;
