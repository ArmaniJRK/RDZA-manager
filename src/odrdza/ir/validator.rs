//! Walidacja wspólnego modelu IR przed translacją i budowaniem.

use super::*;
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IrDiagnostic {
    pub code: &'static str,
    pub message: String,
    pub location: SourceLocation,
}

pub fn validate_module(module: &IrModule) -> Vec<IrDiagnostic> {
    let mut diagnostics = Vec::new();
    let mut type_names = BTreeSet::new();
    let mut function_names = BTreeSet::new();

    for declaration in &module.types {
        if declaration.name.trim().is_empty() {
            report(
                &mut diagnostics,
                "IR001",
                "type declaration has an empty name",
                declaration.location.clone(),
            );
        } else if !type_names.insert(declaration.name.clone()) {
            report(
                &mut diagnostics,
                "IR002",
                format!("duplicate type declaration '{}'", declaration.name),
                declaration.location.clone(),
            );
        }

        match &declaration.kind {
            IrDeclaredType::Structure(fields) => {
                let mut names = BTreeSet::new();

                for field in fields {
                    if field.name.trim().is_empty() {
                        report(
                            &mut diagnostics,
                            "IR003",
                            "structure field has an empty name",
                            declaration.location.clone(),
                        );
                    } else if !names.insert(field.name.clone()) {
                        report(
                            &mut diagnostics,
                            "IR004",
                            format!("duplicate field '{}'", field.name),
                            declaration.location.clone(),
                        );
                    }

                    validate_type(&field.field_type, &declaration.location, &mut diagnostics);
                }
            }
            IrDeclaredType::Enumeration(variants) => {
                let mut names = BTreeSet::new();

                for variant in variants {
                    if variant.name.trim().is_empty() {
                        report(
                            &mut diagnostics,
                            "IR005",
                            "enum variant has an empty name",
                            declaration.location.clone(),
                        );
                    } else if !names.insert(variant.name.clone()) {
                        report(
                            &mut diagnostics,
                            "IR006",
                            format!("duplicate enum variant '{}'", variant.name),
                            declaration.location.clone(),
                        );
                    }

                    for field_type in &variant.fields {
                        validate_type(field_type, &declaration.location, &mut diagnostics);
                    }
                }
            }
            IrDeclaredType::Alias(target) => {
                validate_type(target, &declaration.location, &mut diagnostics);
            }
        }
    }

    for function in &module.functions {
        if function.name.trim().is_empty() {
            report(
                &mut diagnostics,
                "IR007",
                "function has an empty name",
                function.location.clone(),
            );
        } else if !function_names.insert(function.name.clone()) {
            report(
                &mut diagnostics,
                "IR008",
                format!("duplicate function '{}'", function.name),
                function.location.clone(),
            );
        }

        validate_type(&function.return_type, &function.location, &mut diagnostics);

        let mut parameter_names = BTreeSet::new();

        for parameter in &function.parameters {
            if parameter.name.trim().is_empty() {
                report(
                    &mut diagnostics,
                    "IR009",
                    format!("function '{}' has an unnamed parameter", function.name),
                    function.location.clone(),
                );
            } else if !parameter_names.insert(parameter.name.clone()) {
                report(
                    &mut diagnostics,
                    "IR010",
                    format!(
                        "function '{}' has duplicate parameter '{}'",
                        function.name, parameter.name
                    ),
                    function.location.clone(),
                );
            }

            validate_type(
                &parameter.parameter_type,
                &function.location,
                &mut diagnostics,
            );

            if let Some(value) = &parameter.default_value {
                validate_expression(value, &function.location, &mut diagnostics);
            }
        }

        validate_statements(&function.body, &mut diagnostics);
    }

    validate_statements(&module.body, &mut diagnostics);

    for unsupported in &module.unsupported {
        report(
            &mut diagnostics,
            "IR011",
            format!(
                "unsupported feature '{}': {}",
                unsupported.feature, unsupported.reason
            ),
            unsupported.location.clone(),
        );
    }

    diagnostics
}

fn validate_type(ty: &IrType, location: &SourceLocation, diagnostics: &mut Vec<IrDiagnostic>) {
    match ty {
        IrType::Integer { bits, .. } if ![8, 16, 32, 64, 128].contains(bits) => {
            report(
                diagnostics,
                "IR012",
                format!("unsupported integer width: {bits}"),
                location.clone(),
            );
        }
        IrType::Float { bits } if ![32, 64].contains(bits) => {
            report(
                diagnostics,
                "IR013",
                format!("unsupported float width: {bits}"),
                location.clone(),
            );
        }
        IrType::Array(inner) | IrType::Optional(inner) => {
            validate_type(inner, location, diagnostics);
        }
        IrType::Function {
            parameters,
            return_type,
        } => {
            for parameter in parameters {
                validate_type(parameter, location, diagnostics);
            }
            validate_type(return_type, location, diagnostics);
        }
        IrType::Named(name) if name.trim().is_empty() => {
            report(
                diagnostics,
                "IR014",
                "named type has an empty name",
                location.clone(),
            );
        }
        _ => {}
    }
}

fn validate_statements(statements: &[IrStatement], diagnostics: &mut Vec<IrDiagnostic>) {
    for statement in statements {
        match statement {
            IrStatement::Variable {
                name,
                variable_type,
                value,
                location,
                ..
            } => {
                if name.trim().is_empty() {
                    report(
                        diagnostics,
                        "IR015",
                        "variable has an empty name",
                        location.clone(),
                    );
                }

                validate_type(variable_type, location, diagnostics);

                if let Some(value) = value {
                    validate_expression(value, location, diagnostics);
                }
            }
            IrStatement::Assignment {
                target,
                value,
                location,
            } => {
                validate_expression(target, location, diagnostics);
                validate_expression(value, location, diagnostics);
            }
            IrStatement::Expression(expression) => {
                validate_expression(expression, &SourceLocation::default(), diagnostics);
            }
            IrStatement::Return(value) => {
                if let Some(value) = value {
                    validate_expression(value, &SourceLocation::default(), diagnostics);
                }
            }
            IrStatement::If {
                condition,
                then_body,
                else_body,
            } => {
                validate_expression(condition, &SourceLocation::default(), diagnostics);
                validate_statements(then_body, diagnostics);
                validate_statements(else_body, diagnostics);
            }
            IrStatement::While { condition, body } => {
                validate_expression(condition, &SourceLocation::default(), diagnostics);
                validate_statements(body, diagnostics);
            }
            IrStatement::For {
                variable,
                iterator,
                body,
            } => {
                if variable.trim().is_empty() {
                    report(
                        diagnostics,
                        "IR016",
                        "for loop has an empty variable name",
                        SourceLocation::default(),
                    );
                }
                validate_expression(iterator, &SourceLocation::default(), diagnostics);
                validate_statements(body, diagnostics);
            }
            IrStatement::Block(body) => validate_statements(body, diagnostics),
            IrStatement::Unsupported(feature) => {
                report(
                    diagnostics,
                    "IR011",
                    format!(
                        "unsupported feature '{}': {}",
                        feature.feature, feature.reason
                    ),
                    feature.location.clone(),
                );
            }
            IrStatement::Break | IrStatement::Continue => {}
        }
    }
}

fn validate_expression(
    expression: &IrExpression,
    location: &SourceLocation,
    diagnostics: &mut Vec<IrDiagnostic>,
) {
    match expression {
        IrExpression::Array(items) => {
            for item in items {
                validate_expression(item, location, diagnostics);
            }
        }
        IrExpression::Unary { operand, .. } => {
            validate_expression(operand, location, diagnostics);
        }
        IrExpression::Binary { left, right, .. } => {
            validate_expression(left, location, diagnostics);
            validate_expression(right, location, diagnostics);
        }
        IrExpression::Call {
            function,
            arguments,
        } => {
            validate_expression(function, location, diagnostics);
            for argument in arguments {
                validate_expression(argument, location, diagnostics);
            }
        }
        IrExpression::Member { object, .. } => {
            validate_expression(object, location, diagnostics);
        }
        IrExpression::Index { object, index } => {
            validate_expression(object, location, diagnostics);
            validate_expression(index, location, diagnostics);
        }
        IrExpression::Cast { value, target_type } => {
            validate_expression(value, location, diagnostics);
            validate_type(target_type, location, diagnostics);
        }
        IrExpression::Conditional {
            condition,
            then_value,
            else_value,
        } => {
            validate_expression(condition, location, diagnostics);
            validate_expression(then_value, location, diagnostics);
            validate_expression(else_value, location, diagnostics);
        }
        IrExpression::Unsupported(feature) => {
            report(
                diagnostics,
                "IR011",
                format!(
                    "unsupported feature '{}': {}",
                    feature.feature, feature.reason
                ),
                feature.location.clone(),
            );
        }
        _ => {}
    }
}

fn report(
    diagnostics: &mut Vec<IrDiagnostic>,
    code: &'static str,
    message: impl Into<String>,
    location: SourceLocation,
) {
    diagnostics.push(IrDiagnostic {
        code,
        message: message.into(),
        location,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_empty_module() {
        let module = IrModule::new("example", LanguageId::Rust);
        assert!(validate_module(&module).is_empty());
    }

    #[test]
    fn rejects_duplicate_function_names() {
        let mut module = IrModule::new("example", LanguageId::Rust);

        for _ in 0..2 {
            module.functions.push(IrFunction {
                name: "run".into(),
                parameters: Vec::new(),
                return_type: IrType::Void,
                body: Vec::new(),
                is_public: false,
                is_async: false,
                location: SourceLocation::default(),
            });
        }

        assert!(validate_module(&module)
            .iter()
            .any(|item| item.code == "IR008"));
    }

    #[test]
    fn rejects_duplicate_parameters() {
        let mut module = IrModule::new("example", LanguageId::C);

        module.functions.push(IrFunction {
            name: "sum".into(),
            parameters: vec![
                IrParameter {
                    name: "value".into(),
                    parameter_type: IrType::Integer {
                        signed: true,
                        bits: 32,
                    },
                    mutable: false,
                    default_value: None,
                },
                IrParameter {
                    name: "value".into(),
                    parameter_type: IrType::Integer {
                        signed: true,
                        bits: 32,
                    },
                    mutable: false,
                    default_value: None,
                },
            ],
            return_type: IrType::Void,
            body: Vec::new(),
            is_public: false,
            is_async: false,
            location: SourceLocation::default(),
        });

        assert!(validate_module(&module)
            .iter()
            .any(|item| item.code == "IR010"));
    }

    #[test]
    fn rejects_invalid_numeric_width() {
        let mut module = IrModule::new("example", LanguageId::Python);

        module.body.push(IrStatement::Variable {
            name: "number".into(),
            variable_type: IrType::Integer {
                signed: true,
                bits: 24,
            },
            value: None,
            mutable: true,
            location: SourceLocation::default(),
        });

        assert!(validate_module(&module)
            .iter()
            .any(|item| item.code == "IR012"));
    }

    #[test]
    fn reports_unsupported_features() {
        let mut module = IrModule::new("example", LanguageId::NodeJs);

        module
            .body
            .push(IrStatement::Unsupported(UnsupportedFeature {
                feature: "dynamic_eval".into(),
                reason: "cannot be translated safely".into(),
                location: SourceLocation::default(),
            }));

        assert!(validate_module(&module)
            .iter()
            .any(|item| item.code == "IR011"));
    }
}
