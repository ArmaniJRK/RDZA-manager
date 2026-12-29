use std::collections::BTreeMap;
use std::path::{Component, Path};

use super::model::*;
use super::syntax::{self, Assignment, Block, Document, Value};
use crate::odrdza::language::LanguageId;

fn find_block<'a>(document: &'a Document, name: &str) -> Result<Option<&'a Block>, String> {
    let mut found = None;

    for block in &document.blocks {
        if block.name == name {
            if found.is_some() {
                return Err(format!(
                    "duplicate RDZA block '{name}' at line {}",
                    block.line
                ));
            }
            found = Some(block);
        }
    }

    Ok(found)
}

fn check_blocks(document: &Document) -> Result<(), String> {
    const ALLOWED: &[&str] = &[
        "project",
        "target",
        "build",
        "sources",
        "dependencies",
        "build-script",
        "build-dependencies",
        "features",
        "profiles",
        "package",
        "application",
        "requirements",
        "artifacts",
    ];

    for block in &document.blocks {
        if !ALLOWED.contains(&block.name.as_str()) {
            return Err(format!(
                "unknown RDZA block '{}' at line {}",
                block.name, block.line
            ));
        }

        if block.name != "profiles" && !block.children.is_empty() {
            return Err(format!(
                "nested blocks are not supported inside '{}' (line {})",
                block.name, block.line
            ));
        }

        if block.name == "profiles" && block.children.is_empty() && !block.assignments.is_empty() {
            return Err(format!(
                "profiles block accepts named child blocks only (line {})",
                block.line
            ));
        }
    }

    Ok(())
}

fn check_keys(block: &Block, allowed: &[&str]) -> Result<(), String> {
    let mut seen = Vec::new();

    for assignment in &block.assignments {
        if !allowed.contains(&assignment.key.as_str()) {
            return Err(format!(
                "unknown property '{}' in block '{}' at line {}",
                assignment.key, block.name, assignment.line
            ));
        }

        if seen.contains(&assignment.key.as_str()) {
            return Err(format!(
                "duplicate property '{}' in block '{}' at line {}",
                assignment.key, block.name, assignment.line
            ));
        }

        seen.push(assignment.key.as_str());
    }

    Ok(())
}

fn value<'a>(block: &'a Block, key: &str) -> Option<&'a Value> {
    block
        .assignments
        .iter()
        .find(|assignment| assignment.key == key)
        .map(|assignment| &assignment.value)
}

fn required_string(block: &Block, key: &str) -> Result<String, String> {
    match value(block, key) {
        Some(Value::String(value)) if !value.trim().is_empty() => Ok(value.clone()),
        Some(Value::String(_)) => Err(format!(
            "property '{}' in block '{}' cannot be empty",
            key, block.name
        )),
        Some(_) => Err(format!(
            "property '{}' in block '{}' must be a non-empty quoted string",
            key, block.name
        )),
        None => Err(format!(
            "missing required property '{}' in block '{}'",
            key, block.name
        )),
    }
}

fn optional_string(block: &Block, key: &str) -> Result<Option<String>, String> {
    match value(block, key) {
        Some(Value::String(value)) if !value.trim().is_empty() => Ok(Some(value.clone())),
        Some(Value::String(_)) => Err(format!(
            "property '{}' in block '{}' cannot be empty",
            key, block.name
        )),
        Some(_) => Err(format!(
            "property '{}' in block '{}' must be a non-empty quoted string",
            key, block.name
        )),
        None => Ok(None),
    }
}

fn string_or_default(block: &Block, key: &str, default: &str) -> Result<String, String> {
    Ok(optional_string(block, key)?.unwrap_or_else(|| default.to_owned()))
}

fn string_list(block: &Block, key: &str) -> Result<Vec<String>, String> {
    let values = match value(block, key) {
        None => return Ok(Vec::new()),
        Some(Value::List(values)) => values
            .iter()
            .map(|value| match value {
                Value::String(value) => Ok(value.clone()),
                _ => Err(format!(
                    "every item in '{}.{}' must be a quoted string",
                    block.name, key
                )),
            })
            .collect::<Result<Vec<_>, _>>()?,
        Some(_) => return Err(format!("property '{}.{}' must be a list", block.name, key)),
    };

    let mut seen = std::collections::BTreeSet::new();
    for item in &values {
        if item.trim().is_empty() {
            return Err(format!("empty item in '{}.{}' is not allowed", block.name, key));
        }
        if !seen.insert(item) {
            return Err(format!("duplicate item '{}' in '{}.{}'", item, block.name, key));
        }
    }

    Ok(values)
}

fn read_package(block: Option<&Block>) -> Result<PackageMetadata, String> {
    let Some(block) = block else {
        return Ok(PackageMetadata::default());
    };
    check_keys(block, &["kind", "description"])?;
    Ok(PackageMetadata {
        kind: string_or_default(block, "kind", "library")?,
        description: string_or_default(block, "description", "")?,
    })
}

fn read_application(block: Option<&Block>) -> Result<Option<ApplicationMetadata>, String> {
    let Some(block) = block else {
        return Ok(None);
    };
    check_keys(block, &["bin", "entrypoint", "runtime"])?;
    Ok(Some(ApplicationMetadata {
        bin: optional_string(block, "bin")?,
        entrypoint: optional_string(block, "entrypoint")?,
        runtime: optional_string(block, "runtime")?,
    }))
}

fn read_requirements(block: Option<&Block>) -> Result<SystemRequirements, String> {
    let Some(block) = block else {
        return Ok(SystemRequirements::default());
    };
    check_keys(block, &["tools", "libraries", "runtimes"])?;
    Ok(SystemRequirements {
        tools: string_list(block, "tools")?,
        libraries: string_list(block, "libraries")?,
        runtimes: string_list(block, "runtimes")?,
    })
}

fn read_project(block: &Block) -> Result<ProjectInfo, String> {
    check_keys(
        block,
        &["name", "version", "language", "edition", "minimum_compiler"],
    )?;

    Ok(ProjectInfo {
        name: required_string(block, "name")?,
        version: required_string(block, "version")?,
        language: required_string(block, "language")?,
        edition: optional_string(block, "edition")?,
        minimum_compiler: optional_string(block, "minimum_compiler")?,
    })
}

fn read_target(block: Option<&Block>) -> Result<TargetConfig, String> {
    let Some(block) = block else {
        return Ok(TargetConfig::default());
    };

    check_keys(block, &["architecture", "system", "triple"])?;

    Ok(TargetConfig {
        architecture: optional_string(block, "architecture")?,
        system: optional_string(block, "system")?,
        triple: optional_string(block, "triple")?,
    })
}

fn read_build(block: &Block) -> Result<BuildConfig, String> {
    check_keys(block, &["type", "mode", "entry", "output", "optimization"])?;

    Ok(BuildConfig {
        kind: required_string(block, "type")?,
        mode: string_or_default(block, "mode", "native")?,
        entry: required_string(block, "entry")?,
        output: required_string(block, "output")?,
        optimization: string_or_default(block, "optimization", "")?,
    })
}

fn read_sources(block: Option<&Block>) -> Result<Sources, String> {
    let Some(block) = block else {
        return Ok(Sources::default());
    };

    check_keys(block, &["rust", "c", "python", "node", "kotlin", "headers"])?;

    Ok(Sources {
        rust: string_list(block, "rust")?,
        c: string_list(block, "c")?,
        python: string_list(block, "python")?,
        node: string_list(block, "node")?,
        kotlin: string_list(block, "kotlin")?,
        headers: string_list(block, "headers")?,
    })
}

fn read_dependencies(block: Option<&Block>) -> Result<Dependencies, String> {
    let Some(block) = block else {
        return Ok(Dependencies::default());
    };

    check_keys(block, &["registry", "local", "system"])?;

    Ok(Dependencies {
        registry: string_list(block, "registry")?,
        local: string_list(block, "local")?,
        system: string_list(block, "system")?,
    })
}

fn read_build_script(block: Option<&Block>) -> Result<Option<BuildScriptConfig>, String> {
    let Some(block) = block else { return Ok(None); };
    check_keys(block, &["entry"])?;
    Ok(Some(BuildScriptConfig { entry: required_string(block, "entry")? }))
}

fn read_build_dependencies(block: Option<&Block>) -> Result<BuildDependencies, String> {
    let Some(block) = block else { return Ok(BuildDependencies::default()); };
    check_keys(block, &["registry", "local"])?;
    Ok(BuildDependencies {
        registry: string_list(block, "registry")?,
        local: string_list(block, "local")?,
    })
}

fn read_features(block: Option<&Block>) -> Result<Features, String> {
    let Some(block) = block else {
        return Ok(Features::default());
    };

    check_keys(block, &["default"])?;

    Ok(Features {
        default: string_list(block, "default")?,
    })
}

fn read_artifacts(block: Option<&Block>) -> Result<Artifacts, String> {
    let Some(block) = block else {
        return Ok(Artifacts::default());
    };

    check_keys(block, &["directory"])?;

    Ok(Artifacts {
        directory: string_or_default(block, "directory", "")?,
    })
}

fn read_profiles(block: Option<&Block>) -> Result<BTreeMap<String, Profile>, String> {
    let Some(block) = block else {
        return Ok(BTreeMap::new());
    };

    if !block.assignments.is_empty() {
        return Err("profiles block accepts named child blocks only".into());
    }

    let mut profiles = BTreeMap::new();

    for profile_block in &block.children {
        if !valid_name(&profile_block.name) {
            return Err(format!("invalid profile name {}", profile_block.name));
        }

        if profiles.contains_key(&profile_block.name) {
            return Err(format!("duplicate profile {}", profile_block.name));
        }

        if !profile_block.children.is_empty() {
            return Err(format!(
                "nested blocks are not supported inside profile {}",
                profile_block.name
            ));
        }

        check_keys(profile_block, &["optimization", "debug_symbols"])?;

        let optimization = required_string(profile_block, "optimization")?;
        if !matches!(
            optimization.as_str(),
            "0" | "1" | "2" | "3" | "s" | "z" | "debug" | "release"
        ) {
            return Err(format!(
                "unsupported optimization level in profile {}",
                profile_block.name
            ));
        }

        let debug_symbols = match value(profile_block, "debug_symbols") {
            Some(Value::Bool(value)) => *value,
            Some(_) => {
                return Err(format!(
                    "debug_symbols in profile {} must be a boolean",
                    profile_block.name
                ))
            }
            None => {
                return Err(format!(
                    "missing debug_symbols in profile {}",
                    profile_block.name
                ))
            }
        };

        profiles.insert(
            profile_block.name.clone(),
            Profile {
                optimization,
                debug_symbols,
            },
        );
    }

    Ok(profiles)
}
fn from_document(document: Document) -> Result<Project, String> {
    check_blocks(&document)?;

    let project_block =
        find_block(&document, "project")?.ok_or("missing required RDZA block 'project'")?;
    let build_block =
        find_block(&document, "build")?.ok_or("missing required RDZA block 'build'")?;

    let project = Project {
        project: read_project(project_block)?,
        target: read_target(find_block(&document, "target")?)?,
        build: read_build(build_block)?,
        sources: read_sources(find_block(&document, "sources")?)?,
        dependencies: read_dependencies(find_block(&document, "dependencies")?)?,
        build_script: read_build_script(find_block(&document, "build-script")?)?,
        build_dependencies: read_build_dependencies(find_block(&document, "build-dependencies")?)?,
        features: read_features(find_block(&document, "features")?)?,
        profiles: read_profiles(find_block(&document, "profiles")?)?,
        artifacts: read_artifacts(find_block(&document, "artifacts")?)?,
        package: read_package(find_block(&document, "package")?)?,
        application: read_application(find_block(&document, "application")?)?,
        requirements: read_requirements(find_block(&document, "requirements")?)?,
    };

    validate(&project)?;
    Ok(project)
}

pub fn parse(source: &str) -> Result<Project, String> {
    let document =
        syntax::parse(source).map_err(|error| format!("invalid RDZA manifest: {error}"))?;

    from_document(document)
}

pub fn parse_file(path: &Path) -> Result<Project, String> {
    let source = std::fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;

    parse(&source)
}

fn valid_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

fn safe_relative_path(value: &str) -> bool {
    let path = Path::new(value);

    !value.trim().is_empty()
        && !path.is_absolute()
        && path
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
}

pub fn validate(project: &Project) -> Result<(), String> {
    if !valid_name(&project.project.name) {
        return Err("invalid project name".into());
    }

    if project.project.version.trim().is_empty() {
        return Err("project version cannot be empty".into());
    }

    if LanguageId::from_name(&project.project.language).is_none() {
        return Err(format!(
            "unsupported project language '{}'",
            project.project.language
        ));
    }

    if !matches!(
        project.build.kind.as_str(),
        "executable" | "library" | "static-library" | "proc-macro"
    ) {
        return Err(format!("unsupported build type '{}'", project.build.kind));
    }

    let language = LanguageId::from_name(&project.project.language)
        .ok_or_else(|| format!("unsupported project language '{}'", project.project.language))?;
    let compatible = match language {
        LanguageId::Rust => true,
        LanguageId::C => matches!(project.build.kind.as_str(), "executable" | "static-library"),
        LanguageId::Python | LanguageId::NodeJs | LanguageId::Kotlin => {
            project.build.kind == "executable"
        }
    };
    if !compatible {
        return Err(format!(
            "build type '{}' is not supported for language '{}'",
            project.build.kind,
            language.as_str()
        ));
    }

    if !matches!(project.build.mode.as_str(), "native" | "rust-translation") {
        return Err(format!("unsupported build mode: {}", project.build.mode));
    }

    if !safe_relative_path(&project.build.entry) {
        return Err("build entry must be a safe relative path".into());
    }
    if let Some(script) = &project.build_script {
        if language != LanguageId::Rust {
            return Err("build scripts are currently supported only for Rust projects".into());
        }
        if !safe_relative_path(&script.entry) {
            return Err("build script entry must be a safe relative path".into());
        }
    }
    for dependency in &project.build_dependencies.local {
        if !safe_relative_path(dependency) {
            return Err(format!("unsafe local build dependency path: {dependency}"));
        }
    }
    for dependency in &project.build_dependencies.registry {
        let Some((name, requirement)) = dependency.split_once("@") else {
            return Err(format!("invalid registry build dependency: {dependency}"));
        };
        if !valid_name(name) || requirement.trim().is_empty() {
            return Err(format!("invalid registry build dependency: {dependency}"));
        }
        crate::dependencies::parse_requirement(requirement)
            .map_err(|error| format!("invalid build dependency version requirement for {name}: {error}"))?;
    }

    if !valid_name(&project.build.output) {
        return Err("invalid build output name".into());
    }

    if !project.build.optimization.is_empty()
        && !matches!(
            project.build.optimization.as_str(),
            "0" | "1" | "2" | "3" | "s" | "z" | "debug" | "release"
        )
    {
        return Err("unsupported optimization level".into());
    }

    for pattern in project
        .sources
        .rust
        .iter()
        .chain(project.sources.c.iter())
        .chain(project.sources.python.iter())
        .chain(project.sources.node.iter())
        .chain(project.sources.kotlin.iter())
        .chain(project.sources.headers.iter())
    {
        if !safe_relative_path(pattern) {
            return Err(format!("unsafe source path or pattern: {pattern}"));
        }
    }

    for dependency in &project.dependencies.registry {
        let Some((name, requirement)) = dependency.split_once("@") else {
            return Err(format!("invalid registry dependency: {dependency}"));
        };
        if !valid_name(name) || requirement.trim().is_empty() {
            return Err(format!("invalid registry dependency: {dependency}"));
        }
        crate::dependencies::parse_requirement(requirement)
            .map_err(|error| format!("invalid version requirement for {name}: {error}"))?;
    }

    for dependency in &project.dependencies.local {
        if !safe_relative_path(dependency) {
            return Err(format!("unsafe local dependency path: {dependency}"));
        }
    }

    for dependency in &project.dependencies.system {
        if !valid_name(dependency) {
            return Err(format!("invalid system dependency name: {dependency}"));
        }
    }

    for feature in &project.features.default {
        if !valid_name(feature) {
            return Err(format!("invalid default feature name: {feature}"));
        }
    }

    for (field, values) in [
        ("required tool", &project.requirements.tools),
        ("required library", &project.requirements.libraries),
        ("required runtime", &project.requirements.runtimes),
    ] {
        if values.iter().any(|value| value.trim().is_empty()) {
            return Err(format!("{field} name cannot be empty"));
        }
    }

    for (field, value) in [
        ("target architecture", project.target.architecture.as_deref()),
        ("target system", project.target.system.as_deref()),
        ("target triple", project.target.triple.as_deref()),
    ] {
        if value.is_some_and(|value| value.trim().is_empty()) {
            return Err(format!("{field} cannot be empty"));
        }
    }

    if let Some(triple) = &project.target.triple {
        if triple.contains('/') || triple.contains('\\') {
            return Err("invalid target triple".into());
        }
    }

    if !project.artifacts.directory.is_empty()
        && !safe_relative_path(&project.artifacts.directory)
    {
        return Err("artifact directory must be a safe relative path".into());
    }

    if let Some(application) = &project.application {
        if application.bin.as_deref().is_some_and(|name| !valid_name(name)) {
            return Err("invalid application binary name".into());
        }
        if application
            .entrypoint
            .as_deref()
            .is_some_and(|entry| !safe_relative_path(entry))
        {
            return Err("application entrypoint must be a safe relative path".into());
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &str = r#"
project {
    name = "cola"
    version = "2026"
    language = "rust"
    edition = "2021"
}

build {
    type = "executable"
    entry = "src/main.rs"
    output = "cola"
    optimization = "release"
}

sources {
    rust = ["src/**/*.rs"]
    c = ["native/**/*.c"]
    headers = ["native/**/*.h"]
}
"#;

    #[test]
    fn parses_valid_manifest() {
        let project = parse(VALID).unwrap();
        assert_eq!(project.project.name, "cola");
        assert_eq!(project.project.version, "2026");
        assert_eq!(project.build.output, "cola");
        assert_eq!(project.sources.rust.len(), 1);
    }

    #[test]
    fn parses_sources_for_all_registered_languages() {
        let source = VALID.replace(
            "headers = [",
            "python = [\"python/**/*.py\"]\nnode = [\"js/**/*.js\"]\nkotlin = [\"kotlin/**/*.kt\"]\nheaders = [",
        );

        let project = parse(&source).unwrap();
        assert_eq!(project.sources.python.len(), 1);
        assert_eq!(project.sources.node.len(), 1);
        assert_eq!(project.sources.kotlin.len(), 1);
    }

    #[test]
    fn accepts_all_registered_project_languages() {
        for language in ["c", "rust", "python", "node", "kotlin"] {
            let source =
                VALID.replace("language = \"rust\"", &format!("language = \"{language}\""));

            assert!(
                parse(&source).is_ok(),
                "language should be accepted: {language}"
            );
        }
    }

    #[test]
    fn defaults_build_mode_to_native() {
        let project = parse(VALID).unwrap();
        assert_eq!(project.build.mode, "native");
    }

    #[test]
    fn accepts_rust_translation_mode() {
        let source = VALID.replace(
            "type = \"executable\"",
            "type = \"executable\"\n    mode = \"rust-translation\"",
        );

        let project = parse(&source).unwrap();
        assert_eq!(project.build.mode, "rust-translation");
    }

    #[test]
    fn rejects_unknown_build_mode() {
        let source = VALID.replace(
            "type = \"executable\"",
            "type = \"executable\"\n    mode = \"unknown\"",
        );

        assert!(parse(&source).is_err());
    }

    #[test]
    fn rejects_unknown_project_language() {
        let source = VALID.replace("language = \"rust\"", "language = \"unknown\"");

        assert!(parse(&source).is_err());
    }

    #[test]
    fn rejects_invalid_build_type() {
        let source = VALID.replace("type = \"executable\"", "type = \"unknown\"");

        assert!(parse(&source).is_err());
    }

    #[test]
    fn rejects_parent_directory_entry() {
        let source = VALID.replace("src/main.rs", "../outside.rs");
        assert!(parse(&source).is_err());
    }

    #[test]
    fn rejects_empty_project_name() {
        let source = VALID.replace("name = \"cola\"", "name = \"\"");

        assert!(parse(&source).is_err());
    }

    #[test]
    fn rejects_invalid_output_name() {
        let source = VALID.replace("output = \"cola\"", "output = \"../cola\"");

        assert!(parse(&source).is_err());
    }

    #[test]
    fn rejects_duplicate_properties() {
        let source = VALID.replace(
            "version = \"2026\"",
            "version = \"2026\"\n    version = \"2027\"",
        );

        assert!(parse(&source).is_err());
    }

    #[test]
    fn rejects_unknown_properties() {
        let source = VALID.replace(
            "version = \"2026\"",
            "version = \"2026\"\n    unknown = \"value\"",
        );

        assert!(parse(&source).is_err());
    }

    #[test]
    fn rejects_duplicate_blocks() {
        let source = format!("{VALID}\nproject {{\n    name = \"other\"\n}}\n");
        assert!(parse(&source).is_err());
    }
    #[test]
    fn accepts_valid_registry_dependency() {
        let source = VALID.replace(
            "build {",
            "dependencies {\n    registry = [\"serde@^1.0\"]\n}\nbuild {",
        );
        assert!(parse(&source).is_ok());
    }

    #[test]
    fn rejects_invalid_registry_version() {
        let source = VALID.replace(
            "build {",
            "dependencies {\n    registry = [\"serde@invalid\"]\n}\nbuild {",
        );
        assert!(parse(&source).is_err());
    }

    #[test]
    fn rejects_registry_dependency_without_version() {
        let source = VALID.replace(
            "build {",
            "dependencies {\n    registry = [\"serde\"]\n}\nbuild {",
        );
        assert!(parse(&source).is_err());
    }

    #[test]
    fn rejects_unsafe_local_dependency() {
        let source = VALID.replace(
            "build {",
            "dependencies {\n    local = [\"../outside\"]\n}\nbuild {",
        );
        assert!(parse(&source).is_err());
    }

    #[test]
    fn rejects_invalid_system_dependency_name() {
        let source = VALID.replace(
            "build {",
            "dependencies {\n    system = [\"openssl/lib\"]\n}\nbuild {",
        );
        assert!(parse(&source).is_err());
    }
    #[test]
    fn rejects_nested_blocks_outside_profiles() {
        let source = VALID.replace(
            "build {",
            "build {\n    unexpected {\n        value = \"x\"\n    }",
        );
        assert!(parse(&source).is_err());
    }

    #[test]
    fn rejects_duplicate_source_entries() {
        let source = VALID.replace(
            "rust = [\"src/**/*.rs\"]",
            "rust = [\"src/**/*.rs\", \"src/**/*.rs\"]",
        );
        assert!(parse(&source).is_err());
    }

    #[test]
    fn rejects_empty_source_entries() {
        let source = VALID.replace(
            "rust = [\"src/**/*.rs\"]",
            "rust = [\"\"]",
        );
        assert!(parse(&source).is_err());
    }


    #[test]
    fn rejects_empty_required_build_property() {
        let source = VALID.replace("entry = \"src/main.rs\"", "entry = \"\"");
        assert!(parse(&source).is_err());
    }

    #[test]
    fn rejects_empty_optional_target_property() {
        let source = VALID.replace(
            "build {",
            "target {\n    architecture = \"\"\n}\nbuild {",
        );
        assert!(parse(&source).is_err());
    }

    #[test]
    fn rejects_unsafe_artifact_directory() {
        let source = VALID.replace(
            "build {",
            "artifacts {\n    directory = \"../outside\"\n}\nbuild {",
        );
        assert!(parse(&source).is_err());
    }

    #[test]
    fn rejects_unsafe_application_entrypoint() {
        let source = VALID.replace(
            "build {",
            "application {\n    entrypoint = \"../outside\"\n}\nbuild {",
        );
        assert!(parse(&source).is_err());
    }


    #[test]
    fn rejects_wrong_scalar_types_in_manifest_sections() {
        let cases = [
            VALID.replace("version = \"2026\"", "version = 2026"),
            VALID.replace("optimization = \"release\"", "optimization = true"),
            VALID.replace("rust = [\"src/**/*.rs\"]", "rust = \"src/**/*.rs\""),
        ];
        for source in cases {
            assert!(parse(&source).is_err());
        }
    }

    #[test]
    fn rejects_build_kind_incompatible_with_language() {
        let source = VALID
            .replace("language = \"rust\"", "language = \"python\"")
            .replace("type = \"executable\"", "type = \"static-library\"");
        assert!(parse(&source).is_err());
    }

    #[test]
    fn rejects_invalid_default_feature_name() {
        let source = VALID.replace(
            "build {",
            "features {\n    default = [\"bad/feature\"]\n}\nbuild {",
        );
        assert!(parse(&source).is_err());
    }

    #[test]
    fn rejects_non_boolean_profile_debug_symbols() {
        let source = VALID.replace(
            "build {",
            "profiles {\n    release {\n        optimization = \"3\"\n        debug_symbols = \"yes\"\n    }\n}\nbuild {",
        );
        assert!(parse(&source).is_err());
    }

}
