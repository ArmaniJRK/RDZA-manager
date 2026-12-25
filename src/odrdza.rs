//! OdRdza build backend.
//! The .rdza file is a build descriptor, not a package-manager manifest.
use serde::Deserialize;
use std::{
    collections::BTreeSet,
    env, fs,
    path::{Component, Path, PathBuf},
    process::Command,
};

const DESCRIPTOR: &str = "OdRdza.rdza";

#[derive(Debug, Default, Deserialize)]
struct Dependencies {
    #[serde(default)]
    tools: Vec<String>,
    #[serde(default)]
    libraries: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct Descriptor {
    #[serde(default)]
    dependencies: Dependencies,
    build: Plan,
    #[serde(default)]
    clean: Option<Plan>,
}

#[derive(Debug, Default, Deserialize)]
struct Plan {
    #[serde(default)]
    steps: Vec<Step>,
}

#[derive(Debug, Deserialize)]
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
    let path = root.join(DESCRIPTOR);
    let source = fs::read_to_string(&path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    toml::from_str(&source).map_err(|e| format!("invalid {}: {e}", DESCRIPTOR))
}

fn command_available(program: &str) -> bool {
    let path = Path::new(program);
    if path.components().count() > 1 || path.is_absolute() {
        return path.is_file();
    }
    env::split_paths(&env::var_os("PATH").unwrap_or_default()).any(|dir| {
        let candidate = dir.join(program);
        if candidate.is_file() {
            return true;
        }
        #[cfg(windows)]
        {
            return [".exe", ".cmd", ".bat"].iter()
                .any(|ext| dir.join(format!("{program}{ext}")).is_file());
        }
        #[cfg(not(windows))]
        {
            false
        }
    })
}

fn step_cwd(root: &Path, step: &Step) -> Result<PathBuf, String> {
    let Some(relative) = step.cwd.as_deref() else {
        return Ok(root.to_path_buf());
    };
    if relative.is_absolute()
        || relative.components().any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_)))
    {
        return Err(format!("OdRdza step working directory must stay inside the project: {}", relative.display()));
    }
    let path = root.join(relative);
    if !path.is_dir() {
        return Err(format!("OdRdza step directory does not exist: {}", path.display()));
    }
    Ok(path)
}

fn check_dependencies(descriptor: &Descriptor) -> Result<(), String> {
    let mut tools: BTreeSet<String> = descriptor.dependencies.tools.iter().cloned().collect();
    for step in descriptor.build.steps.iter()
        .chain(descriptor.clean.iter().flat_map(|p| p.steps.iter()))
    {
        if step.program.trim().is_empty() {
            return Err("OdRdza step has an empty program".into());
        }
        tools.insert(step.program.clone());
    }

    for tool in tools {
        if !command_available(&tool) {
            return Err(format!("missing required build tool '{tool}' (install it and make sure it is in PATH)"));
        }
    }

    if !descriptor.dependencies.libraries.is_empty() {
        if !command_available("pkg-config") {
            return Err("OdRdza needs pkg-config/pkgconf to check native libraries; install pkg-config first".into());
        }
        for library in &descriptor.dependencies.libraries {
            let status = Command::new("pkg-config")
                .args(["--exists", library])
                .status()
                .map_err(|e| format!("cannot run pkg-config: {e}"))?;
            if !status.success() {
                return Err(format!("required native library '{library}' was not found by pkg-config"));
            }
        }
    }
    Ok(())
}

fn execute_plan(root: &Path, plan: &Plan, extra: &[String], label: &str) -> Result<(), String> {
    if plan.steps.is_empty() {
        return Err(format!("OdRdza {label} plan has no steps"));
    }
    for (index, step) in plan.steps.iter().enumerate() {
        let cwd = step_cwd(root, step)?;
        let mut command = Command::new(&step.program);
        command.args(&step.args).current_dir(cwd).envs(&step.env);
        if index + 1 == plan.steps.len() {
            command.args(extra);
        }
        eprintln!("[OdRdza] {} {}", step.program, step.args.join(" "));
        let status = command.status()
            .map_err(|e| format!("cannot start OdRdza step '{}': {e}", step.program))?;
        if !status.success() {
            return Err(format!("OdRdza step '{}' failed with {status}", step.program));
        }
    }
    Ok(())
}

pub fn build(root: &Path, extra: &[String]) -> Result<(), String> {
    let descriptor = read_descriptor(root)?;
    check_dependencies(&descriptor)?;
    execute_plan(root, &descriptor.build, extra, "build")
}

pub fn clean(root: &Path) -> Result<(), String> {
    let descriptor = read_descriptor(root)?;
    let Some(plan) = descriptor.clean.as_ref() else {
        eprintln!("[OdRdza] no clean steps configured");
        return Ok(());
    };
    check_dependencies(&descriptor)?;
    execute_plan(root, plan, &[], "clean")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_build_steps_and_dependency_lists() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(DESCRIPTOR), r#"
[dependencies]
tools = ["cargo"]
libraries = ["zlib"]

[build]
steps = [{ program = "cargo", args = ["build", "--release"] }]

[clean]
steps = [{ program = "cargo", args = ["clean"] }]
"#).unwrap();
        let descriptor = read_descriptor(dir.path()).unwrap();
        assert_eq!(descriptor.dependencies.tools, vec!["cargo"]);
        assert_eq!(descriptor.dependencies.libraries, vec!["zlib"]);
        assert_eq!(descriptor.build.steps[0].program, "cargo");
        assert_eq!(descriptor.clean.unwrap().steps[0].args, vec!["clean"]);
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
