pub(crate) mod archive;
use semver::{Version, VersionReq};

use crate::{RegistryIndex, RegistryPackage};

use std::io::Read;

const MAX_DOWNLOAD_BYTES: u64 = 512 * 1024 * 1024;

/// Pobiera dane z zachowaniem limitu rozmiaru.
pub(crate) fn download(client: &reqwest::blocking::Client, url: &str) -> Result<Vec<u8>, String> {
    let response = client
        .get(url)
        .send()
        .map_err(|e| format!("download {url}: {e}"))?
        .error_for_status()
        .map_err(|e| format!("HTTP error for {url}: {e}"))?;

    if response
        .content_length()
        .is_some_and(|size| size > MAX_DOWNLOAD_BYTES)
    {
        return Err(format!(
            "download exceeds the {MAX_DOWNLOAD_BYTES}-byte size limit"
        ));
    }

    let mut bytes = Vec::new();
    response
        .take(MAX_DOWNLOAD_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;

    if bytes.len() as u64 > MAX_DOWNLOAD_BYTES {
        return Err(format!(
            "download exceeds the {MAX_DOWNLOAD_BYTES}-byte size limit"
        ));
    }

    Ok(bytes)
}

/// Oblicza sumę SHA-256 w postaci małych liter hex.
pub(crate) fn sha256(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};

    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Sprawdza bezpieczną nazwę pakietu RDZA.
pub(crate) fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Parsuje wymaganie wersji pakietu zgodne z SemVer.
pub(crate) fn parse_requirement(requirement: &str) -> Result<VersionReq, semver::Error> {
    VersionReq::parse(requirement)
}

/// Wybiera najwyższą wersję pakietu spełniającą wymaganie SemVer.
pub(crate) fn choose_version(
    index: &RegistryIndex,
    name: &str,
    requirement: &str,
) -> Result<RegistryPackage, String> {
    let req = parse_requirement(requirement)
        .map_err(|e| format!("invalid version requirement '{requirement}': {e}"))?;

    index
        .packages
        .iter()
        .filter(|package| package.name == name)
        .filter_map(|package| {
            Version::parse(&package.version)
                .ok()
                .filter(|version| req.matches(version))
                .map(|version| (version, package))
        })
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, package)| package.clone())
        .ok_or_else(|| format!("no registry release found for {name} {requirement}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_package_names() {
        assert!(valid_name("rust-tools_2"));
        assert!(valid_name("RDZA2026"));
        assert!(!valid_name(""));
        assert!(!valid_name("../escape"));
        assert!(!valid_name("name.with.dots"));
        assert!(!valid_name(&"a".repeat(65)));
    }

    #[test]
    fn parses_semver_requirements() {
        assert!(parse_requirement("^1.2").is_ok());
        assert!(parse_requirement(">=1.0, <2.0").is_ok());
        assert!(parse_requirement("not-a-version").is_err());
    }

    #[test]
    fn selects_highest_compatible_version() {
        let index = RegistryIndex {
            packages: vec![
                RegistryPackage {
                    name: "demo".into(),
                    version: "1.2.0".into(),
                    url: "https://example.test/1.2".into(),
                    sha256: "a".repeat(64),
                    description: String::new(),
                },
                RegistryPackage {
                    name: "demo".into(),
                    version: "1.9.0".into(),
                    url: "https://example.test/1.9".into(),
                    sha256: "b".repeat(64),
                    description: String::new(),
                },
                RegistryPackage {
                    name: "demo".into(),
                    version: "2.0.0".into(),
                    url: "https://example.test/2.0".into(),
                    sha256: "c".repeat(64),
                    description: String::new(),
                },
            ],
        };

        assert_eq!(
            choose_version(&index, "demo", "^1.2").unwrap().version,
            "1.9.0"
        );
        assert!(choose_version(&index, "demo", "^3").is_err());
    }
}
