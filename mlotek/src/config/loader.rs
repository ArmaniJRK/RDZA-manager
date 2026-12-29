use crate::config::validator::validate;
use crate::config::{parse, tokenize, Config, LexError, ParseError, ValidationError};
use std::fs;
use std::path::Path;

#[derive(Debug)]
pub enum LoadError {
    Io(String),
    InvalidExtension,
    InvalidUtf8,
    Lex(LexError),
    Parse(ParseError),
    Validation(Vec<ValidationError>),
}

pub fn load_config(path: impl AsRef<Path>) -> Result<Config, LoadError> {
    let path = path.as_ref();

    if path.extension().and_then(|ext| ext.to_str()) != Some("rdza") {
        return Err(LoadError::InvalidExtension);
    }

    let bytes = fs::read(path).map_err(|e| LoadError::Io(e.to_string()))?;
    let source = String::from_utf8(bytes).map_err(|_| LoadError::InvalidUtf8)?;

    let tokens = tokenize(&source).map_err(LoadError::Lex)?;
    let config = parse(tokens).map_err(LoadError::Parse)?;

    validate(&config).map_err(LoadError::Validation)?;

    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_file(extension: &str, bytes: &[u8]) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "mlotek-loader-{}-{}.{}",
            std::process::id(),
            TEST_COUNTER.fetch_add(1, Ordering::Relaxed),
            extension
        ));

        fs::write(&path, bytes).unwrap();
        path
    }

    const VALID_CONFIG: &str = r#"
project {
    name = "Mlotek"
    version = "0.1.0"
    engine = "mlotek-core"
}

build {
    target = "native"
    profile = "debug"
}
"#;

    #[test]
    fn loads_valid_rdza_configuration() {
        let path = temp_file("rdza", VALID_CONFIG.as_bytes());

        let result = load_config(&path);

        assert!(result.is_ok());
        assert!(result.unwrap().section("project").is_some());

        fs::remove_file(path).unwrap();
    }

    #[test]
    fn rejects_invalid_extension() {
        let path = temp_file("toml", VALID_CONFIG.as_bytes());

        let result = load_config(&path);

        assert!(matches!(result, Err(LoadError::InvalidExtension)));

        fs::remove_file(path).unwrap();
    }

    #[test]
    fn reports_missing_file() {
        let path =
            std::env::temp_dir().join(format!("mlotek-loader-missing-{}.rdza", std::process::id()));

        let result = load_config(path);

        assert!(matches!(result, Err(LoadError::Io(_))));
    }

    #[test]
    fn rejects_invalid_utf8() {
        let path = temp_file("rdza", &[0xFF, 0xFE, 0xFD]);

        let result = load_config(&path);

        assert!(matches!(result, Err(LoadError::InvalidUtf8)));

        fs::remove_file(path).unwrap();
    }

    #[test]
    fn reports_lexer_error_with_position() {
        let path = temp_file("rdza", b"@");

        let result = load_config(&path);

        match result {
            Err(LoadError::Lex(error)) => {
                assert_eq!(error.line, 1);
                assert_eq!(error.column, 1);
            }
            other => panic!("Oczekiwano błędu lexera, otrzymano: {:?}", other),
        }

        fs::remove_file(path).unwrap();
    }

    #[test]
    fn reports_parser_error_with_position() {
        let path = temp_file("rdza", b"project {");

        let result = load_config(&path);

        match result {
            Err(LoadError::Parse(error)) => {
                assert_eq!(error.line, 1);
                assert!(error.column >= 1);
            }
            other => panic!("Oczekiwano błędu parsera, otrzymano: {:?}", other),
        }

        fs::remove_file(path).unwrap();
    }

    #[test]
    fn rejects_invalid_configuration() {
        let source = r#"
project {
    name = "Mlotek"
    version = "0.1.0"
    engine = "mlotek-core"
}
"#;

        let path = temp_file("rdza", source.as_bytes());

        let result = load_config(&path);

        assert!(matches!(result, Err(LoadError::Validation(_))));

        fs::remove_file(path).unwrap();
    }
}
