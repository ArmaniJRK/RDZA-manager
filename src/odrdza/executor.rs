use std::path::{Path, PathBuf};

use super::{
    backend::{self, Target, Toolchain},
    manifest::{self, Project},
    planner::{self, TaskKind},
};

fn project_input(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let path = Path::new(relative);

    if path.is_absolute() {
        return Err(format!("absolute project input is forbidden: {relative}"));
    }

    let root_real =
        std::fs::canonicalize(root).map_err(|e| format!("cannot resolve project root: {e}"))?;

    let input_real = std::fs::canonicalize(root.join(path))
        .map_err(|e| format!("cannot resolve project input '{relative}': {e}"))?;

    if !input_real.starts_with(&root_real) || !input_real.is_file() {
        return Err(format!(
            "project input is outside project or not a file: {relative}"
        ));
    }

    Ok(input_real)
}

pub fn build(root: &Path, project: &Project) -> Result<PathBuf, String> {
    let language = project.project.language.as_str();

    if !matches!(language, "rust" | "c" | "kotlin") {
        return Err(format!(
            "native executor currently supports Rust, C and Kotlin projects, not '{language}'"
        ));
    }

    if project.build.kind == "library" {
        return Err("dynamic libraries are not implemented yet".into());
    }

    let plan = planner::create(root, project)?;
    let tools = Toolchain::discover()?;

    let is_native = matches!(language, "rust" | "c");

    let target = match project.target.triple.as_deref() {
        Some(triple) => Target::from_triple(triple),
        None => Target::from_rustc(&tools.rustc)?,
    };

    if is_native && !target.is_supported() {
        return Err(format!("unsupported build target: {}", target.triple));
    }

    let edition = project.project.edition.as_deref().unwrap_or("2021");
    let optimization = project.build.optimization.as_str();
    let mut c_objects = Vec::new();

    for task in &plan.tasks {
        match task.kind {
            TaskKind::Validate => {
                eprintln!("[OdRdza] project validated: {}", project.project.name);
            }

            TaskKind::CompileC => {
                let source = project_input(root, &task.input)?;
                let output = root.join(&task.output);

                eprintln!("[OdRdza] Clang: {}", task.input);

                backend::compile::compile_c(&source, &output, &target, &tools)?;
                c_objects.push(output);
            }

            TaskKind::BuildRustExecutable => {
                let entry = project_input(root, &task.input)?;
                let output = root.join(&task.output);

                eprintln!("[OdRdza] rustc executable: {}", task.input);

                backend::compile::compile_rust_executable(
                    &entry,
                    &output,
                    &c_objects,
                    &target,
                    &tools,
                    edition,
                    optimization,
                    &[],
                    &[],
                )?;
            }

            TaskKind::BuildRustStaticLibrary => {
                let entry = project_input(root, &task.input)?;
                let output = root.join(&task.output);

                eprintln!("[OdRdza] rustc static library: {}", task.input);

                backend::compile::compile_rust_static_library(
                    &entry,
                    &output,
                    &target,
                    &tools,
                    edition,
                    optimization,
                    &[],
                    &[],
                )?;
            }

            TaskKind::BuildCStaticLibrary => {
                let output = root.join(&task.output);

                eprintln!("[OdRdza] llvm-ar static library: {}", task.output);

                backend::archive::create_static_library(&output, &c_objects, &tools)?;
            }

            TaskKind::BuildCExecutable => {
                let output = root.join(&task.output);

                eprintln!("[OdRdza] native C linker: {}", task.output);

                backend::linker::link_native(&output, &c_objects, &[], &target, &tools)?;
            }

            TaskKind::CompileKotlin => {
                let kotlin_sources = manifest::sources::resolve(root, &project.sources.kotlin)?;

                let sources = kotlin_sources
                    .iter()
                    .map(|source| {
                        let relative = source.to_string_lossy();
                        project_input(root, &relative)
                    })
                    .collect::<Result<Vec<_>, _>>()?;

                let output = root.join(&task.output);

                eprintln!(
                    "[OdRdza] kotlinc: compiling {} source file(s)",
                    sources.len()
                );

                backend::compile::compile_kotlin(&sources, &output, &tools)?;
            }

            TaskKind::PreparePython => {
                return Err(
                    "Python task is planned, but the Python build executor is not implemented yet"
                        .into(),
                );
            }

            TaskKind::PrepareNode => {
                return Err(
                    "Node.js task is planned, but the Node.js build executor is not implemented yet"
                        .into(),
                );
            }
        }
    }

    let artifact = root.join(&plan.output);

    if !artifact.is_file() {
        return Err(format!(
            "OdRdza build finished without producing artifact: {}",
            artifact.display()
        ));
    }

    eprintln!("[OdRdza] build completed: {}", artifact.display());
    Ok(artifact)
}

pub fn build_from_file(root: &Path) -> Result<PathBuf, String> {
    let manifest_path =
        super::descriptor_path(root).ok_or("missing native OdRdza project manifest")?;

    let project = manifest::parse_file(&manifest_path)?;
    build(root, &project)
}
