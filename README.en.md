# COLA / RDZA — package and application manager

[Polski](README.md) · [Changelog](CHANGELOG.en.md)

COLA is a package and application manager written in Rust, inspired by `apt`,
Pop!_Shop and `pip`. It started as **RDZA**; today the binary and the Cargo package
are named **cola**, while the RDZA name remains in the repository name, the manifest
format (`rdza.toml`), the lockfile (`rdza.lock`) and the **OdRdza** build backend.

> **Status: pre-release.** The project moves fast and is not yet a stable production
> tool. The latest test release is **v0.1.2** (Android ARM64), while `Cargo.toml`
> declares package version **0.3.0** — the two numberings are not unified yet.
> The default registry (`registry/index.json`) is currently empty, so registry
> installs need your own index; installing from a local archive or a Git source
> works independently of the registry.

## Features

- Install packages from a local `.tar.gz` archive, a Git source, or a remote
  registry (JSON index with name, semver version, archive URL and SHA-256).
- Recursive semver dependency resolution with cycle detection and an install
  plan (`cola plan`) shown before anything runs.
- Transactional installs: system-requirement preflight, SHA-256 verification
  before extraction, and rollback of newly installed packages on failure.
- Reverse-dependency protection — `cola remove` refuses to remove a package
  another installed package requires.
- Lockfile `rdza.lock`: `cola lock` records exact versions, `cola sync`
  installs exactly those versions.
- Multiple registries (`cola repo`), TOML package profiles (`cola profile`),
  transaction history, archive cache, `cola outdated`, `cola check`,
  `cola freeze`, `cola doctor`.
- **Ed25519** registry-index signatures with trusted-key management (`cola key`)
  and mandatory verification mode (`require_signatures = true`).
- Optional download transport through a local **Tor SOCKS5** proxy
  (`cola transport-tor`), with remote DNS resolution and TLS verification on.
- **OdRdza** build backend (`.rdza`, `.rdz`, `.rsni` descriptors) plus
  autodetection of Cargo, CMake, Make, npm, Python and Gradle/Kotlin
  (`cola build`, `cola odcola ...`).
- Aptitude-style terminal UI (`cola tui`): browse, search, install and remove
  with plan confirmation.
- **age** file encryption (`cola crypto encrypt/decrypt`), passphrase without
  echo, no overwriting of outputs, `0600` permissions on Unix.
- Toolchain audit (`cola audit`, including `--json` for CI) with modules defined
  in `cola-modules.toml`.
- A registry of 30 directed translation routes between C, Node.js, Python,
  Rust, Kotlin and Ruby (`cola translate routes/plan`), plus one working,
  experimental **Python → Rust** adapter with an explicitly limited subset.
- Maltego integration (transforms in `integrations/maltego/`).

Supported package languages: Rust, Python, Node.js, Kotlin, C, Ruby and native
binaries. Non-Rust applications declare a runtime and entrypoint in the manifest;
native packages declare an exact target.

## Building and tests

Rust 1.85 or newer is required (edition 2021).

```sh
cargo test
cargo build --release
./target/release/cola --help
```

CI-style checks:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo build --release
```

A test binary for Android ARM64 is in `releases/v0.1.2/`
(with the `.tar.gz` archive, SHA-256 sums and release notes).

## Quick start

```sh
cola doctor                 # environment diagnostics
cola search <TEXT>          # search the registry
cola plan <PACKAGE>         # show the dependency plan before installing
cola install <PACKAGE[@VERSION]|PATH|GIT_URL>
cola list                   # installed packages
cola run <APPLICATION> [ARGUMENTS...]
cola update                 # update everything (or one: cola update <PACKAGE>)
cola remove <PACKAGE>
```

Installs default to `~/.rdza`; `COLA_HOME` changes the prefix.

## Commands

```sh
cola install <PACKAGE[@VERSION]|PATH|GIT_URL>
cola remove <PACKAGE>           # alias: uninstall
cola update [PACKAGE]            # alias: upgrade
cola search <TEXT>
cola info <PACKAGE>              # alias: show
cola list                        # alias: ls
cola refresh                     # fetch current registry metadata
cola plan <PACKAGE[@VERSION]>    # dependencies and requirements before install
cola repo list|add|remove        # multiple registries
cola key list|add|remove         # trusted Ed25519 signature keys
cola profile list|show|install <FILE>
cola doctor                      # environment and install-consistency diagnostics
cola lock                        # write the dependency graph to rdza.lock
cola sync                        # install exact versions from rdza.lock
cola history                     # transaction history
cola download <PACKAGE[@VERSION]> # fetch and verify an archive into the cache
cola outdated
cola check                       # version consistency of installed dependencies
cola freeze                      # installed packages as name==version
cola cache list
cola cache clean
cola run <APPLICATION> [ARGUMENTS...]
cola registry
cola tui                         # alias: ui
cola build [--system odrdza]     # build-backend autodetection
cola odcola deps|configure|build|test|check|install|package|clean|rebuild
cola crypto encrypt <FILE>
cola crypto decrypt <FILE.age>
cola audit [--json] [--strict] [--run]
cola transport-tor on|off|status|test
cola translate routes
cola translate plan <SOURCE> <TARGET>
cola translate python2rust <input.py> [output.rs]
```

## Package manifest

A package archive contains `rdza.toml`:

```toml
[package]
name = "my-app"
version = "1.0.0"
description = "Example app"
kind = "application"   # library | application | plugin | runtime
language = "rust"      # rust | python | node | nodejs | kotlin | c | ruby | native

[application]
bin = "my-app"
# script apps:    runtime = "python3", entrypoint = "src/main.py"
# native binaries: target = "aarch64-linux-android", entrypoint = "bin/my-app"

[dependencies]
some-library = "^1.2"

[requirements]
tools = ["git", "cargo"]
runtimes = ["python3"]
libraries = ["openssl", "zlib"]
```

Before installing, COLA checks programs in `PATH` and libraries via `pkg-config`,
resolves dependencies recursively and prints the plan deepest-first. In the TUI the
plan requires confirmation. On failure the transaction removes the new packages
and leaves the previous state intact.

Package profiles are TOML files with package sets installed as one transaction:

```toml
name = "rust-dev"
description = "Rust development tools"
packages = ["rdza-core@^0.3", "odrdza-backend@^0.1"]
```

## Remote registry and signatures

The default index is `registry/index.json` in this repository (currently empty).
Override it with the `RDZA_REGISTRY` variable or an entry in `~/.rdza/config.toml`,
and add more registries with `cola repo add`.

Each index release carries a name, semver version, archive URL and SHA-256;
the sum is verified before extraction. Indexes can be Ed25519-signed:

```sh
cola key add rdza-main <BASE64_PUBLIC_KEY>   # public key: 32 bytes, Base64
```

```toml
# ~/.rdza/config.toml
require_signatures = true
```

The signature covers the canonical JSON of the `packages` array
(`serde_json::to_vec(packages)`). Without `require_signatures`, unsigned indexes
are accepted with a warning; enable enforcement for production use.

## Security

- SHA-256 of every archive verified before extraction.
- Archive paths validated; symbolic and hard links rejected
  (path-traversal protection).
- Ed25519 index signatures, exact-version lockfile, transactional rollback,
  reverse-dependency checks.
- age file encryption with a no-echo passphrase and `0600` permissions.
- The Tor transport keeps TLS verification on; COLA neither installs nor starts
  Tor automatically and does not tunnel external Git commands.

Not there yet: per-archive signatures, commit pinning and signature verification
for Git installs, dpkg/rpm integration, and a graphical store.

## OdRdza — build backend

OdRdza is a configurable CMake/Make-style build backend. A descriptor
(`OdRdza.rdza`, also `.rdz` and `.rsni`) describes required tools, system
libraries and deps/configure/build/test/check/install/package/clean/rebuild
command sequences. Programs run without a shell, with separate arguments;
system packages are installed by the user with the platform package manager —
OdRdza never installs them automatically. See [docs/odrdza.md](docs/odrdza.md).

Rust is the primary implementation language of COLA, RDZA and OdRdza; other
languages are handled by the integration and migration layer. The target APK
pipeline (Rust compiled for Android ABIs with the NDK, JNI/NativeActivity,
packaging, alignment, signing and verification with Android SDK tools) is an
architecture direction, not a finished feature — it still needs a complete
backend, ABI tests, packaging, signing and CI.

## Language translation

The registry covers 30 directed routes between C, Node.js, Python, Rust, Kotlin
and Ruby; each route has a `<source>2<target>` module. The registry alone does
not mean working translators: a route is supported only after its parser,
semantics mapping, generator, conformance tests and CI exist. External libraries
are integrated first through FFI/ABI, official bindings or WebAssembly instead
of being rewritten automatically.

One experimental adapter works today, **Python → Rust**: a single file with one
typed function (`int` → `i64`, `bool` → `bool`), a `return` statement, limited
`if/else`, literals, names, parentheses, unary minus and `+`, `-`, `*`.
Unsupported syntax is rejected explicitly. Python `int` is arbitrary precision
while the adapter maps it to `i64`, so computations outside the 64-bit range are
not preserved. See [docs/first-adapter.md](docs/first-adapter.md),
[docs/language-interop.md](docs/language-interop.md) and
[translations/README.md](translations/README.md).

## Repository layout

```text
src/main.rs            package-manager core and CLI
src/build.rs           build backends
src/odrdza.rs          OdRdza backend
src/crypto.rs          age file encryption
src/audit.rs           toolchain audit (cola audit)
src/tui.rs             terminal interface
src/translations.rs    translation-route registry
src/translation_ir.rs  translation intermediate representation
src/i18n.rs            internationalization
registry/index.json    default registry index (currently empty)
docs/                  module documentation
translations/          language ports and route registry
integrations/maltego/  Maltego transforms
releases/, dist/       test-release binaries and notes
scripts/               repository synchronization scripts
```

## CI

- GitHub Actions (`.github/workflows/rdza-rust-ci.yml`): formatting, Clippy,
  tests, release build, Chimera Linux validation, and an optional Nikto scan
  only for a manually supplied, authorized staging target.
- GitLab CI (`.gitlab-ci.yml`): a single `testy-rdza` job on pushes to `main`
  and merge requests; no auto-formatting and no pushing from CI.

## Libraries

Rust dependencies are declared in `Cargo.toml`, including `reqwest` (HTTPS,
rustls, SOCKS), `serde`/`serde_json`/`toml` (manifests and index), `semver`,
`flate2`/`tar` (archives), `sha2` (SHA-256), `crossterm` (TUI),
`base64`/`ed25519-dalek` (signatures), and `age`/`rpassword` (file encryption).
COLA does not replace Cargo — it builds and manages application packages, while
Rust library dependencies are still resolved by Cargo.

## License

MIT — see [LICENSE](LICENSE).

Author: ArmaniJRK.
