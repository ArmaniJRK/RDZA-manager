//! OdRdza: configurable build backend used alongside Cargo, CMake and Make.
#[path = "odrdza/backend/mod.rs"]
mod backend;
mod build_script;
mod dependencies;
#[path = "odrdza/executor.rs"]
mod executor;
mod ir;
#[path = "odrdza/language.rs"]
mod language;
#[path = "odrdza/manifest/mod.rs"]
mod manifest;
#[path = "odrdza/planner/mod.rs"]
mod planner;
#[path = "odrdza/translation.rs"]
mod translation;

use serde::Deserialize;
use std::{
    collections::BTreeSet,
    env, fs,
    path::{Component, Path, PathBuf},
    process::Command,
};

const DESCRIPTOR: &str = "OdRdza.rdza";

pub(crate) fn descriptor_path(root: &Path) -> Option<PathBuf> {
    ["OdRdza.rdza", "OdRdza.rdz", "OdRdza.rsni"]
        .iter()
        .map(|name| root.join(name))
        .find(|path| path.is_file())
}

#[derive(Debug, Default, Deserialize)]
struct Dependencies {
    #[serde(default)]
    tools: Vec<String>,
    #[serde(default)]
    libraries: Vec<String>,
    /// Commands that fetch/prepare language-specific dependencies.
    #[serde(default)]
    steps: Vec<Step>,
}

#[derive(Debug, Deserialize)]
struct Descriptor {
    #[serde(default)]
    dependencies: Dependencies,
    #[serde(default)]
    configure: Option<Plan>,
    build: Plan,
    #[serde(default)]
    test: Option<Plan>,
    #[serde(default)]
    check: Option<Plan>,
    #[serde(default)]
    install: Option<Plan>,
    #[serde(default)]
    package: Option<Plan>,
    #[serde(default)]
    clean: Option<Plan>,
}

#[derive(Debug, Default, Deserialize)]
struct Plan {
    #[serde(default)]
    steps: Vec<Step>,
}

#[derive(Debug, Clone, Deserialize)]
struct Step {
    program: String,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    cwd: Option<PathBuf>,
    #[serde(default)]
    env: std::collections::BTreeMap<String, String>,
}

fn read_descriptor(root: &Path) -> Result<Descriptor, String> {
    let path = descriptor_path(root).ok_or_else(|| {
        format!("missing OdRdza descriptor ({DESCRIPTOR}, OdRdza.rdz or OdRdza.rsni)")
    })?;
    let source =
        fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    toml::from_str(&source).map_err(|e| format!("invalid {}: {e}", path.display()))
}

fn command_available(program: &str, cwd: &Path) -> bool {
    let path = Path::new(program);
    if path.components().count() > 1 || path.is_absolute() {
        return if path.is_absolute() {
            path.is_file()
        } else {
            cwd.join(path).is_file()
        };
    }
    env::split_paths(&env::var_os("PATH").unwrap_or_default()).any(|dir| {
        let candidate = dir.join(program);
        #[cfg(windows)]
        {
            candidate.is_file()
                || [".exe", ".cmd", ".bat"]
                    .iter()
                    .any(|ext| dir.join(format!("{program}{ext}")).is_file())
        }
        #[cfg(not(windows))]
        {
            candidate.is_file()
        }
    })
}

fn step_cwd(root: &Path, step: &Step) -> Result<PathBuf, String> {
    let Some(relative) = step.cwd.as_deref() else {
        return Ok(root.to_path_buf());
    };
    if relative.is_absolute()
        || relative.components().any(|c| {
            matches!(
                c,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(format!(
            "OdRdza step working directory must stay inside the project: {}",
            relative.display()
        ));
    }
    let path = root.join(relative);
    if !path.is_dir() {
        return Err(format!(
            "OdRdza step directory does not exist: {}",
            path.display()
        ));
    }
    let root_real = fs::canonicalize(root).map_err(|e| e.to_string())?;
    let path_real = fs::canonicalize(&path).map_err(|e| e.to_string())?;
    if !path_real.starts_with(&root_real) {
        return Err(format!(
            "OdRdza step directory resolves outside the project: {}",
            path.display()
        ));
    }
    Ok(path_real)
}

fn validate_step_program(root: &Path, step: &Step) -> Result<(), String> {
    if step.program.trim().is_empty() {
        return Err("OdRdza step has an empty program".into());
    }
    let cwd = step_cwd(root, step)?;
    if !command_available(&step.program, &cwd) {
        return Err(format!(
            "missing required step program '{}' (install it or check the step cwd)",
            step.program
        ));
    }
    Ok(())
}

fn pkg_config_program(root: &Path) -> Option<&'static str> {
    if command_available("pkg-config", root) {
        Some("pkg-config")
    } else if command_available("pkgconf", root) {
        Some("pkgconf")
    } else {
        None
    }
}

fn check_dependencies(
    root: &Path,
    dependencies: &Dependencies,
    plans: &[&Plan],
    include_prepare: bool,
) -> Result<(), String> {
    let tools: BTreeSet<String> = dependencies.tools.iter().cloned().collect();
    for tool in tools {
        if !command_available(&tool, root) {
            return Err(format!(
                "missing required build tool '{tool}' (install it and make sure it is in PATH)"
            ));
        }
    }

    if include_prepare {
        for step in &dependencies.steps {
            validate_step_program(root, step)?;
        }
    }
    for plan in plans {
        for step in &plan.steps {
            validate_step_program(root, step)?;
        }
    }

    if !dependencies.libraries.is_empty() {
        let pkg_config = pkg_config_program(root).ok_or(
            "OdRdza needs pkg-config or pkgconf to check native libraries; install one first",
        )?;
        for library in &dependencies.libraries {
            let status = Command::new(pkg_config)
                .args(["--exists", library])
                .status()
                .map_err(|e| format!("cannot run {pkg_config}: {e}"))?;
            if !status.success() {
                return Err(format!(
                    "required native library '{library}' was not found by pkg-config"
                ));
            }
        }
    }
    Ok(())
}

fn library_environment(
    root: &Path,
    dependencies: &Dependencies,
) -> Result<std::collections::BTreeMap<String, String>, String> {
    let mut values = std::collections::BTreeMap::new();
    if dependencies.libraries.is_empty() {
        return Ok(values);
    }
    let pkg_config = pkg_config_program(root)
        .ok_or("OdRdza needs pkg-config or pkgconf to export native library flags")?;

    let output_for = |flag: &str| -> Result<String, String> {
        let output = Command::new(pkg_config)
            .arg(flag)
            .args(&dependencies.libraries)
            .output()
            .map_err(|e| format!("cannot run {pkg_config}: {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "{pkg_config} {flag} failed for declared native libraries"
            ));
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    };

    let cflags = output_for("--cflags")?;
    let libs = output_for("--libs")?;
    values.insert("ODRDZA_CFLAGS".into(), cflags.clone());
    values.insert("ODRDZA_LIBS".into(), libs.clone());

    for key in ["CFLAGS", "CPPFLAGS", "CXXFLAGS"] {
        let inherited = env::var(key).unwrap_or_default();
        let combined = [inherited, cflags.clone()]
            .into_iter()
            .filter(|s| !s.trim().is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        values.insert(key.into(), combined);
    }
    for key in ["LDFLAGS", "LIBS"] {
        let inherited = env::var(key).unwrap_or_default();
        let combined = [inherited, libs.clone()]
            .into_iter()
            .filter(|s| !s.trim().is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        values.insert(key.into(), combined);
    }
    Ok(values)
}

fn execute_plan(
    root: &Path,
    plan: &Plan,
    extra: &[String],
    label: &str,
    dependency_env: &std::collections::BTreeMap<String, String>,
) -> Result<(), String> {
    if plan.steps.is_empty() {
        return Err(format!("OdRdza {label} plan has no steps"));
    }
    for (index, step) in plan.steps.iter().enumerate() {
        let cwd = step_cwd(root, step)?;
        let mut command = Command::new(&step.program);
        command
            .args(&step.args)
            .current_dir(cwd)
            .envs(dependency_env)
            .envs(&step.env);
        if index + 1 == plan.steps.len() {
            command.args(extra);
        }
        eprintln!("[OdRdza:{label}] {} {}", step.program, step.args.join(" "));
        let status = command
            .status()
            .map_err(|e| format!("cannot start OdRdza step '{}': {e}", step.program))?;
        if !status.success() {
            return Err(format!(
                "OdRdza step '{}' failed with {status}",
                step.program
            ));
        }
    }
    Ok(())
}

fn prepare_dependencies(root: &Path, descriptor: &Descriptor) -> Result<(), String> {
    if descriptor.dependencies.steps.is_empty() {
        return Ok(());
    }
    let plan = Plan {
        steps: descriptor.dependencies.steps.clone(),
    };
    execute_plan(
        root,
        &plan,
        &[],
        "dependencies",
        &std::collections::BTreeMap::new(),
    )
}

fn selected_plan<'a>(descriptor: &'a Descriptor, action: &str) -> Result<&'a Plan, String> {
    match action {
        "configure" => descriptor.configure.as_ref(),
        "test" => descriptor.test.as_ref(),
        "check" => descriptor.check.as_ref(),
        "install" => descriptor.install.as_ref(),
        "package" => descriptor.package.as_ref(),
        "clean" => descriptor.clean.as_ref(),
        _ => None,
    }
    .ok_or_else(|| format!("OdRdza action '{action}' is not configured in {DESCRIPTOR}"))
}

/// Compatibility entry point used by the shared rdza build command.
pub fn build(root: &Path, extra: &[String]) -> Result<(), String> {
    run(root, "build", extra)
}

/// Compatibility entry point used by the shared rdza clean command.
pub fn clean(root: &Path) -> Result<(), String> {
    run(root, "clean", &[])
}

pub fn actions() -> &'static [&'static str] {
    &[
        "deps",
        "configure",
        "build",
        "test",
        "check",
        "install",
        "package",
        "clean",
        "rebuild",
        "native-build",
    ]
}

pub fn run(root: &Path, action: &str, extra: &[String]) -> Result<(), String> {
    if action == "native-build" {
        if !extra.is_empty() {
            return Err("native-build does not accept extra arguments yet".into());
        }
        executor::build_from_file(root)?;
        return Ok(());
    }

    let descriptor = read_descriptor(root)?;
    if !actions().contains(&action) {
        return Err(format!(
            "unknown OdRdza action '{action}' (available: {})",
            actions().join(", ")
        ));
    }

    if action == "deps" {
        check_dependencies(root, &descriptor.dependencies, &[], true)?;
        return prepare_dependencies(root, &descriptor);
    }

    if action == "rebuild" {
        if descriptor.clean.is_some() {
            run(root, "clean", &[])?;
        }
        return run(root, "build", extra);
    }

    if action == "build" {
        let mut plans: Vec<&Plan> = Vec::new();
        if let Some(configure) = descriptor.configure.as_ref() {
            plans.push(configure);
        }
        plans.push(&descriptor.build);
        check_dependencies(root, &descriptor.dependencies, &plans, true)?;
        prepare_dependencies(root, &descriptor)?;
        if let Some(configure) = descriptor.configure.as_ref() {
            let env = library_environment(root, &descriptor.dependencies)?;
            execute_plan(root, configure, &[], "configure", &env)?;
        }
        let env = library_environment(root, &descriptor.dependencies)?;
        return execute_plan(root, &descriptor.build, extra, "build", &env);
    }

    if action == "clean" {
        let plan = selected_plan(&descriptor, action)?;
        check_dependencies(root, &descriptor.dependencies, &[plan], false)?;
        return execute_plan(
            root,
            plan,
            extra,
            action,
            &std::collections::BTreeMap::new(),
        );
    }

    let plan = selected_plan(&descriptor, action)?;
    check_dependencies(root, &descriptor.dependencies, &[plan], true)?;
    prepare_dependencies(root, &descriptor)?;
    let env = library_environment(root, &descriptor.dependencies)?;
    execute_plan(root, plan, extra, action, &env)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_backend_actions_and_dependency_lists() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join(DESCRIPTOR),
            r#"
[dependencies]
tools = ["cargo", "pkg-config"]
libraries = ["zlib"]
steps = [{ program = "cargo", args = ["fetch"] }]

[configure]
steps = [{ program = "cmake", args = ["-S", ".", "-B", "build"] }]

[build]
steps = [{ program = "cmake", args = ["--build", "build"] }]

[test]
steps = [{ program = "ctest", args = ["--test-dir", "build"] }]

[check]
steps = [{ program = "cargo", args = ["check"] }]

[install]
steps = [{ program = "cmake", args = ["--install", "build"] }]

[package]
steps = [{ program = "tar", args = ["-czf", "package.tar.gz", "build"] }]

[clean]
steps = [{ program = "cmake", args = ["--build", "build", "--target", "clean"] }]
"#,
        )
        .unwrap();
        let descriptor = read_descriptor(dir.path()).unwrap();
        assert_eq!(descriptor.dependencies.tools, vec!["cargo", "pkg-config"]);
        assert_eq!(descriptor.dependencies.libraries, vec!["zlib"]);
        assert_eq!(descriptor.dependencies.steps[0].args, vec!["fetch"]);
        assert_eq!(descriptor.configure.unwrap().steps[0].program, "cmake");
        assert_eq!(
            descriptor.test.unwrap().steps[0].args,
            vec!["--test-dir", "build"]
        );
        assert_eq!(descriptor.check.unwrap().steps[0].args, vec!["check"]);
        assert_eq!(
            descriptor.install.unwrap().steps[0].args,
            vec!["--install", "build"]
        );
        assert_eq!(
            descriptor.package.unwrap().steps[0].args,
            vec!["-czf", "package.tar.gz", "build"]
        );
        assert_eq!(
            descriptor.clean.unwrap().steps[0].args,
            vec!["--build", "build", "--target", "clean"]
        );
    }

    #[test]
    fn rejects_missing_build_plan() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(DESCRIPTOR), "[dependencies]\ntools = []\n").unwrap();
        assert!(read_descriptor(dir.path()).is_err());
    }

    #[test]
    fn rejects_working_directory_escape() {
        let step = Step {
            program: "cargo".into(),
            args: vec![],
            cwd: Some(PathBuf::from("../outside")),
            env: Default::default(),
        };
        let dir = tempfile::tempdir().unwrap();
        assert!(step_cwd(dir.path(), &step).is_err());
    }
}
