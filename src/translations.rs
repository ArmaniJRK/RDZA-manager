//! Directional language-port registry and translation planning interface.
//! Actual source translation is enabled only when a route has a production adapter.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Port {
    pub source: &'static str,
    pub target: &'static str,
    pub module: &'static str,
    pub status: &'static str,
}

const LANGUAGES: &[&str] = &["c", "nodejs", "python", "rust", "kotlin", "ruby"];

pub const PORTS: &[Port] = &[
    Port {
        source: "c",
        target: "nodejs",
        module: "c2nodejs",
        status: "planned",
    },
    Port {
        source: "c",
        target: "python",
        module: "c2python",
        status: "planned",
    },
    Port {
        source: "c",
        target: "rust",
        module: "c2rust",
        status: "planned",
    },
    Port {
        source: "c",
        target: "kotlin",
        module: "c2kotlin",
        status: "planned",
    },
    Port {
        source: "c",
        target: "ruby",
        module: "c2ruby",
        status: "planned",
    },
    Port {
        source: "nodejs",
        target: "c",
        module: "nodejs2c",
        status: "planned",
    },
    Port {
        source: "nodejs",
        target: "python",
        module: "nodejs2python",
        status: "planned",
    },
    Port {
        source: "nodejs",
        target: "rust",
        module: "nodejs2rust",
        status: "planned",
    },
    Port {
        source: "nodejs",
        target: "kotlin",
        module: "nodejs2kotlin",
        status: "planned",
    },
    Port {
        source: "nodejs",
        target: "ruby",
        module: "nodejs2ruby",
        status: "planned",
    },
    Port {
        source: "python",
        target: "c",
        module: "python2c",
        status: "planned",
    },
    Port {
        source: "python",
        target: "nodejs",
        module: "python2nodejs",
        status: "planned",
    },
    Port {
        source: "python",
        target: "rust",
        module: "python2rust",
        status: "experimental",
    },
    Port {
        source: "python",
        target: "kotlin",
        module: "python2kotlin",
        status: "planned",
    },
    Port {
        source: "python",
        target: "ruby",
        module: "python2ruby",
        status: "planned",
    },
    Port {
        source: "rust",
        target: "c",
        module: "rust2c",
        status: "planned",
    },
    Port {
        source: "rust",
        target: "nodejs",
        module: "rust2nodejs",
        status: "planned",
    },
    Port {
        source: "rust",
        target: "python",
        module: "rust2python",
        status: "planned",
    },
    Port {
        source: "rust",
        target: "kotlin",
        module: "rust2kotlin",
        status: "planned",
    },
    Port {
        source: "rust",
        target: "ruby",
        module: "rust2ruby",
        status: "planned",
    },
    Port {
        source: "kotlin",
        target: "c",
        module: "kotlin2c",
        status: "planned",
    },
    Port {
        source: "kotlin",
        target: "nodejs",
        module: "kotlin2nodejs",
        status: "planned",
    },
    Port {
        source: "kotlin",
        target: "python",
        module: "kotlin2python",
        status: "planned",
    },
    Port {
        source: "kotlin",
        target: "rust",
        module: "kotlin2rust",
        status: "planned",
    },
    Port {
        source: "kotlin",
        target: "ruby",
        module: "kotlin2ruby",
        status: "planned",
    },
    Port {
        source: "ruby",
        target: "c",
        module: "ruby2c",
        status: "planned",
    },
    Port {
        source: "ruby",
        target: "nodejs",
        module: "ruby2nodejs",
        status: "planned",
    },
    Port {
        source: "ruby",
        target: "python",
        module: "ruby2python",
        status: "planned",
    },
    Port {
        source: "ruby",
        target: "rust",
        module: "ruby2rust",
        status: "planned",
    },
    Port {
        source: "ruby",
        target: "kotlin",
        module: "ruby2kotlin",
        status: "planned",
    },
];

fn normalize(language: &str) -> Option<&'static str> {
    match language
        .to_ascii_lowercase()
        .replace(['-', '_'], "")
        .as_str()
    {
        "c" => Some("c"),
        "node" | "nodejs" | "javascript" | "js" => Some("nodejs"),
        "python" | "py" => Some("python"),
        "rust" | "rs" => Some("rust"),
        "kotlin" | "kt" => Some("kotlin"),
        "ruby" | "rb" => Some("ruby"),
        _ => None,
    }
}

pub fn run(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str).unwrap_or("help") {
        "routes" | "list" => {
            println!("Language ports ({} directional routes):", PORTS.len());
            for port in PORTS {
                println!(
                    "{} -> {}  [{}]  {}",
                    port.source, port.target, port.status, port.module
                );
            }
            println!("Route status 'planned' means no production translator is available yet.");
            Ok(())
        }
        "python2rust" => {
            let input = args
                .get(1)
                .ok_or("usage: cola translate python2rust <INPUT.py> [OUTPUT.rs]")?;
            let output = args.get(2).map(std::path::Path::new);
            if args.len() > 3 {
                return Err(
                    "too many arguments; usage: cola translate python2rust <INPUT.py> [OUTPUT.rs]"
                        .into(),
                );
            }
            crate::translation_ir::translate_file(std::path::Path::new(input), output)
        }
        "plan" => {
            let source = args
                .get(1)
                .ok_or("usage: cola translate plan <SOURCE> <TARGET>")?;
            let target = args
                .get(2)
                .ok_or("usage: cola translate plan <SOURCE> <TARGET>")?;
            let source = normalize(source).ok_or_else(|| {
                format!(
                    "unsupported source language '{source}'; supported: {}",
                    LANGUAGES.join(", ")
                )
            })?;
            let target = normalize(target).ok_or_else(|| {
                format!(
                    "unsupported target language '{target}'; supported: {}",
                    LANGUAGES.join(", ")
                )
            })?;
            if source == target {
                return Err(
                    "source and target languages are identical; no translation is needed".into(),
                );
            }
            let port = PORTS
                .iter()
                .find(|p| p.source == source && p.target == target)
                .ok_or("directional translation route is not registered")?;
            println!("Translation route: {} -> {}", port.source, port.target);
            println!("Adapter module: {}", port.module);
            println!("Status: {}", port.status);
            if port.status == "experimental" {
                println!(
                    "Adapter is experimental. Run: cola translate {} <INPUT.py> [OUTPUT.rs]",
                    port.module
                );
                Ok(())
            } else {
                Err(format!("{} is registered but not implemented; COLA will not pretend to translate code or silently alter program semantics", port.module))
            }
        }
        "help" | "--help" | "-h" => {
            println!("COLA translation commands:\n  cola translate routes\n  cola translate plan <SOURCE> <TARGET>\nLanguages: {}", LANGUAGES.join(", "));
            Ok(())
        }
        other => Err(format!(
            "unknown translate action '{other}' (available: routes, plan)"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn complete_six_language_directional_matrix_has_thirty_routes() {
        assert_eq!(PORTS.len(), 30);
        for source in LANGUAGES {
            for target in LANGUAGES {
                if source != target {
                    assert!(PORTS
                        .iter()
                        .any(|p| p.source == *source && p.target == *target));
                }
            }
        }
    }

    #[test]
    fn every_direction_has_an_independent_named_module() {
        let mut names = std::collections::BTreeSet::new();
        for port in PORTS {
            assert_eq!(port.module, format!("{}2{}", port.source, port.target));
            assert!(names.insert(port.module));
        }
    }

    #[test]
    fn language_aliases_are_normalized() {
        assert_eq!(normalize("JavaScript"), Some("nodejs"));
        assert_eq!(normalize("py"), Some("python"));
        assert_eq!(normalize("kt"), Some("kotlin"));
        assert_eq!(normalize("rb"), Some("ruby"));
        assert_eq!(normalize("unknown"), None);
    }
}
