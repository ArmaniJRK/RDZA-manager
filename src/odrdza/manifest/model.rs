use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct Project {
    pub project: ProjectInfo,
    pub target: TargetConfig,
    pub build: BuildConfig,
    pub build_script: Option<BuildScriptConfig>,
    pub build_dependencies: BuildDependencies,
    pub sources: Sources,
    pub dependencies: Dependencies,
    pub features: Features,
    pub profiles: BTreeMap<String, Profile>,
    pub artifacts: Artifacts,
    pub package: PackageMetadata,
    pub application: Option<ApplicationMetadata>,
    pub requirements: SystemRequirements,
}

#[derive(Debug, Clone)]
pub struct ProjectInfo {
    pub name: String,
    pub version: String,
    pub language: String,
    pub edition: Option<String>,
    pub minimum_compiler: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct TargetConfig {
    pub architecture: Option<String>,
    pub system: Option<String>,
    pub triple: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct BuildScriptConfig {
    pub entry: String,
}

#[derive(Debug, Clone, Default)]
pub struct BuildDependencies {
    pub registry: Vec<String>,
    pub local: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct BuildConfig {
    pub kind: String,
    pub mode: String,
    pub entry: String,
    pub output: String,
    pub optimization: String,
}

#[derive(Debug, Clone, Default)]
pub struct Sources {
    pub rust: Vec<String>,
    pub c: Vec<String>,
    pub python: Vec<String>,
    pub node: Vec<String>,
    pub kotlin: Vec<String>,
    pub headers: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Dependencies {
    pub registry: Vec<String>,
    pub local: Vec<String>,
    pub system: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Features {
    pub default: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Profile {
    pub optimization: String,
    pub debug_symbols: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Artifacts {
    pub directory: String,
}

#[derive(Debug, Clone, Default)]
pub struct PackageMetadata {
    pub kind: String,
    pub description: String,
}

#[derive(Debug, Clone, Default)]
pub struct ApplicationMetadata {
    pub bin: Option<String>,
    pub entrypoint: Option<String>,
    pub runtime: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct SystemRequirements {
    pub tools: Vec<String>,
    pub libraries: Vec<String>,
    pub runtimes: Vec<String>,
}
