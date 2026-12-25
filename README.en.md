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

## Remote registry

Default index: `registry/index.json`. Override it with `RDZA_REGISTRY` or `~/.rdza/config.toml`.

Each release in the index contains a name, semver version, archive URL and SHA-256. The digest is checked before extraction. Archives contain `rdza.toml`; dependencies are resolved recursively and cycles are detected.

## Manager libraries

Rust dependencies are declared in `Cargo.toml`:
- `reqwest` — HTTPS downloads for indexes and packages (rustls).
- `serde`, `serde_json`, `toml` — manifests and index.
- `semver` — versions and dependency constraints.
- `flate2`, `tar` — `.tar.gz` archives.
- `sha2` — SHA-256 verification.
- `tempfile` — isolated test directories.

## OdRdza build backend

OdRdza is a build backend, like CMake or Make. The OdRdza.rdza file declares required tools, native system libraries, and build/clean command steps. It is auto-detected from the descriptor or can be selected explicitly with `rdza build --system odrdza`.

The backend checks tools on PATH and native libraries through pkg-config. Commands are started directly, without a shell, and arguments are passed separately. OdRdza does not install host system packages automatically; install those with the package manager for your platform.

## Security and limitations

RDZA verifies archive SHA-256, validates archive paths and rejects symbolic/hard links. Default installation is user-scoped in `~/.rdza`; `RDZA_HOME` changes the prefix.

Publisher signatures, a complete lockfile, transactional rollback, reverse-dependency checks, dpkg/rpm integration and a GUI store are not implemented yet. Direct Git installs do not yet pin a commit or verify signatures.

## Build subsystem: rdza-build

RDZA includes the `rdza-build` module, exposing unified project build and clean commands. The backend is auto-detected from project files or selected explicitly.

```sh
rdza build
rdza build --system cmake
rdza build --system make
rdza build --system cargo
rdza build --system npm
rdza build --system python
rdza build --system gradle
rdza clean
rdza clean --system cmake
rdza build --dir ./path/to/project
```

Supported backends: Cargo, CMake, Make, npm, Python and Gradle (including Kotlin projects). For CMake, the module configures the `build/` directory and runs a Release build. Arguments after RDZA options are forwarded to the backend.

The backend can be selected in the manifest:

```toml
[build]
system = "cmake" # auto | cargo | cmake | make | npm | python | gradle
```

The module does not install external toolchains automatically. The required tool (such as `cmake`, `make`, `cargo`, `npm` or `gradle`) must already be available on the system.


## OdRdza manifest format

New packages use `OdRdza.rdza` (TOML syntax) for package metadata, dependencies, application settings and build backend selection. Legacy `rdza.toml` remains supported; the new file takes precedence when both exist.

```toml
[package]
name = "my-app"
version = "1.0.0"
kind = "application"
language = "rust"

[dependencies]
some-library = "^1.2"

[build]
system = "cargo"
```

Create a manifest with `rdza init [DIR]`. Set `RDZA_LANG=pl` or `RDZA_LANG=en` to choose the CLI help language.
