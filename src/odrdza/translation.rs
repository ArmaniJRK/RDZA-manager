//! Rejestr kierunków translacji między językami.
//! Rejestracja kierunku nie oznacza jeszcze implementacji translatora.

use super::language::LanguageId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TranslationRoute {
    pub source: LanguageId,
    pub target: LanguageId,
}

pub const ROUTES: [TranslationRoute; 20] = [
    TranslationRoute {
        source: LanguageId::C,
        target: LanguageId::Rust,
    },
    TranslationRoute {
        source: LanguageId::C,
        target: LanguageId::Python,
    },
    TranslationRoute {
        source: LanguageId::C,
        target: LanguageId::NodeJs,
    },
    TranslationRoute {
        source: LanguageId::C,
        target: LanguageId::Kotlin,
    },
    TranslationRoute {
        source: LanguageId::Rust,
        target: LanguageId::C,
    },
    TranslationRoute {
        source: LanguageId::Rust,
        target: LanguageId::Python,
    },
    TranslationRoute {
        source: LanguageId::Rust,
        target: LanguageId::NodeJs,
    },
    TranslationRoute {
        source: LanguageId::Rust,
        target: LanguageId::Kotlin,
    },
    TranslationRoute {
        source: LanguageId::Python,
        target: LanguageId::C,
    },
    TranslationRoute {
        source: LanguageId::Python,
        target: LanguageId::Rust,
    },
    TranslationRoute {
        source: LanguageId::Python,
        target: LanguageId::NodeJs,
    },
    TranslationRoute {
        source: LanguageId::Python,
        target: LanguageId::Kotlin,
    },
    TranslationRoute {
        source: LanguageId::NodeJs,
        target: LanguageId::C,
    },
    TranslationRoute {
        source: LanguageId::NodeJs,
        target: LanguageId::Rust,
    },
    TranslationRoute {
        source: LanguageId::NodeJs,
        target: LanguageId::Python,
    },
    TranslationRoute {
        source: LanguageId::NodeJs,
        target: LanguageId::Kotlin,
    },
    TranslationRoute {
        source: LanguageId::Kotlin,
        target: LanguageId::C,
    },
    TranslationRoute {
        source: LanguageId::Kotlin,
        target: LanguageId::Rust,
    },
    TranslationRoute {
        source: LanguageId::Kotlin,
        target: LanguageId::Python,
    },
    TranslationRoute {
        source: LanguageId::Kotlin,
        target: LanguageId::NodeJs,
    },
];

pub fn find(source: LanguageId, target: LanguageId) -> Option<&'static TranslationRoute> {
    ROUTES
        .iter()
        .find(|route| route.source == source && route.target == target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_twenty_translation_directions_are_registered() {
        assert_eq!(ROUTES.len(), 20);
    }

    #[test]
    fn every_language_can_translate_to_every_other_language() {
        use super::super::language::LANGUAGES;

        for source in LANGUAGES {
            for target in LANGUAGES {
                if source.id == target.id {
                    continue;
                }

                assert!(
                    find(source.id, target.id).is_some(),
                    "missing translation route: {} -> {}",
                    source.name,
                    target.name
                );
            }
        }
    }

    #[test]
    fn reverse_directions_are_independent() {
        assert!(find(LanguageId::C, LanguageId::Rust).is_some());
        assert!(find(LanguageId::Rust, LanguageId::C).is_some());
    }

    #[test]
    fn same_language_translation_is_not_registered() {
        assert!(find(LanguageId::Rust, LanguageId::Rust).is_none());
    }
}
