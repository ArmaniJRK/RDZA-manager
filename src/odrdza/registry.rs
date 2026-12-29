use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

use crate::{dependencies::{self, archive}, RegistryIndex, RegistryPackage};

use super::manifest::{self, Project};

#[derive(Debug, Clone)]
pub struct ResolvedRegistryGraph {
    pub root_dependencies: Vec<PathBuf>,
    /// Packages are stored in dependency-first build order.
    pub packages: Vec<ResolvedRegistryDependency>,
}

#[derive(Debug, Clone)]
pub struct ResolvedRegistryDependency {
    pub project: Project,
    pub name: String,
    pub version: String,
    pub root: PathBuf,
    pub manifest: PathBuf,
    pub dependencies: Vec<PathBuf>,
}

pub fn resolve_registry(root: &Path, project: &Project) -> Result<ResolvedRegistryGraph, String> {
    if project.dependencies.registry.is_empty() {
        return Ok(ResolvedRegistryGraph { root_dependencies: Vec::new(), packages: Vec::new() });
    }

    let index = crate::fetch_index()?;
    let cache_root = root.join("target/odrdza/registry-source");
    let mut resolver = Resolver {
        index: &index,
        cache_root: &cache_root,
        visiting: HashSet::new(),
        visited: HashMap::new(),
        packages: Vec::new(),
    };
    let root_dependencies = resolver.resolve_specs(&project.dependencies.registry)?;
    Ok(ResolvedRegistryGraph { root_dependencies, packages: resolver.packages })
}

struct Resolver<'a> {
    index: &'a RegistryIndex,
    cache_root: &'a Path,
    visiting: HashSet<String>,
    visited: HashMap<String, PathBuf>,
    packages: Vec<ResolvedRegistryDependency>,
}

impl Resolver<'_> {
    fn resolve_specs(&mut self, specs: &[String]) -> Result<Vec<PathBuf>, String> {
        let mut manifests = Vec::with_capacity(specs.len());
        for spec in specs {
            let (name, requirement) = spec.split_once('@')
                .ok_or_else(|| format!("invalid registry dependency '{spec}'; expected name@version"))?;
            if !dependencies::valid_name(name) {
                return Err(format!("invalid registry package name: {name}"));
            }
            let release = dependencies::choose_version(self.index, name, requirement)?;
            manifests.push(self.resolve_release(&release)?);
        }
        Ok(manifests)
    }

    fn resolve_release(&mut self, release: &RegistryPackage) -> Result<PathBuf, String> {
        if !dependencies::valid_name(&release.name) {
            return Err(format!("invalid registry package name: {}", release.name));
        }
        let version = semver::Version::parse(&release.version)
            .map_err(|e| format!("invalid registry version {}@{}: {e}", release.name, release.version))?;
        let identity = format!("{}@{}", release.name, version);
        if let Some(path) = self.visited.get(&identity) {
            return Ok(path.clone());
        }
        if !self.visiting.insert(identity.clone()) {
            return Err(format!("registry dependency cycle detected at {identity}"));
        }

        let result = (|| {
            if release.sha256.len() != 64 || !release.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(format!("invalid SHA-256 metadata for {identity}"));
            }
            let destination = self.cache_root.join(&release.name).join(version.to_string());
            if !destination.is_dir() {
                let bytes = crate::download(&release.url)?;
                if dependencies::sha256(&bytes) != release.sha256.to_ascii_lowercase() {
                    return Err(format!("SHA-256 verification failed for {identity}"));
                }
                let parent = destination.parent().ok_or("invalid registry cache path")?;
                fs::create_dir_all(parent).map_err(|e| format!("cannot create registry cache: {e}"))?;
                let staging = parent.join(format!(".{}-{}-{}", release.name, version, std::process::id()));
                if staging.exists() { fs::remove_dir_all(&staging).map_err(|e| e.to_string())?; }
                archive::unpack_archive(&bytes, &staging)?;
                if destination.exists() { fs::remove_dir_all(&destination).map_err(|e| e.to_string())?; }
                fs::rename(&staging, &destination).map_err(|e| format!("cannot publish registry source cache: {e}"))?;
            }

            let manifest_path = super::package_manifest_path(&destination)
                .ok_or_else(|| format!("registry package {identity} has no Project.rdza manifest"))?;
            let package = manifest::parse_file(&manifest_path)?;
            if package.project.name != release.name || package.project.version != version.to_string() {
                return Err(format!("registry metadata does not match Project.rdza for {identity}"));
            }
            if package.project.language != "rust" || package.build.kind != "library" {
                return Err(format!("registry dependency {identity} must declare a Rust library"));
            }

            let dependencies = self.resolve_specs(&package.dependencies.registry)?;
            if !package.dependencies.local.is_empty() || !package.dependencies.system.is_empty() {
                return Err(format!("registry dependency {identity} declares unsupported local/system dependencies"));
            }
            let resolved = ResolvedRegistryDependency {
                project: package,
                name: release.name.clone(),
                version: version.to_string(),
                root: destination,
                manifest: manifest_path.clone(),
                dependencies,
            };
            self.packages.push(resolved);
            self.visited.insert(identity, manifest_path.clone());
            Ok(manifest_path)
        })();

        self.visiting.remove(&format!("{}@{}", release.name, version));
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_graph_is_empty_without_registry_dependencies() {
        let project = manifest::parse(r#"
project { name = "root" version = "2026" language = "rust" }
build { type = "executable" entry = "src/main.rs" output = "root" }
sources { rust = ["src/main.rs"] }
"#).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let graph = resolve_registry(dir.path(), &project).unwrap();
        assert!(graph.packages.is_empty());
        assert!(graph.root_dependencies.is_empty());
    }
}
