use std::{
    path::{Path, PathBuf},
    process::Command,
};

use crate::odrdza::backend::Target;

/// A host-compiled dependency required by a build script.
#[derive(Debug, Clone)]
pub struct HostDependency {
    pub name: String,
    pub artifact: PathBuf,
}

/// Compile a Rust build script for HOST.
///
/// Dependencies must already have been compiled for HOST.
/// No Cargo invocation is performed.
pub fn compile_script(
    rustc: &Path,
    source: &Path,
    output: &Path,
    host: &Target,
    dependencies: &[HostDependency],
    dependency_dirs: &[PathBuf],
) -> Result<(), String> {
    if !rustc.is_file() {
        return Err(format!("Rust compiler does not exist: {}", rustc.display()));
    }

    if !source.is_file() {
        return Err(format!("build script does not exist: {}", source.display()));
    }

    if !host.is_supported() {
        return Err(format!("unsupported build-script HOST: {host}"));
    }

    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create build-script directory: {e}"))?;
    }

    let mut command = Command::new(rustc);

    command
        .arg("--crate-name")
        .arg("odrdza_build_script")
        .arg("--crate-type")
        .arg("bin")
        .arg("--edition")
        .arg("2021")
        .arg("--target")
        .arg(&host.triple)
        .arg(source)
        .arg("-o")
        .arg(output)
        .arg("-C")
        .arg("debuginfo=0");

    for directory in dependency_dirs {
        command
            .arg("-L")
            .arg(format!("dependency={}", directory.display()));
    }

    for dependency in dependencies {
        if !dependency.artifact.is_file() {
            return Err(format!(
                "host dependency '{}' is missing: {}",
                dependency.name,
                dependency.artifact.display()
            ));
        }

        command.arg("--extern").arg(format!(
            "{}={}",
            dependency.name,
            dependency.artifact.display()
        ));
    }

    let result = command
        .output()
        .map_err(|e| format!("cannot execute rustc for build script: {e}"))?;

    if !result.status.success() {
        return Err(format!(
            "build-script compilation failed\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr),
        ));
    }

    if !output.is_file() {
        return Err(format!(
            "rustc reported success but build-script executable is missing: {}",
            output.display()
        ));
    }

    Ok(())
}
