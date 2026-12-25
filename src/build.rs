use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Backend {
    Cargo,
    Cmake,
    Make,
    Node,
    Python,
    Gradle,
    Kotlin,
}

impl Backend {
    fn name(self) -> &'static str {
        match self {
            Self::Cargo => "cargo",
            Self::Cmake => "cmake",
            Self::Make => "make",
            Self::Node => "npm",
            Self::Python => "python",
            Self::Gradle => "gradle",
            Self::Kotlin => "kotlin",
        }
    }
}

fn configured_backend(root: &Path) -> Result<Option<String>, String> {
    let path = root.join("rdza.toml");
    if !path.is_file() {
        return Ok(None);
    }
    let text = fs::read_to_string(&path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let value: toml::Value =
        toml::from_str(&text).map_err(|e| format!("invalid rdza.toml: {e}"))?;
    Ok(value
        .get("build")
        .and_then(|v| v.get("system"))
        .and_then(toml::Value::as_str)
        .map(str::to_owned))
}

fn detect_backend(root: &Path, requested: Option<&str>) -> Result<Backend, String> {
    let choice = match requested {
        Some(value) => Some(value.to_owned()),
        None => configured_backend(root)?,
    };
    if let Some(name) = choice {
        return match name.as_str() {
            "auto" => detect_backend(root, None),
            "cargo" => Ok(Backend::Cargo),
            "cmake" => Ok(Backend::Cmake),
            "make" => Ok(Backend::Make),
            "npm" | "node" => Ok(Backend::Node),
            "python" | "python3" => Ok(Backend::Python),
            "gradle" => Ok(Backend::Gradle),
            "kotlin" => Ok(Backend::Kotlin),
            other => Err(format!(
                "unknown build system '{other}' (supported: auto, cargo, cmake, make, npm, python, gradle, kotlin)"
            )),
        };
    }

    if root.join("Cargo.toml").is_file() {
        return Ok(Backend::Cargo);
    }
    if root.join("CMakeLists.txt").is_file() {
        return Ok(Backend::Cmake);
    }
    if ["Makefile", "makefile", "GNUmakefile"]
        .iter()
        .any(|name| root.join(name).is_file())
    {
        return Ok(Backend::Make);
    }
    if root.join("package.json").is_file() {
        return Ok(Backend::Node);
    }
    if ["settings.gradle", "settings.gradle.kts", "build.gradle", "build.gradle.kts"]
        .iter()
        .any(|name| root.join(name).is_file())
    {
        return Ok(Backend::Gradle);
    }
    if root.join("gradlew").is_file() {
        return Ok(Backend::Gradle);
    }
    if root.join("build.sh").is_file() && root.join("src/main/kotlin").is_dir() {
        return Ok(Backend::Kotlin);
    }
    if ["pyproject.toml", "setup.py", "requirements.txt"]
        .iter()
        .any(|name| root.join(name).is_file())
    {
        return Ok(Backend::Python);
    }
    Err("cannot detect build system; add [build] system = \"...\" to rdza.toml or pass --system".into())
}

fn execute(program: &str, args: &[String], cwd: &Path) -> Result<(), String> {
    eprintln!("rdza-build: {} {}", program, args.join(" "));
    let status = Command::new(program)
        .args(args)
        .current_dir(cwd)
        .status()
        .map_err(|e| format!("cannot start {program}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{program} failed with {status}"))
    }
}

fn run_script(script: &str, args: &[String], root: &Path) -> Result<(), String> {
    let mut command_args = vec![script.to_owned()];
    command_args.extend_from_slice(args);
    execute("sh", &command_args, root)
}

fn build_with(backend: Backend, root: &Path, extra: &[String]) -> Result<(), String> {
    match backend {
        Backend::Cargo => {
            let mut args = vec!["build".into(), "--release".into()];
            args.extend_from_slice(extra);
            execute("cargo", &args, root)
        }
        Backend::Cmake => {
            execute(
                "cmake",
                &["-S".into(), ".".into(), "-B".into(), "build".into(), "-DCMAKE_BUILD_TYPE=Release".into()],
                root,
            )?;
            let mut args = vec![
                "--build".into(),
                "build".into(),
                "--config".into(),
                "Release".into(),
            ];
            args.extend_from_slice(extra);
            execute("cmake", &args, root)
        }
        Backend::Make => {
            let mut args = vec!["-j".into()];
            args.extend_from_slice(extra);
            execute("make", &args, root)
        }
        Backend::Node => {
            let package = fs::read_to_string(root.join("package.json"))
                .map_err(|e| format!("cannot read package.json: {e}"))?;
            let manifest: serde_json::Value = serde_json::from_str(&package)
                .map_err(|e| format!("invalid package.json: {e}"))?;
            let has_build = manifest
                .get("scripts")
                .and_then(|v| v.get("build"))
                .and_then(serde_json::Value::as_str)
                .is_some();
            if has_build {
                let mut args = vec!["run".into(), "build".into()];
                if !extra.is_empty() {
                    args.push("--".into());
                    args.extend_from_slice(extra);
                }
                execute("npm", &args, root)
            } else {
                let mut args = vec!["test".into()];
                if !extra.is_empty() {
                    args.push("--".into());
                    args.extend_from_slice(extra);
                }
                execute("npm", &args, root)
            }
        }
        Backend::Python => {
            let mut args = vec!["-m".into(), "compileall".into(), "-q".into(), ".".into()];
            args.extend_from_slice(extra);
            execute("python3", &args, root)
        }
        Backend::Gradle => {
            let program = if root.join("gradlew").is_file() {
                "./gradlew"
            } else {
                "gradle"
            };
            let mut args = vec!["build".into()];
            args.extend_from_slice(extra);
            execute(program, &args, root)
        }
        Backend::Kotlin => {
            if !root.join("build.sh").is_file() {
                return Err("Kotlin package requires build.sh or a Gradle build".into());
            }
            run_script("build.sh", extra, root)
        }
    }
}

fn remove_generated_dir(root: &Path, name: &str) -> Result<(), String> {
    let path = root.join(name);
    let metadata = match fs::symlink_metadata(&path) {
        Ok(value) => value,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(format!("cannot inspect {}: {error}", path.display())),
    };
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(format!("refusing to clean non-directory or symlink: {}", path.display()));
    }
    let canonical_root = fs::canonicalize(root).map_err(|e| e.to_string())?;
    let canonical_path = fs::canonicalize(&path).map_err(|e| e.to_string())?;
    if canonical_path.parent() != Some(canonical_root.as_path()) {
        return Err(format!("refusing to clean path outside project root: {}", path.display()));
    }
    fs::remove_dir_all(&canonical_path)
        .map_err(|e| format!("cannot remove {}: {e}", canonical_path.display()))
}

fn clean_with(backend: Backend, root: &Path) -> Result<(), String> {
    match backend {
        Backend::Cargo => execute("cargo", &["clean".into()], root),
        Backend::Cmake => {
            if root.join("build").is_dir() {
                execute(
                    "cmake",
                    &["--build".into(), "build".into(), "--target".into(), "clean".into()],
                    root,
                )
            } else {
                Ok(())
            }
        }
        Backend::Make => execute("make", &["clean".into()], root),
        Backend::Node => {
            remove_generated_dir(root, "dist")?;
            remove_generated_dir(root, "build")
        }
        Backend::Python => {
            remove_generated_dir(root, "build")?;
            remove_generated_dir(root, "dist")?;
            remove_generated_dir(root, "__pycache__")
        }
        Backend::Gradle => {
            let program = if root.join("gradlew").is_file() {
                "./gradlew"
            } else {
                "gradle"
            };
            execute(program, &["clean".into()], root)
        }
        Backend::Kotlin => remove_generated_dir(root, "build"),
    }
}

fn project_root(args: &[String]) -> Result<(PathBuf, Option<String>, Vec<String>), String> {
    let mut root = env::current_dir().map_err(|e| e.to_string())?;
    let mut system = None;
    let mut extra = Vec::new();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--system" => {
                system = Some(
                    iter.next()
                        .ok_or("--system requires a backend name")?
                        .clone(),
                );
            }
            "--dir" => {
                root = PathBuf::from(
                    iter.next()
                        .ok_or("--dir requires a directory")?,
                );
            }
            "--" => extra.extend(iter.cloned()),
            _ => extra.push(arg.clone()),
        }
    }
    if !root.is_dir() {
        return Err(format!("project directory does not exist: {}", root.display()));
    }
    let root = fs::canonicalize(&root).map_err(|e| format!("cannot resolve project directory: {e}"))?;
    Ok((root, system, extra))
}

pub fn build(args: &[String]) -> Result<(), String> {
    let (root, system, extra) = project_root(args)?;
    let backend = detect_backend(&root, system.as_deref())?;
    eprintln!("rdza-build: backend {}", backend.name());
    build_with(backend, &root, &extra)
}

pub fn clean(args: &[String]) -> Result<(), String> {
    let (root, system, _) = project_root(args)?;
    let backend = detect_backend(&root, system.as_deref())?;
    eprintln!("rdza-build: cleaning with {}", backend.name());
    clean_with(backend, &root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_kotlin_cli_package_without_gradle() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("src/main/kotlin")).unwrap();
        fs::write(dir.path().join("build.sh"), "#!/bin/sh\n").unwrap();
        assert_eq!(detect_backend(dir.path(), None).unwrap(), Backend::Kotlin);
    }

    #[test]
    fn detects_node_and_python_projects() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("package.json"), "{}").unwrap();
        assert_eq!(detect_backend(dir.path(), None).unwrap(), Backend::Node);
        fs::remove_file(dir.path().join("package.json")).unwrap();
        fs::write(dir.path().join("pyproject.toml"), "[project]\nname='demo'").unwrap();
        assert_eq!(detect_backend(dir.path(), None).unwrap(), Backend::Python);
    }

    #[test]
    fn refuses_to_clean_symlinked_build_directories() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let root = tempfile::tempdir().unwrap();
            let outside = tempfile::tempdir().unwrap();
            fs::create_dir(root.path().join("build")).unwrap();
            fs::remove_dir(root.path().join("build")).unwrap();
            symlink(outside.path(), root.path().join("build")).unwrap();
            assert!(remove_generated_dir(root.path(), "build").is_err());
            assert!(outside.path().exists());
        }
    }

    #[test]
    fn rejects_unknown_backend() {
        let dir = tempfile::tempdir().unwrap();
        assert!(detect_backend(dir.path(), Some("unknown")).is_err());
    }
}
