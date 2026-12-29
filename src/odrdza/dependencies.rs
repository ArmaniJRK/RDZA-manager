use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

use super::manifest::{self, Project};

#[derive(Debug, Clone)]
pub struct ResolvedLocalGraph {
    pub root_dependencies: Vec<PathBuf>,
    pub packages: Vec<ResolvedLocalDependency>,
}

#[derive(Debug, Clone)]
pub struct ResolvedLocalDependency {
    pub project: Project,
    pub name: String,
    pub version: String,
    pub root: PathBuf,
    pub manifest: PathBuf,
    pub dependencies: Vec<PathBuf>,
}

pub fn resolve_local(
    root: &Path,
    main_manifest: &Path,
    project: &Project,
) -> Result<ResolvedLocalGraph, String> {
    let root = root
        .canonicalize()
        .map_err(|e| format!("cannot resolve project root: {e}"))?;

    let mut resolved = Vec::new();
    let mut visited = HashSet::new();
    let main_manifest = manifest_identity(main_manifest)?;
    let mut visiting = HashSet::new();
    visiting.insert(main_manifest);

    let root_dependencies = resolve_recursive(
        &root,
        project,
        &root,
        &mut visiting,
        &mut visited,
        &mut resolved,
    )?;

    Ok(ResolvedLocalGraph {
        root_dependencies,
        packages: resolved,
    })
}
fn resolve_recursive(
    project_root: &Path,
    project: &Project,
    current_root: &Path,
    visiting: &mut HashSet<PathBuf>,
    visited: &mut HashSet<PathBuf>,
    resolved: &mut Vec<ResolvedLocalDependency>,
) -> Result<Vec<PathBuf>, String> {
    let mut direct_dependencies = Vec::new();
    for dependency in &project.dependencies.local {
        let relative = Path::new(dependency);

        if relative.is_absolute() {
            return Err(format!("absolute dependency path: {dependency}"));
        }

        let candidate = current_root.join(relative);
        let canonical = candidate
            .canonicalize()
            .map_err(|e| format!("cannot resolve dependency {dependency}: {e}"))?;

        if !canonical.starts_with(project_root) {
            return Err(format!(
                "local dependency escapes project root: {dependency}"
            ));
        }

        let manifest_path = if canonical.is_file() {
            validate_manifest_extension(&canonical)?;
            canonical.clone()
        } else if canonical.is_dir() {
            find_manifest(&canonical)?
        } else {
            return Err(format!(
                "local dependency is not a file or directory: {dependency}"
            ));
        };

        direct_dependencies.push(manifest_path.clone());

        if visiting.contains(&manifest_path) {
            return Err(format!(
                "local dependency cycle detected: {}",
                manifest_path.display()
            ));
        }

        if visited.contains(&manifest_path) {
            continue;
        }

        visiting.insert(manifest_path.clone());

        let package = manifest::parse_file(&manifest_path)?;
        let package_root = manifest_path
            .parent()
            .ok_or("dependency manifest has no parent directory")?
            .to_path_buf();

        let package_dependencies = resolve_recursive(
            project_root,
            &package,
            &package_root,
            visiting,
            visited,
            resolved,
        )?;
        resolved.push(ResolvedLocalDependency {
            project: package.clone(),
            name: package.project.name.clone(),
            version: package.project.version.clone(),
            root: package_root.clone(),
            manifest: manifest_path.clone(),
            dependencies: package_dependencies,
        });

        visiting.remove(&manifest_path);
        visited.insert(manifest_path);
    }

    Ok(direct_dependencies)
}

fn validate_manifest_extension(path: &Path) -> Result<(), String> {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("rdza" | "rdz" | "rsni") => Ok(()),
        _ => Err(format!(
            "unsupported dependency manifest extension: {}",
            path.display()
        )),
    }
}

fn find_manifest(directory: &Path) -> Result<PathBuf, String> {
    let mut manifests = Vec::new();

    for entry in
        fs::read_dir(directory).map_err(|e| format!("cannot read dependency directory: {e}"))?
    {
        let entry = entry.map_err(|e| format!("cannot read directory entry: {e}"))?;
        let path = entry.path();

        if entry
            .file_type()
            .map(|kind| kind.is_file())
            .unwrap_or(false)
            && validate_manifest_extension(&path).is_ok()
        {
            manifests.push(path);
        }
    }

    manifests.sort();

    match manifests.len() {
        0 => Err(format!("no RDZA manifest found in {}", directory.display())),
        1 => Ok(manifests.remove(0)),
        _ => Err(format!(
            "multiple RDZA manifests found in {}",
            directory.display()
        )),
    }
}

fn manifest_identity(path: &Path) -> Result<PathBuf, String> {
    path.canonicalize()
        .map_err(|e| format!("cannot resolve manifest identity: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    const VALID: &str = r#"
project {
    name = "test-package"
    version = "2026"
    language = "rust"
}
build {
    type = "executable"
    entry = "src/main.rs"
    output = "test-package"
}
"#;

    fn test_root() -> PathBuf {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("odrdza-resolver-{}-{id}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn write_manifest(path: &Path, dependencies: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let source = format!("{VALID}\ndependencies {{\n    local = [{dependencies}]\n}}\n");
        fs::write(path, source).unwrap();
    }

    #[test]
    fn resolves_dependency_directory() {
        let root = test_root();
        write_manifest(&root.join("OdRdza.rdza"), r#""libs/pkg""#);
        write_manifest(&root.join("libs/pkg/Pakiet.rdza"), "");

        let project = manifest::parse_file(&root.join("OdRdza.rdza")).unwrap();
        let result = resolve_local(&root, &root.join("OdRdza.rdza"), &project).unwrap();

        assert_eq!(result.packages.len(), 1);
        assert_eq!(result.packages[0].name, "test-package");

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn resolves_direct_manifest_path() {
        let root = test_root();
        write_manifest(&root.join("OdRdza.rdza"), r#""libs/pkg/Pakiet.rdza""#);
        write_manifest(&root.join("libs/pkg/Pakiet.rdza"), "");

        let project = manifest::parse_file(&root.join("OdRdza.rdza")).unwrap();
        let result = resolve_local(&root, &root.join("OdRdza.rdza"), &project).unwrap();

        assert_eq!(result.packages.len(), 1);
        assert!(result.packages[0].manifest.ends_with("Pakiet.rdza"));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_directory_without_manifest() {
        let root = test_root();
        write_manifest(&root.join("OdRdza.rdza"), r#""libs/pkg""#);
        fs::create_dir_all(root.join("libs/pkg")).unwrap();

        let project = manifest::parse_file(&root.join("OdRdza.rdza")).unwrap();
        assert!(resolve_local(&root, &root.join("OdRdza.rdza"), &project).is_err());

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn detects_local_dependency_cycle() {
        use std::os::unix::fs::symlink;

        let root = test_root();
        write_manifest(&root.join("OdRdza.rdza"), r#""libs/pkg""#);
        write_manifest(&root.join("libs/pkg/Pakiet.rdza"), r#""back""#);
        symlink(&root, root.join("libs/pkg/back")).unwrap();

        let project = manifest::parse_file(&root.join("OdRdza.rdza")).unwrap();
        let error = resolve_local(&root, &root.join("OdRdza.rdza"), &project).unwrap_err();
        assert!(error.contains("cycle"), "unexpected error: {error}");

        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlink_outside_project_root() {
        use std::os::unix::fs::symlink;

        let root = test_root();
        let outside = test_root();

        write_manifest(&root.join("OdRdza.rdza"), r#""libs/external""#);
        fs::create_dir_all(root.join("libs")).unwrap();
        write_manifest(&outside.join("Pakiet.rdza"), "");

        symlink(&outside, root.join("libs/external")).unwrap();

        let project = manifest::parse_file(&root.join("OdRdza.rdza")).unwrap();
        let error = resolve_local(&root, &root.join("OdRdza.rdza"), &project).unwrap_err();

        assert!(error.contains("escapes project root"));

        fs::remove_dir_all(root).unwrap();
        fs::remove_dir_all(outside).unwrap();
    }
    #[test]
    fn preserves_shared_dependency_edges() {
        let root = test_root();

        write_manifest(&root.join("OdRdza.rdza"), r#""libs/a", "libs/b""#);
        write_manifest(&root.join("libs/a/Pakiet.rdza"), r#""common""#);
        write_manifest(&root.join("libs/b/Pakiet.rdza"), r#""shared""#);
        write_manifest(&root.join("libs/a/common/Pakiet.rdza"), "");

        std::os::unix::fs::symlink("../a/common", root.join("libs/b/shared")).unwrap();

        let project = manifest::parse_file(&root.join("OdRdza.rdza")).unwrap();
        let result = resolve_local(&root, &root.join("OdRdza.rdza"), &project).unwrap();

        let common = root
            .join("libs/a/common/Pakiet.rdza")
            .canonicalize()
            .unwrap();

        let package_a = result
            .packages
            .iter()
            .find(|item| item.manifest.ends_with("libs/a/Pakiet.rdza"))
            .unwrap();
        let package_b = result
            .packages
            .iter()
            .find(|item| item.manifest.ends_with("libs/b/Pakiet.rdza"))
            .unwrap();

        assert_eq!(package_a.dependencies, vec![common.clone()]);
        assert_eq!(package_b.dependencies, vec![common]);
        assert_eq!(result.packages.len(), 3);

        fs::remove_dir_all(root).unwrap();
    }
}
