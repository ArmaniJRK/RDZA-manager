use crate::config::ast::{Config, Section, Value};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationError {
    pub path: String,
    pub message: String,
}

impl ValidationError {
    fn new(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
        }
    }
}

fn error(errors: &mut Vec<ValidationError>, path: impl Into<String>, message: impl Into<String>) {
    errors.push(ValidationError::new(path, message));
}

fn check_keys(section: &Section, allowed: &[&str], errors: &mut Vec<ValidationError>) {
    for key in section.properties.keys() {
        if !allowed.contains(&key.as_str()) {
            error(
                errors,
                format!("{}.{}", section.name, key),
                "Nieznany klucz konfiguracji",
            );
        }
    }
}

fn check_string(section: &Section, key: &str, required: bool, errors: &mut Vec<ValidationError>) {
    match section.properties.get(key) {
        Some(Value::String(value)) if !value.trim().is_empty() => {}
        Some(Value::String(_)) => error(
            errors,
            format!("{}.{}", section.name, key),
            "Wartość nie może być pusta",
        ),
        Some(_) => error(
            errors,
            format!("{}.{}", section.name, key),
            "Oczekiwano tekstu",
        ),
        None if required => error(
            errors,
            format!("{}.{}", section.name, key),
            "Brak wymaganego pola",
        ),
        None => {}
    }
}

fn check_boolean(section: &Section, key: &str, errors: &mut Vec<ValidationError>) {
    if let Some(value) = section.properties.get(key) {
        if !matches!(value, Value::Boolean(_)) {
            error(
                errors,
                format!("{}.{}", section.name, key),
                "Oczekiwano wartości true lub false",
            );
        }
    }
}

fn check_number(section: &Section, key: &str, errors: &mut Vec<ValidationError>) {
    if let Some(value) = section.properties.get(key) {
        match value {
            Value::Number(number) => {
                if number.parse::<u32>().is_err() {
                    error(
                        errors,
                        format!("{}.{}", section.name, key),
                        "Oczekiwano nieujemnej liczby całkowitej",
                    );
                }
            }
            _ => error(
                errors,
                format!("{}.{}", section.name, key),
                "Oczekiwano liczby całkowitej",
            ),
        }
    }
}

fn check_choice(section: &Section, key: &str, allowed: &[&str], errors: &mut Vec<ValidationError>) {
    if let Some(value) = section.properties.get(key) {
        match value {
            Value::String(value) if allowed.contains(&value.as_str()) => {}
            Value::String(_) => error(
                errors,
                format!("{}.{}", section.name, key),
                format!("Dozwolone wartości: {}", allowed.join(", ")),
            ),
            _ => error(
                errors,
                format!("{}.{}", section.name, key),
                "Oczekiwano tekstu",
            ),
        }
    }
}

fn validate_project(section: &Section, errors: &mut Vec<ValidationError>) {
    check_keys(section, &["name", "version", "engine"], errors);
    check_string(section, "name", true, errors);
    check_string(section, "version", true, errors);
    check_string(section, "engine", true, errors);
}

fn validate_build(section: &Section, errors: &mut Vec<ValidationError>) {
    check_keys(section, &["target", "profile", "backend"], errors);
    check_choice(section, "target", &["native", "android"], errors);
    check_choice(section, "profile", &["debug", "release"], errors);
    check_choice(section, "backend", &["native"], errors);

    for key in ["target", "profile"] {
        if !section.properties.contains_key(key) {
            error(errors, format!("build.{}", key), "Brak wymaganego pola");
        }
    }
}

fn validate_android(section: &Section, errors: &mut Vec<ValidationError>) {
    check_keys(section, &["enabled", "target", "min_sdk"], errors);
    check_boolean(section, "enabled", errors);
    check_choice(section, "target", &["apk", "aab"], errors);
    check_number(section, "min_sdk", errors);
}

fn validate_toolchain(section: &Section, errors: &mut Vec<ValidationError>) {
    check_keys(section, &["rust", "c", "kotlin"], errors);

    for key in ["rust", "c", "kotlin"] {
        check_boolean(section, key, errors);
    }
}

fn validate_translations(section: &Section, errors: &mut Vec<ValidationError>) {
    check_keys(section, &["enabled", "source_languages"], errors);
    check_boolean(section, "enabled", errors);

    if let Some(value) = section.properties.get("source_languages") {
        match value {
            Value::List(languages) => {
                let allowed = ["C", "Node.js", "Python", "Rust", "Kotlin", "Ruby"];

                let mut seen = std::collections::BTreeSet::new();

                for (index, language) in languages.iter().enumerate() {
                    let path = format!("translations.source_languages[{}]", index);

                    match language {
                        Value::String(name) if !allowed.contains(&name.as_str()) => {
                            error(errors, path, format!("Nieobsługiwany język: {}", name));
                        }
                        Value::String(name) if !seen.insert(name.as_str()) => {
                            error(errors, path, format!("Powtórzony język: {}", name));
                        }
                        Value::String(_) => {}
                        _ => error(errors, path, "Nazwa języka musi być tekstem"),
                    }
                }
            }
            _ => error(
                errors,
                "translations.source_languages",
                "Oczekiwano listy języków",
            ),
        }
    }
}

pub fn validate(config: &Config) -> Result<(), Vec<ValidationError>> {
    let mut errors = Vec::new();

    let allowed_sections = ["project", "build", "android", "toolchain", "translations"];

    for name in config.sections.keys() {
        if !allowed_sections.contains(&name.as_str()) {
            error(&mut errors, name, "Nieznana sekcja konfiguracji");
        }
    }

    for required in ["project", "build"] {
        if !config.sections.contains_key(required) {
            error(&mut errors, required, "Brak wymaganej sekcji");
        }
    }

    if let Some(section) = config.section("project") {
        validate_project(section, &mut errors);
    }

    if let Some(section) = config.section("build") {
        validate_build(section, &mut errors);
    }

    if let Some(section) = config.section("android") {
        validate_android(section, &mut errors);
    }

    if let Some(section) = config.section("toolchain") {
        validate_toolchain(section, &mut errors);
    }

    if let Some(section) = config.section("translations") {
        validate_translations(section, &mut errors);
    }

    if let Some(build) = config.section("build") {
        if matches!(
            build.properties.get("target"),
            Some(Value::String(target)) if target == "android"
        ) {
            match config.section("android") {
                None => error(&mut errors, "android", "Cel android wymaga sekcji android"),
                Some(android)
                    if !matches!(
                        android.properties.get("enabled"),
                        Some(Value::Boolean(true))
                    ) =>
                {
                    error(
                        &mut errors,
                        "android.enabled",
                        "Cel android wymaga android.enabled = true",
                    )
                }
                Some(_) => {}
            }
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{parse, tokenize};

    fn parse_config(source: &str) -> Config {
        let tokens = tokenize(source).unwrap();
        parse(tokens).unwrap()
    }

    #[test]
    fn accepts_valid_configuration() {
        let config = parse_config(
            "project {\n name = \"Mlotek\"\n version = \"0.1.0\"\n engine = \"mlotek-core\"\n}\nbuild {\n target = \"native\"\n profile = \"debug\"\n}",
        );

        assert_eq!(validate(&config), Ok(()));
    }

    #[test]
    fn rejects_missing_required_sections() {
        let config = Config::new();
        let errors = validate(&config).unwrap_err();

        assert!(errors.iter().any(|e| e.path == "project"));
        assert!(errors.iter().any(|e| e.path == "build"));
    }

    #[test]
    fn rejects_unknown_section_and_key() {
        let config = parse_config(
            "project {\n name = \"Mlotek\"\n version = \"0.1.0\"\n engine = \"mlotek-core\"\n extra = true\n}\nbuild {\n target = \"native\"\n profile = \"debug\"\n}\nunknown {\n value = true\n}",
        );

        let errors = validate(&config).unwrap_err();

        assert!(errors.iter().any(|e| e.path == "unknown"));
        assert!(errors.iter().any(|e| e.path == "project.extra"));
    }

    #[test]
    fn rejects_invalid_build_target() {
        let config = parse_config(
            "project {\n name = \"Mlotek\"\n version = \"0.1.0\"\n engine = \"mlotek-core\"\n}\nbuild {\n target = \"wrong\"\n profile = \"debug\"\n}",
        );

        let errors = validate(&config).unwrap_err();
        assert!(errors.iter().any(|e| e.path == "build.target"));
    }

    #[test]
    fn rejects_android_target_when_android_is_disabled() {
        let config = parse_config(
            "project {\n name = \"Mlotek\"\n version = \"0.1.0\"\n engine = \"mlotek-core\"\n}\nbuild {\n target = \"android\"\n profile = \"release\"\n}\nandroid {\n enabled = false\n}",
        );

        let errors = validate(&config).unwrap_err();
        assert!(errors.iter().any(|e| e.path == "android.enabled"));
    }

    #[test]
    fn accepts_supported_translation_languages() {
        let config = parse_config(
            "project {\n name = \"Mlotek\"\n version = \"0.1.0\"\n engine = \"mlotek-core\"\n}\nbuild {\n target = \"native\"\n profile = \"debug\"\n}\ntranslations {\n enabled = true\n source_languages = [\"C\", \"Node.js\", \"Python\", \"Rust\", \"Kotlin\", \"Ruby\"]\n}",
        );

        assert_eq!(validate(&config), Ok(()));
    }

    #[test]
    fn rejects_empty_project_name() {
        let config = parse_config(
            "project {\n name = \"  \"\n version = \"0.1.0\"\n engine = \"mlotek-core\"\n}\nbuild {\n target = \"native\"\n profile = \"debug\"\n}"
        );

        let errors = validate(&config).unwrap_err();
        assert!(errors.iter().any(|e| e.path == "project.name"));
    }

    #[test]
    fn rejects_wrong_toolchain_value_type() {
        let config = parse_config(
            "project {\n name = \"Mlotek\"\n version = \"0.1.0\"\n engine = \"mlotek-core\"\n}\nbuild {\n target = \"native\"\n profile = \"debug\"\n}\ntoolchain {\n rust = \"yes\"\n}"
        );

        let errors = validate(&config).unwrap_err();
        assert!(errors.iter().any(|e| e.path == "toolchain.rust"));
    }

    #[test]
    fn rejects_duplicate_translation_languages() {
        let config = parse_config(
            "project {\n name = \"Mlotek\"\n version = \"0.1.0\"\n engine = \"mlotek-core\"\n}\nbuild {\n target = \"native\"\n profile = \"debug\"\n}\ntranslations {\n enabled = true\n source_languages = [\"Rust\", \"Rust\"]\n}"
        );

        let errors = validate(&config).unwrap_err();
        assert!(errors
            .iter()
            .any(|e| e.path == "translations.source_languages[1]"));
    }

    #[test]
    fn rejects_android_target_without_android_section() {
        let config = parse_config(
            "project {\n name = \"Mlotek\"\n version = \"0.1.0\"\n engine = \"mlotek-core\"\n}\nbuild {\n target = \"android\"\n profile = \"release\"\n}"
        );

        let errors = validate(&config).unwrap_err();
        assert!(errors.iter().any(|e| e.path == "android"));
    }

    #[test]
    fn accepts_native_build_without_android_section() {
        let config = parse_config(
            "project {\n name = \"Mlotek\"\n version = \"0.1.0\"\n engine = \"mlotek-core\"\n}\nbuild {\n target = \"native\"\n profile = \"release\"\n}"
        );

        assert_eq!(validate(&config), Ok(()));
    }

    #[test]
    fn rejects_cargo_backend() {
        let config = parse_config(
            "project {\n name = \"Mlotek\"\n version = \"0.1.0\"\n engine = \"mlotek-core\"\n}\nbuild {\n target = \"native\"\n profile = \"debug\"\n backend = \"cargo\"\n}",
        );
        assert!(validate(&config)
            .unwrap_err()
            .iter()
            .any(|e| e.path == "build.backend"));
    }

    #[test]
    fn accepts_native_backend_selection() {
        let config = parse_config(
            "project {\n name = \"Mlotek\"\n version = \"0.1.0\"\n engine = \"mlotek-core\"\n}\nbuild {\n target = \"native\"\n profile = \"debug\"\n backend = \"native\"\n}",
        );
        assert_eq!(validate(&config), Ok(()));
    }

    #[test]
    fn rejects_unknown_backend() {
        let config = parse_config(
            "project {\n name = \"Mlotek\"\n version = \"0.1.0\"\n engine = \"mlotek-core\"\n}\nbuild {\n target = \"native\"\n profile = \"debug\"\n backend = \"unknown\"\n}",
        );
        let errors = validate(&config).unwrap_err();
        assert!(errors.iter().any(|e| e.path == "build.backend"));
    }
}
