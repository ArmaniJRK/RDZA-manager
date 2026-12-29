//! COLA module and toolchain verifier. Commands are invoked directly (never through a shell).
use serde::Serialize;
use std::{env, fs, process::Command};

#[derive(Debug)]
struct ModuleSpec {
    name: String,
    program: String,
    version_args: Vec<String>,
    check_args: Vec<String>,
    required: bool,
}

/// Dodatkowe moduły z cola-modules.rdza: powtarzane bloki module.
fn parse_modules(text: &str) -> Result<Vec<ModuleSpec>, String> {
    let document =
        crate::format::parse(text).map_err(|e| format!("invalid cola-modules.rdza: {e}"))?;
    let mut modules = Vec::new();
    for block in document.blocks_named("module") {
        let name = block
            .get_str("name")
            .ok_or("invalid cola-modules.rdza: module.name is required")?
            .to_string();
        let program = block
            .get_str("program")
            .ok_or("invalid cola-modules.rdza: module.program is required")?
            .to_string();
        modules.push(ModuleSpec {
            name,
            program,
            version_args: block
                .get_string_list("version_args")
                .unwrap_or_else(default_version_args),
            check_args: block.get_string_list("check_args").unwrap_or_default(),
            required: block.get_bool("required").unwrap_or(false),
        });
    }
    Ok(modules)
}

fn default_version_args() -> Vec<String> {
    vec!["--version".into()]
}

#[derive(Debug, Serialize)]
struct ResultRow {
    module: String,
    program: String,
    status: String,
    detail: String,
    required: bool,
}

fn builtins() -> Vec<ModuleSpec> {
    vec![
        ModuleSpec {
            name: "Rust/Cargo".into(),
            program: "cargo".into(),
            version_args: vec!["--version".into()],
            check_args: vec![],
            required: true,
        },
        ModuleSpec {
            name: "Git".into(),
            program: "git".into(),
            version_args: vec!["--version".into()],
            check_args: vec![],
            required: true,
        },
        ModuleSpec {
            name: "Python runtime".into(),
            program: "python3".into(),
            version_args: vec!["--version".into()],
            check_args: vec![],
            required: false,
        },
        ModuleSpec {
            name: "Chimera apk".into(),
            program: "apk".into(),
            version_args: vec!["--version".into()],
            check_args: vec![],
            required: false,
        },
        ModuleSpec {
            name: "Chimera cbuild".into(),
            program: "cbuild".into(),
            version_args: vec!["--version".into()],
            check_args: vec![],
            required: false,
        },
        ModuleSpec {
            name: "Nikto".into(),
            program: "nikto".into(),
            version_args: vec!["-Version".into()],
            check_args: vec![],
            required: false,
        },
        ModuleSpec {
            name: "Maltego Transforms SDK".into(),
            program: "python3".into(),
            version_args: vec![
                "-c".into(),
                "import importlib.metadata as m; print(m.version('maltego-transforms'))".into(),
            ],
            check_args: vec![
                "-c".into(),
                "import maltego.server; print('Maltego SDK import OK')".into(),
            ],
            required: false,
        },
    ]
}

fn validate_program(program: &str) -> Result<(), String> {
    if program.is_empty()
        || program.len() > 128
        || !program
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
    {
        return Err(format!("invalid executable name '{program}'; use a PATH command name, not a shell expression or path"));
    }
    Ok(())
}

fn execute(spec: &ModuleSpec, run_check: bool) -> Result<String, String> {
    validate_program(&spec.program)?;
    let configured_args = if run_check && !spec.check_args.is_empty() {
        &spec.check_args
    } else {
        &spec.version_args
    };
    let mut args = configured_args.clone();
    if spec.name.to_ascii_lowercase().contains("nikto") && run_check && !spec.check_args.is_empty()
    {
        let target = env::var("COLA_NIKTO_TARGET")
            .map_err(|_| "scan not started: set COLA_NIKTO_TARGET to an explicitly authorized HTTP/HTTPS staging URL".to_string())?;
        let parsed = reqwest::Url::parse(&target)
            .map_err(|_| "COLA_NIKTO_TARGET must be a valid URL".to_string())?;
        if !matches!(parsed.scheme(), "http" | "https")
            || parsed.host_str().is_none()
            || !parsed.username().is_empty()
            || parsed.password().is_some()
            || parsed.query().is_some()
            || parsed.fragment().is_some()
        {
            return Err("COLA_NIKTO_TARGET must be an HTTP/HTTPS URL without credentials, query, or fragment".into());
        }
        let placeholder = "${COLA_NIKTO_TARGET}";
        if !args.iter().any(|arg| arg.contains(placeholder)) {
            return Err("Nikto check_args must contain the literal ${COLA_NIKTO_TARGET} placeholder; the target is never guessed".into());
        }
        args = args
            .iter()
            .map(|arg| arg.replace(placeholder, &target))
            .collect();
    }
    let output = Command::new(&spec.program)
        .args(&args)
        .output()
        .map_err(|e| format!("cannot start {}: {e}", spec.program))?;
    if !output.status.success() {
        return Err(format!(
            "{} exited with {}; {}",
            spec.program,
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    Ok(if stdout.is_empty() { stderr } else { stdout })
}

pub fn run(args: &[String]) -> Result<(), String> {
    let json = args.iter().any(|a| a == "--json");
    let strict = args.iter().any(|a| a == "--strict");
    let run_check = args.iter().any(|a| a == "--run");
    for arg in args {
        if !["--json", "--strict", "--run"].contains(&arg.as_str()) {
            return Err(format!(
                "unknown audit option '{arg}' (use --json, --strict, --run)"
            ));
        }
    }

    let mut modules = builtins();
    let dir = env::current_dir().map_err(|e| e.to_string())?;
    let config_path = dir.join("cola-modules.rdza");
    if !config_path.exists() && dir.join("cola-modules.toml").exists() {
        return Err(
            "found legacy cola-modules.toml but COLA now reads cola-modules.rdza; rewrite it in the COLA format, for example:\nmodule {\n    name = \"Example extra tool\"\n    program = \"example-tool\"\n}"
                .into(),
        );
    }
    if config_path.exists() {
        let raw = fs::read_to_string(&config_path)
            .map_err(|e| format!("cannot read {}: {e}", config_path.display()))?;
        modules.extend(parse_modules(&raw)?);
    }

    let mut rows = Vec::new();
    let mut failed = false;
    for spec in modules {
        let required = spec.required || strict;
        match execute(&spec, run_check) {
            Ok(detail) => rows.push(ResultRow {
                module: spec.name,
                program: spec.program,
                status: "ok".into(),
                detail,
                required,
            }),
            Err(detail) => {
                let status = if detail.starts_with("cannot start") {
                    "missing"
                } else {
                    "failed"
                };
                if required {
                    failed = true;
                }
                rows.push(ResultRow {
                    module: spec.name,
                    program: spec.program,
                    status: status.into(),
                    detail,
                    required,
                });
            }
        }
    }

    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&rows).map_err(|e| e.to_string())?
        );
    } else {
        println!("COLA module verification");
        for row in &rows {
            let mark = if row.status == "ok" {
                "[ok]"
            } else if row.required {
                "[FAIL]"
            } else {
                "[optional]"
            };
            println!(
                "{mark} {} ({}): {}",
                row.module,
                row.program,
                row.detail.replace('\n', " ")
            );
        }
        println!(
            "{} modules checked; required failures: {}",
            rows.len(),
            rows.iter()
                .filter(|r| r.required && r.status != "ok")
                .count()
        );
    }
    if failed {
        Err("COLA audit found missing or failing required modules".into())
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_shell_metacharacters_and_paths() {
        assert!(validate_program("cargo").is_ok());
        assert!(validate_program("python3").is_ok());
        assert!(validate_program("sh -c whoami").is_err());
        assert!(validate_program("../nikto").is_err());
        assert!(validate_program("/usr/bin/nikto").is_err());
    }

    #[test]
    fn parses_module_blocks_with_defaults() {
        let modules = parse_modules(
            "module {\n    name = \"Extra\"\n    program = \"extra-tool\"\n    required = true\n}\n",
        )
        .unwrap();
        assert_eq!(modules.len(), 1);
        assert_eq!(modules[0].version_args, vec!["--version"]);
        assert!(modules[0].required);
        assert!(parse_modules("module {\n    name = \"x\"\n}\n").is_err());
    }

    #[test]
    fn version_arguments_are_nonempty() {
        assert_eq!(default_version_args(), vec!["--version".to_string()]);
    }
}
