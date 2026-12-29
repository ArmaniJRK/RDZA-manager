use std::path::Path;

use crate::odrdza::{
    dependencies::ResolvedLocalGraph,
    language::LanguageId,
    manifest::{self, Project},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskKind {
    Validate,
    CompileC,
    BuildRustExecutable,
    BuildRustRlib,
    BuildRustProcMacro,
    BuildRustStaticLibrary,
    BuildCStaticLibrary,
    BuildCExecutable,
    PreparePython,
    PrepareNode,
    CompileKotlin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildTask {
    pub id: String,
    pub kind: TaskKind,
    pub input: String,
    pub output: String,
}

#[derive(Debug, Clone)]
pub struct BuildPlan {
    pub tasks: Vec<BuildTask>,
    pub output: String,
    /// Local dependency graph resolved from the same manifest used for planning.
    pub local_dependencies: Option<ResolvedLocalGraph>,
}

pub fn create(root: &Path, project: &Project) -> Result<BuildPlan, String> {
    manifest::validate(project)?;

    let local_dependencies = if project.dependencies.local.is_empty() {
        None
    } else {
        let manifest = super::super::package_manifest_path(root)
            .ok_or("local dependencies require a Project.rdza manifest on disk")?;
        Some(super::super::dependencies::resolve_local(root, &manifest, project)?)
    };

    let language = LanguageId::from_name(&project.project.language)
        .ok_or_else(|| format!("unknown project language: {}", project.project.language))?;

    let rust_sources = manifest::sources::resolve(root, &project.sources.rust)?;
    let c_sources = manifest::sources::resolve(root, &project.sources.c)?;
    let python_sources = manifest::sources::resolve(root, &project.sources.python)?;
    let node_sources = manifest::sources::resolve(root, &project.sources.node)?;
    let kotlin_sources = manifest::sources::resolve(root, &project.sources.kotlin)?;

    let entry = Path::new(&project.build.entry);

    if !root.join(entry).is_file() {
        return Err(format!("build entry does not exist: {}", entry.display()));
    }

    let selected_sources = match language {
        LanguageId::Rust => &rust_sources,
        LanguageId::C => &c_sources,
        LanguageId::Python => &python_sources,
        LanguageId::NodeJs => &node_sources,
        LanguageId::Kotlin => &kotlin_sources,
    };

    let expected_extension = match language {
        LanguageId::Rust => "rs",
        LanguageId::C => "c",
        LanguageId::Python => "py",
        LanguageId::NodeJs => match entry.extension().and_then(|e| e.to_str()) {
            Some("js" | "mjs" | "cjs") => entry.extension().and_then(|e| e.to_str()).unwrap(),
            _ => return Err("Node.js entry must be a .js, .mjs or .cjs file".into()),
        },
        LanguageId::Kotlin => match entry.extension().and_then(|e| e.to_str()) {
            Some("kt" | "kts") => entry.extension().and_then(|e| e.to_str()).unwrap(),
            _ => return Err("Kotlin entry must be a .kt or .kts file".into()),
        },
    };

    if entry.extension().and_then(|e| e.to_str()) != Some(expected_extension) {
        return Err(format!(
            "project entry has an invalid extension for {}",
            language.as_str()
        ));
    }

    if !selected_sources.iter().any(|source| source == entry) {
        return Err(format!(
            "entry '{}' is not covered by the corresponding sources block",
            entry.display()
        ));
    }

    if language == LanguageId::Rust
        && project.build.kind == "static-library"
        && !c_sources.is_empty()
    {
        return Err("mixed Rust/C static libraries are not supported by this build stage".into());
    }

    if !matches!(
        project.build.kind.as_str(),
        "executable" | "library" | "static-library" | "proc-macro"
    ) {
        return Err("unsupported build configuration".into());
    }

    if project.build.kind == "static-library"
        && !matches!(language, LanguageId::Rust | LanguageId::C)
    {
        return Err(format!(
            "{} does not support static-library output in this build stage",
            language.as_str()
        ));
    }

    let artifact_dir = Path::new("target").join("odrdza");

    let mut tasks = vec![BuildTask {
        id: "validate".into(),
        kind: TaskKind::Validate,
        input: project.project.name.clone(),
        output: String::new(),
    }];

    if matches!(language, LanguageId::C | LanguageId::Rust) {
        for source in &c_sources {
            let input = source.to_string_lossy().into_owned();
            let object_name = format!("{}.o", input.replace(['/', '\\', '.'], "_"));
            let output = artifact_dir
                .join("objects")
                .join(object_name)
                .to_string_lossy()
                .into_owned();

            tasks.push(BuildTask {
                id: format!("c:{input}"),
                kind: TaskKind::CompileC,
                input,
                output,
            });
        }
    }

    let (kind, output_name) = match (language, project.build.kind.as_str()) {
        (LanguageId::Rust, "static-library") => (
            TaskKind::BuildRustStaticLibrary,
            format!("lib{}.a", project.build.output),
        ),
        (LanguageId::C, "static-library") => (
            TaskKind::BuildCStaticLibrary,
            format!("lib{}.a", project.build.output),
        ),
        (LanguageId::C, "executable") => (TaskKind::BuildCExecutable, project.build.output.clone()),
        (LanguageId::Rust, "executable") => {
            (TaskKind::BuildRustExecutable, project.build.output.clone())
        }
        (LanguageId::Rust, "library") => (
            TaskKind::BuildRustRlib,
            format!("lib{}.rlib", project.build.output),
        ),
        (LanguageId::Rust, "proc-macro") => (
            TaskKind::BuildRustProcMacro,
            format!("lib{}{}", project.build.output, std::env::consts::DLL_SUFFIX),
        ),
        (LanguageId::Python, "executable") => {
            (TaskKind::PreparePython, project.build.output.clone())
        }
        (LanguageId::NodeJs, "executable") => (TaskKind::PrepareNode, project.build.output.clone()),
        (LanguageId::Kotlin, "executable") => (
            TaskKind::CompileKotlin,
            if project.build.output.ends_with(".jar") {
                project.build.output.clone()
            } else {
                format!("{}.jar", project.build.output)
            },
        ),
        _ => return Err("unsupported language/build configuration".into()),
    };

    let output = artifact_dir
        .join(output_name)
        .to_string_lossy()
        .into_owned();

    let id = match kind {
        TaskKind::BuildRustExecutable => "rust-executable",
        TaskKind::BuildRustRlib => "rust-rlib",
        TaskKind::BuildRustProcMacro => "rust-proc-macro",
        TaskKind::BuildRustStaticLibrary => "rust-static-library",
        TaskKind::BuildCStaticLibrary => "c-static-library",
        TaskKind::BuildCExecutable => "c-executable",
        TaskKind::PreparePython => "python-prepare",
        TaskKind::PrepareNode => "node-prepare",
        TaskKind::CompileKotlin => "kotlin-compile",
        _ => unreachable!(),
    };

    tasks.push(BuildTask {
        id: id.into(),
        kind,
        input: project.build.entry.clone(),
        output: output.clone(),
    });

    Ok(BuildPlan { tasks, output, local_dependencies })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_language_project(
        root: &Path,
        language: &str,
        extension: &str,
        source_section: &str,
    ) -> Project {
        let directory = match language {
            "python" => "python",
            "node" => "js",
            "kotlin" => "kotlin",
            "c" => "native",
            _ => "src",
        };

        std::fs::create_dir_all(root.join(directory)).unwrap();
        let entry = format!("{directory}/main.{extension}");
        std::fs::write(root.join(&entry), "// test").unwrap();

        let source = format!(
            r#"
project {{
name = "RDZA_compiler"
version = "2026"
language = "{language}"

}}
build {{
type = "executable"
entry = "{entry}"
output = "demo"

}}
sources {{
{source_section} = ["{directory}/**/*.{extension}"]
}}
"#
        );

        manifest::parse(&source).unwrap()
    }

    #[test]
    fn creates_python_task() {
        let dir = tempfile::tempdir().unwrap();
        let project = create_language_project(dir.path(), "python", "py", "python");
        let plan = create(dir.path(), &project).unwrap();

        assert_eq!(plan.tasks.last().unwrap().kind, TaskKind::PreparePython);
    }

    #[test]
    fn creates_node_task() {
        let dir = tempfile::tempdir().unwrap();
        let project = create_language_project(dir.path(), "node", "js", "node");
        let plan = create(dir.path(), &project).unwrap();

        assert_eq!(plan.tasks.last().unwrap().kind, TaskKind::PrepareNode);
    }

    #[test]
    fn creates_kotlin_task() {
        let dir = tempfile::tempdir().unwrap();
        let project = create_language_project(dir.path(), "kotlin", "kt", "kotlin");
        let plan = create(dir.path(), &project).unwrap();

        assert_eq!(plan.tasks.last().unwrap().kind, TaskKind::CompileKotlin);
    }

    #[test]
    fn rejects_python_static_library() {
        let dir = tempfile::tempdir().unwrap();
        let project = create_language_project(dir.path(), "python", "py", "python");
        let source = format!(
            r#"
project {{
name = "RDZA_compiler"
version = "2026"
language = "python"

}}
build {{
type = "static-library"
entry = "python/main.py"
output = "demo"

}}
sources {{
python = ["python/*.py"]
}}
"#
        );
        let _ = project;
        let parsed = manifest::parse(&source).unwrap();

        assert!(create(dir.path(), &parsed).is_err());
    }

    #[test]
    fn creates_one_rust_entry_task_and_separate_c_objects() {
        let dir = tempfile::tempdir().unwrap();

        std::fs::create_dir_all(dir.path().join("src/nested")).unwrap();
        std::fs::write(dir.path().join("src/main.rs"), "fn main() {}").unwrap();
        std::fs::write(dir.path().join("src/nested/lib.rs"), "").unwrap();

        std::fs::create_dir_all(dir.path().join("native")).unwrap();
        std::fs::write(
            dir.path().join("native/main.c"),
            "int value(void) { return 1; }",
        )
        .unwrap();

        let source = r#"
project {
name = "RDZA_compiler"
version = "2026"
language = "rust"
edition = "2021"

}
build {
type = "executable"
entry = "src/main.rs"
output = "demo"

}
sources {
rust = ["src/**/*.rs"]
c = ["native/*.c"]
}
"#;

        let project = manifest::parse(source).unwrap();
        let first = create(dir.path(), &project).unwrap();
        let second = create(dir.path(), &project).unwrap();

        assert_eq!(first.tasks, second.tasks);
        assert_eq!(first.tasks.len(), 3);
        assert_eq!(first.tasks[0].kind, TaskKind::Validate);
        assert_eq!(first.tasks[1].kind, TaskKind::CompileC);
        assert_eq!(first.tasks[2].kind, TaskKind::BuildRustExecutable);
        assert_eq!(first.tasks[2].input, "src/main.rs");
        assert!(first.tasks[1].output.ends_with(".o"));
        assert!(first.output.ends_with("demo"));
    }

    #[test]
    fn static_library_uses_rust_static_library_task() {
        let dir = tempfile::tempdir().unwrap();

        std::fs::create_dir_all(dir.path().join("src")).unwrap();
        std::fs::write(dir.path().join("src/lib.rs"), "pub fn value() {}").unwrap();

        let source = r#"
project {
name = "RDZA_compiler"
version = "2026"
language = "rust"
edition = "2021"

}
build {
type = "static-library"
entry = "src/lib.rs"
output = "demo"

}
sources {
rust = ["src/lib.rs"]
}
"#;

        let project = manifest::parse(source).unwrap();
        let plan = create(dir.path(), &project).unwrap();

        assert_eq!(
            plan.tasks.last().unwrap().kind,
            TaskKind::BuildRustStaticLibrary
        );
        assert!(plan.output.ends_with("libdemo.a"));
    }

    #[test]
    fn rejects_mixed_rust_c_static_library_for_now() {
        let dir = tempfile::tempdir().unwrap();

        std::fs::create_dir_all(dir.path().join("src")).unwrap();
        std::fs::create_dir_all(dir.path().join("native")).unwrap();

        std::fs::write(dir.path().join("src/lib.rs"), "pub fn value() {}").unwrap();
        std::fs::write(
            dir.path().join("native/value.c"),
            "int value(void) { return 1; }",
        )
        .unwrap();

        let source = r#"
project {
name = "RDZA_compiler"
version = "2026"
language = "rust"

}
build {
type = "static-library"
entry = "src/lib.rs"
output = "demo"

}
sources {
rust = ["src/lib.rs"]
c = ["native/*.c"]
}
"#;

        let project = manifest::parse(source).unwrap();
        assert!(create(dir.path(), &project).is_err());
    }

    #[test]
    fn creates_c_static_library_task_after_compilation_tasks() {
        let dir = tempfile::tempdir().unwrap();

        std::fs::create_dir_all(dir.path().join("native")).unwrap();
        std::fs::write(
            dir.path().join("native/lib.c"),
            "int value(void) { return 42; }",
        )
        .unwrap();

        let source = r#"
project {
name = "c-demo"
version = "2026"
language = "c"

}
build {
type = "static-library"
entry = "native/lib.c"
output = "demo"

}
sources {
c = ["native/*.c"]
}
"#;

        let project = manifest::parse(source).unwrap();
        let plan = create(dir.path(), &project).unwrap();

        assert_eq!(plan.tasks.len(), 3);
        assert_eq!(plan.tasks[0].kind, TaskKind::Validate);
        assert_eq!(plan.tasks[1].kind, TaskKind::CompileC);
        assert_eq!(plan.tasks[2].kind, TaskKind::BuildCStaticLibrary);
        assert!(plan.output.ends_with("libdemo.a"));
    }
    #[test]
    fn creates_rust_proc_macro_host_task() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("src")).unwrap();
        std::fs::write(
            dir.path().join("src/lib.rs"),
            "extern crate proc_macro; use proc_macro::TokenStream; #[proc_macro] pub fn demo(_: TokenStream) -> TokenStream { \"()\".parse().unwrap() }",
        ).unwrap();
        let source = r#"
project {
name = "demo-macro"
version = "2026"
language = "rust"
edition = "2021"
}
build {
type = "proc-macro"
entry = "src/lib.rs"
output = "demo_macro"
}
sources {
rust = ["src/lib.rs"]
}
"#;
        let project = manifest::parse(source).unwrap();
        let plan = create(dir.path(), &project).unwrap();
        assert_eq!(plan.tasks.last().unwrap().kind, TaskKind::BuildRustProcMacro);
        assert!(plan.output.ends_with(std::env::consts::DLL_SUFFIX));
    }



    #[test]
    fn planner_includes_resolved_local_dependency_graph() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/main.rs"), "fn main() {}").unwrap();
        std::fs::create_dir_all(root.join("libs/math/src")).unwrap();
        std::fs::write(root.join("libs/math/src/lib.rs"), "pub fn value() {}").unwrap();

        std::fs::write(
            root.join("Project.rdza"),
            r#"
project {
    name = "root-app"
    version = "2026"
    language = "rust"
}
build {
    type = "executable"
    entry = "src/main.rs"
    output = "root_app"
}
sources {
    rust = ["src/**/*.rs"]
}
dependencies {
    local = ["libs/math"]
}
"#,
        )
        .unwrap();
        std::fs::write(
            root.join("libs/math/Project.rdza"),
            r#"
project {
    name = "math"
    version = "2026"
    language = "rust"
}
build {
    type = "library"
    entry = "src/lib.rs"
    output = "math"
}
sources {
    rust = ["src/**/*.rs"]
}
"#,
        )
        .unwrap();

        let project = manifest::parse_file(&root.join("Project.rdza")).unwrap();
        let plan = create(root, &project).unwrap();
        let graph = plan.local_dependencies.as_ref().unwrap();
        assert_eq!(graph.packages.len(), 1);
        assert_eq!(graph.packages[0].name, "math");
    }



    #[test]
    fn planner_resolves_three_level_dependency_chain_in_build_order() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for package in ["src", "libs/math/src", "libs/math/core/src"] {
            std::fs::create_dir_all(root.join(package)).unwrap();
        }
        std::fs::write(root.join("src/main.rs"), "fn main() {}").unwrap();
        std::fs::write(root.join("libs/math/src/lib.rs"), "pub fn math() {}").unwrap();
        std::fs::write(root.join("libs/math/core/src/lib.rs"), "pub fn core() {}").unwrap();

        let manifest = |name: &str, entry: &str, local: &str| format!(r#"
project {{
    name = "{name}"
    version = "2026"
    language = "rust"
    edition = "2021"
}}
build {{
    type = "{kind}"
    entry = "{entry}"
    output = "{name}"
}}
sources {{
    rust = ["src/**/*.rs"]
}}
{local}
"#, kind = if name == "root-app" { "executable" } else { "library" });

        std::fs::write(root.join("Project.rdza"), manifest(
            "root-app", "src/main.rs",
            r#"dependencies {\n    local = ["libs/math"]\n}"#,
        )).unwrap();
        std::fs::write(root.join("libs/math/Project.rdza"), manifest(
            "math", "src/lib.rs",
            r#"dependencies {\n    local = ["core"]\n}"#,
        )).unwrap();
        std::fs::write(root.join("libs/math/core/Project.rdza"), manifest(
            "core", "src/lib.rs", "",
        )).unwrap();

        let project = manifest::parse_file(&root.join("Project.rdza")).unwrap();
        let plan = create(root, &project).unwrap();
        let graph = plan.local_dependencies.unwrap();

        assert_eq!(graph.packages.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
                   vec!["core", "math"]);
        assert_eq!(graph.packages[1].dependencies, vec![
            root.join("libs/core/Project.rdza").canonicalize().unwrap()
        ]);
        assert_eq!(graph.root_dependencies, vec![
            root.join("libs/math/Project.rdza").canonicalize().unwrap()
        ]);
    }

}
