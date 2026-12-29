use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::{
    backend::{self, Target, Toolchain},
    manifest::{self, Project},
    planner::{self, TaskKind},
};

fn rust_crate_name(name: &str) -> Result<String, String> {
    let normalized = name.replace('-', "_");
    let mut chars = normalized.chars();
    let valid_first = chars
        .next()
        .map(|c| c == '_' || c.is_ascii_alphabetic())
        .unwrap_or(false);
    if !valid_first || !chars.all(|c| c == '_' || c.is_ascii_alphanumeric()) {
        return Err(format!("invalid Rust crate name: {name}"));
    }
    Ok(normalized)
}

fn compile_local_rust_dependencies(
    root: &Path,
    project: &Project,
    target: &Target,
    tools: &Toolchain,
    edition: &str,
    graph: Option<&super::dependencies::ResolvedLocalGraph>,
) -> Result<(Vec<backend::compile::RustDependency>, Vec<PathBuf>), String> {
    if project.dependencies.local.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }

    if !project.dependencies.system.is_empty() {
        return Err("system dependencies are not supported by native OdRdza yet".into());
    }

    if project.project.language != "rust" {
        return Err("local Rust dependencies require a Rust root project".into());
    }

    let graph = graph.ok_or("planner did not provide the resolved local dependency graph")?;

    let mut compiled: HashMap<PathBuf, backend::compile::RustDependency> = HashMap::new();
    let mut crate_names = HashSet::new();
    let mut library_paths = Vec::new();

    for (index, package) in graph.packages.iter().enumerate() {
        if package.project.project.language != "rust" || package.project.build.kind != "library" {
            return Err(format!(
                "local dependency '{}' must be a Rust library",
                package.name
            ));
        }

        if !package.project.dependencies.registry.is_empty()
            || !package.project.dependencies.system.is_empty()
        {
            return Err(format!(
                "dependency '{}' uses unsupported registry or system dependencies",
                package.name
            ));
        }

        if let Some(triple) = package.project.target.triple.as_deref() {
            if triple != target.triple {
                return Err(format!(
                    "dependency '{}' target differs from root target",
                    package.name
                ));
            }
        }

        let crate_name = rust_crate_name(&package.name)?;
        if !crate_names.insert(crate_name.clone()) {
            return Err(format!("duplicate Rust crate name: {crate_name}"));
        }

        let entry = project_input(&package.root, &package.project.build.entry)?;
        let output_dir = root
            .join("target/odrdza/deps")
            .join(format!("{index}-{crate_name}"));
        let output = output_dir.join(format!("lib{crate_name}.rlib"));

        let mut dependencies = Vec::new();
        for manifest_path in &package.dependencies {
            let dependency = compiled
                .get(manifest_path)
                .ok_or_else(|| format!("dependency not compiled before '{}'", package.name))?;
            dependencies.push(dependency.clone());
        }

        backend::compile::compile_rust_rlib(
            &entry,
            &output,
            &crate_name,
            target,
            tools,
            package
                .project
                .project
                .edition
                .as_deref()
                .unwrap_or(edition),
            package.project.build.optimization.as_str(),
            &dependencies,
            &library_paths,
            None,
        )?;

        compiled.insert(
            package.manifest.clone(),
            backend::compile::RustDependency {
                crate_name,
                library_path: output,
            },
        );
        library_paths.push(output_dir);
    }

    let mut root_dependencies = Vec::new();
    for manifest_path in &graph.root_dependencies {
        let dependency = compiled
            .get(manifest_path)
            .ok_or_else(|| format!("root dependency not compiled: {}", manifest_path.display()))?;
        root_dependencies.push(dependency.clone());
    }

    Ok((root_dependencies, library_paths))
}
fn compile_registry_rust_dependencies(
    root: &Path,
    project: &Project,
    target: &Target,
    tools: &Toolchain,
    edition: &str,
) -> Result<(Vec<backend::compile::RustDependency>, Vec<PathBuf>), String> {
    if project.dependencies.registry.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    if project.project.language != "rust" {
        return Err("registry Rust dependencies require a Rust root project".into());
    }

    let graph = super::registry::resolve_registry(root, project)?;
    let mut compiled: HashMap<PathBuf, backend::compile::RustDependency> = HashMap::new();
    let mut library_paths = Vec::new();
    let mut crate_names = HashSet::new();

    for (index, package) in graph.packages.iter().enumerate() {
        let crate_name = rust_crate_name(&package.name)?;
        if !crate_names.insert(crate_name.clone()) {
            return Err(format!("duplicate Rust crate name: {crate_name}"));
        }
        if let Some(triple) = package.project.target.triple.as_deref() {
            if triple != target.triple {
                return Err(format!(
                    "registry dependency '{}' target differs from root target",
                    package.name
                ));
            }
        }

        let mut dependencies = Vec::new();
        for manifest_path in &package.dependencies {
            let dependency = compiled.get(manifest_path).ok_or_else(|| {
                format!("registry dependency not compiled before '{}'", package.name)
            })?;
            dependencies.push(dependency.clone());
        }

        let entry = project_input(&package.root, &package.project.build.entry)?;
        let output_dir = root
            .join("target/odrdza/deps")
            .join(format!("registry-{index}-{crate_name}"));
        let output = output_dir.join(format!("lib{crate_name}.rlib"));
        backend::compile::compile_rust_rlib(
            &entry,
            &output,
            &crate_name,
            target,
            tools,
            package.project.project.edition.as_deref().unwrap_or(edition),
            package.project.build.optimization.as_str(),
            &dependencies,
            &library_paths,
            None,
        )?;
        compiled.insert(
            package.manifest.clone(),
            backend::compile::RustDependency {
                crate_name,
                library_path: output,
            },
        );
        library_paths.push(output_dir);
    }

    let mut root_dependencies = Vec::new();
    for manifest_path in &graph.root_dependencies {
        let dependency = compiled.get(manifest_path).ok_or_else(|| {
            format!("root registry dependency not compiled: {}", manifest_path.display())
        })?;
        root_dependencies.push(dependency.clone());
    }
    Ok((root_dependencies, library_paths))
}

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

    // Build scripts execute on the host and complete before target compilation.
    let build_script_output = if let Some(script) = &project.build_script {
        let entry = project_input(root, &script.entry)?;
        eprintln!("[OdRdza] rustc host build script: {}", script.entry);
        let output = super::build_script::run(
            root,
            &tools.rustc,
            &entry,
            edition,
            optimization,
            &project.project.name,
            &project.project.version,
            &target,
        )?;
        for warning in &output.warnings {
            eprintln!("[OdRdza] build.rs warning: {warning}");
        }
        Some(output)
    } else {
        None
    };
    let (mut rust_dependencies, mut rust_library_paths) = compile_local_rust_dependencies(
        root,
        project,
        &target,
        &tools,
        edition,
        plan.local_dependencies.as_ref(),
    )?;
    let (registry_dependencies, registry_library_paths) =
        compile_registry_rust_dependencies(root, project, &target, &tools, edition)?;
    rust_dependencies.extend(registry_dependencies);
    rust_library_paths.extend(registry_library_paths);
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
                    &rust_dependencies,
                    &rust_library_paths,
                    build_script_output.as_ref(),
                )?;
            }

            TaskKind::BuildRustRlib => {
                let entry = project_input(root, &task.input)?;
                let output = root.join(&task.output);
                let crate_name = project.build.output.replace('-', "_");
                eprintln!("[OdRdza] rustc rlib: {}", task.input);
                backend::compile::compile_rust_rlib(
                    &entry,
                    &output,
                    &crate_name,
                    &target,
                    &tools,
                    edition,
                    optimization,
                    &rust_dependencies,
                    &rust_library_paths,
                    build_script_output.as_ref(),
                )?;
            }

            TaskKind::BuildRustProcMacro => {
                let entry = project_input(root, &task.input)?;
                let output = root.join(&task.output);
                let crate_name = rust_crate_name(&project.build.output)?;
                eprintln!("[OdRdza] rustc host proc-macro: {}", task.input);
                backend::compile::compile_rust_proc_macro_host(
                    &entry,
                    &output,
                    &crate_name,
                    &tools,
                    edition,
                    optimization,
                    &rust_dependencies,
                    &rust_library_paths,
                    build_script_output.as_ref(),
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
                    &rust_dependencies,
                    &rust_library_paths,
                    build_script_output.as_ref(),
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
        super::package_manifest_path(root).ok_or("missing native OdRdza project manifest")?;

    let project = manifest::parse_file(&manifest_path)?;
    build(root, &project)
}


#[cfg(test)]
mod project_flow_tests {
    use super::*;
    use std::fs;

    fn write_project(root: &Path, dependencies: &str) {
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("src/main.rs"), "fn main() {}").unwrap();
        fs::write(
            root.join("Project.rdza"),
            format!(r#"
project {{
    name = "flow-root"
    version = "2026"
    language = "rust"
    edition = "2021"
}}
build {{
    type = "executable"
    entry = "src/main.rs"
    output = "flow_root"
}}
sources {{
    rust = ["src/**/*.rs"]
}}
{dependencies}
"#),
        )
        .unwrap();
    }

    #[test]
    fn build_from_file_rejects_malformed_manifest_before_execution() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("Project.rdza"),
            "project { name = 42 }\nbuild { type = true }\n",
        )
        .unwrap();

        let error = build_from_file(dir.path()).unwrap_err();
        assert!(
            error.contains("invalid RDZA manifest") || error.contains("must be"),
            "unexpected error: {error}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn build_from_file_rejects_dependency_cycle_before_toolchain_discovery() {
        use std::os::unix::fs::symlink;

        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write_project(root, r#"dependencies {\n    local = ["libs/math"]\n}"#);

        fs::create_dir_all(root.join("libs/math/src")).unwrap();
        fs::write(root.join("libs/math/src/lib.rs"), "pub fn math() {}").unwrap();
        fs::write(
            root.join("libs/math/Project.rdza"),
            r#"
project { name = "math" version = "2026" language = "rust" edition = "2021" }
build { type = "library" entry = "src/lib.rs" output = "math" }
sources { rust = ["src/**/*.rs"] }
dependencies { local = ["back"] }
"#,
        )
        .unwrap();
        symlink(root, root.join("libs/math/back")).unwrap();

        let error = build_from_file(root).unwrap_err();
        assert!(error.contains("cycle"), "unexpected error: {error}");
    }

    #[test]
    fn build_from_file_rejects_malformed_transitive_dependency_manifest() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write_project(root, r#"dependencies {
    local = ["libs/math"]
}"#);
        fs::create_dir_all(root.join("libs/math")).unwrap();
        fs::write(
            root.join("libs/math/Project.rdza"),
            r#"
project {
    name = "math"
    version = "2026"
    language = "rust"
}
build {
    type = "library"
    entry = "../escape.rs"
    output = "math"
}
sources {
    rust = ["src/**/*.rs"]
}
"#,
        )
        .unwrap();

        let error = build_from_file(root).unwrap_err();
        assert!(
            error.contains("safe relative path") || error.contains("unsafe source"),
            "unexpected error: {error}"
        );
    }

}
