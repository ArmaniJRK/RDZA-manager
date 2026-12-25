mod build;
use flate2::read::GzDecoder;
use reqwest::blocking::Client;
use semver::{Version, VersionReq};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    io::{self, Cursor, Read},
    path::{Component, Path, PathBuf},
    process::{self, Command},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use xz2::read::XzDecoder;
use zstd::stream::read::Decoder as ZstdDecoder;

#[derive(Debug, Deserialize, Clone)]
struct Manifest {
    package: Package,
    #[serde(default)]
    application: Option<Application>,
    #[serde(default)]
    dependencies: BTreeMap<String, String>,
}
#[derive(Debug, Deserialize, Clone)]
struct Package {
    name: String,
    version: String,
    #[serde(default)]
    description: String,
    #[serde(default = "default_kind")]
    kind: String,
    #[serde(default = "default_language")]
    language: String,
    #[serde(rename = "rust-version", default)]
    rust_version: Option<String>,
    #[serde(default)]
    target: Option<String>,
}
#[derive(Debug, Deserialize, Clone)]
struct Application {
    #[serde(default)]
    bin: Option<String>,
    #[serde(default)]
    entrypoint: Option<String>,
    #[serde(default)]
    runtime: Option<String>,
}
#[derive(Debug, Deserialize)]
struct RegistryIndex {
    packages: Vec<RegistryPackage>,
}
#[derive(Debug, Deserialize, Clone)]
struct RegistryPackage {
    name: String,
    version: String,
    url: String,
    sha256: String,
    #[serde(default)]
    description: String,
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
    eprintln!("rdza: {message}");
    process::exit(1);
}
fn valid_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.as_bytes()[0].is_ascii_alphanumeric()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'+'))
        && s != "."
        && s != ".."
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
fn ensure_storage_dir(path: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(path)
        .map_err(|e| format!("cannot create storage directory {}: {e}", path.display()))?;
    let metadata = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(format!("unsafe storage directory: {}", path.display()));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o700))
            .map_err(|e| format!("cannot restrict storage permissions: {e}"))?;
    }
    fs::canonicalize(path).map_err(|e| e.to_string())
}
fn package_dir(name: &str, version: &str) -> Result<PathBuf, String> {
    if !valid_name(name) {
        return Err("invalid package name".into());
    }
    Version::parse(version).map_err(|_| "invalid package version".to_string())?;
    let home = ensure_storage_dir(&root())?;
    let base = ensure_storage_dir(&home.join("packages"))?;
    let parent = base.join(name);
    fs::create_dir_all(&parent).map_err(|e| e.to_string())?;
    let metadata = fs::symlink_metadata(&parent).map_err(|e| e.to_string())?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(format!("unsafe package directory: {}", parent.display()));
    }
    let canonical_parent = fs::canonicalize(&parent).map_err(|e| e.to_string())?;
    if !canonical_parent.starts_with(&base) {
        return Err("package directory escapes RDZA storage".into());
    }
    let destination = canonical_parent.join(version);
    if let Ok(metadata) = fs::symlink_metadata(&destination) {
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(format!(
                "unsafe package destination: {}",
                destination.display()
            ));
        }
    }
    Ok(destination)
}
const MAX_DOWNLOAD_BYTES: u64 = 128 * 1024 * 1024;
const MAX_ARCHIVE_ENTRIES: usize = 50_000;
const MAX_UNPACKED_BYTES: u64 = 512 * 1024 * 1024;
fn valid_https_url(value: &str) -> Result<reqwest::Url, String> {
    let url = reqwest::Url::parse(value).map_err(|e| format!("invalid URL: {e}"))?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err("only HTTPS URLs without embedded credentials are allowed".into());
    }
    Ok(url)
}
fn valid_relative_entrypoint(value: &str) -> Result<PathBuf, String> {
    let path = Path::new(value);
    if value.is_empty()
        || value.contains('\\')
        || value.chars().any(char::is_control)
        || path.is_absolute()
        || path
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
    {
        return Err("application.entrypoint must be a safe relative path".into());
    }
    Ok(path.to_path_buf())
}
fn config_path() -> PathBuf {
    root().join("config.toml")
}
fn registry_url() -> String {
    if let Ok(url) = env::var("RDZA_REGISTRY") {
        return url;
    }
    fs::read_to_string(config_path())
        .ok()
        .and_then(|s| toml::from_str::<BTreeMap<String, String>>(&s).ok())
        .and_then(|m| m.get("registry").cloned())
        .unwrap_or_else(|| {
            "https://raw.githubusercontent.com/ArmaniJRK/RDZA-manager/main/registry/index.json"
                .into()
        })
}
fn client() -> Client {
    Client::builder()
        .user_agent(concat!("rdza/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(120))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap_or_else(|e| fail(e))
}
fn read_manifest(path: &Path) -> Result<Manifest, String> {
    let text = fs::read_to_string(path.join("rdza.toml"))
        .map_err(|e| format!("{}: {e}", path.join("rdza.toml").display()))?;
    let m: Manifest = toml::from_str(&text).map_err(|e| format!("invalid rdza.toml: {e}"))?;
    if !valid_name(&m.package.name) {
        return Err("invalid package.name".into());
    }
    Version::parse(&m.package.version)
        .map_err(|_| "package.version must be semantic version (e.g. 1.2.3)".to_string())?;
    if !["library", "application", "plugin", "runtime"].contains(&m.package.kind.as_str()) {
        return Err(format!("unsupported package.kind: {}", m.package.kind));
    }
    if !["rust", "python", "node", "kotlin", "c", "native"].contains(&m.package.language.as_str()) {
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
            .ok_or("application packages must declare [application]")?;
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
#[derive(Default)]
struct CopyBudget {
    entries: usize,
    bytes: u64,
}
fn copy_tree_inner(
    from: &Path,
    to: &Path,
    budget: &mut CopyBudget,
    depth: usize,
) -> io::Result<()> {
    if depth > 128 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "package directory nesting exceeds 128 levels",
        ));
    }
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
        budget.entries += 1;
        if budget.entries > MAX_ARCHIVE_ENTRIES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "package contains too many filesystem entries",
            ));
        }
        if ty.is_dir() {
            copy_tree_inner(&path, &dest, budget, depth + 1)?;
        } else if ty.is_file() {
            let size = entry.metadata()?.len();
            budget.bytes = budget.bytes.checked_add(size).ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "package size overflow")
            })?;
            if budget.bytes > MAX_UNPACKED_BYTES {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "package exceeds the 512 MiB installation limit",
                ));
            }
            fs::copy(&path, &dest)?;
        }
    }
    Ok(())
}
fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    copy_tree_inner(from, to, &mut CopyBudget::default(), 0)
}
fn installed() -> io::Result<Vec<(String, String, String, String)>> {
    let mut rows = Vec::new();
    let base = ensure_storage_dir(&packages_dir()).map_err(io::Error::other)?;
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
fn download(url: &str) -> Result<Vec<u8>, String> {
    let parsed = valid_https_url(url)?;
    let response = client()
        .get(parsed)
        .send()
        .map_err(|e| format!("download failed: {e}"))?;
    if response.status().is_redirection() {
        return Err("HTTP redirects are disabled for package downloads".into());
    }
    let mut response = response
        .error_for_status()
        .map_err(|e| format!("HTTP error: {e}"))?;
    if response
        .content_length()
        .is_some_and(|size| size > MAX_DOWNLOAD_BYTES)
    {
        return Err("download exceeds the 128 MiB safety limit".into());
    }
    let mut bytes = Vec::new();
    response
        .take(MAX_DOWNLOAD_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_DOWNLOAD_BYTES {
        return Err("download exceeds the 128 MiB safety limit".into());
    }
    Ok(bytes)
}
fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn temp_dir(label: &str) -> Result<PathBuf, String> {
    let base = ensure_storage_dir(&root().join("tmp"))?;
    let safe_label = if valid_name(label) { label } else { "package" };
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = base.join(format!("{safe_label}-{}-{nonce}", process::id()));
    fs::create_dir(&path).map_err(|e| format!("cannot create private temporary directory: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700))
            .map_err(|e| format!("cannot restrict temporary directory permissions: {e}"))?;
    }
    let canonical = fs::canonicalize(&path).map_err(|e| e.to_string())?;
    if !canonical.starts_with(&base) {
        let _ = fs::remove_dir_all(&canonical);
        return Err("temporary directory escaped RDZA storage".into());
    }
    Ok(canonical)
}
#[derive(Clone, Copy)]
enum ArchiveCompression {
    Tar,
    Gzip,
    Xz,
    Zstd,
}
fn compression_from_suffix(name: &str) -> Result<ArchiveCompression, String> {
    if name.ends_with(".tar") {
        Ok(ArchiveCompression::Tar)
    } else if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
        Ok(ArchiveCompression::Gzip)
    } else if name.ends_with(".tar.xz") {
        Ok(ArchiveCompression::Xz)
    } else if name.ends_with(".tar.zst") || name.ends_with(".tar.zstd") {
        Ok(ArchiveCompression::Zstd)
    } else {
        Err(format!("unsupported archive format: {name}"))
    }
}
fn read_bounded<R: Read>(reader: R, limit: u64) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    reader
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > limit {
        return Err("archive expands beyond the 512 MiB safety limit".into());
    }
    Ok(bytes)
}
fn decode_tar_payload(bytes: &[u8], compression: ArchiveCompression) -> Result<Vec<u8>, String> {
    if bytes.len() as u64 > MAX_DOWNLOAD_BYTES {
        return Err("compressed archive exceeds the 128 MiB safety limit".into());
    }
    match compression {
        ArchiveCompression::Tar => {
            if bytes.len() as u64 > MAX_UNPACKED_BYTES {
                return Err("tar archive exceeds the 512 MiB safety limit".into());
            }
            Ok(bytes.to_vec())
        }
        ArchiveCompression::Gzip => read_bounded(GzDecoder::new(bytes), MAX_UNPACKED_BYTES),
        ArchiveCompression::Xz => read_bounded(XzDecoder::new(bytes), MAX_UNPACKED_BYTES),
        ArchiveCompression::Zstd => {
            let decoder =
                ZstdDecoder::new(bytes).map_err(|e| format!("invalid zstd archive: {e}"))?;
            read_bounded(decoder, MAX_UNPACKED_BYTES)
        }
    }
}
fn validate_tar_payload(tar_bytes: &[u8]) -> Result<(), String> {
    let mut archive = tar::Archive::new(Cursor::new(tar_bytes));
    let entries = archive
        .entries()
        .map_err(|e| format!("invalid package archive: {e}"))?;
    let mut count = 0usize;
    let mut total_size = 0u64;
    for entry in entries {
        let entry = entry.map_err(|e| format!("invalid package archive entry: {e}"))?;
        count += 1;
        if count > MAX_ARCHIVE_ENTRIES {
            return Err("archive contains too many entries".into());
        }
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
        if !(kind.is_file() || kind.is_dir()) {
            return Err(format!(
                "unsupported special archive entry: {}",
                path.display()
            ));
        }
        let size = entry
            .header()
            .size()
            .map_err(|e| format!("invalid archive entry size: {e}"))?;
        total_size = total_size
            .checked_add(size)
            .ok_or("archive size overflow")?;
        if total_size > MAX_UNPACKED_BYTES {
            return Err("archive expands beyond the 512 MiB safety limit".into());
        }
    }
    Ok(())
}
fn unpack_tar_payload(
    tar_bytes: &[u8],
    dest: &Path,
    flatten_single_root: bool,
) -> Result<(), String> {
    validate_tar_payload(tar_bytes)?;
    fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    let mut archive = tar::Archive::new(Cursor::new(tar_bytes));
    archive
        .unpack(dest)
        .map_err(|e| format!("unsafe or invalid package archive: {e}"))?;
    if flatten_single_root {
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
    }
    Ok(())
}
fn validate_archive(bytes: &[u8]) -> Result<(), String> {
    let tar_bytes = decode_tar_payload(bytes, ArchiveCompression::Gzip)?;
    validate_tar_payload(&tar_bytes)
}
fn unpack_archive(bytes: &[u8], dest: &Path) -> Result<(), String> {
    let tar_bytes = decode_tar_payload(bytes, ArchiveCompression::Gzip)?;
    unpack_tar_payload(&tar_bytes, dest, true)
}

fn read_local_file_limited(path: &Path) -> Result<Vec<u8>, String> {
    let file = fs::File::open(path).map_err(|e| format!("cannot open {}: {e}", path.display()))?;
    read_bounded(file, MAX_DOWNLOAD_BYTES)
}
fn parse_ar_members(bytes: &[u8]) -> Result<BTreeMap<String, &[u8]>, String> {
    if !bytes.starts_with(b"!<arch>\n") {
        return Err("invalid Debian package: missing ar archive signature".into());
    }
    let mut members = BTreeMap::new();
    let mut offset = 8usize;
    while offset < bytes.len() {
        let header_end = offset.checked_add(60).ok_or("ar header offset overflow")?;
        if header_end > bytes.len() {
            return Err("truncated Debian ar header".into());
        }
        let header = &bytes[offset..header_end];
        if &header[58..60] != b"`\n" {
            return Err("invalid Debian ar member header".into());
        }
        let raw_name = std::str::from_utf8(&header[..16])
            .map_err(|_| "invalid ar member name")?
            .trim();
        if raw_name.is_empty() || raw_name.starts_with("#1/") || raw_name == "//" {
            return Err("unsupported extended ar member name".into());
        }
        let name = raw_name.strip_suffix('/').unwrap_or(raw_name).to_string();
        let size_text = std::str::from_utf8(&header[48..58])
            .map_err(|_| "invalid ar member size")?
            .trim();
        if size_text.is_empty() || !size_text.bytes().all(|b| b.is_ascii_digit()) {
            return Err("invalid ar member size".into());
        }
        let size: usize = size_text.parse().map_err(|_| "ar member size overflow")?;
        let data_start = header_end;
        let data_end = data_start
            .checked_add(size)
            .ok_or("ar member size overflow")?;
        if data_end > bytes.len() {
            return Err(format!("truncated Debian ar member: {name}"));
        }
        if members
            .insert(name.clone(), &bytes[data_start..data_end])
            .is_some()
        {
            return Err(format!("duplicate Debian ar member: {name}"));
        }
        offset = data_end
            .checked_add(size % 2)
            .ok_or("ar padding offset overflow")?;
        if offset > bytes.len() {
            return Err("missing Debian ar padding byte".into());
        }
    }
    Ok(members)
}
fn deb_member<'m, 'b>(
    members: &'m BTreeMap<String, &'b [u8]>,
    prefix: &str,
) -> Result<(&'m str, &'b [u8]), String> {
    let mut matches = members.iter().filter(|(name, _)| name.starts_with(prefix));
    let found = matches
        .next()
        .ok_or_else(|| format!("Debian package is missing {prefix}"))?;
    if matches.next().is_some() {
        return Err(format!("Debian package contains multiple {prefix} members"));
    }
    Ok((found.0.as_str(), *found.1))
}

fn deb_control_text(tar_bytes: &[u8]) -> Result<String, String> {
    validate_tar_payload(tar_bytes)?;
    let mut archive = tar::Archive::new(Cursor::new(tar_bytes));
    let entries = archive
        .entries()
        .map_err(|e| format!("invalid Debian control archive: {e}"))?;
    let mut found = None;
    for entry in entries {
        let mut entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path().map_err(|e| e.to_string())?;
        let parts: Vec<_> = path
            .components()
            .filter_map(|c| match c {
                Component::CurDir => None,
                Component::Normal(v) => Some(v.to_string_lossy().to_string()),
                _ => Some(String::new()),
            })
            .collect();
        if parts.len() == 1 && parts[0] == "control" && entry.header().entry_type().is_file() {
            if found.is_some() {
                return Err("duplicate control file in Debian package".into());
            }
            let bytes = read_bounded(&mut entry, 1024 * 1024)?;
            found = Some(String::from_utf8(bytes).map_err(|_| "Debian control file is not UTF-8")?);
        }
    }
    found.ok_or_else(|| "Debian package does not contain a control file".into())
}
fn parse_deb_fields(text: &str) -> BTreeMap<String, String> {
    let mut fields = BTreeMap::new();
    let mut current: Option<String> = None;
    for line in text.lines() {
        if line.starts_with(' ') || line.starts_with('\t') {
            if let Some(key) = &current {
                let value = fields.entry(key.clone()).or_insert_with(String::new);
                value.push(' ');
                value.push_str(line.trim());
            }
        } else if let Some((key, value)) = line.split_once(':') {
            let key = key.trim().to_ascii_lowercase();
            if !key.is_empty() {
                fields.insert(key.clone(), value.trim().to_string());
                current = Some(key);
            }
        } else {
            current = None;
        }
    }
    fields
}
fn debian_semver_version(debian_version: &str) -> String {
    let original = debian_version.trim();
    let (epoch, remainder) = original.split_once(':').unwrap_or(("0", original));
    let epoch = if epoch.bytes().all(|b| b.is_ascii_digit()) {
        epoch
    } else {
        "0"
    };
    let (upstream, _) = remainder.split_once('-').unwrap_or((remainder, "0"));
    let mut numbers = Vec::new();
    for component in upstream.split('.').take(3) {
        let digits: String = component
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        if digits.is_empty() {
            break;
        }
        numbers.push(digits.parse::<u64>().unwrap_or(0));
    }
    if numbers.is_empty() {
        numbers.push(0);
    }
    while numbers.len() < 3 {
        numbers.push(0);
    }
    let fingerprint = &sha256(original.as_bytes())[..12];
    format!(
        "{}.{}.{}+deb.e{}.v{}",
        numbers[0], numbers[1], numbers[2], epoch, fingerprint
    )
}
fn deb_host_architecture() -> &'static str {
    match env::consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        "arm" => "armhf",
        "x86" => "i386",
        _ => "unsupported",
    }
}

fn install_deb_file(path: &Path, visiting: &mut BTreeSet<String>) -> Result<(), String> {
    let bytes = read_local_file_limited(path)?;
    let members = parse_ar_members(&bytes)?;
    if members.get("debian-binary").copied() != Some(&b"2.0\n"[..]) {
        return Err("unsupported Debian package format (expected debian-binary 2.0)".into());
    }
    let (control_name, control_compressed) = deb_member(&members, "control.tar")?;
    let control_tar =
        decode_tar_payload(control_compressed, compression_from_suffix(control_name)?)?;
    let control_text = deb_control_text(&control_tar)?;
    let fields = parse_deb_fields(&control_text);
    let name = fields
        .get("package")
        .ok_or("Debian control file is missing Package")?;
    let original_version = fields
        .get("version")
        .ok_or("Debian control file is missing Version")?;
    if !valid_name(name) {
        return Err(format!("unsupported Debian package name: {name}"));
    }
    let architecture = fields
        .get("architecture")
        .map(String::as_str)
        .unwrap_or("all");
    if architecture != "all" && architecture != deb_host_architecture() {
        return Err(format!(
            "Debian architecture '{architecture}' does not match host '{}'",
            deb_host_architecture()
        ));
    }
    let (data_name, data_compressed) = deb_member(&members, "data.tar")?;
    let data_tar = decode_tar_payload(data_compressed, compression_from_suffix(data_name)?)?;
    let temp = temp_dir("deb-package")?;
    let result = (|| -> Result<(), String> {
        unpack_tar_payload(&data_tar, &temp, false)?;
        let manifest_path = temp.join("rdza.toml");
        if manifest_path.exists() {
            return Err("Debian data archive already contains rdza.toml; refusing to overwrite package metadata".into());
        }
        let version = debian_semver_version(original_version);
        let description = fields
            .get("description")
            .cloned()
            .unwrap_or_else(|| format!("Debian package {name}"));
        let quoted_name = serde_json::to_string(name).map_err(|e| e.to_string())?;
        let quoted_description = serde_json::to_string(&format!(
            "{description} (Debian version {original_version}, arch {architecture})"
        ))
        .map_err(|e| e.to_string())?;
        let quoted_version = serde_json::to_string(&version).map_err(|e| e.to_string())?;
        let quoted_target = serde_json::to_string(host_target()).map_err(|e| e.to_string())?;
        let manifest = format!(
            "[package]\nname = {quoted_name}\nversion = {quoted_version}\ndescription = {quoted_description}\nkind = \"library\"\nlanguage = \"native\"\ntarget = {quoted_target}\n"
        );
        fs::write(&manifest_path, manifest).map_err(|e| e.to_string())?;
        fs::write(temp.join(".rdza-deb-version"), original_version).map_err(|e| e.to_string())?;
        install_local(&temp, visiting, None)?;
        println!("Debian maintainer scripts were not executed; package files are stored under RDZA_HOME.");
        Ok(())
    })();
    let _ = fs::remove_dir_all(&temp);
    result
}
fn install_archive_file(path: &Path, visiting: &mut BTreeSet<String>) -> Result<(), String> {
    let name = path
        .file_name()
        .and_then(|v| v.to_str())
        .ok_or("invalid archive file name")?;
    let compression = compression_from_suffix(name)?;
    let bytes = read_local_file_limited(path)?;
    let tar_bytes = decode_tar_payload(&bytes, compression)?;
    let temp = temp_dir("tar-package")?;
    let result = (|| -> Result<(), String> {
        unpack_tar_payload(&tar_bytes, &temp, true)?;
        let index = fetch_index().ok();
        install_local(&temp, visiting, index.as_ref())
    })();
    let _ = fs::remove_dir_all(&temp);
    result
}
fn fetch_index() -> Result<RegistryIndex, String> {
    let bytes = download(&registry_url())?;
    let index: RegistryIndex =
        serde_json::from_slice(&bytes).map_err(|e| format!("invalid registry index JSON: {e}"))?;
    if index.packages.len() > 100_000 {
        return Err("registry index contains too many packages".into());
    }
    Ok(index)
}
fn validate_registry_release(release: &RegistryPackage) -> Result<(), String> {
    if !valid_name(&release.name) {
        return Err("registry contains an invalid package name".into());
    }
    Version::parse(&release.version)
        .map_err(|_| "registry contains an invalid package version".to_string())?;
    valid_https_url(&release.url)?;
    if release.sha256.len() != 64 || !release.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!(
            "registry contains an invalid SHA-256 for {} {}",
            release.name, release.version
        ));
    }
    Ok(())
}
fn choose_version(
    index: &RegistryIndex,
    name: &str,
    requirement: &str,
) -> Result<RegistryPackage, String> {
    let req = VersionReq::parse(requirement)
        .map_err(|e| format!("invalid version requirement '{requirement}': {e}"))?;
    let mut candidates = Vec::new();
    for release in index.packages.iter().filter(|p| p.name == name) {
        validate_registry_release(release)?;
        let version = Version::parse(&release.version).map_err(|e| e.to_string())?;
        if req.matches(&version) {
            candidates.push((version, release));
        }
    }
    candidates
        .into_iter()
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, release)| release.clone())
        .ok_or_else(|| format!("no registry release found for {name} {requirement}"))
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
    let dest = package_dir(&name, &version)?;
    if dest.exists() {
        println!("Already installed: {identity}");
        return Ok(());
    }
    if manifest.package.kind == "application"
        && manifest.package.language == "rust"
        && env::var("RDZA_ALLOW_PACKAGE_BUILD").as_deref() != Ok("1")
    {
        return Err(format!("installing {identity} requires executing Cargo build scripts; set RDZA_ALLOW_PACKAGE_BUILD=1 only for trusted packages"));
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
    println!("Installed {identity} [{}]", manifest.package.kind);
    visiting.remove(&identity);
    Ok(())
}
fn install_registry_release(
    release: &RegistryPackage,
    visiting: &mut BTreeSet<String>,
    index: &RegistryIndex,
) -> Result<(), String> {
    validate_registry_release(release)?;
    let dest = package_dir(&release.name, &release.version)?;
    if dest.exists() {
        return Ok(());
    }
    let bytes = download(&release.url)?;
    let expected = release.sha256.to_ascii_lowercase();
    if sha256(&bytes) != expected {
        return Err(format!(
            "SHA-256 verification failed for {} {}",
            release.name, release.version
        ));
    }
    let temp = temp_dir(&release.name)?;
    let result = (|| -> Result<(), String> {
        unpack_archive(&bytes, &temp)?;
        let manifest = read_manifest(&temp)?;
        if manifest.package.name != release.name || manifest.package.version != release.version {
            return Err("registry metadata does not match package manifest".into());
        }
        install_local(&temp, visiting, Some(index))
    })();
    let _ = fs::remove_dir_all(&temp);
    result
}
fn install_git(url: &str, visiting: &mut BTreeSet<String>) -> Result<(), String> {
    valid_https_url(url).map_err(|_| {
        "Git package sources must use HTTPS without embedded credentials".to_string()
    })?;
    let temp = temp_dir("git-package")?;
    let result = (|| -> Result<(), String> {
        let status = Command::new("git")
            .args([
                "-c",
                "protocol.ext.allow=never",
                "-c",
                "protocol.file.allow=never",
                "-c",
                "protocol.ssh.allow=never",
                "-c",
                "http.followRedirects=false",
                "clone",
                "--depth",
                "1",
                "--no-recurse-submodules",
                url,
                temp.to_str().ok_or("invalid temporary path")?,
            ])
            .status()
            .map_err(|e| format!("cannot start git: {e}"))?;
        if !status.success() {
            return Err("git clone failed".into());
        }
        let index = fetch_index().ok();
        install_local(&temp, visiting, index.as_ref())
    })();
    let _ = fs::remove_dir_all(&temp);
    result
}
fn resolve_app_entrypoint(package_dir: &Path, entrypoint: &str) -> Result<PathBuf, String> {
    let relative = valid_relative_entrypoint(entrypoint)?;
    let root = fs::canonicalize(package_dir).map_err(|e| e.to_string())?;
    let candidate = fs::canonicalize(root.join(relative))
        .map_err(|e| format!("application entrypoint is missing: {e}"))?;
    if !candidate.starts_with(&root) || !candidate.is_file() {
        return Err(
            "application entrypoint must resolve to a file inside its package directory".into(),
        );
    }
    Ok(candidate)
}
fn valid_runtime(runtime: &str) -> bool {
    !runtime.is_empty()
        && runtime.len() <= 64
        && runtime.as_bytes()[0].is_ascii_alphanumeric()
        && runtime
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'+'))
        && runtime != "."
        && runtime != ".."
}
fn run_app(name: &str, args: &[String]) -> Result<(), String> {
    if !valid_name(name) {
        return Err("invalid application name".into());
    }
    let rows = installed().map_err(|e| e.to_string())?;
    let (_, version, _, _) = rows
        .iter()
        .rev()
        .find(|(n, _, k, _)| n == name && k == "application")
        .ok_or_else(|| format!("application not installed: {name}"))?;
    let dir = package_dir(name, version)?;
    let manifest = read_manifest(&dir)?;
    let app = manifest
        .application
        .ok_or("application manifest section is required")?;
    let (program, mut command_args): (String, Vec<String>) = if manifest.package.language == "rust"
    {
        let bin = app.bin.unwrap_or_else(|| name.replace('-', "_"));
        if !valid_name(&bin) {
            return Err("application.bin must be a simple executable name".into());
        }
        let executable = resolve_app_entrypoint(&dir, &format!("target/release/{bin}"))?;
        (executable.to_string_lossy().into_owned(), Vec::new())
    } else if manifest.package.language == "native" {
        let entry = app
            .entrypoint
            .ok_or("native application requires application.entrypoint")?;
        let executable = resolve_app_entrypoint(&dir, &entry)?;
        (executable.to_string_lossy().into_owned(), Vec::new())
    } else {
        let runtime = app.runtime.ok_or("application.runtime is required")?;
        if !valid_runtime(&runtime) {
            return Err(
                "application.runtime must be a command name without arguments or a path".into(),
            );
        }
        let entry = app.entrypoint.ok_or("application.entrypoint is required")?;
        let executable = resolve_app_entrypoint(&dir, &entry)?;
        (runtime, vec![executable.to_string_lossy().into_owned()])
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
fn command_available(name: &str) -> bool {
    Command::new("sh")
        .args(["-c", "command -v \"$1\" >/dev/null 2>&1", "rdza-doctor", name])
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}
fn runtime_doctor() -> Result<(), String> {
    println!("RDZA Runtime Doctor");
    println!("Platform: {} / {}", env::consts::OS, env::consts::ARCH);
    println!("Target: {}", host_target());
    let mut missing = Vec::new();
    for tool in ["rustc", "cargo", "clang", "pkg-config", "git"] {
        if command_available(tool) { println!("[OK] {tool}"); }
        else { println!("[MISSING] {tool}"); missing.push(tool); }
    }
    if command_available("pkg-config") {
        let lzma = Command::new("pkg-config").args(["--exists", "liblzma"]).status()
            .map(|status| status.success()).unwrap_or(false);
        if lzma { println!("[OK] liblzma development files"); }
        else { println!("[MISSING] liblzma development files (needed by xz2)"); missing.push("liblzma"); }
    }
    println!("Optional application runtimes:");
    for tool in ["python3", "node", "npm", "java", "kotlinc", "cmake", "make"] {
        println!("[{}] {tool}", if command_available(tool) { "OK" } else { "OPTIONAL / NOT FOUND" });
    }
    if env::consts::OS == "android" {
        println!("Termux hint: pkg install rust clang pkg-config liblzma git");
    } else if env::consts::OS == "linux" {
        println!("Debian/Ubuntu hint: sudo apt-get install build-essential pkg-config liblzma-dev git");
    }
    if missing.is_empty() { println!("RDZA build prerequisites look complete."); Ok(()) }
    else { Err(format!("missing required build prerequisites: {}", missing.join(", "))) }
}
fn usage() {
    println!("rdza 0.3.0 — Rust package & application manager\n\nUSAGE:\n  rdza init [DIR]\n  rdza install <PATH|FILE.deb|FILE.tar|FILE.tar.gz|GIT_URL|PACKAGE[@VERSION]>\n  rdza update [PACKAGE]\n  rdza remove <NAME>\n  rdza list\n  rdza search <TEXT>\n  rdza info <NAME>\n  rdza run <APP> [ARGS...]\n  rdza registry\n  rdza doctor\n  rdza build [--system BACKEND] [--dir DIR] [-- BACKEND_ARGS...]\n  rdza clean [--system BACKEND] [--dir DIR]\n\nRegistry index format: {{\"packages\":[{{\"name\":\"demo\",\"version\":\"1.0.0\",\"url\":\"https://...tar.gz\",\"sha256\":\"64-hex-digits\"}}]}}");
}
fn main() {
    let mut args = env::args().skip(1);
    let Some(cmd) = args.next() else {
        usage();
        return;
    };
    let rest: Vec<String> = args.collect();
    match cmd.as_str() {
        "--help" | "-h" | "help" => usage(),
        "init" => {
            let dir = rest
                .first()
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."));
            fs::create_dir_all(&dir).unwrap_or_else(|e| fail(e));
            let manifest = dir.join("rdza.toml");
            if manifest.exists() {
                fail("rdza.toml already exists");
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
            let body = format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\ndescription = \"A RDZA package\"\nkind = \"library\"\nlanguage = \"rust\"\n");
            fs::write(&manifest, body).unwrap_or_else(|e| fail(e));
            println!("Created {}", manifest.display());
        }
        "install" => {
            let source = rest.first().unwrap_or_else(|| fail("usage: rdza install <PATH|FILE.deb|FILE.tar|FILE.tar.gz|GIT_URL|PACKAGE[@VERSION]>"));
            let mut visiting = BTreeSet::new();
            let path = Path::new(source);
            let result = if path.is_dir() {
                let idx = fetch_index().ok();
                install_local(path, &mut visiting, idx.as_ref())
            } else if path.is_file() {
                let filename = path.file_name().and_then(|v| v.to_str()).unwrap_or("");
                if filename.ends_with(".deb") {
                    install_deb_file(path, &mut visiting)
                } else {
                    install_archive_file(path, &mut visiting)
                }
            } else if source.starts_with("https://") {
                install_git(source, &mut visiting)
            } else {
                let (name, req) = source.split_once('@').unwrap_or((source, "*"));
                if !valid_name(name) {
                    Err("invalid package name".into())
                } else {
                    (|| -> Result<(), String> {
                        let idx = fetch_index()?;
                        let release = choose_version(&idx, name, req)?;
                        install_registry_release(&release, &mut visiting, &idx)
                    })()
                }
            };
            result.unwrap_or_else(|e| fail(e));
        }
        "remove" | "uninstall" => {
            let name = rest
                .first()
                .unwrap_or_else(|| fail("usage: rdza remove <NAME>"));
            if !valid_name(name) {
                fail("invalid package name");
            }
            let base = ensure_storage_dir(&packages_dir()).unwrap_or_else(|e| fail(e));
            let dir = base.join(name);
            let metadata = fs::symlink_metadata(&dir)
                .unwrap_or_else(|_| fail(format!("package not installed: {name}")));
            if metadata.file_type().is_symlink() || !metadata.is_dir() {
                fail("refusing to remove an unsafe package path");
            }
            let canonical = fs::canonicalize(&dir).unwrap_or_else(|e| fail(e));
            if !canonical.starts_with(&base) {
                fail("refusing to remove a path outside RDZA storage");
            }
            fs::remove_dir_all(&canonical).unwrap_or_else(|e| fail(e));
            println!("Removed {name}");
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
                fail("usage: rdza search <TEXT>");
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
        "info" => {
            let name = rest
                .first()
                .unwrap_or_else(|| fail("usage: rdza info <NAME>"));
            let idx = fetch_index().unwrap_or_else(|e| fail(e));
            for p in idx.packages.iter().filter(|p| &p.name == name) {
                println!(
                    "{} {}\n{}\nURL: {}\nSHA-256: {}",
                    p.name, p.version, p.description, p.url, p.sha256
                );
            }
        }
        "registry" => println!("Registry: {}", registry_url()),
        "doctor" => runtime_doctor().unwrap_or_else(|e| fail(e)),
        "build" => build::build(&rest).unwrap_or_else(|e| fail(e)),
        "clean" => build::clean(&rest).unwrap_or_else(|e| fail(e)),
        "run" => {
            let name = rest
                .first()
                .unwrap_or_else(|| fail("usage: rdza run <APP> [ARGS...]"));
            run_app(name, &rest[1..]).unwrap_or_else(|e| fail(e));
        }
        "update" => {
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
                    .map(|r| Version::parse(&r.1).ok())
                    .flatten()
                    .max();
                let release = choose_version(&idx, &name, "*").unwrap_or_else(|e| fail(e));
                let latest = Version::parse(&release.version).unwrap_or_else(|e| fail(e));
                if current.as_ref().map(|v| v >= &latest).unwrap_or(false) {
                    println!("{name} is up to date");
                    continue;
                }
                let mut visiting = BTreeSet::new();
                install_registry_release(&release, &mut visiting, &idx).unwrap_or_else(|e| fail(e));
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
            dir.path().join("rdza.toml"),
            "[package]\nname='unit-test'\nversion='1.0.0'\nkind='library'\nlanguage='rust'\n",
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
            dir.path().join("rdza.toml"),
            "[package]\nname='app'\nversion='1.0.0'\n[dependencies]\ncore='not-semver'\n",
        )
        .unwrap();
        assert!(read_manifest(dir.path())
            .unwrap_err()
            .contains("invalid version requirement"));
    }
    #[test]
    fn manifest_requires_runtime_and_entrypoint_for_script_apps() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("rdza.toml"), "[package]\nname='script-app'\nversion='1.0.0'\nkind='application'\nlanguage='python'\n[application]\nruntime='python3'\n").unwrap();
        assert!(read_manifest(dir.path())
            .unwrap_err()
            .contains("application.entrypoint"));
    }
    #[test]
    fn archive_validation_rejects_parent_directory_traversal() {
        use flate2::{write::GzEncoder, Compression};
        use std::io::Write;

        // Build a valid archive first, then replace the name field and checksum
        // to model an untrusted TAR produced outside the tar crate.
        let mut raw_tar = Vec::new();
        {
            let mut builder = tar::Builder::new(&mut raw_tar);
            let mut header = tar::Header::new_gnu();
            header.set_size(4);
            header.set_mode(0o644);
            builder
                .append_data(&mut header, "inside.txt", &b"evil"[..])
                .unwrap();
            builder.finish().unwrap();
        }
        let malicious_path = b"../outside.txt";
        raw_tar[..100].fill(0);
        raw_tar[..malicious_path.len()].copy_from_slice(malicious_path);
        raw_tar[148..156].fill(b' ');
        let checksum: u64 = raw_tar[..512].iter().map(|byte| u64::from(*byte)).sum();
        let checksum_field = format!("{checksum:06o}\0 ");
        assert_eq!(checksum_field.len(), 8);
        raw_tar[148..156].copy_from_slice(checksum_field.as_bytes());

        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(&raw_tar).unwrap();
        let bytes = encoder.finish().unwrap();
        assert!(validate_archive(&bytes)
            .unwrap_err()
            .contains("escapes package directory"));
    }
    #[test]
    fn ar_parser_reads_debian_members_and_padding() {
        fn append_member(archive: &mut Vec<u8>, name: &str, data: &[u8]) {
            let mut header = [b' '; 60];
            let filename = format!("{name}/");
            header[..filename.len()].copy_from_slice(filename.as_bytes());
            header[16..17].copy_from_slice(b"0");
            header[28..29].copy_from_slice(b"0");
            header[34..35].copy_from_slice(b"0");
            header[40..46].copy_from_slice(b"100644");
            let size = format!("{:>10}", data.len());
            header[48..58].copy_from_slice(size.as_bytes());
            header[58..60].copy_from_slice(b"`\n");
            archive.extend_from_slice(&header);
            archive.extend_from_slice(data);
            if data.len() % 2 == 1 {
                archive.push(b'\n');
            }
        }
        let mut archive = b"!<arch>\n".to_vec();
        append_member(&mut archive, "debian-binary", b"2.0\n");
        append_member(&mut archive, "control.tar.gz", b"abc");
        let members = parse_ar_members(&archive).unwrap();
        assert_eq!(*members.get("debian-binary").unwrap(), &b"2.0\n"[..]);
        assert_eq!(*members.get("control.tar.gz").unwrap(), &b"abc"[..]);
    }
    #[test]
    fn debian_version_is_converted_to_valid_semver() {
        let version = Version::parse(&debian_semver_version("1:2.4.6-2ubuntu1")).unwrap();
        assert_eq!((version.major, version.minor, version.patch), (2, 4, 6));
    }
    #[test]
    fn archive_suffixes_select_supported_compressors() {
        assert!(matches!(
            compression_from_suffix("app.tar"),
            Ok(ArchiveCompression::Tar)
        ));
        assert!(matches!(
            compression_from_suffix("app.tar.gz"),
            Ok(ArchiveCompression::Gzip)
        ));
        assert!(matches!(
            compression_from_suffix("app.tar.xz"),
            Ok(ArchiveCompression::Xz)
        ));
        assert!(matches!(
            compression_from_suffix("app.tar.zst"),
            Ok(ArchiveCompression::Zstd)
        ));
        assert!(compression_from_suffix("app.zip").is_err());
    }
    #[test]
    fn app_entrypoints_cannot_escape_package_root() {
        assert!(valid_relative_entrypoint("bin/app").is_ok());
        assert!(valid_relative_entrypoint("../outside").is_err());
        assert!(valid_relative_entrypoint("/etc/passwd").is_err());
        assert!(valid_relative_entrypoint("bin\\\\app").is_err());
    }
    #[test]
    fn sha256_is_stable() {
        assert_eq!(
            sha256(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
