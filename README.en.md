# RDZA — package and application manager

[Polski](README.md)

RDZA is a Rust package manager inspired by apt, Pop!_Shop and pip. It handles local packages, Git sources, a remote package index, semver dependencies, and Rust, Python, Node.js, Kotlin, C and native applications.

## Build and test

```sh
cargo test
cargo build --release
```

## Commands

```sh
rdza init my-app
rdza install ./my-app
rdza install ./my-app.tar
rdza install ./my-app.tar.gz
rdza install ./package.deb
rdza install https://gitlab.com/group/package.git
rdza install my-library@^1.2
rdza search editor
rdza info my-library
rdza list
rdza update
rdza update my-library
rdza run my-app --help
rdza remove my-app
rdza registry
```

## Package manifest

```toml
[package]
name = "my-app"
version = "1.0.0"
description = "Example app"
kind = "application" # library | application | plugin | runtime
language = "rust"     # rust | python | node | kotlin | c | native

[application]
bin = "my-app"
# script applications: runtime = "python3", entrypoint = "src/main.py"
# native binaries: target = "aarch64-linux-android", entrypoint = "bin/my-app"

[dependencies]
some-library = "^1.2"
```

Non-Rust applications must explicitly declare a runtime and entrypoint. Native packages must declare an exact target.

## Installing archive files

`rdza install ./package.tar` and `rdza install ./package.tar.gz` install local TAR archives. The archive must contain `rdza.toml` at its root (or inside one common top-level directory). `.tar.xz` and `.tar.zst` are also supported.

`rdza install ./package.deb` reads metadata from `control` and files from `data.tar`. Gzip, xz and zstd compressed data archives are supported. Files are extracted into RDZA's private package directory (`~/.rdza/packages` or `RDZA_HOME`), never into `/usr`. Debian maintainer scripts are never executed, links and special archive entries are rejected, and `Depends` packages are not installed automatically. This is safe payload extraction, not system-level dpkg integration.

## Remote registry

Default index: `registry/index.json`. Override it with `RDZA_REGISTRY` or `~/.rdza/config.toml`.

Each release in the index contains a name, semver version, archive URL and SHA-256. The digest is checked before extraction. Archives contain `rdza.toml`; dependencies are resolved recursively and cycles are detected.

## Manager libraries

Rust dependencies are declared in `Cargo.toml`:
- `reqwest` — HTTPS downloads for indexes and packages (rustls).
- `serde`, `serde_json`, `toml` — manifests and index.
- `semver` — versions and dependency constraints.
- `flate2`, `xz2`, `zstd`, `tar` — gzip/xz/zstd and TAR archives.
- `sha2` — SHA-256 verification.
- `tempfile` — isolated test directories.

## Security and limitations

RDZA verifies registry archive SHA-256, bounds downloads and decompression, validates archive paths and rejects symbolic/hard links. Installation is user-scoped in `~/.rdza`; `RDZA_HOME` changes the prefix. Cargo build scripts are not run unless `RDZA_ALLOW_PACKAGE_BUILD=1` is set explicitly.

Publisher signatures, a complete lockfile, transactional rollback, reverse-dependency checks, dpkg/rpm integration and a GUI store are not implemented yet. Direct Git installs do not yet pin a commit or verify signatures.
