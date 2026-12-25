//! OdRdza manifest format and essential Polish/English strings.
use std::path::{Path, PathBuf};

pub const MANIFEST_FILE: &str = "OdRdza.rdza";

/// Prefer the new .rdza manifest; retain rdza.toml as a compatibility fallback.
pub fn manifest_path(root: &Path) -> PathBuf {
    let modern = root.join(MANIFEST_FILE);
    if modern.is_file() { modern } else { root.join("rdza.toml") }
}

pub fn language() -> &'static str {
    match std::env::var("RDZA_LANG").unwrap_or_else(|_| "en".into()).to_ascii_lowercase().as_str() {
        "pl" => "pl",
        _ => "en",
    }
}

pub fn tr(key: &str, value: &str) -> String {
    let template = match (language(), key) {
        ("pl", "created_manifest") => "Utworzono manifest OdRdza: {}",
        ("en", "created_manifest") => "Created OdRdza manifest: {}",
        ("pl", "installed") => "Zainstalowano pakiet: {}",
        ("en", "installed") => "Installed package: {}",
        ("pl", "removed") => "Usunięto pakiet: {}",
        ("en", "removed") => "Removed package: {}",
        ("pl", "already_installed") => "Pakiet jest już zainstalowany: {}",
        ("en", "already_installed") => "Already installed: {}",
        ("pl", "registry") => "Rejestr pakietów: {}",
        ("en", "registry") => "Package registry: {}",
        (_, _) => "{}",
    };
    template.replace("{}", value)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prefers_odrdza_and_falls_back_to_legacy_manifest() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(manifest_path(dir.path()), dir.path().join("rdza.toml"));
        std::fs::write(dir.path().join(MANIFEST_FILE), "[package]").unwrap();
        assert_eq!(manifest_path(dir.path()), dir.path().join(MANIFEST_FILE));
    }
}
