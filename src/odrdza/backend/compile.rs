use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Debug, Clone)]
pub struct RustDependency {
    pub crate_name: String,
    pub library_path: PathBuf,
}

use super::{target::Target, toolchain::Toolchain};

fn prepare_output(output: &Path) -> Result<(), String> {
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("cannot create output directory: {e}"))?;
    }
    Ok(())
}

fn execute(mut command: Command, description: &str) -> Result<(), String> {
    let output = command
        .output()
        .map_err(|e| format!("cannot start {description}: {e}"))?;

    if !output.status.success() {
        return Err(format!(
            "{description} failed ({}):\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    Ok(())
}

fn apply_optimization(command: &mut Command, optimization: &str) {
    let level = match optimization {
        "debug" => "0",
        "release" => "3",
        "s" | "z" => optimization,
        "0" | "1" | "2" | "3" => optimization,
        _ => "0",
    };

    command.arg("-C").arg(format!("opt-level={level}"));
}

fn apply_build_script(command: &mut Command, output: Option<&super::super::build_script::BuildScriptOutput>) {
    let Some(output) = output else { return; };
    for (name, value) in &output.rustc_env { command.env(name, value); }
    for cfg in &output.rustc_cfg { command.arg("--cfg").arg(cfg); }
    for path in &output.link_search { command.arg("-L").arg(path); }
    for library in &output.link_lib { command.arg("-l").arg(library); }
    for argument in &output.link_args {
        command.arg("-C").arg(format!("link-arg={argument}"));
    }
}

pub fn compile_c(
    source: &Path,
    output: &Path,
    target: &Target,
    tools: &Toolchain,
) -> Result<(), String> {
    if !source.is_file() {
        return Err(format!("C source does not exist: {}", source.display()));
    }

    prepare_output(output)?;

    let mut command = Command::new(&tools.clang);
    command
        .arg(format!("--target={}", target.triple))
        .arg("-c")
        .arg(source)
        .arg("-o")
        .arg(output);

    execute(command, "Clang C compilation")
}

/// Builds a complete Rust executable from its crate entry point.
/// Rust modules are discovered by rustc from the entry file.
/// C object files are passed to rustc's final linker invocation.
pub fn compile_rust_executable(
    entry: &Path,
    output: &Path,
    c_objects: &[PathBuf],
    target: &Target,
    tools: &Toolchain,
    edition: &str,
    optimization: &str,
    dependencies: &[RustDependency],
    library_paths: &[PathBuf],
    build_script: Option<&super::super::build_script::BuildScriptOutput>,
) -> Result<(), String> {
    if !entry.is_file() {
        return Err(format!(
            "Rust entry file does not exist: {}",
            entry.display()
        ));
    }

    for object in c_objects {
        if !object.is_file() {
            return Err(format!(
                "C object file does not exist: {}",
                object.display()
            ));
        }
    }

    prepare_output(output)?;

    let mut command = Command::new(&tools.rustc);
    command
        .arg("--edition")
        .arg(edition)
        .arg("--target")
        .arg(&target.triple)
        .arg(entry)
        .arg("-o")
        .arg(output);

    apply_optimization(&mut command, optimization);
    apply_build_script(&mut command, build_script);
    for path in library_paths {
        command.arg("-L").arg(path);
    }
    for dependency in dependencies {
        if !dependency.library_path.is_file() {
            return Err(format!(
                "Rust dependency library does not exist: {}",
                dependency.library_path.display()
            ));
        }
        command.arg("--extern").arg(format!(
            "{}={}",
            dependency.crate_name,
            dependency.library_path.display()
        ));
    }

    for object in c_objects {
        command
            .arg("-C")
            .arg(format!("link-arg={}", object.display()));
    }

    execute(command, "native Rust executable build")
}

/// Builds a Rust static library from its crate entry point.
pub fn compile_rust_static_library(
    entry: &Path,
    output: &Path,
    target: &Target,
    tools: &Toolchain,
    edition: &str,
    optimization: &str,
    dependencies: &[RustDependency],
    library_paths: &[PathBuf],
    build_script: Option<&super::super::build_script::BuildScriptOutput>,
) -> Result<(), String> {
    if !entry.is_file() {
        return Err(format!(
            "Rust entry file does not exist: {}",
            entry.display()
        ));
    }

    prepare_output(output)?;

    let mut command = Command::new(&tools.rustc);
    command
        .arg("--crate-type=staticlib")
        .arg("--edition")
        .arg(edition)
        .arg("--target")
        .arg(&target.triple)
        .arg(entry)
        .arg("-o")
        .arg(output);

    apply_optimization(&mut command, optimization);
    apply_build_script(&mut command, build_script);
    for path in library_paths {
        command.arg("-L").arg(path);
    }
    for dependency in dependencies {
        if !dependency.library_path.is_file() {
            return Err(format!(
                "Rust dependency library does not exist: {}",
                dependency.library_path.display()
            ));
        }
        command.arg("--extern").arg(format!(
            "{}={}",
            dependency.crate_name,
            dependency.library_path.display()
        ));
    }

    execute(command, "native Rust static-library build")
}

/// Compiles Kotlin source files into a self-contained JVM JAR.
pub fn compile_kotlin(sources: &[PathBuf], output: &Path, tools: &Toolchain) -> Result<(), String> {
    if sources.is_empty() {
        return Err("Kotlin project has no source files".into());
    }

    let kotlinc = tools
        .kotlinc
        .as_ref()
        .ok_or_else(|| "cannot find Kotlin compiler 'kotlinc' (KOTLINC)".to_owned())?;

    for source in sources {
        if !source.is_file() {
            return Err(format!(
                "Kotlin source does not exist: {}",
                source.display()
            ));
        }

        if source.extension().and_then(|ext| ext.to_str()) != Some("kt") {
            return Err(format!(
                "Kotlin executable JAR currently requires .kt sources: {}",
                source.display()
            ));
        }
    }

    prepare_output(output)?;

    let mut command = Command::new(kotlinc);
    command.arg("-include-runtime").arg("-d").arg(output);

    for source in sources {
        command.arg(source);
    }

    execute(command, "Kotlin JVM compilation")
}

/// Builds a Rust dependency as an .rlib artifact.
pub fn compile_rust_rlib(
    entry: &Path,
    output: &Path,
    crate_name: &str,
    target: &Target,
    tools: &Toolchain,
    edition: &str,
    optimization: &str,
    dependencies: &[RustDependency],
    library_paths: &[PathBuf],
    build_script: Option<&super::super::build_script::BuildScriptOutput>,
) -> Result<(), String> {
    if !entry.is_file() {
        return Err(format!(
            "Rust dependency entry does not exist: {}",
            entry.display()
        ));
    }
    if !crate_name
        .chars()
        .next()
        .map(|c| c == '_' || c.is_ascii_alphabetic())
        .unwrap_or(false)
        || !crate_name
            .chars()
            .all(|c| c == '_' || c.is_ascii_alphanumeric())
    {
        return Err(format!("invalid Rust crate name: {crate_name}"));
    }

    prepare_output(output)?;
    let mut command = Command::new(&tools.rustc);
    command
        .arg("--crate-type=rlib")
        .arg("--crate-name")
        .arg(crate_name)
        .arg("--edition")
        .arg(edition)
        .arg("--target")
        .arg(&target.triple)
        .arg(entry)
        .arg("-o")
        .arg(output);

    apply_optimization(&mut command, optimization);
    apply_build_script(&mut command, build_script);

    for path in library_paths {
        command.arg("-L").arg(path);
    }

    for dependency in dependencies {
        if !dependency.library_path.is_file() {
            return Err(format!(
                "Rust dependency library does not exist: {}",
                dependency.library_path.display()
            ));
        }
        command.arg("--extern").arg(format!(
            "{}={}",
            dependency.crate_name,
            dependency.library_path.display()
        ));
    }

    execute(command, "native Rust rlib build")
}


/// Builds a procedural macro for the HOST compiler, never for the target triple.
pub fn compile_rust_proc_macro_host(
    entry: &Path,
    output: &Path,
    crate_name: &str,
    tools: &Toolchain,
    edition: &str,
    optimization: &str,
    dependencies: &[RustDependency],
    library_paths: &[PathBuf],
    build_script: Option<&super::super::build_script::BuildScriptOutput>,
) -> Result<(), String> {
    if !entry.is_file() {
        return Err(format!("Rust proc-macro entry does not exist: {}", entry.display()));
    }
    if !crate_name.chars().next().map(|c| c == '_' || c.is_ascii_alphabetic()).unwrap_or(false)
        || !crate_name.chars().all(|c| c == '_' || c.is_ascii_alphanumeric())
    {
        return Err(format!("invalid Rust crate name: {crate_name}"));
    }
    prepare_output(output)?;
    let mut command = Command::new(&tools.rustc);
    command.arg("--crate-type=proc-macro")
        .arg("--crate-name").arg(crate_name)
        .arg("--edition").arg(edition)
        .arg(entry).arg("-o").arg(output);
    apply_optimization(&mut command, optimization);
    apply_build_script(&mut command, build_script);
    for path in library_paths { command.arg("-L").arg(path); }
    for dependency in dependencies {
        if !dependency.library_path.is_file() {
            return Err(format!("Rust proc-macro dependency library does not exist: {}", dependency.library_path.display()));
        }
        command.arg("--extern").arg(format!("{}={}", dependency.crate_name, dependency.library_path.display()));
    }
    execute(command, "native host Rust proc-macro build")
}
