//! Walidacja semantyczna wspólnego IR OdRdza.

use super::*;
use std::collections::HashMap;

#[derive(Debug, Clone)]
struct FunctionSignature {
    parameters: Vec<IrType>,
    required_parameters: usize,
    return_type: IrType,
}

#[derive(Debug, Clone)]
struct VariableInfo {
    ty: IrType,
    initialized: bool,
}

struct Analyzer<'a> {
    diagnostics: Vec<IrDiagnostic>,
    functions: HashMap<String, FunctionSignature>,
    scopes: Vec<HashMap<String, VariableInfo>>,
    expected_return: Option<&'a IrType>,
    loop_depth: usize,
}

pub fn validate_semantics(module: &IrModule) -> Vec<IrDiagnostic> {
    let mut analyzer = Analyzer {
        diagnostics: Vec::new(),
        functions: HashMap::new(),
        scopes: Vec::new(),
        expected_return: None,
        loop_depth: 0,
    };

    for function in &module.functions {
        analyzer.functions.insert(
            function.name.clone(),
            FunctionSignature {
                parameters: function
                    .parameters
                    .iter()
                    .map(|parameter| parameter.parameter_type.clone())
                    .collect(),
                required_parameters: function
                    .parameters
                    .iter()
                    .filter(|parameter| parameter.default_value.is_none())
                    .count(),
                return_type: function.return_type.clone(),
            },
        );
    }

    analyzer.push_scope();
    analyzer.analyze_statements(&module.body);

    for function in &module.functions {
        analyzer.push_scope();

        for parameter in &function.parameters {
            analyzer.declare(
                &parameter.name,
                parameter.parameter_type.clone(),
                &function.location,
                true,
            );

            if let Some(default_value) = &parameter.default_value {
                let actual = analyzer.expression_type(default_value);
                analyzer.check_compatible(
                    &parameter.parameter_type,
                    &actual,
                    &function.location,
                    "default parameter value",
                );
            }
        }

        analyzer.expected_return = Some(&function.return_type);
        analyzer.analyze_statements(&function.body);
        analyzer.expected_return = None;

        analyzer.pop_scope();
    }

    analyzer.pop_scope();
    analyzer.diagnostics
}

impl<'a> Analyzer<'a> {
    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    fn declare(&mut self, name: &str, ty: IrType, location: &SourceLocation, initialized: bool) {
        if name.trim().is_empty() {
            return;
        }

        let scope = self.scopes.last_mut().expect("semantic scope missing");

        if scope.contains_key(name) {
            self.report(
                "IR102",
                format!("duplicate declaration of variable '{name}'"),
                location,
            );
        } else {
            scope.insert(name.to_string(), VariableInfo { ty, initialized });
        }
    }

    fn lookup(&self, name: &str) -> Option<&VariableInfo> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name))
    }

    fn set_initialized(&mut self, name: &str) {
        for scope in self.scopes.iter_mut().rev() {
            if let Some(info) = scope.get_mut(name) {
                info.initialized = true;
                return;
            }
        }
    }

    fn report(
        &mut self,
        code: &'static str,
        message: impl Into<String>,
        location: &SourceLocation,
    ) {
        self.diagnostics.push(IrDiagnostic {
            code,
            message: message.into(),
            location: location.clone(),
        });
    }

    fn compatible(expected: &IrType, actual: &IrType) -> bool {
        if expected == actual
            || matches!(expected, IrType::Any | IrType::Unknown)
            || matches!(actual, IrType::Any | IrType::Unknown)
        {
            return true;
        }

        match (expected, actual) {
            (IrType::Integer { .. }, IrType::Integer { .. }) => true,
            (IrType::Float { .. }, IrType::Integer { .. }) => true,
            (IrType::Float { .. }, IrType::Float { .. }) => true,
            (IrType::Optional(expected), actual) => Self::compatible(expected, actual),
            (IrType::Array(expected), IrType::Array(actual)) => Self::compatible(expected, actual),
            _ => false,
        }
    }

    fn check_compatible(
        &mut self,
        expected: &IrType,
        actual: &IrType,
        location: &SourceLocation,
        context: &str,
    ) {
        if !Self::compatible(expected, actual) {
            self.report(
                "IR103",
                format!("type mismatch in {context}: expected {expected:?}, found {actual:?}"),
                location,
            );
        }
    }

    fn analyze_statements(&mut self, statements: &[IrStatement]) {
        for statement in statements {
            match statement {
                IrStatement::Variable {
                    name,
                    variable_type,
                    value,
                    location,
                    ..
                } => {
                    if let Some(value) = value {
                        let actual = self.expression_type(value);
                        self.check_compatible(
                            variable_type,
                            &actual,
                            location,
                            "variable initializer",
                        );
                    }

                    self.declare(name, variable_type.clone(), location, value.is_some());
                }

                IrStatement::Assignment {
                    target,
                    value,
                    location,
                } => {
                    let expected = self.expression_type(target);
                    let actual = self.expression_type(value);

                    if matches!(target, IrExpression::Variable(_)) {
                        self.check_compatible(&expected, &actual, location, "assignment");
                    } else if matches!(expected, IrType::Unknown) {
                        self.report("IR104", "assignment target cannot be resolved", location);
                    }
                }

                IrStatement::Expression(expression) => {
                    self.expression_type(expression);
                }

                IrStatement::Return(value) => match (self.expected_return.cloned(), value) {
                    (Some(expected), Some(_)) if matches!(expected, IrType::Void) => {
                        self.report(
                            "IR105",
                            "void function returns a value",
                            &SourceLocation::default(),
                        );
                    }
                    (Some(expected), Some(value)) => {
                        let actual = self.expression_type(value);
                        self.check_compatible(
                            &expected,
                            &actual,
                            &SourceLocation::default(),
                            "return value",
                        );
                    }
                    (Some(expected), None) if !matches!(expected, IrType::Void) => {
                        self.report(
                            "IR105",
                            "non-void function returns without a value",
                            &SourceLocation::default(),
                        );
                    }
                    (None, _) => {
                        self.report(
                            "IR105",
                            "return statement is outside a function",
                            &SourceLocation::default(),
                        );
                    }
                    _ => {}
                },

                IrStatement::If {
                    condition,
                    then_body,
                    else_body,
                } => {
                    let condition_type = self.expression_type(condition);
                    self.check_condition(&condition_type, "if condition");

                    self.push_scope();
                    self.analyze_statements(then_body);
                    self.pop_scope();

                    self.push_scope();
                    self.analyze_statements(else_body);
                    self.pop_scope();
                }

                IrStatement::While { condition, body } => {
                    let condition_type = self.expression_type(condition);
                    self.check_condition(&condition_type, "while condition");

                    self.push_scope();
                    self.loop_depth += 1;
                    self.analyze_statements(body);
                    self.loop_depth -= 1;
                    self.pop_scope();
                }

                IrStatement::For {
                    variable,
                    iterator,
                    body,
                } => {
                    let iterator_type = self.expression_type(iterator);
                    let item_type = match iterator_type {
                        IrType::Array(inner) => *inner,
                        IrType::String => IrType::Character,
                        _ => IrType::Unknown,
                    };

                    self.push_scope();
                    self.declare(variable, item_type, &SourceLocation::default(), true);
                    self.loop_depth += 1;
                    self.analyze_statements(body);
                    self.loop_depth -= 1;
                    self.pop_scope();
                }

                IrStatement::Block(body) => {
                    self.push_scope();
                    self.analyze_statements(body);
                    self.pop_scope();
                }

                IrStatement::Unsupported(_) => {}

                IrStatement::Break | IrStatement::Continue => {
                    if self.loop_depth == 0 {
                        self.report(
                            "IR108",
                            "break or continue used outside a loop",
                            &SourceLocation::default(),
                        );
                    }
                }
            }
        }
    }

    fn check_condition(&mut self, ty: &IrType, context: &str) {
        if !matches!(ty, IrType::Bool | IrType::Any | IrType::Unknown) {
            self.report(
                "IR106",
                format!("{context} must have boolean type, found {ty:?}"),
                &SourceLocation::default(),
            );
        }
    }

    fn expression_type(&mut self, expression: &IrExpression) -> IrType {
        match expression {
            IrExpression::Boolean(_) => IrType::Bool,
            IrExpression::Integer(_) => IrType::Integer {
                signed: true,
                bits: 64,
            },
            IrExpression::Float(_) => IrType::Float { bits: 64 },
            IrExpression::String(_) => IrType::String,
            IrExpression::Character(_) => IrType::Character,
            IrExpression::Null => IrType::Optional(Box::new(IrType::Unknown)),

            IrExpression::Variable(name) => {
                if let Some(info) = self.lookup(name).cloned() {
                    if !info.initialized {
                        self.report(
                            "IR109",
                            format!("use of uninitialized variable '{name}'"),
                            &SourceLocation::default(),
                        );
                    }
                    return info.ty;
                }

                self.report(
                    "IR101",
                    format!("use of undeclared variable '{name}'"),
                    &SourceLocation::default(),
                );
                IrType::Unknown
            }

            IrExpression::Array(items) => {
                if let Some(first) = items.first() {
                    let item_type = self.expression_type(first);

                    for item in items.iter().skip(1) {
                        let actual = self.expression_type(item);
                        if !Self::compatible(&item_type, &actual) {
                            self.report(
                                "IR103",
                                "array contains incompatible element types",
                                &SourceLocation::default(),
                            );
                        }
                    }

                    IrType::Array(Box::new(item_type))
                } else {
                    IrType::Array(Box::new(IrType::Unknown))
                }
            }

            IrExpression::Unary { operator, operand } => {
                let operand_type = self.expression_type(operand);

                match operator {
                    UnaryOperator::Not => IrType::Bool,
                    UnaryOperator::Negate => operand_type,
                    UnaryOperator::BitwiseNot => operand_type,
                    UnaryOperator::Reference => IrType::Named(format!("ref<{operand_type:?}>")),
                    UnaryOperator::Dereference => IrType::Unknown,
                }
            }

            IrExpression::Binary {
                operator,
                left,
                right,
            } => {
                let left_type = self.expression_type(left);
                let right_type = self.expression_type(right);

                match operator {
                    BinaryOperator::Equal
                    | BinaryOperator::NotEqual
                    | BinaryOperator::Less
                    | BinaryOperator::LessEqual
                    | BinaryOperator::Greater
                    | BinaryOperator::GreaterEqual
                    | BinaryOperator::LogicalAnd
                    | BinaryOperator::LogicalOr => IrType::Bool,

                    _ => {
                        if !Self::compatible(&left_type, &right_type) {
                            self.report(
                                "IR103",
                                format!(
                                    "incompatible binary operands: {left_type:?} and {right_type:?}"
                                ),
                                &SourceLocation::default(),
                            );
                        }
                        left_type
                    }
                }
            }

            IrExpression::Call {
                function,
                arguments,
            } => {
                let function_name = match function.as_ref() {
                    IrExpression::Variable(name) => Some(name.clone()),
                    _ => None,
                };

                for argument in arguments {
                    self.expression_type(argument);
                }

                if let Some(name) = function_name {
                    if let Some(signature) = self.functions.get(&name).cloned() {
                        if arguments.len() < signature.required_parameters
                            || arguments.len() > signature.parameters.len()
                        {
                            self.report(
                                "IR107",
                                format!(
                                    "function '{name}' expects between {} and {} arguments, received {}",
                                    signature.required_parameters,
                                    signature.parameters.len(),
                                    arguments.len()
                                ),
                                &SourceLocation::default(),
                            );
                        }

                        for (index, (expected, argument)) in signature
                            .parameters
                            .iter()
                            .zip(arguments.iter())
                            .enumerate()
                        {
                            let actual = self.expression_type(argument);
                            self.check_compatible(
                                expected,
                                &actual,
                                &SourceLocation::default(),
                                &format!("argument {} of '{name}'", index + 1),
                            );
                        }

                        return signature.return_type;
                    }
                } else {
                    self.expression_type(function);
                }

                IrType::Unknown
            }

            IrExpression::Member { object, .. } => {
                self.expression_type(object);
                IrType::Unknown
            }

            IrExpression::Index { object, index } => {
                let object_type = self.expression_type(object);
                self.expression_type(index);

                match object_type {
                    IrType::Array(inner) => *inner,
                    IrType::String => IrType::Character,
                    _ => IrType::Unknown,
                }
            }

            IrExpression::Cast { value, target_type } => {
                self.expression_type(value);
                target_type.clone()
            }

            IrExpression::Conditional {
                condition,
                then_value,
                else_value,
            } => {
                let condition_type = self.expression_type(condition);
                self.check_condition(&condition_type, "conditional expression");

                let then_type = self.expression_type(then_value);
                let else_type = self.expression_type(else_value);

                if Self::compatible(&then_type, &else_type) {
                    then_type
                } else {
                    self.report(
                        "IR103",
                        "conditional branches have incompatible types",
                        &SourceLocation::default(),
                    );
                    IrType::Unknown
                }
            }

            IrExpression::Unsupported(_) => IrType::Unknown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn location() -> SourceLocation {
        SourceLocation {
            file: "test.rdza".into(),
            line: 1,
            column: 1,
        }
    }

    #[test]
    fn rejects_undeclared_variable() {
        let mut module = IrModule::new("test", LanguageId::Rust);
        module
            .body
            .push(IrStatement::Expression(IrExpression::Variable(
                "missing".into(),
            )));

        assert!(validate_semantics(&module)
            .iter()
            .any(|item| item.code == "IR101"));
    }

    #[test]
    fn rejects_duplicate_variable_in_scope() {
        let mut module = IrModule::new("test", LanguageId::Rust);

        for _ in 0..2 {
            module.body.push(IrStatement::Variable {
                name: "value".into(),
                variable_type: IrType::Bool,
                value: None,
                mutable: false,
                location: location(),
            });
        }

        assert!(validate_semantics(&module)
            .iter()
            .any(|item| item.code == "IR102"));
    }

    #[test]
    fn rejects_incompatible_initializer() {
        let mut module = IrModule::new("test", LanguageId::Rust);
        module.body.push(IrStatement::Variable {
            name: "value".into(),
            variable_type: IrType::Bool,
            value: Some(IrExpression::String("text".into())),
            mutable: false,
            location: location(),
        });

        assert!(validate_semantics(&module)
            .iter()
            .any(|item| item.code == "IR103"));
    }

    #[test]
    fn rejects_non_boolean_condition() {
        let mut module = IrModule::new("test", LanguageId::Rust);
        module.body.push(IrStatement::If {
            condition: IrExpression::Integer(1),
            then_body: Vec::new(),
            else_body: Vec::new(),
        });

        assert!(validate_semantics(&module)
            .iter()
            .any(|item| item.code == "IR106"));
    }

    #[test]
    fn rejects_wrong_function_argument_count() {
        let mut module = IrModule::new("test", LanguageId::Rust);

        module.functions.push(IrFunction {
            name: "run".into(),
            parameters: vec![IrParameter {
                name: "value".into(),
                parameter_type: IrType::Bool,
                mutable: false,
                default_value: None,
            }],
            return_type: IrType::Void,
            body: Vec::new(),
            is_public: false,
            is_async: false,
            location: location(),
        });

        module
            .body
            .push(IrStatement::Expression(IrExpression::Call {
                function: Box::new(IrExpression::Variable("run".into())),
                arguments: Vec::new(),
            }));

        assert!(validate_semantics(&module)
            .iter()
            .any(|item| item.code == "IR107"));
    }

    #[test]
    fn accepts_variable_in_nested_scope() {
        let mut module = IrModule::new("test", LanguageId::Rust);
        module.body.push(IrStatement::Variable {
            name: "value".into(),
            variable_type: IrType::Bool,
            value: Some(IrExpression::Boolean(true)),
            mutable: false,
            location: location(),
        });

        module
            .body
            .push(IrStatement::Block(vec![IrStatement::Expression(
                IrExpression::Variable("value".into()),
            )]));

        assert!(validate_semantics(&module).is_empty());
    }
}

#[test]
fn accepts_call_with_default_parameter_omitted() {
    let mut module = IrModule::new("test", LanguageId::Rust);

    module.functions.push(IrFunction {
        name: "run".into(),
        parameters: vec![IrParameter {
            name: "enabled".into(),
            parameter_type: IrType::Bool,
            mutable: false,
            default_value: Some(IrExpression::Boolean(true)),
        }],
        return_type: IrType::Void,
        body: Vec::new(),
        is_public: false,
        is_async: false,
        location: SourceLocation {
            file: "test.rdza".into(),
            line: 1,
            column: 1,
        },
    });

    module
        .body
        .push(IrStatement::Expression(IrExpression::Call {
            function: Box::new(IrExpression::Variable("run".into())),
            arguments: Vec::new(),
        }));

    assert!(validate_semantics(&module).is_empty());
}

#[test]
fn rejects_break_outside_loop() {
    let mut module = IrModule::new("test", LanguageId::Rust);
    module.body.push(IrStatement::Break);

    assert!(validate_semantics(&module)
        .iter()
        .any(|item| item.code == "IR108"));
}

#[test]
fn rejects_continue_outside_loop() {
    let mut module = IrModule::new("test", LanguageId::Rust);
    module.body.push(IrStatement::Continue);

    assert!(validate_semantics(&module)
        .iter()
        .any(|item| item.code == "IR108"));
}

#[test]
fn accepts_break_and_continue_inside_loop() {
    let mut module = IrModule::new("test", LanguageId::Rust);

    module.body.push(IrStatement::While {
        condition: IrExpression::Boolean(true),
        body: vec![IrStatement::Break, IrStatement::Continue],
    });

    assert!(validate_semantics(&module).is_empty());
}
