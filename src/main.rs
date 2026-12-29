mod audit;
mod build;
mod crypto;
mod dependencies;
mod format;
mod i18n;
mod odrdza;
mod translation_ir;
mod translations;
mod tui;
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use flate2::read::GzDecoder;
use reqwest::blocking::Client;
use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    io::{self, Read},
    path::{Component, Path, PathBuf},
    process::{self, Command},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Debug, Clone)]
struct Manifest {
    package: Package,
    application: Option<Application>,
    dependencies: BTreeMap<String, String>,
    requirements: SystemRequirements,
}

#[derive(Debug, Default, Clone)]
struct SystemRequirements {
    tools: Vec<String>,
    libraries: Vec<String>,
    runtimes: Vec<String>,
}
#[derive(Debug, Clone)]
struct Package {
    name: String,
    version: String,
    description: String,
    kind: String,
    language: String,
    rust_version: Option<String>,
    target: Option<String>,
}
#[derive(Debug, Clone)]
struct Application {
    bin: Option<String>,
    entrypoint: Option<String>,
    runtime: Option<String>,
}
#[derive(Debug, Deserialize)]
pub(crate) struct RegistryIndex {
    pub(crate) packages: Vec<RegistryPackage>,
}
#[derive(Debug, Deserialize)]
struct RegistrySignature {
    key_id: String,
    signature: String,
}
#[derive(Debug, Deserialize)]
struct RegistryIndexWire {
    packages: Vec<RegistryPackage>,
    #[serde(default)]
    signature: Option<RegistrySignature>,
}
#[derive(Debug, Deserialize, Serialize, Clone)]
pub(crate) struct RegistryPackage {
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) url: String,
    pub(crate) sha256: String,
    #[serde(default)]
    pub(crate) description: String,
}
fn target_for(arch: &str, os: &str) -> &'static str {
    match (arch, os) {
        ("aarch64", "android") => "aarch64-linux-android",
        ("arm", "android") => "armv7-linux-androideabi",
        ("x86_64", "android") => "x86_64-linux-android",
        ("i686", "android") => "i686-linux-android",
        ("aarch64", "linux") => "aarch64-unknown-linux-gnu",
        ("x86_64", "linux") => "x86_64-unknown-linux-gnu",
        ("arm", "linux") => "armv7-unknown-linux-gnueabihf",
        ("i686", "linux") => "i686-unknown-linux-gnu",
        ("x86_64", "windows") => "x86_64-pc-windows-msvc",
        ("aarch64", "windows") => "aarch64-pc-windows-msvc",
        ("x86_64", "macos") => "x86_64-apple-darwin",
        ("aarch64", "macos") => "aarch64-apple-darwin",
        _ => "unsupported-target",
    }
}
fn host_target() -> &'static str {
    target_for(env::consts::ARCH, env::consts::OS)
}
fn default_kind() -> String {
    "library".into()
}
fn default_language() -> String {
    "rust".into()
}
fn fail(message: impl std::fmt::Display) -> ! {
    eprintln!("cola: {message}");
    process::exit(1);
}
fn valid_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
fn root() -> PathBuf {
    env::var_os("RDZA_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os("HOME")
                .or_else(|| env::var_os("USERPROFILE"))
                .map(PathBuf::from)
                .map(|p| p.join(".rdza"))
        })
        .unwrap_or_else(|| fail("cannot locate home directory"))
}
fn packages_dir() -> PathBuf {
    root().join("packages")
}
fn package_dir(name: &str, version: &str) -> PathBuf {
    packages_dir().join(name).join(version)
}
fn config_path() -> PathBuf {
    root().join("config.rdza")
}

/// Stary plik TOML obok brakującego pliku .rdza: jasna podpowiedź
/// zamiast cichego ignorowania ustawień użytkownika.
fn legacy_toml_hint(new_path: &Path, old_name: &str, example: &str) -> Option<String> {
    let old_path = new_path.with_file_name(old_name);
    if !new_path.exists() && old_path.exists() {
        Some(format!(
            "found legacy {} but COLA now reads {}; rewrite it in the COLA format, for example:\n{example}",
            old_path.display(),
            new_path.display()
        ))
    } else {
        None
    }
}

const CONFIG_EXAMPLE: &str = "registries {\n    default = \"https://example.test/index.json\"\n}\ntransport {\n    tor = false\n    proxy = \"socks5h://127.0.0.1:9050\"\n}";
const MANIFEST_EXAMPLE: &str = "package {\n    name = \"my-package\"\n    version = \"0.1.0\"\n}";

fn load_config() -> Result<format::Document, String> {
    let path = config_path();
    if let Some(hint) = legacy_toml_hint(&path, "config.toml", CONFIG_EXAMPLE) {
        return Err(hint);
    }
    match fs::read_to_string(&path) {
        Ok(text) => format::parse(&text).map_err(|e| format!("invalid {}: {e}", path.display())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            Ok(format::Document { blocks: Vec::new() })
        }
        Err(e) => Err(format!("cannot read {}: {e}", path.display())),
    }
}

fn save_config(config: &format::Document) -> Result<(), String> {
    let path = config_path();
    fs::create_dir_all(root()).map_err(|e| e.to_string())?;
    fs::write(&path, format::serialize(config))
        .map_err(|e| format!("cannot write {}: {e}", path.display()))
}

fn registry_urls() -> Vec<(String, String)> {
    if let Ok(url) = env::var("RDZA_REGISTRY") {
        return vec![("environment".into(), url)];
    }
    let config = load_config().unwrap_or_else(|e| fail(e));
    let mut repos = Vec::new();
    if let Some(block) = config.block("registries") {
        for assignment in &block.assignments {
            if let Some(url) = assignment.value.as_str() {
                repos.push((assignment.key.clone(), url.to_string()));
            }
        }
    }
    if repos.is_empty() {
        let legacy = config
            .block("cola")
            .and_then(|block| block.get_str("registry"))
            .map(str::to_owned)
            .unwrap_or_else(|| {
                "https://raw.githubusercontent.com/ArmaniJRK/RDZA-manager/main/registry/index.json"
                    .into()
            });
        repos.push(("default".into(), legacy));
    }
    repos.sort_by(|a, b| a.0.cmp(&b.0));
    repos
}

fn registry_url() -> String {
    registry_urls()
        .first()
        .map(|(_, url)| url.clone())
        .unwrap_or_else(|| {
            "https://raw.githubusercontent.com/ArmaniJRK/RDZA-manager/main/registry/index.json"
                .into()
        })
}

fn valid_tor_proxy(proxy: &str) -> bool {
    proxy.starts_with("socks5h://") && proxy.len() > "socks5h://".len()
}

fn transport_tor_settings() -> Result<(bool, String), String> {
    let config = load_config()?;
    let section = config.block("transport");
    let enabled = section
        .and_then(|block| block.get_bool("tor"))
        .unwrap_or(false);
    let proxy = env::var("RDZA_TOR_PROXY")
        .ok()
        .or_else(|| {
            section
                .and_then(|block| block.get_str("proxy"))
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "socks5h://127.0.0.1:9050".into());
    Ok((enabled, proxy))
}

fn set_tor_transport(enabled: bool, proxy: Option<&str>) -> Result<(), String> {
    if let Some(proxy) = proxy {
        if !valid_tor_proxy(proxy) {
            return Err("Tor proxy must use socks5h:// so DNS lookups also go through Tor".into());
        }
    }
    let mut config = load_config()?;
    let section = config.ensure_block("transport");
    section.set("tor", format::Value::Bool(enabled));
    if let Some(proxy) = proxy {
        section.set("proxy", format::Value::String(proxy.to_string()));
    } else if section.get("proxy").is_none() {
        section.set(
            "proxy",
            format::Value::String("socks5h://127.0.0.1:9050".into()),
        );
    }
    save_config(&config)
}

fn transport_tor_command(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str).unwrap_or("status") {
        "on" | "enable" => {
            let proxy = args.get(1).map(String::as_str);
            set_tor_transport(true, proxy)?;
            let (_, proxy) = transport_tor_settings()?;
            println!("Tor transport enabled for COLA downloads via {proxy}. Ensure Tor is running.");
            Ok(())
        }
        "off" | "disable" => {
            set_tor_transport(false, None)?;
            println!("Tor transport disabled; direct HTTPS transport will be used.");
            Ok(())
        }
        "status" => {
            let (enabled, proxy) = transport_tor_settings()?;
            println!("Tor transport: {}\nSOCKS proxy: {}", if enabled { "enabled" } else { "disabled" }, proxy);
            Ok(())
        }
        "test" => {
            let (enabled, _) = transport_tor_settings()?;
            if !enabled { return Err("Tor transport is disabled; run cola transport-tor on first".into()); }
            let response = client().get("https://check.torproject.org/api/ip").send()
                .map_err(|e| format!("Tor connectivity test failed: {e}"))?
                .error_for_status().map_err(|e| format!("Tor connectivity test HTTP error: {e}"))?;
            let result: serde_json::Value = response.json().map_err(|e| format!("invalid Tor test response: {e}"))?;
            if result.get("IsTor").and_then(serde_json::Value::as_bool) == Some(true) {
                println!("Tor connectivity verified; exit IP: {}", result.get("IP").and_then(serde_json::Value::as_str).unwrap_or("unknown"));
                Ok(())
            } else {
                Err("proxy is reachable, but the exit was not identified as Tor".into())
            }
        }
        other => Err(format!("unknown transport-tor action '{other}' (available: on [socks5h://HOST:PORT], off, status, test)")),
    }
}

fn client() -> Client {
    let mut builder = Client::builder().user_agent(concat!("cola/", env!("CARGO_PKG_VERSION")));
    if let (true, proxy) = transport_tor_settings()
        .unwrap_or_else(|e| fail(format!("Tor transport configuration error: {e}")))
    {
        if !valid_tor_proxy(&proxy) {
            fail("Tor proxy must use socks5h:// so DNS lookups also go through Tor");
        }
        let proxy = reqwest::Proxy::all(&proxy)
            .unwrap_or_else(|e| fail(format!("invalid Tor SOCKS proxy: {e}")));
        builder = builder.proxy(proxy);
    }
    builder.build().unwrap_or_else(|e| fail(e))
}
fn required_str(block: &format::Block, key: &str, context: &str) -> Result<String, String> {
    block
        .get_str(key)
        .map(str::to_owned)
        .ok_or_else(|| format!("{context}.{key} is required and must be a string"))
}

fn optional_str(block: &format::Block, key: &str) -> Option<String> {
    block.get_str(key).map(str::to_owned)
}

/// Manifest pakietu w formacie COLA (rdza.rdza):
/// package { name = "..." version = "..." }
/// dependencies { some-library = "^1.2" }
/// requirements { tools = ["git"] }
fn parse_manifest(text: &str) -> Result<Manifest, String> {
    let document = format::parse(text).map_err(|e| format!("invalid rdza.rdza: {e}"))?;
    let package = document
        .block("package")
        .ok_or("rdza.rdza must declare a package block")?;
    let application = document.block("application").map(|block| Application {
        bin: optional_str(block, "bin"),
        entrypoint: optional_str(block, "entrypoint"),
        runtime: optional_str(block, "runtime"),
    });
    let mut dependencies = BTreeMap::new();
    if let Some(block) = document.block("dependencies") {
        for assignment in &block.assignments {
            let requirement = assignment.value.as_str().ok_or_else(|| {
                format!(
                    "dependencies.{} must be a version requirement string",
                    assignment.key
                )
            })?;
            dependencies.insert(assignment.key.clone(), requirement.to_string());
        }
    }
    let requirements = match document.block("requirements") {
        Some(block) => SystemRequirements {
            tools: block.get_string_list("tools").unwrap_or_default(),
            libraries: block.get_string_list("libraries").unwrap_or_default(),
            runtimes: block.get_string_list("runtimes").unwrap_or_default(),
        },
        None => SystemRequirements::default(),
    };
    Ok(Manifest {
        package: Package {
            name: required_str(package, "name", "package")?,
            version: required_str(package, "version", "package")?,
            description: optional_str(package, "description").unwrap_or_default(),
            kind: optional_str(package, "kind").unwrap_or_else(default_kind),
            language: optional_str(package, "language").unwrap_or_else(default_language),
            rust_version: optional_str(package, "rust-version"),
            target: optional_str(package, "target"),
        },
        application,
        dependencies,
        requirements,
    })
}

fn read_manifest(path: &Path) -> Result<Manifest, String> {
    let manifest_path = path.join("rdza.rdza");
    if let Some(hint) = legacy_toml_hint(&manifest_path, "rdza.toml", MANIFEST_EXAMPLE) {
        return Err(hint);
    }
    let text = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("{}: {e}", manifest_path.display()))?;
    let m = parse_manifest(&text)?;
    if !valid_name(&m.package.name) {
        return Err("invalid package.name".into());
    }
    Version::parse(&m.package.version)
        .map_err(|_| "package.version must be semantic version (e.g. 1.2.3)".to_string())?;
    if let Some(required) = m.package.rust_version.as_deref() {
        Version::parse(required)
            .map_err(|_| "package.rust-version must be a semantic version".to_string())?;
    }
    if !["library", "application", "plugin", "runtime"].contains(&m.package.kind.as_str()) {
        return Err(format!("unsupported package.kind: {}", m.package.kind));
    }
    if ![
        "rust", "python", "node", "nodejs", "kotlin", "c", "ruby", "native",
    ]
    .contains(&m.package.language.as_str())
    {
        return Err(format!(
            "unsupported package.language: {}",
            m.package.language
        ));
    }
    for (dependency, requirement) in &m.dependencies {
        if !valid_name(dependency) {
            return Err(format!("invalid dependency name: {dependency}"));
        }
        VersionReq::parse(requirement)
            .map_err(|e| format!("invalid version requirement for {dependency}: {e}"))?;
    }
    if m.package.kind == "application" {
        let app = m
            .application
            .as_ref()
            .ok_or("application packages must declare an application block")?;
        if m.package.language != "rust" && m.package.language != "native" {
            if app.runtime.as_deref().unwrap_or("").is_empty() {
                return Err("non-Rust applications must declare application.runtime".into());
            }
            if app.entrypoint.as_deref().unwrap_or("").is_empty() {
                return Err("non-Rust applications must declare application.entrypoint".into());
            }
        }
        if m.package.language == "native" && app.entrypoint.as_deref().unwrap_or("").is_empty() {
            return Err("native applications must declare application.entrypoint".into());
        }
    }
    if m.package.language == "native" {
        let target = m
            .package
            .target
            .as_deref()
            .ok_or("native packages must declare package.target")?;
        let host = host_target();
        if target != host {
            return Err(format!(
                "package target '{target}' does not match this system '{host}'"
            ));
        }
    }
    Ok(m)
}
fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name();
        if name == ".git" || name == "target" {
            continue;
        }
        let dest = to.join(name);
        let ty = entry.file_type()?;
        if ty.is_symlink() {
            continue;
        }
        if ty.is_dir() {
            copy_tree(&path, &dest)?;
        } else if ty.is_file() {
            fs::copy(&path, &dest)?;
        }
    }
    Ok(())
}
fn installed() -> io::Result<Vec<(String, String, String, String)>> {
    let mut rows = Vec::new();
    let base = packages_dir();
    if !base.exists() {
        return Ok(rows);
    }
    for p in fs::read_dir(base)? {
        let p = p?;
        if !p.file_type()?.is_dir() {
            continue;
        }
        for v in fs::read_dir(p.path())? {
            let v = v?;
            if !v.file_type()?.is_dir() {
                continue;
            }
            if let Ok(m) = read_manifest(&v.path()) {
                rows.push((
                    m.package.name,
                    m.package.version,
                    m.package.kind,
                    m.package.description,
                ));
            }
        }
    }
    rows.sort();
    Ok(rows)
}
const MAX_DOWNLOAD_BYTES: u64 = 512 * 1024 * 1024;

fn download(url: &str) -> Result<Vec<u8>, String> {
    let response = client()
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
fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
fn temp_dir(label: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    root()
        .join("tmp")
        .join(format!("{label}-{}-{nonce}", process::id()))
}
fn validate_archive(bytes: &[u8]) -> Result<(), String> {
    let decoder = GzDecoder::new(bytes);
    let mut archive = tar::Archive::new(decoder);
    let entries = archive
        .entries()
        .map_err(|e| format!("invalid package archive: {e}"))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("invalid package archive entry: {e}"))?;
        let path = entry
            .path()
            .map_err(|e| format!("invalid archive path: {e}"))?;
        if path.components().any(|part| {
            matches!(
                part,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        }) {
            return Err(format!(
                "archive path escapes package directory: {}",
                path.display()
            ));
        }
        let kind = entry.header().entry_type();
        if kind.is_symlink() || kind.is_hard_link() {
            return Err(format!("archive links are not allowed: {}", path.display()));
        }
    }
    Ok(())
}
fn unpack_archive(bytes: &[u8], dest: &Path) -> Result<(), String> {
    validate_archive(bytes)?;
    fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    let decoder = GzDecoder::new(bytes);
    let mut archive = tar::Archive::new(decoder);
    archive
        .unpack(dest)
        .map_err(|e| format!("unsafe or invalid package archive: {e}"))?;
    // Registry archives may have a single top-level directory.
    let entries: Vec<_> = fs::read_dir(dest)
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();
    if entries.len() == 1 && entries[0].file_type().map(|t| t.is_dir()).unwrap_or(false) {
        let nested = entries[0].path();
        let children: Vec<_> = fs::read_dir(&nested)
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .collect();
        for child in children {
            let target = dest.join(child.file_name());
            fs::rename(child.path(), target).map_err(|e| e.to_string())?;
        }
        fs::remove_dir(nested).map_err(|e| e.to_string())?;
    }
    Ok(())
}
fn require_registry_signatures() -> bool {
    if env::var("RDZA_REQUIRE_SIGNATURES")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
    {
        return true;
    }
    load_config()
        .unwrap_or_else(|e| fail(e))
        .block("cola")
        .and_then(|block| block.get_bool("require_signatures"))
        .unwrap_or(false)
}

fn verify_registry_index(
    _bytes: &[u8],
    wire: &RegistryIndexWire,
    repository: &str,
) -> Result<(), String> {
    let Some(signature) = &wire.signature else {
        return if require_registry_signatures() {
            Err(format!(
                "repository '{repository}' has an unsigned index; signatures are required"
            ))
        } else {
            eprintln!("cola: warning: repository '{repository}' index is unsigned");
            Ok(())
        };
    };
    let config = load_config()?;
    let encoded = config
        .block("trusted_keys")
        .and_then(|keys| keys.get_str(&signature.key_id))
        .ok_or_else(|| {
            format!(
                "unknown signing key '{}' for repository '{repository}'",
                signature.key_id
            )
        })?;
    let public_bytes = BASE64
        .decode(encoded)
        .map_err(|e| format!("invalid trusted key '{}': {e}", signature.key_id))?;
    let public_array: [u8; 32] = public_bytes
        .try_into()
        .map_err(|_| format!("trusted key '{}' must decode to 32 bytes", signature.key_id))?;
    let key = VerifyingKey::from_bytes(&public_array)
        .map_err(|e| format!("invalid Ed25519 public key '{}': {e}", signature.key_id))?;
    let signature_bytes = BASE64
        .decode(&signature.signature)
        .map_err(|e| format!("invalid index signature: {e}"))?;
    let signature = Signature::from_slice(&signature_bytes)
        .map_err(|e| format!("invalid Ed25519 signature: {e}"))?;
    let payload = serde_json::to_vec(&wire.packages)
        .map_err(|e| format!("cannot canonicalize registry package list: {e}"))?;
    key.verify(&payload, &signature).map_err(|_| {
        format!("Ed25519 signature verification failed for repository '{repository}'")
    })?;
    Ok(())
}

fn fetch_index() -> Result<RegistryIndex, String> {
    let repositories = registry_urls();
    let mut merged = BTreeMap::<(String, String), RegistryPackage>::new();
    let mut successful = 0usize;
    let mut errors = Vec::new();
    for (name, url) in repositories {
        let result = download(&url).and_then(|bytes| {
            let wire: RegistryIndexWire = serde_json::from_slice(&bytes)
                .map_err(|e| format!("invalid registry index JSON: {e}"))?;
            verify_registry_index(&bytes, &wire, &name)?;
            Ok(wire.packages)
        });
        match result {
            Ok(packages) => {
                successful += 1;
                for release in packages {
                    merged
                        .entry((release.name.clone(), release.version.clone()))
                        .or_insert(release);
                }
            }
            Err(error) => {
                eprintln!("cola: repository '{name}' unavailable: {error}");
                errors.push(format!("{name}: {error}"));
            }
        }
    }
    if successful == 0 {
        return Err(format!(
            "all package repositories failed: {}",
            errors.join("; ")
        ));
    }
    Ok(RegistryIndex {
        packages: merged.into_values().collect(),
    })
}

fn choose_version(
    index: &RegistryIndex,
    name: &str,
    requirement: &str,
) -> Result<RegistryPackage, String> {
    let req = VersionReq::parse(requirement)
        .map_err(|e| format!("invalid version requirement '{requirement}': {e}"))?;
    index
        .packages
        .iter()
        .filter(|p| p.name == name)
        .filter_map(|p| {
            Version::parse(&p.version)
                .ok()
                .filter(|v| req.matches(v))
                .map(|v| (v, p))
        })
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, p)| p.clone())
        .ok_or_else(|| format!("no registry release found for {name} {requirement}"))
}
fn executable_on_path(name: &str) -> bool {
    let candidate = Path::new(name);
    if candidate.components().count() > 1 {
        return candidate.is_file();
    }
    env::var_os("PATH")
        .map(|paths| {
            env::split_paths(&paths).any(|dir| {
                let path = dir.join(name);
                path.is_file() || (cfg!(windows) && dir.join(format!("{name}.exe")).is_file())
            })
        })
        .unwrap_or(false)
}

fn check_system_requirements(manifest: &Manifest) -> Result<(), String> {
    let mut missing = Vec::new();
    for tool in manifest
        .requirements
        .tools
        .iter()
        .chain(manifest.requirements.runtimes.iter())
    {
        if !executable_on_path(tool) {
            missing.push(format!("tool/runtime: {tool}"));
        }
    }
    if !manifest.requirements.libraries.is_empty() {
        if !executable_on_path("pkg-config") && !executable_on_path("pkgconf") {
            missing.push("pkg-config (needed to check native libraries)".into());
        } else {
            let checker = if executable_on_path("pkg-config") {
                "pkg-config"
            } else {
                "pkgconf"
            };
            for library in &manifest.requirements.libraries {
                let ok = Command::new(checker)
                    .args(["--exists", library])
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
                if !ok {
                    missing.push(format!("native library: {library} (pkg-config)"));
                }
            }
        }
    }
    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!("missing system requirements for {} {}:\n  - {}\nInstall these prerequisites before retrying.",
            manifest.package.name, manifest.package.version, missing.join("\n  - ")))
    }
}

fn preflight_release(
    release: &RegistryPackage,
    index: &RegistryIndex,
    visiting: &mut BTreeSet<String>,
    checked: &mut BTreeSet<String>,
    plan: &mut Vec<String>,
) -> Result<(), String> {
    let identity = format!("{}@{}", release.name, release.version);
    if checked.contains(&identity) || package_dir(&release.name, &release.version).exists() {
        return Ok(());
    }
    if !visiting.insert(identity.clone()) {
        return Err(format!("dependency cycle detected at {identity}"));
    }
    let bytes = download(&release.url)?;
    let expected = release.sha256.to_ascii_lowercase();
    if expected.len() != 64 || sha256(&bytes) != expected {
        return Err(format!("SHA-256 verification failed for {identity}"));
    }
    let temp = temp_dir("rdza-preflight");
    let _ = fs::remove_dir_all(&temp);
    let result = (|| -> Result<(), String> {
        unpack_archive(&bytes, &temp)?;
        let manifest = read_manifest(&temp)?;
        if manifest.package.name != release.name || manifest.package.version != release.version {
            return Err(format!(
                "registry metadata does not match manifest for {identity}"
            ));
        }
        check_system_requirements(&manifest)?;
        for (dep, requirement) in &manifest.dependencies {
            if !valid_name(dep) {
                return Err(format!("invalid dependency name: {dep}"));
            }
            let dependency = choose_version(index, dep, requirement)?;
            preflight_release(&dependency, index, visiting, checked, plan)?;
        }
        plan.push(identity.clone());
        Ok(())
    })();
    let _ = fs::remove_dir_all(&temp);
    visiting.remove(&identity);
    result?;
    checked.insert(identity);
    Ok(())
}

fn resolve_release_graph(
    release: &RegistryPackage,
    index: &RegistryIndex,
    visiting: &mut BTreeSet<String>,
    checked: &mut BTreeSet<String>,
    resolved: &mut Vec<RegistryPackage>,
) -> Result<(), String> {
    let identity = format!("{}@{}", release.name, release.version);
    if checked.contains(&identity) {
        return Ok(());
    }
    if !visiting.insert(identity.clone()) {
        return Err(format!("dependency cycle detected at {identity}"));
    }
    let installed_path = package_dir(&release.name, &release.version);
    let (manifest, temp) = if installed_path.exists() {
        (read_manifest(&installed_path)?, None)
    } else {
        let bytes = download(&release.url)?;
        if release.sha256.len() != 64 || sha256(&bytes) != release.sha256.to_ascii_lowercase() {
            return Err(format!("SHA-256 verification failed for {identity}"));
        }
        let temp = temp_dir("rdza-lock-resolve");
        let _ = fs::remove_dir_all(&temp);
        unpack_archive(&bytes, &temp)?;
        let manifest = read_manifest(&temp)?;
        (manifest, Some(temp))
    };
    let result = (|| -> Result<(), String> {
        if manifest.package.name != release.name || manifest.package.version != release.version {
            return Err(format!(
                "registry metadata does not match manifest for {identity}"
            ));
        }
        check_system_requirements(&manifest)?;
        for (dep, requirement) in &manifest.dependencies {
            let dependency = choose_version(index, dep, requirement)?;
            resolve_release_graph(&dependency, index, visiting, checked, resolved)?;
        }
        resolved.push(release.clone());
        Ok(())
    })();
    if let Some(temp) = temp {
        let _ = fs::remove_dir_all(temp);
    }
    visiting.remove(&identity);
    result?;
    checked.insert(identity);
    Ok(())
}

fn preflight_local(
    source: &Path,
    index: Option<&RegistryIndex>,
    visiting: &mut BTreeSet<String>,
    checked: &mut BTreeSet<String>,
    plan: &mut Vec<String>,
) -> Result<(), String> {
    let manifest = read_manifest(source)?;
    let identity = format!("{}@{}", manifest.package.name, manifest.package.version);
    if checked.contains(&identity) {
        return Ok(());
    }
    if !visiting.insert(identity.clone()) {
        return Err(format!("dependency cycle detected at {identity}"));
    }
    check_system_requirements(&manifest)?;
    for (dep, requirement) in &manifest.dependencies {
        let idx = index.ok_or_else(|| format!("{identity} requires registry dependency {dep} {requirement}, but registry is unavailable"))?;
        let release = choose_version(idx, dep, requirement)?;
        preflight_release(&release, idx, visiting, checked, plan)?;
    }
    visiting.remove(&identity);
    checked.insert(identity.clone());
    if !package_dir(&manifest.package.name, &manifest.package.version).exists() {
        plan.push(identity);
    }
    Ok(())
}

fn installed_identities() -> Result<BTreeSet<String>, String> {
    Ok(installed()
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|(name, version, _, _)| format!("{name}@{version}"))
        .collect())
}

struct TransactionLock(PathBuf);
impl TransactionLock {
    fn acquire() -> Result<Self, String> {
        fs::create_dir_all(root()).map_err(|e| e.to_string())?;
        let path = root().join("install.lock");
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|e| {
                format!(
                    "another COLA transaction may be running ({}): {e}",
                    path.display()
                )
            })?;
        use std::io::Write;
        writeln!(file, "pid={}", process::id()).map_err(|e| e.to_string())?;
        Ok(Self(path))
    }
}
impl Drop for TransactionLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn append_history(action: &str, packages: &[String]) -> Result<(), String> {
    use std::io::Write;
    fs::create_dir_all(root()).map_err(|e| e.to_string())?;
    let path = root().join("history.log");
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| format!("cannot open history log: {e}"))?;
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    writeln!(file, "{timestamp}\t{action}\t{}", packages.join(","))
        .map_err(|e| format!("cannot append history: {e}"))
}

fn show_history() -> Result<(), String> {
    let path = root().join("history.log");
    if !path.exists() {
        println!("No COLA history yet.");
        return Ok(());
    }
    let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    for line in text.lines() {
        println!("{line}");
    }
    Ok(())
}

fn package_directories() -> Result<BTreeSet<PathBuf>, String> {
    let base = packages_dir();
    let mut paths = BTreeSet::new();
    if !base.exists() {
        return Ok(paths);
    }
    for package in fs::read_dir(&base).map_err(|e| e.to_string())? {
        let package = package.map_err(|e| e.to_string())?;
        if !package.file_type().map_err(|e| e.to_string())?.is_dir() {
            continue;
        }
        for version in fs::read_dir(package.path()).map_err(|e| e.to_string())? {
            let version = version.map_err(|e| e.to_string())?;
            if version.file_type().map_err(|e| e.to_string())?.is_dir() {
                paths.insert(version.path());
            }
        }
    }
    Ok(paths)
}

fn install_transaction<F>(install: F) -> Result<(), String>
where
    F: FnOnce() -> Result<(), String>,
{
    let _lock = TransactionLock::acquire()?;
    let before_paths = package_directories()?;
    let before = installed_identities()?;
    if let Err(error) = install() {
        let after_paths = package_directories().unwrap_or_default();
        let mut rollback_errors = Vec::new();
        for path in after_paths.difference(&before_paths) {
            if let Err(e) = fs::remove_dir_all(path) {
                if path.exists() {
                    rollback_errors.push(format!("{}: {e}", path.display()));
                }
            }
        }
        if rollback_errors.is_empty() {
            return Err(format!(
                "{error}\nTransaction rolled back; previously installed packages were preserved."
            ));
        }
        return Err(format!(
            "{error}\nRollback incomplete: {}",
            rollback_errors.join("; ")
        ));
    }
    let after = installed_identities()?;
    let added: Vec<String> = after.difference(&before).cloned().collect();
    if !added.is_empty() {
        let _ = append_history("install", &added);
    }
    Ok(())
}

fn install_registry_transaction_with_output(
    release: &RegistryPackage,
    index: &RegistryIndex,
    show_plan: bool,
) -> Result<(), String> {
    let mut visiting = BTreeSet::new();
    let mut checked = BTreeSet::new();
    let mut plan = Vec::new();
    preflight_release(release, index, &mut visiting, &mut checked, &mut plan)?;
    if show_plan {
        println!("Install plan (dependencies first):");
        for item in &plan {
            println!("  + {item}");
        }
    }
    install_transaction(|| {
        let mut visiting = BTreeSet::new();
        install_registry_release(release, &mut visiting, index)
    })
}

fn install_registry_transaction(
    release: &RegistryPackage,
    index: &RegistryIndex,
) -> Result<(), String> {
    install_registry_transaction_with_output(release, index, true)
}

fn install_local(
    source: &Path,
    visiting: &mut BTreeSet<String>,
    index: Option<&RegistryIndex>,
) -> Result<(), String> {
    let manifest = read_manifest(source)?;
    let name = manifest.package.name.clone();
    let version = manifest.package.version.clone();
    let identity = format!("{name}@{version}");
    if visiting.contains(&identity) {
        return Err(format!("dependency cycle detected at {identity}"));
    }
    let dest = package_dir(&name, &version);
    if dest.exists() {
        println!("{}", i18n::tr("already_installed", &identity));
        return Ok(());
    }
    visiting.insert(identity.clone());
    if !manifest.dependencies.is_empty() {
        let idx = match index {
            Some(i) => i,
            None => {
                return Err(format!(
                    "{identity} has dependencies; a registry index is required"
                ))
            }
        };
        for (dep, requirement) in &manifest.dependencies {
            if !valid_name(dep) {
                return Err(format!("invalid dependency name: {dep}"));
            }
            let release = choose_version(idx, dep, requirement)?;
            install_registry_release(&release, visiting, idx)?;
        }
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    copy_tree(source, &dest).map_err(|e| e.to_string())?;
    if manifest.package.kind == "application" && manifest.package.language == "rust" {
        let status = Command::new("cargo")
            .args(["build", "--release"])
            .current_dir(&dest)
            .status()
            .map_err(|e| format!("cannot start cargo build: {e}"))?;
        if !status.success() {
            let _ = fs::remove_dir_all(&dest);
            return Err(format!("Cargo build failed for {identity}"));
        }
    }
    println!(
        "{} [{}]",
        i18n::tr("installed", &identity),
        manifest.package.kind
    );
    visiting.remove(&identity);
    Ok(())
}
fn install_registry_release(
    release: &RegistryPackage,
    visiting: &mut BTreeSet<String>,
    index: &RegistryIndex,
) -> Result<(), String> {
    let dest = package_dir(&release.name, &release.version);
    if dest.exists() {
        return Ok(());
    }
    let bytes = download(&release.url)?;
    let expected = release.sha256.to_ascii_lowercase();
    if expected.len() != 64 || sha256(&bytes) != expected {
        return Err(format!(
            "SHA-256 verification failed for {} {}",
            release.name, release.version
        ));
    }
    let temp = temp_dir(&release.name);
    let _ = fs::remove_dir_all(&temp);
    unpack_archive(&bytes, &temp)?;
    let manifest = read_manifest(&temp)?;
    if manifest.package.name != release.name || manifest.package.version != release.version {
        let _ = fs::remove_dir_all(&temp);
        return Err("registry metadata does not match package manifest".into());
    }
    install_local(&temp, visiting, Some(index))?;
    let _ = fs::remove_dir_all(&temp);
    Ok(())
}
fn install_git(url: &str, visiting: &mut BTreeSet<String>) -> Result<(), String> {
    let temp = temp_dir("git-package");
    let _ = fs::remove_dir_all(&temp);
    let status = Command::new("git")
        .args([
            "clone",
            "--depth",
            "1",
            url,
            temp.to_str().ok_or("invalid temporary path")?,
        ])
        .status()
        .map_err(|e| format!("cannot start git: {e}"))?;
    if !status.success() {
        return Err("git clone failed".into());
    }
    let index = fetch_index().ok();
    let mut checked = BTreeSet::new();
    let mut plan = Vec::new();
    let result = preflight_local(
        &temp,
        index.as_ref(),
        &mut BTreeSet::new(),
        &mut checked,
        &mut plan,
    )
    .and_then(|_| install_transaction(|| install_local(&temp, visiting, index.as_ref())));
    let _ = fs::remove_dir_all(&temp);
    result
}
fn safe_package_path(root: &Path, relative: &Path, label: &str) -> Result<PathBuf, String> {
    if relative.as_os_str().is_empty()
        || relative.is_absolute()
        || relative.components().any(|part| {
            matches!(
                part,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(format!(
            "{label} must be a relative path inside the installed package"
        ));
    }
    let root_real = fs::canonicalize(root)
        .map_err(|e| format!("cannot resolve package directory {}: {e}", root.display()))?;
    let path = fs::canonicalize(root.join(relative))
        .map_err(|e| format!("cannot resolve {label} {}: {e}", relative.display()))?;
    if !path.starts_with(&root_real) {
        return Err(format!("{label} resolves outside the installed package"));
    }
    if !path.is_file() {
        return Err(format!("{label} is not a regular file: {}", path.display()));
    }
    Ok(path)
}

fn run_app(name: &str, args: &[String]) -> Result<(), String> {
    let rows = installed().map_err(|e| e.to_string())?;
    let (_, version, _, _) = rows
        .iter()
        .rev()
        .find(|(installed_name, _, kind, _)| installed_name == name && kind == "application")
        .ok_or_else(|| format!("application not installed: {name}"))?;
    let dir = package_dir(name, version);
    let manifest = read_manifest(&dir)?;
    let app = manifest
        .application
        .ok_or("application manifest section is required")?;
    let (program, mut command_args): (String, Vec<String>) = if manifest.package.language == "rust"
    {
        let bin = app.bin.unwrap_or_else(|| name.replace('-', "_"));
        let relative = Path::new("target").join("release").join(bin);
        let executable = safe_package_path(&dir, &relative, "application.bin")?;
        (executable.to_string_lossy().into_owned(), Vec::new())
    } else if manifest.package.language == "native" {
        let entry = app
            .entrypoint
            .ok_or("native application requires application.entrypoint")?;
        let executable = safe_package_path(&dir, Path::new(&entry), "application.entrypoint")?;
        (executable.to_string_lossy().into_owned(), Vec::new())
    } else {
        let runtime = app.runtime.ok_or("application.runtime is required")?;
        let entry = app.entrypoint.ok_or("application.entrypoint is required")?;
        let script = safe_package_path(&dir, Path::new(&entry), "application.entrypoint")?;
        (runtime, vec![script.to_string_lossy().into_owned()])
    };
    command_args.extend_from_slice(args);
    let status = Command::new(program)
        .args(command_args)
        .status()
        .map_err(|e| e.to_string())?;
    if !status.success() {
        return Err(format!("application exited with {status}"));
    }
    Ok(())
}
fn download_package(spec: &str) -> Result<PathBuf, String> {
    let (name, requirement) = spec.split_once('@').unwrap_or((spec, "*"));
    if !valid_name(name) {
        return Err("invalid package name".into());
    }
    let index = fetch_index()?;
    let release = choose_version(&index, name, requirement)?;
    let bytes = download(&release.url)?;
    if release.sha256.len() != 64 || sha256(&bytes) != release.sha256.to_ascii_lowercase() {
        return Err(format!(
            "SHA-256 verification failed for {name} {}",
            release.version
        ));
    }
    let cache = root().join("cache");
    fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
    let path = cache.join(format!("{name}-{}.tar.gz", release.version));
    fs::write(&path, bytes).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    Ok(path)
}

#[derive(Debug)]
struct PackageProfile {
    name: String,
    description: String,
    packages: Vec<String>,
}

/// Profil w formacie COLA: profile { name = "..." packages = ["a", "b@^1"] }
fn parse_profile(text: &str) -> Result<PackageProfile, String> {
    let document = format::parse(text).map_err(|e| format!("invalid profile: {e}"))?;
    let block = document
        .block("profile")
        .ok_or("invalid profile: missing profile block")?;
    Ok(PackageProfile {
        name: required_str(block, "name", "profile")
            .map_err(|e| format!("invalid profile: {e}"))?,
        description: optional_str(block, "description").unwrap_or_default(),
        packages: block.get_string_list("packages").unwrap_or_default(),
    })
}

fn profile_command(args: &[String]) -> Result<(), String> {
    let action = args.first().map(String::as_str).unwrap_or("list");
    match action {
        "list" | "ls" => {
            let dir = env::current_dir()
                .map_err(|e| e.to_string())?
                .join("profiles");
            if !dir.exists() {
                println!("No ./profiles directory. Create one with profile .rdza files.");
                return Ok(());
            }
            let mut files = Vec::new();
            for entry in fs::read_dir(&dir).map_err(|e| e.to_string())? {
                let entry = entry.map_err(|e| e.to_string())?;
                if entry.path().extension().and_then(|v| v.to_str()) == Some("rdza") {
                    files.push(entry.path());
                }
            }
            files.sort();
            for path in files {
                println!("{}", path.display());
            }
            Ok(())
        }
        "show" | "install" => {
            let path = PathBuf::from(
                args.get(1)
                    .ok_or("usage: cola profile show|install <FILE.rdza>")?,
            );
            if path.extension().and_then(|v| v.to_str()) == Some("toml") {
                return Err(format!(
                    "{} is a legacy TOML profile; rewrite it as .rdza, for example:\nprofile {{\n    name = \"my-profile\"\n    packages = [\"some-package\"]\n}}",
                    path.display()
                ));
            }
            let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let profile = parse_profile(&text)?;
            if action == "show" {
                println!("{}\n{}\nPackages:", profile.name, profile.description);
                for package in profile.packages {
                    println!("  {package}");
                }
                return Ok(());
            }
            if profile.packages.is_empty() {
                return Err("profile contains no packages".into());
            }
            let index = fetch_index()?;
            let mut releases = Vec::new();
            let mut visiting = BTreeSet::new();
            let mut checked = BTreeSet::new();
            let mut plan = Vec::new();
            for spec in &profile.packages {
                let (name, requirement) = spec.split_once('@').unwrap_or((spec.as_str(), "*"));
                if !valid_name(name) {
                    return Err(format!("invalid package in profile: {spec}"));
                }
                let release = choose_version(&index, name, requirement)?;
                preflight_release(&release, &index, &mut visiting, &mut checked, &mut plan)?;
                releases.push(release);
            }
            println!(
                "Profile: {} — {} package(s) to install",
                profile.name,
                plan.len()
            );
            for item in &plan {
                println!("  + {item}");
            }
            install_transaction(|| {
                for release in &releases {
                    install_registry_release(release, &mut BTreeSet::new(), &index)?;
                }
                Ok(())
            })?;
            println!("Profile '{}' installed.", profile.name);
            Ok(())
        }
        other => Err(format!(
            "unknown profile action '{other}' (available: list, show, install)"
        )),
    }
}

fn plan_package(spec: &str) -> Result<(), String> {
    let (name, requirement) = spec.split_once('@').unwrap_or((spec, "*"));
    if !valid_name(name) {
        return Err("invalid package name".into());
    }
    let index = fetch_index()?;
    let release = choose_version(&index, name, requirement)?;
    let mut visiting = BTreeSet::new();
    let mut checked = BTreeSet::new();
    let mut plan = Vec::new();
    preflight_release(&release, &index, &mut visiting, &mut checked, &mut plan)?;
    if plan.is_empty() {
        println!("{name} {requirement}: already installed");
    } else {
        println!("Install plan (dependencies first):");
        for (number, item) in plan.iter().enumerate() {
            println!("  {}. + {item}", number + 1);
        }
        println!("All declared system tools, runtimes and native libraries are available.");
    }
    Ok(())
}

fn key_command(args: &[String]) -> Result<(), String> {
    let action = args.first().map(String::as_str).unwrap_or("list");
    let mut config = load_config()?;
    match action {
        "list" | "ls" => {
            if let Some(keys) = config.block("trusted_keys") {
                for assignment in &keys.assignments {
                    println!("{}", assignment.key);
                }
            }
            Ok(())
        }
        "add" => {
            let id = args
                .get(1)
                .ok_or("usage: cola key add <KEY_ID> <BASE64_PUBLIC_KEY>")?;
            let encoded = args
                .get(2)
                .ok_or("usage: cola key add <KEY_ID> <BASE64_PUBLIC_KEY>")?;
            if !valid_name(id) {
                return Err("invalid key id".into());
            }
            let bytes = BASE64
                .decode(encoded)
                .map_err(|e| format!("invalid base64 public key: {e}"))?;
            if bytes.len() != 32 {
                return Err("Ed25519 public key must decode to exactly 32 bytes".into());
            }
            config
                .ensure_block("trusted_keys")
                .set(id, format::Value::String(encoded.clone()));
            save_config(&config)?;
            println!("Trusted Ed25519 key '{id}' added.");
            Ok(())
        }
        "remove" | "rm" => {
            let id = args.get(1).ok_or("usage: cola key remove <KEY_ID>")?;
            let removed = config
                .block_mut("trusted_keys")
                .and_then(|keys| keys.remove(id));
            if removed.is_none() {
                return Err(format!("trusted key not found: {id}"));
            }
            save_config(&config)?;
            println!("Trusted key '{id}' removed.");
            Ok(())
        }
        other => Err(format!(
            "unknown key action '{other}' (available: list, add, remove)"
        )),
    }
}

fn repository_command(args: &[String]) -> Result<(), String> {
    let action = args.first().map(String::as_str).unwrap_or("list");
    let mut config = load_config()?;
    if config.block("registries").is_none() {
        // Migracja dawnego pojedynczego adresu z bloku cola.
        let legacy = config
            .block("cola")
            .and_then(|block| block.get_str("registry"))
            .unwrap_or(
                "https://raw.githubusercontent.com/ArmaniJRK/RDZA-manager/main/registry/index.json",
            )
            .to_string();
        config
            .ensure_block("registries")
            .set("default", format::Value::String(legacy));
    }
    match action {
        "list" | "ls" => {
            let registries = config.block("registries").unwrap();
            if registries.assignments.is_empty() {
                for (name, url) in registry_urls() {
                    println!("{name}: {url}");
                }
            } else {
                for assignment in &registries.assignments {
                    if let Some(url) = assignment.value.as_str() {
                        println!("{}: {url}", assignment.key);
                    }
                }
            }
            Ok(())
        }
        "add" => {
            let name = args
                .get(1)
                .ok_or("usage: cola repo add <NAME> <HTTPS_INDEX_URL>")?;
            let url = args
                .get(2)
                .ok_or("usage: cola repo add <NAME> <HTTPS_INDEX_URL>")?;
            if !valid_name(name) {
                return Err("invalid repository name".into());
            }
            if !url.starts_with("https://") {
                return Err("repository index URL must use HTTPS".into());
            }
            config
                .ensure_block("registries")
                .set(name, format::Value::String(url.clone()));
            save_config(&config)?;
            println!("Added repository '{name}'.");
            Ok(())
        }
        "remove" | "rm" => {
            let name = args.get(1).ok_or("usage: cola repo remove <NAME>")?;
            let removed = config
                .block_mut("registries")
                .and_then(|registries| registries.remove(name));
            if removed.is_none() {
                return Err(format!("repository not found: {name}"));
            }
            save_config(&config)?;
            println!("Removed repository '{name}'.");
            Ok(())
        }
        other => Err(format!(
            "unknown repo action '{other}' (available: list, add, remove)"
        )),
    }
}

fn refresh_registry() -> Result<(), String> {
    let index = fetch_index()?;
    println!(
        "{}",
        i18n::tr("registry_refreshed", &index.packages.len().to_string())
    );
    Ok(())
}

fn list_outdated() -> Result<(), String> {
    let index = fetch_index()?;
    let rows = installed().map_err(|e| e.to_string())?;
    let names: BTreeSet<String> = rows.iter().map(|row| row.0.clone()).collect();
    let mut found = false;
    for name in names {
        let current = rows
            .iter()
            .filter(|row| row.0 == name)
            .filter_map(|row| Version::parse(&row.1).ok())
            .max();
        let latest = match choose_version(&index, &name, "*") {
            Ok(release) => Version::parse(&release.version).map_err(|e| e.to_string())?,
            Err(_) => continue,
        };
        if let Some(current) = current {
            if latest > current {
                println!("{name} {current} -> {latest}");
                found = true;
            }
        }
    }
    if !found {
        println!("All installed packages are up to date.");
    }
    Ok(())
}

fn check_installed_packages() -> Result<(), String> {
    let rows = installed().map_err(|e| e.to_string())?;
    let mut versions: BTreeMap<String, Vec<Version>> = BTreeMap::new();
    for (name, version, _, _) in &rows {
        if let Ok(parsed) = Version::parse(version) {
            versions.entry(name.clone()).or_default().push(parsed);
        }
    }

    let mut problems = Vec::new();
    for (name, version, _, _) in &rows {
        let manifest = read_manifest(&package_dir(name, version))?;
        for (dependency, requirement) in &manifest.dependencies {
            let req = VersionReq::parse(requirement)
                .map_err(|e| format!("invalid dependency requirement {dependency}: {e}"))?;
            let satisfied = versions
                .get(dependency)
                .map(|available| available.iter().any(|version| req.matches(version)))
                .unwrap_or(false);
            if !satisfied {
                problems.push(format!(
                    "{name} {version}: missing {dependency} {requirement}"
                ));
            }
        }
    }

    if problems.is_empty() {
        println!("Installed package dependencies are consistent.");
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

fn cache_command(args: &[String]) -> Result<(), String> {
    let cache = root().join("cache");
    match args.first().map(String::as_str).unwrap_or("list") {
        "list" | "ls" => {
            if !cache.exists() {
                println!("Package cache is empty.");
                return Ok(());
            }
            let mut entries = Vec::new();
            for entry in fs::read_dir(&cache).map_err(|e| e.to_string())? {
                let entry = entry.map_err(|e| e.to_string())?;
                if entry.file_type().map_err(|e| e.to_string())?.is_file() {
                    entries.push(entry.path());
                }
            }
            entries.sort();
            if entries.is_empty() {
                println!("Package cache is empty.");
            }
            for path in entries {
                println!("{}", path.display());
            }
            Ok(())
        }
        "clean" | "clear" => {
            if cache.exists() {
                fs::remove_dir_all(&cache)
                    .map_err(|e| format!("cannot clear {}: {e}", cache.display()))?;
            }
            println!("Package cache cleared.");
            Ok(())
        }
        other => Err(format!(
            "unknown cache action '{other}' (available: list, clean)"
        )),
    }
}

#[derive(Debug, Clone)]
pub(crate) struct TuiPackage {
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) description: String,
    pub(crate) installed: bool,
}

pub(crate) fn tui_packages() -> Result<Vec<TuiPackage>, String> {
    let installed_rows = installed().map_err(|e| e.to_string())?;
    let installed_set: BTreeSet<(String, String)> = installed_rows
        .iter()
        .map(|row| (row.0.clone(), row.1.clone()))
        .collect();
    let mut packages = BTreeMap::<(String, String), TuiPackage>::new();

    if let Ok(index) = fetch_index() {
        for release in index.packages {
            let key = (release.name.clone(), release.version.clone());
            packages.insert(
                key.clone(),
                TuiPackage {
                    name: release.name,
                    version: release.version,
                    description: release.description,
                    installed: installed_set.contains(&key),
                },
            );
        }
    }

    for (name, version, _, description) in installed_rows {
        let key = (name.clone(), version.clone());
        packages
            .entry(key.clone())
            .or_insert(TuiPackage {
                name,
                version,
                description,
                installed: true,
            })
            .installed = true;
    }

    Ok(packages.into_values().collect())
}

pub(crate) fn tui_plan(name: &str, version: &str) -> Result<Vec<String>, String> {
    if !valid_name(name) {
        return Err("invalid package name".into());
    }
    let index = fetch_index()?;
    let release = choose_version(&index, name, version)?;
    let mut visiting = BTreeSet::new();
    let mut checked = BTreeSet::new();
    let mut plan = Vec::new();
    preflight_release(&release, &index, &mut visiting, &mut checked, &mut plan)?;
    Ok(plan)
}

pub(crate) fn tui_install(name: &str, version: &str) -> Result<(), String> {
    if !valid_name(name) {
        return Err("invalid package name".into());
    }
    let index = fetch_index()?;
    let release = choose_version(&index, name, version)?;
    install_registry_transaction(&release, &index)
}

fn check_reverse_dependencies(name: &str) -> Result<(), String> {
    let rows = installed().map_err(|e| e.to_string())?;
    let mut blockers = Vec::new();
    for (owner, version, _, _) in &rows {
        if owner == name {
            continue;
        }
        let manifest = read_manifest(&package_dir(owner, version))?;
        if let Some(requirement) = manifest.dependencies.get(name) {
            let req = VersionReq::parse(requirement).map_err(|e| e.to_string())?;
            if rows
                .iter()
                .filter(|(n, _, _, _)| n == name)
                .any(|(_, v, _, _)| Version::parse(v).map(|v| req.matches(&v)).unwrap_or(false))
            {
                blockers.push(format!("{owner}@{version} requires {name} {requirement}"));
            }
        }
    }
    if blockers.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "cannot remove {name}; installed packages depend on it:\n  - {}",
            blockers.join("\n  - ")
        ))
    }
}

fn remove_transaction(name: &str) -> Result<(), String> {
    if !valid_name(name) {
        return Err("invalid package name".into());
    }
    let _lock = TransactionLock::acquire()?;
    check_reverse_dependencies(name)?;
    let dir = packages_dir().join(name);
    if !dir.exists() {
        return Err(format!("package not installed: {name}"));
    }
    fs::remove_dir_all(&dir).map_err(|e| format!("cannot remove {}: {e}", dir.display()))?;
    let _ = append_history("remove", &[name.to_string()]);
    Ok(())
}

pub(crate) fn tui_remove(name: &str) -> Result<(), String> {
    remove_transaction(name)
}

fn doctor() -> Result<(), String> {
    let home = root();
    fs::create_dir_all(&home)
        .map_err(|e| format!("cannot create COLA home {}: {e}", home.display()))?;
    let probe = home.join(".rdza-write-test");
    fs::write(&probe, b"rdza").map_err(|e| format!("COLA home is not writable: {e}"))?;
    fs::remove_file(&probe).map_err(|e| e.to_string())?;
    println!("[ok] COLA home: {}", home.display());
    if home.join("install.lock").exists() {
        println!(
            "[warn] install.lock exists; a previous interrupted transaction may need manual review"
        );
    }
    match fetch_index() {
        Ok(index) => println!(
            "[ok] registry reachable ({} releases)",
            index.packages.len()
        ),
        Err(error) => println!("[warn] registry unavailable: {error}"),
    }
    if executable_on_path("pkg-config") || executable_on_path("pkgconf") {
        println!("[ok] pkg-config available");
    } else {
        println!("[warn] pkg-config/pkgconf not found; native library checks unavailable");
    }
    let rows = installed().map_err(|e| e.to_string())?;
    let mut problems = Vec::new();
    for (name, version, _, _) in &rows {
        match read_manifest(&package_dir(name, version)) {
            Ok(manifest) => {
                if let Err(error) = check_system_requirements(&manifest) {
                    problems.push(error);
                }
            }
            Err(error) => problems.push(format!("{name}@{version}: {error}")),
        }
    }
    if let Err(error) = check_installed_packages() {
        problems.push(error);
    }
    if problems.is_empty() {
        println!("[ok] {} installed package(s); dependencies and declared system requirements look healthy", rows.len());
        Ok(())
    } else {
        Err(format!(
            "doctor found problems:\n- {}",
            problems.join("\n- ")
        ))
    }
}

#[derive(Debug)]
struct LockedPackage {
    name: String,
    version: String,
    sha256: String,
}
#[derive(Debug)]
struct RdzaLockfile {
    manifest: String,
    package: Vec<LockedPackage>,
}

/// Lockfile w formacie COLA: blok lock plus powtarzane bloki package.
fn parse_lockfile(text: &str) -> Result<RdzaLockfile, String> {
    let document = format::parse(text).map_err(|e| format!("invalid rdza.lock: {e}"))?;
    let lock = document
        .block("lock")
        .ok_or("invalid rdza.lock: missing lock block; run cola lock to regenerate it")?;
    let mut package = Vec::new();
    for block in document.blocks_named("package") {
        package.push(LockedPackage {
            name: required_str(block, "name", "package")
                .map_err(|e| format!("invalid rdza.lock: {e}"))?,
            version: required_str(block, "version", "package")
                .map_err(|e| format!("invalid rdza.lock: {e}"))?,
            sha256: optional_str(block, "sha256").unwrap_or_default(),
        });
    }
    Ok(RdzaLockfile {
        manifest: required_str(lock, "manifest", "lock")
            .map_err(|e| format!("invalid rdza.lock: {e}"))?,
        package,
    })
}

fn serialize_lockfile(manifest_name: &str, registry: &str, releases: &[RegistryPackage]) -> String {
    let mut blocks = vec![format::Block {
        name: "lock".into(),
        assignments: vec![
            format::Assignment {
                key: "manifest".into(),
                value: format::Value::String(manifest_name.to_string()),
                line: 0,
            },
            format::Assignment {
                key: "registry".into(),
                value: format::Value::String(registry.to_string()),
                line: 0,
            },
        ],
        children: Vec::new(),
        line: 0,
    }];
    for release in releases {
        blocks.push(format::Block {
            name: "package".into(),
            assignments: vec![
                format::Assignment {
                    key: "name".into(),
                    value: format::Value::String(release.name.clone()),
                    line: 0,
                },
                format::Assignment {
                    key: "version".into(),
                    value: format::Value::String(release.version.clone()),
                    line: 0,
                },
                format::Assignment {
                    key: "sha256".into(),
                    value: format::Value::String(release.sha256.clone()),
                    line: 0,
                },
            ],
            children: Vec::new(),
            line: 0,
        });
    }
    format!(
        "# RDZA dependency lockfile; generated by cola lock.\n{}",
        format::serialize(&format::Document { blocks })
    )
}

fn sync_lockfile() -> Result<(), String> {
    let project = env::current_dir().map_err(|e| e.to_string())?;
    let manifest = read_manifest(&project)?;
    let path = project.join("rdza.lock");
    let text = fs::read_to_string(&path)
        .map_err(|e| format!("{}: {e}; run cola lock first", path.display()))?;
    let lock = parse_lockfile(&text)?;
    if lock.manifest != manifest.package.name {
        return Err(format!(
            "rdza.lock belongs to manifest '{}', not '{}'",
            lock.manifest, manifest.package.name
        ));
    }
    let index = fetch_index()?;
    let mut releases = Vec::new();
    for locked in &lock.package {
        let release = choose_version(&index, &locked.name, &format!("={}", locked.version))?;
        if !locked.sha256.is_empty() && locked.sha256 != release.sha256 {
            return Err(format!(
                "locked SHA-256 mismatch for {}@{}",
                locked.name, locked.version
            ));
        }
        releases.push(release);
    }
    let locked_index = RegistryIndex {
        packages: releases.clone(),
    };
    for (name, requirement) in &manifest.dependencies {
        choose_version(&locked_index, name, requirement)
            .map_err(|_| format!("rdza.lock is stale: it does not contain a compatible locked release for {name} {requirement}; run cola lock"))?;
    }
    let mut visiting = BTreeSet::new();
    let mut checked = BTreeSet::new();
    let mut plan = Vec::new();
    for release in &releases {
        preflight_release(
            release,
            &locked_index,
            &mut visiting,
            &mut checked,
            &mut plan,
        )?;
    }
    if releases.is_empty() {
        println!("Lockfile contains no dependencies.");
        return Ok(());
    }
    println!("Locked install plan:");
    for item in &plan {
        println!("  + {item}");
    }
    install_transaction(|| {
        for release in &releases {
            install_registry_release(release, &mut BTreeSet::new(), &locked_index)?;
        }
        Ok(())
    })?;
    println!("Project dependencies synchronized from rdza.lock.");
    Ok(())
}

fn write_lockfile() -> Result<(), String> {
    let project = env::current_dir().map_err(|e| e.to_string())?;
    let manifest = read_manifest(&project)?;
    let index = fetch_index()?;
    let mut visiting = BTreeSet::new();
    let mut checked = BTreeSet::new();
    let mut resolved = Vec::new();
    for (name, requirement) in &manifest.dependencies {
        let release = choose_version(&index, name, requirement)?;
        resolve_release_graph(&release, &index, &mut visiting, &mut checked, &mut resolved)?;
    }
    let output = serialize_lockfile(&manifest.package.name, &registry_url(), &resolved);
    let path = project.join("rdza.lock");
    fs::write(&path, output).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    println!("Wrote dependency lockfile: {}", path.display());
    Ok(())
}

fn usage() {
    if i18n::language() == "pl" {
        println!("COLA 0.3.0 — menedżer pakietów i aplikacji\n\nPAKIETY:\n  cola init [KATALOG]\n  cola install <PAKIET[@WERSJA]|ŚCIEŻKA|GIT_URL>\n  cola remove|uninstall <PAKIET>\n  cola update|upgrade [PAKIET]\n  cola search <TEKST>\n  cola info|show <PAKIET>\n  cola list|ls\n  cola refresh\n  cola plan <PAKIET[@WERSJA]>\n  cola tui                     # interaktywny menedżer pakietów\n  cola download <PAKIET[@WERSJA]>\n  cola outdated\n  cola check\n  cola doctor\n  cola audit [--json] [--strict] [--run]\n  cola translate routes|plan <SOURCE> <TARGET>\n  cola translate python2rust <INPUT.py> [OUTPUT.rs]\n  cola translate python2rust <INPUT.py> [OUTPUT.rs]\n  cola crypto <encrypt|decrypt> <PLIK> [--output PLIK]\n  cola lock\n  cola sync                      # install exact versions from rdza.lock\n  cola history\n  cola profile list|show|install <FILE>\n  cola freeze\n  cola cache list|clean\n  cola run <APLIKACJA> [ARGUMENTY...]\n  cola registry\n  cola repo list|add|remove\n  cola key list|add|remove\n  cola transport-tor on|off|status|test [socks5h://HOST:PORT]\n\nBUDOWANIE:\n  cola build [--system BACKEND] [--dir KATALOG]\n  cola clean [--system BACKEND] [--dir KATALOG]\n  cola odrdza <deps|configure|build|test|check|install|package|clean|rebuild> [--dir KATALOG]\n\nBackend OdRdza czyta konfigurację z OdRdza.rdza. Manifest pakietu jest w rdza.rdza.");
    } else {
        println!("COLA 0.3.0 — Rust package and application manager\n\nPACKAGES:\n  cola init [DIR]\n  cola install <PACKAGE[@VERSION]|PATH|GIT_URL>\n  cola remove|uninstall <PACKAGE>\n  cola update|upgrade [PACKAGE]\n  cola search <TEXT>\n  cola info|show <PACKAGE>\n  cola list|ls\n  cola tui                     # interactive package manager\n  cola download <PACKAGE[@VERSION]>\n  cola outdated\n  cola check\n  cola doctor\n  cola audit [--json] [--strict] [--run]\n  cola translate routes|plan <SOURCE> <TARGET>\n  cola crypto <encrypt|decrypt> <FILE> [--output FILE]\n  cola freeze\n  cola cache list|clean\n  cola run <APP> [ARGS...]\n  cola registry\n\nBUILDING:\n  cola build [--system BACKEND] [--dir DIR]\n  cola clean [--system BACKEND] [--dir DIR]\n  cola odrdza <deps|configure|build|test|check|install|package|clean|rebuild> [--dir DIR]\n\nOdRdza reads build actions from OdRdza.rdza. The package manifest is rdza.rdza.");
    }
}
fn main() {
    let mut args = env::args().skip(1);
    let Some(cmd) = args.next() else {
        usage();
        return;
    };
    let cmd = cmd.to_ascii_lowercase();
    let rest: Vec<String> = args.collect();
    match cmd.as_str() {
        "--help" | "-h" | "help" => usage(),
        "build" => build::build(&rest).unwrap_or_else(|e| fail(e)),
        "clean" => build::clean(&rest).unwrap_or_else(|e| fail(e)),
        "odrdza" => build::odrdza_action(&rest).unwrap_or_else(|e| fail(e)),
        "transport-tor" => transport_tor_command(&rest).unwrap_or_else(|e| fail(e)),
        "translate" => translations::run(&rest).unwrap_or_else(|e| fail(e)),
        "tui" | "ui" => tui::run().unwrap_or_else(|e| fail(e)),
        "init" => {
            let dir = rest
                .first()
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."));
            fs::create_dir_all(&dir).unwrap_or_else(|e| fail(e));
            let manifest = dir.join("rdza.rdza");
            if manifest.exists() {
                fail("rdza.rdza already exists");
            }
            let candidate = dir
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .replace(' ', "-");
            let name = if valid_name(&candidate) {
                candidate.as_str()
            } else {
                "my-package"
            };
            let body = format!("package {{\n    name = \"{name}\"\n    version = \"0.1.0\"\n    description = \"A COLA package\"\n    kind = \"library\"\n    language = \"rust\"\n}}\n");
            fs::write(&manifest, body).unwrap_or_else(|e| fail(e));
            println!(
                "{}",
                i18n::tr("created_manifest", &manifest.display().to_string())
            );
        }
        "install" => {
            let source = rest
                .first()
                .unwrap_or_else(|| fail("usage: cola install <PATH|GIT_URL|PACKAGE[@VERSION]>"));
            let mut visiting = BTreeSet::new();
            let result = (|| -> Result<(), String> {
                if Path::new(source).is_dir() {
                    let idx = fetch_index().ok();
                    let mut checked = BTreeSet::new();
                    let mut plan = Vec::new();
                    preflight_local(
                        Path::new(source),
                        idx.as_ref(),
                        &mut BTreeSet::new(),
                        &mut checked,
                        &mut plan,
                    )?;
                    println!(
                        "Install plan (dependencies first):\\n  {}",
                        plan.join("\\n  ")
                    );
                    install_transaction(|| {
                        install_local(Path::new(source), &mut visiting, idx.as_ref())
                    })
                } else if source.starts_with("https://")
                    || source.starts_with("ssh://")
                    || source.starts_with("git@")
                {
                    install_git(source, &mut visiting)
                } else {
                    let (name, req) = source.split_once('@').unwrap_or((source, "*"));
                    if !valid_name(name) {
                        Err("invalid package name".into())
                    } else {
                        let idx = fetch_index()?;
                        let release = choose_version(&idx, name, req)?;
                        install_registry_transaction(&release, &idx)
                    }
                }
            })();
            result.unwrap_or_else(|e| fail(e));
        }
        "remove" | "uninstall" => {
            let name = rest
                .first()
                .unwrap_or_else(|| fail("usage: cola remove <NAME>"));
            if !valid_name(name) {
                fail("invalid package name");
            }
            remove_transaction(name).unwrap_or_else(|e| fail(e));
            println!("{}", i18n::tr("removed", name));
        }
        "list" | "ls" => match installed() {
            Ok(rows) if rows.is_empty() => println!("No packages installed."),
            Ok(rows) => {
                for (n, v, k, d) in rows {
                    println!("{n} {v} [{k}]  {d}");
                }
            }
            Err(e) => fail(e),
        },
        "search" => {
            let query = rest.join(" ").to_lowercase();
            if query.is_empty() {
                fail("usage: cola search <TEXT>");
            }
            let idx = fetch_index().unwrap_or_else(|e| fail(e));
            let mut found: Vec<_> = idx
                .packages
                .iter()
                .filter(|p| {
                    format!("{} {} {}", p.name, p.version, p.description)
                        .to_lowercase()
                        .contains(&query)
                })
                .collect();
            found.sort_by(|a, b| a.name.cmp(&b.name).then(a.version.cmp(&b.version)));
            for p in found {
                println!("{} {}  {}", p.name, p.version, p.url);
            }
        }
        "info" | "show" => {
            let name = rest
                .first()
                .unwrap_or_else(|| fail("usage: cola info <NAME>"));
            let idx = fetch_index().unwrap_or_else(|e| fail(e));
            for p in idx.packages.iter().filter(|p| &p.name == name) {
                println!(
                    "{} {}\n{}\nURL: {}\nSHA-256: {}",
                    p.name, p.version, p.description, p.url, p.sha256
                );
            }
        }
        "registry" => println!("{}", i18n::tr("registry", &registry_url())),
        "repo" => repository_command(&rest).unwrap_or_else(|e| fail(e)),
        "key" => key_command(&rest).unwrap_or_else(|e| fail(e)),
        "download" => {
            let spec = rest
                .first()
                .unwrap_or_else(|| fail("usage: cola download <PACKAGE[@VERSION]>"));
            let path = download_package(spec).unwrap_or_else(|e| fail(e));
            println!("Downloaded to {}", path.display());
        }
        "refresh" => refresh_registry().unwrap_or_else(|e| fail(e)),
        "plan" => plan_package(
            rest.first()
                .unwrap_or_else(|| fail("usage: cola plan <PACKAGE[@VERSION]>")),
        )
        .unwrap_or_else(|e| fail(e)),
        "outdated" => list_outdated().unwrap_or_else(|e| fail(e)),
        "check" => check_installed_packages().unwrap_or_else(|e| fail(e)),
        "doctor" => doctor().unwrap_or_else(|e| fail(e)),
        "audit" => audit::run(&rest).unwrap_or_else(|e| fail(e)),
        "crypto" => crypto::run(&rest).unwrap_or_else(|e| fail(e)),
        "lock" => write_lockfile().unwrap_or_else(|e| fail(e)),
        "sync" => sync_lockfile().unwrap_or_else(|e| fail(e)),
        "history" => show_history().unwrap_or_else(|e| fail(e)),
        "profile" => profile_command(&rest).unwrap_or_else(|e| fail(e)),
        "freeze" => {
            let rows = installed().unwrap_or_else(|e| fail(e));
            for (name, version, _, _) in rows {
                println!("{name}=={version}");
            }
        }
        "cache" => cache_command(&rest).unwrap_or_else(|e| fail(e)),
        "run" => {
            let name = rest
                .first()
                .unwrap_or_else(|| fail("usage: cola run <APP> [ARGS...]"));
            run_app(name, &rest[1..]).unwrap_or_else(|e| fail(e));
        }
        "update" | "upgrade" => {
            let idx = fetch_index().unwrap_or_else(|e| fail(e));
            let rows = installed().unwrap_or_else(|e| fail(e));
            let wanted: BTreeSet<String> = if let Some(name) = rest.first() {
                [name.clone()].into_iter().collect()
            } else {
                rows.iter().map(|r| r.0.clone()).collect()
            };
            for name in wanted {
                let current = rows
                    .iter()
                    .filter(|r| r.0 == name)
                    .filter_map(|r| Version::parse(&r.1).ok())
                    .max();
                let release = choose_version(&idx, &name, "*").unwrap_or_else(|e| fail(e));
                let latest = Version::parse(&release.version).unwrap_or_else(|e| fail(e));
                if current.as_ref().map(|v| v >= &latest).unwrap_or(false) {
                    println!("{name} is up to date");
                    continue;
                }
                install_registry_transaction(&release, &idx).unwrap_or_else(|e| fail(e));
            }
        }
        other => {
            eprintln!("unknown command: {other}");
            usage();
            process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn package_entrypoint_rejects_parent_traversal() {
        let dir = tempfile::tempdir().unwrap();
        let outside_dir = tempfile::tempdir().unwrap();
        let outside = outside_dir.path().join("outside");
        fs::write(&outside, b"outside").unwrap();
        assert!(safe_package_path(
            dir.path(),
            Path::new("../rdza-outside-entrypoint-test"),
            "entrypoint"
        )
        .is_err());
        fs::remove_file(outside).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn package_entrypoint_rejects_symlink_escape() {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir().unwrap();
        let outside_dir = tempfile::tempdir().unwrap();
        let outside = outside_dir.path().join("outside");
        fs::write(&outside, b"outside").unwrap();
        symlink(&outside, dir.path().join("escape")).unwrap();
        assert!(safe_package_path(dir.path(), Path::new("escape"), "entrypoint").is_err());
        fs::remove_file(outside).unwrap();
    }

    #[test]
    fn package_entrypoint_accepts_regular_file_inside_package() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("app.py"), b"print('ok')").unwrap();
        assert_eq!(
            safe_package_path(dir.path(), Path::new("app.py"), "entrypoint").unwrap(),
            fs::canonicalize(dir.path().join("app.py")).unwrap()
        );
    }

    #[test]
    fn tor_proxy_requires_remote_dns_socks5h() {
        assert!(valid_tor_proxy("socks5h://127.0.0.1:9050"));
        assert!(!valid_tor_proxy("socks5://127.0.0.1:9050"));
        assert!(!valid_tor_proxy("http://127.0.0.1:9050"));
        assert!(!valid_tor_proxy("socks5h://"));
    }
    #[test]
    fn package_names_are_restricted() {
        assert!(valid_name("rust-tools_2"));
        assert!(!valid_name("../escape"));
        assert!(!valid_name(""));
    }
    #[test]
    fn semver_constraints_are_supported() {
        let req = VersionReq::parse("^1.2").unwrap();
        assert!(req.matches(&Version::parse("1.9.0").unwrap()));
        assert!(!req.matches(&Version::parse("2.0.0").unwrap()));
    }
    #[test]
    fn native_target_mapping_covers_termux_and_desktop() {
        assert_eq!(target_for("aarch64", "android"), "aarch64-linux-android");
        assert_eq!(target_for("aarch64", "linux"), "aarch64-unknown-linux-gnu");
        assert_eq!(target_for("x86_64", "windows"), "x86_64-pc-windows-msvc");
        assert_eq!(target_for("mips", "linux"), "unsupported-target");
    }
    #[test]
    fn manifest_requires_semver_and_name() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("rdza.rdza"),
            "package {\n    name = \"unit-test\"\n    version = \"1.0.0\"\n    kind = \"library\"\n    language = \"rust\"\n}\n",
        )
        .unwrap();
        let m = read_manifest(dir.path()).unwrap();
        assert_eq!(m.package.name, "unit-test");
    }
    #[test]
    fn registry_selects_highest_compatible_version() {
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
    #[test]
    fn manifest_rejects_invalid_dependency_constraints() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("rdza.rdza"),
            "package {\n    name = \"app\"\n    version = \"1.0.0\"\n}\ndependencies {\n    core = \"not-semver\"\n}\n",
        )
        .unwrap();
        assert!(read_manifest(dir.path())
            .unwrap_err()
            .contains("invalid version requirement"));
    }
    #[test]
    fn manifest_requires_runtime_and_entrypoint_for_script_apps() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("rdza.rdza"), "package {\n    name = \"script-app\"\n    version = \"1.0.0\"\n    kind = \"application\"\n    language = \"python\"\n}\napplication {\n    runtime = \"python3\"\n}\n").unwrap();
        assert!(read_manifest(dir.path())
            .unwrap_err()
            .contains("application.entrypoint"));
    }
    #[test]
    fn archive_validation_rejects_parent_directory_traversal() {
        use flate2::{write::GzEncoder, Compression};
        let encoder = GzEncoder::new(Vec::new(), Compression::default());
        let mut builder = tar::Builder::new(encoder);
        let mut header = tar::Header::new_gnu();
        let traversal = b"../outside.txt";
        header.as_mut_bytes()[..traversal.len()].copy_from_slice(traversal);
        header.as_mut_bytes()[traversal.len()] = 0;
        header.set_size(4);
        header.set_mode(0o644);
        header.set_cksum();
        builder.append(&header, &b"evil"[..]).unwrap();
        let encoder = builder.into_inner().unwrap();
        let bytes = encoder.finish().unwrap();
        assert!(validate_archive(&bytes)
            .unwrap_err()
            .contains("escapes package directory"));
    }
    #[test]
    fn manifest_parses_declared_host_requirements() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("rdza.rdza"), "package {\n    name = \"req-test\"\n    version = \"1.0.0\"\n}\nrequirements {\n    tools = [\"git\"]\n    runtimes = [\"python3\"]\n    libraries = [\"zlib\"]\n}\n").unwrap();
        let m = read_manifest(dir.path()).unwrap();
        assert_eq!(m.requirements.tools, vec!["git"]);
        assert_eq!(m.requirements.runtimes, vec!["python3"]);
        assert_eq!(m.requirements.libraries, vec!["zlib"]);
    }
    #[test]
    fn missing_host_tool_is_reported_before_install() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("rdza.rdza"), "package {\n    name = \"req-test\"\n    version = \"1.0.0\"\n}\nrequirements {\n    tools = [\"rdza-definitely-missing-tool-9f4d\"]\n}\n").unwrap();
        let manifest = read_manifest(dir.path()).unwrap();
        assert!(check_system_requirements(&manifest)
            .unwrap_err()
            .contains("rdza-definitely-missing-tool-9f4d"));
    }
    #[test]
    fn ed25519_verifier_accepts_rfc8032_test_vector() {
        let public = BASE64
            .decode("11qYAYKxCrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHURo=")
            .unwrap();
        let public: [u8; 32] = public.try_into().unwrap();
        let key = VerifyingKey::from_bytes(&public).unwrap();
        let signature = BASE64.decode("5VZDAMNgrHKQhuLMgG6CioSHfx645dl02HPgZSJJAVVfuIIVkKM7rMYeOXAc+bRr0lv18FlbviRlUUFDjnoQCw==").unwrap();
        let signature = Signature::from_slice(&signature).unwrap();
        assert!(key.verify(&[], &signature).is_ok());
    }
    #[test]
    fn manifest_defaults_and_dependencies_parse() {
        let m = parse_manifest(
            "package {\n    name = \"demo\"\n    version = \"0.2.0\"\n}\ndependencies {\n    core = \"^1.2\"\n}\n",
        )
        .unwrap();
        assert_eq!(m.package.kind, "library");
        assert_eq!(m.package.language, "rust");
        assert_eq!(m.dependencies.get("core").map(String::as_str), Some("^1.2"));
        assert!(parse_manifest("package {\n    version = \"1.0.0\"\n}\n").is_err());
    }

    #[test]
    fn legacy_toml_manifest_gets_rewrite_hint() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("rdza.toml"), "[package]\n").unwrap();
        let error = read_manifest(dir.path()).unwrap_err();
        assert!(error.contains("legacy"), "{error}");
        assert!(error.contains("rdza.rdza"), "{error}");
    }

    #[test]
    fn config_document_roundtrips_through_format() {
        let mut config =
            format::parse("registries {\n    default = \"https://example.test/index.json\"\n}\n")
                .unwrap();
        config
            .ensure_block("transport")
            .set("tor", format::Value::Bool(true));
        config.ensure_block("transport").set(
            "proxy",
            format::Value::String("socks5h://127.0.0.1:9050".into()),
        );
        config
            .ensure_block("trusted_keys")
            .set("main", format::Value::String("AAAA".into()));
        let again = format::parse(&format::serialize(&config)).unwrap();
        assert_eq!(
            again.block("transport").unwrap().get_bool("tor"),
            Some(true)
        );
        assert_eq!(
            again.block("trusted_keys").unwrap().get_str("main"),
            Some("AAAA")
        );
        assert_eq!(
            again.block("registries").unwrap().get_str("default"),
            Some("https://example.test/index.json")
        );
    }

    #[test]
    fn lockfile_roundtrips_through_format() {
        let releases = vec![RegistryPackage {
            name: "core".into(),
            version: "1.2.3".into(),
            url: "https://example.test/core.tgz".into(),
            sha256: "a".repeat(64),
            description: String::new(),
        }];
        let text = serialize_lockfile("demo", "https://example.test/index.json", &releases);
        let lock = parse_lockfile(&text).unwrap();
        assert_eq!(lock.manifest, "demo");
        assert_eq!(lock.package.len(), 1);
        assert_eq!(lock.package[0].name, "core");
        assert_eq!(lock.package[0].version, "1.2.3");
    }

    #[test]
    fn profile_parses_packages() {
        let profile = parse_profile(
            "profile {\n    name = \"dev\"\n    packages = [\"core\", \"tools@^2\"]\n}\n",
        )
        .unwrap();
        assert_eq!(profile.name, "dev");
        assert_eq!(profile.packages, vec!["core", "tools@^2"]);
    }

    #[test]
    fn sha256_is_stable() {
        assert_eq!(
            sha256(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
// CI parser repair: keep this source file on the OdRdza integration branch.
