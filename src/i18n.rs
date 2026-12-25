//! Minimal Polish/English CLI translations.
pub fn language() -> &'static str {
    match std::env::var("RDZA_LANG")
        .unwrap_or_else(|_| "en".into())
        .to_ascii_lowercase()
        .as_str()
    {
        "pl" => "pl",
        _ => "en",
    }
}

pub fn tr(key: &str, value: &str) -> String {
    let template = match (language(), key) {
        ("pl", "created_manifest") => "Utworzono manifest: {}",
        ("en", "created_manifest") => "Created manifest: {}",
        ("pl", "installed") => "Zainstalowano pakiet: {}",
        ("en", "installed") => "Installed package: {}",
        ("pl", "removed") => "Usunięto pakiet: {}",
        ("en", "removed") => "Removed package: {}",
        ("pl", "already_installed") => "Pakiet jest już zainstalowany: {}",
        ("en", "already_installed") => "Already installed: {}",
        ("pl", "registry") => "Rejestr pakietów: {}",
        ("en", "registry") => "Package registry: {}",
        ("pl", "registry_refreshed") => "Odświeżono indeks; liczba wydań pakietów: {}",
        ("en", "registry_refreshed") => "Registry metadata refreshed; package releases indexed: {}",
        (_, _) => "{}",
    };
    template.replace("{}", value)
}
