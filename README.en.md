# RDZA — package, application and tool manager

[Polski](README.md) [Changelog](CHANGELOG.en.md) [Historia zmian](CHANGELOG)
[Integrations and tools](docs/integrations-and-tools.en.md) [Integracje
PL](docs/integrations-and-tools.md) zmian](CHANGELOG) · [Integrations and
tools](docs/integrations-and-tools.en.md) · [Integracje
PL](docs/integrations-and-tools.md)

RDZA is an ecosystem for managing packages, applications, dependencies and
build workflows. Its current user-facing program is written in Rust and
exposes a CLI named **COLA** (command: `cola`). The names describe different
project layers. This project is under active development; implemented,
experimental and target features are distinguished below.

## Names and responsibilities

- **RDZA** — the package-management ecosystem: metadata, indexes,
versions, dependencies, installation, cache and synchronization.
- **COLA** — the current CLI program and orchestration layer.
The current executable is named `cola`.
- **OdRdza** — a configurable backend for building, testing and packaging
projects. It is not the package manager or a language translator.
- **ZŁOM** — an independent Rust system-shell project. Its current
prototype lives under `zlom/` and is independent of COLA/OdRdza.

The repository is named RDZA-manager, while Cargo currently defines the
package and binary as cola, version 0.3.0, Rust Edition 2021 and minimum Rust
1.85. Repository, ecosystem and executable names refer to different layers.

## Quick start

Requires Rust/Cargo compatible with rust-version in Cargo.toml.

    cargo test
    cargo build --release
    ./target/release/cola --help

## COLA package-management features

The program handles local packages, Git sources, a remote index, semver
versions and dependencies. The rdza.rdza manifest (COLA's own format) describes package name,
version, kind, language, target, application entry point, dependencies and
host requirements.

    cola install <PACKAGE[@VERSION]|PATH|GIT_URL>
    cola remove <PACKAGE>          # alias: uninstall
    cola update [PACKAGE]           # alias: upgrade
    cola search <TEXT>
    cola info <PACKAGE>             # alias: show
    cola list                       # alias: ls
    cola refresh
    cola plan <PACKAGE[@VERSION]>
    cola repo list|add|remove
    cola key list|add|remove
    cola profile list|show|install <FILE>
    cola doctor
    cola lock
    cola sync
    cola history
    cola download <PACKAGE[@VERSION]>
    cola outdated
    cola check
    cola freeze
    cola cache list
    cola cache clean
    cola run <APP> [ARGS...]
    cola registry

Command details:
- download fetches an archive into the cache and verifies SHA-256; it does not
install it.
- plan preflights requirements and displays the dependency plan before
installation.
- lock writes resolved versions to rdza.lock; sync restores versions from the
lockfile.
- check verifies installed dependency compatibility; freeze prints a package
snapshot.
- remove protects packages required by other installed packages.
- Profile installation is preflighted and transactional; newly installed
packages are rolled back if the transaction fails.
- doctor diagnoses the environment and installed-package consistency.

### Registries, integrity and installation

- Multiple named HTTPS registries.
- Index entries with semver versions, archive URLs and SHA-256 digests.
- Archive SHA-256 verification before extraction and archive-path validation.
- Optional Ed25519 index signatures and trusted-key management.
- Signature enforcement through require_signatures = true in
~/.rdza/config.rdza.
- Dependency-cycle detection, reverse-dependency protection and transactional
rollback.
- Host requirements can declare tools, runtimes and libraries. Executables are
checked on PATH and libraries through pkg-config; COLA does not automatically
install host system libraries.

An index signature and an archive digest are different mechanisms. The current
implementation verifies index signatures, not publisher signatures on every
archive. Without signature enforcement, an unsigned index may be accepted with
a warning.

### Terminal UI and profiles

cola tui (alias cola ui) opens an aptitude-style interactive manager: browse
registry and local packages, filter, refresh, install and remove after
confirmation.

Keys: ↑/↓ or j/k — select; / — search; Tab — all/installed; i — install; d —
remove; R — refresh; q — quit.

.rdza profiles define reusable package sets installed together.

## Build backends and OdRdza

The shared cola build command detects a backend or lets the user select one
with --system. Integrated build paths include Cargo, CMake, Make, npm, Python,
Gradle/Kotlin and OdRdza. Availability depends on host tools and project
configuration.

OdRdza is a configurable project-lifecycle backend described by OdRdza.rdza.
Its actions are:

    cola odrdza deps
    cola odrdza configure
    cola odrdza build
    cola odrdza test
    cola odrdza check
    cola odrdza install
    cola odrdza package
    cola odrdza clean
    cola odrdza rebuild

The descriptor declares tools/libraries and step programs, arguments, working
directories and environment. Programs are launched directly, without a shell;
the working directory must remain inside the project. OdRdza does not install
host system packages. OdRdza.rdza is an executable recipe, not a sandbox — run
trusted descriptors only.

## Language translation and interoperability

The language family contains C, Node.js, Python, Rust, Kotlin and Ruby. The
registry describes 30 independent directional routes, each named
<source>2<target>.

    cola translate routes
    cola translate plan python rust
    cola translate python2rust input.py [output.rs]

**30 entries do not mean 30 finished translators.** The only currently
executable route is an experimental, limited Python-to-Rust adapter: typed
functions, int/bool parameters and return types, a single return, literals,
names, parentheses, unary minus, integer arithmetic and a restricted if/else
form. Unsupported syntax is rejected. Python integers are arbitrary precision;
mapping them to Rust i64 does not preserve that property.

The other routes are registered but not implemented. Production status
requires a parser, semantic mapping, emitter/binding, diagnostics, conformance
tests, dependency/license handling and CI. See docs/language-interop.md,
translations/README.md and docs/first-adapter.md.

**Rust-first rule:** Rust is the primary implementation language for the core
and the default migration target. Other languages provide interoperability,
library reuse and migration paths. Prefer FFI/ABI, official bindings,
WebAssembly or RPC before rewriting libraries.

## Android and APK builds

The target direction is Rust application logic, compilation for selected
Android ABIs with the Android NDK, JNI/NativeActivity integration, then
manifest/resource assembly, packaging, alignment, signing and APK verification
with Android SDK tools. Kotlin/Java may act as a thin bridge to platform APIs.

This is a target architecture, not a claim that a complete automated APK
pipeline exists. Full support requires the backend, ABI and device/emulator
tests, signature verification and CI.

## File encryption

cola crypto encrypt FILE and cola crypto decrypt FILE.age use the age format
and passphrase-based encryption (scrypt). Passphrases are entered without
echo, a minimum of 12 bytes is required, input files are never overwritten,
and new Unix files receive mode 0600. This is not a custom cryptographic
algorithm or package-signing mechanism.

    cola crypto encrypt backup.tar
    cola crypto decrypt backup.tar.age
    cola crypto encrypt config.rdza --output config.rdza.age

## Tool and module audit

    cola audit
    cola audit --json
    cola audit --strict
    cola audit --run

The audit checks tool availability and versions, can emit JSON and — only with
explicit --run — executes configured checks. Extra modules are described in
cola-modules.rdza, based on cola-modules.example.rdza. Configured programs run
with the user's permissions, so use trusted entries only. Nikto scanning
requires an explicit authorized target through COLA_NIKTO_TARGET.

## Tor transport

COLA can route its own HTTP(S) index and archive requests through a local Tor
SOCKS5 proxy with remote DNS resolution.

    cola transport-tor on
    cola transport-tor on socks5h://127.0.0.1:9050
    cola transport-tor status
    cola transport-tor test
    cola transport-tor off

A running Tor service is required. The setting is stored in
~/.rdza/config.rdza; COLA_TOR_PROXY can override the proxy. TLS remains
enabled. This transport does not tunnel external Git processes.

## ZŁOM — independent shell prototype

ZŁOM lives under zlom/ and is developed as a separate Rust shell. The current
code is an early prototype containing a command parser and
sender/receiver/protocol/security components. It is not yet a complete system
shell or a finished secure IPC channel.

ZŁOM is not a COLA or OdRdza submodule. A shared data and command channel
(working name /swap) remains a separate future component; its protocol and
security boundaries must be specified before implementation.

## Repository layout

- src/ — COLA program source.
- translations/ — route registry and interoperability documentation.
- registry/ — package index.
- docs/ — technical documentation.
- zlom/ — independent ZŁOM shell prototype.
- dist/ and releases/ — artifacts and release materials.
- .github/workflows/ and .gitlab-ci.yml — CI automation.

## Security and limitations

The project includes archive SHA-256 verification, path validation, rejection
of symbolic/hard links in the supported extraction flow, optional Ed25519
index signatures, reverse-dependency checks, installation rollback and age
file encryption. This does not mean all inputs and scripts are sandboxed.

Limitations: no publisher signature for every archive; direct Git installs do
not yet provide full commit pinning and signature verification; OdRdza recipes
and audit configurations launch programs with the user's permissions; Tor
covers COLA HTTP(S) requests, not external Git. Never store keys, passphrases
or secrets in the repository.

## Documentation

- docs/odrdza.md — OdRdza backend.
- docs/rdza-build.md — shared build interface.
- docs/cola-crypto.md — file encryption.
- docs/cola-audit.md — tool audit.
- docs/language-interop.md — translation architecture.
- docs/first-adapter.md — Python-to-Rust adapter.
- CHANGELOG.en.md and CHANGELOG — project history.

## License

MIT — see LICENSE.

## External program integrations

See the integration inventory for build backends, libraries, Chimera Linux,
Maltego, Nikto, Metasploit and forensic tools, with implementation statuses:
[docs/integrations-and-tools.en.md](docs/integrations-and-tools.en.md).
