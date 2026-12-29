use std::{fs, path::{Path, PathBuf}};

use super::manifest::{self, Project};

#[derive(Debug)]
pub(crate) struct ResolvedRegistryPackage {
    pub(crate) project: Project,
    pub(crate) root: PathBuf,
}

pub(crate) fn resolve_registry(
    root: &Path,
    project: &Project,
) -> Result<Vec<ResolvedRegistryPackage>, String> {
    if project.dependencies.registry.is_empty() {
        return Ok(Vec::new());
    }

    let index = crate::fetch_index()?;
    let cache = root.join("target/odrdza/registry");
    fs::create_dir_all(&cache)
        .map_err(|error| format!("cannot create native registry cache: {error}"))?;

    let mut resolved = Vec::new();
    for spec in &project.dependencies.registry {
        let (name, requirement) = spec.split_once('@')
            .ok_or_else(|| format!("invalid registry dependency: {spec}"))?;
        if !crate::dependencies::valid_name(name) {
            return Err(format!("invalid registry package name: {name}"));
        }

        let release = crate::choose_version(&index, name, requirement)?;
        let bytes = crate::download(&release.url)?;
        let actual = crate::sha256(&bytes);
        if !actual.eq_ignore_ascii_case(&release.sha256) {
            return Err(format!("SHA-256 mismatch for registry package {name}@{}", release.version));
        }

        let package_root = cache.join(format!("{}-{}", name, release.version));
        if package_root.exists() {
            fs::remove_dir_all(&package_root)
                .map_err(|error| format!("cannot refresh cached package {name}: {error}"))?;
        }
        fs::create_dir_all(&package_root)
            .map_err(|error| format!("cannot prepare package cache {name}: {error}"))?;
        if let Err(error) = crate::unpack_archive(&bytes, &package_root) {
            let _ = fs::remove_dir_all(&package_root);
            return Err(format!("cannot unpack registry package {name}: {error}"));
        }

        let manifest = super::package_manifest_path(&package_root)
            .ok_or_else(|| format!("registry package {name} has no native Project.rdza manifest"))?;
        let package = manifest::parse_file(&manifest)?;
        if package.project.name != release.name || package.project.version != release.version {
            let _ = fs::remove_dir_all(&package_root);
            return Err(format!("registry metadata does not match Project.rdza for {name}"));
        }

        resolved.push(ResolvedRegistryPackage { project: package, root: package_root });
    }

    Ok(resolved)
}

#[cfg(test)]
mod tests {
    #[test]
    fn registry_specs_require_name_and_semver_requirement() {
        let (name, req) = "serde@^1.0".split_once('@').unwrap();
        assert_eq!(name, "serde");
        assert!(crate::dependencies::parse_requirement(req).is_ok());
        assert!(crate::dependencies::parse_requirement("not-semver").is_err());
    }
}
