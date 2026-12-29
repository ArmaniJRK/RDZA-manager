use crate::config::{LexError, LexErrorKind, ParseError, ParseErrorKind, ValidationError};

pub fn format_lex_error(error: &LexError) -> String {
    let message = match &error.kind {
        LexErrorKind::UnexpectedCharacter(character) => {
            format!("Nieoczekiwany znak: '{}'", character)
        }
        LexErrorKind::UnterminatedString => "Niezamknięty tekst".to_string(),
        LexErrorKind::InvalidEscape(character) => {
            format!("Nieprawidłowa sekwencja escape: '\\{}'", character)
        }
    };

    format!(
        "Linia {}, kolumna {}: {}",
        error.line, error.column, message
    )
}

pub fn format_parse_error(error: &ParseError) -> String {
    let message = match &error.kind {
        ParseErrorKind::UnexpectedToken(token) => {
            format!("Nieoczekiwany token: {:?}", token)
        }
        ParseErrorKind::ExpectedIdentifier => "Oczekiwano nazwy sekcji lub pola".to_string(),
        ParseErrorKind::ExpectedEqual => "Oczekiwano znaku '='".to_string(),
        ParseErrorKind::ExpectedValue => "Oczekiwano wartości".to_string(),
        ParseErrorKind::ExpectedCommaOrRightBracket => "Oczekiwano przecinka lub ']'".to_string(),
        ParseErrorKind::ExpectedNewlineOrRightBrace => "Oczekiwano nowej linii lub '}'".to_string(),
        ParseErrorKind::ExpectedRightBrace => "Oczekiwano zamykającego '}'".to_string(),
        ParseErrorKind::DuplicateSection(name) => {
            format!("Powtórzona sekcja: {}", name)
        }
        ParseErrorKind::DuplicateKey(name) => {
            format!("Powtórzone pole: {}", name)
        }
    };

    format!(
        "Linia {}, kolumna {}: {}",
        error.line, error.column, message
    )
}

pub fn format_validation_errors(errors: &[ValidationError]) -> String {
    let mut output = String::from("Błędy walidacji konfiguracji:");

    for error in errors {
        output.push_str(&format!("\n  {}: {}", error.path, error.message));
    }

    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{parse, tokenize};

    #[test]
    fn formats_lexer_error() {
        let error = tokenize("@").unwrap_err();
        let message = format_lex_error(&error);

        assert!(message.contains("Linia 1, kolumna 1"));
        assert!(message.contains("Nieoczekiwany znak"));
    }

    #[test]
    fn formats_parser_error() {
        let error = parse(tokenize("project {").unwrap()).unwrap_err();
        let message = format_parse_error(&error);

        assert!(message.contains("Linia"));
        assert!(message.contains("kolumna"));
    }

    #[test]
    fn formats_validation_errors() {
        let errors = vec![ValidationError {
            path: "project.name".to_string(),
            message: "Brak wymaganego pola".to_string(),
        }];

        let message = format_validation_errors(&errors);

        assert!(message.contains("project.name"));
        assert!(message.contains("Brak wymaganego pola"));
    }
}
