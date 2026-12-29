//! Centralny rejestr języków obsługiwanych przez ekosystem OdRdza.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LanguageId {
    C,
    Rust,
    Python,
    NodeJs,
    Kotlin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutionModel {
    NativeCompiler,
    JvmCompiler,
    Interpreter,
    Runtime,
}

#[derive(Debug, Clone, Copy)]
pub struct LanguageDescriptor {
    pub id: LanguageId,
    pub name: &'static str,
    pub extensions: &'static [&'static str],
    pub execution: ExecutionModel,
}

pub const LANGUAGES: [LanguageDescriptor; 5] = [
    LanguageDescriptor {
        id: LanguageId::C,
        name: "C",
        extensions: &["c", "h"],
        execution: ExecutionModel::NativeCompiler,
    },
    LanguageDescriptor {
        id: LanguageId::Rust,
        name: "Rust",
        extensions: &["rs"],
        execution: ExecutionModel::NativeCompiler,
    },
    LanguageDescriptor {
        id: LanguageId::Python,
        name: "Python",
        extensions: &["py", "pyw"],
        execution: ExecutionModel::Interpreter,
    },
    LanguageDescriptor {
        id: LanguageId::NodeJs,
        name: "Node.js",
        extensions: &["js", "mjs", "cjs"],
        execution: ExecutionModel::Runtime,
    },
    LanguageDescriptor {
        id: LanguageId::Kotlin,
        name: "Kotlin",
        extensions: &["kt", "kts"],
        execution: ExecutionModel::JvmCompiler,
    },
];

impl LanguageId {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::C => "c",
            Self::Rust => "rust",
            Self::Python => "python",
            Self::NodeJs => "node",
            Self::Kotlin => "kotlin",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "c" => Some(Self::C),
            "rust" | "rs" => Some(Self::Rust),
            "python" | "py" => Some(Self::Python),
            "node" | "nodejs" | "node.js" | "javascript" | "js" => Some(Self::NodeJs),
            "kotlin" | "kt" => Some(Self::Kotlin),
            _ => None,
        }
    }
}

pub fn descriptor(id: LanguageId) -> &'static LanguageDescriptor {
    LANGUAGES
        .iter()
        .find(|language| language.id == id)
        .expect("every registered language must have a descriptor")
}

pub fn detect_from_extension(extension: &str) -> Option<LanguageId> {
    let extension = extension.trim_start_matches('.');

    LANGUAGES
        .iter()
        .find(|language| language.extensions.contains(&extension))
        .map(|language| language.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_contains_all_five_languages() {
        assert_eq!(LANGUAGES.len(), 5);
    }

    #[test]
    fn language_names_are_resolved() {
        assert_eq!(LanguageId::from_name("Rust"), Some(LanguageId::Rust));
        assert_eq!(
            LanguageId::from_name("javascript"),
            Some(LanguageId::NodeJs)
        );
        assert_eq!(LanguageId::from_name("Python"), Some(LanguageId::Python));
        assert_eq!(LanguageId::from_name("Kotlin"), Some(LanguageId::Kotlin));
        assert_eq!(LanguageId::from_name("C"), Some(LanguageId::C));
    }

    #[test]
    fn source_extensions_are_detected() {
        assert_eq!(detect_from_extension("rs"), Some(LanguageId::Rust));
        assert_eq!(detect_from_extension(".py"), Some(LanguageId::Python));
        assert_eq!(detect_from_extension("js"), Some(LanguageId::NodeJs));
        assert_eq!(detect_from_extension("kt"), Some(LanguageId::Kotlin));
        assert_eq!(detect_from_extension("c"), Some(LanguageId::C));
        assert_eq!(detect_from_extension("unknown"), None);
    }
}
