# COLA — package and application manager

[Polski](README.md)

COLA is a Rust package manager inspired by apt, Pop!_Shop and pip. It handles local packages, Git sources, a remote package index, semver dependencies, and Rust, Python, Node.js, Kotlin, C, Ruby and native applications.

## Build and test

```sh
cargo test
cargo build --release
```

## Rust-first architecture and Android

Rust is the primary implementation language for COLA, RDZA and OdRdza. Other languages are supported through interoperability and migration adapters; they are not equal implementation languages for the core. Kotlin is an important Android interoperability and competition target: the goal is to make Rust a first-class option for Android application logic.

The target RDZA/OdRdza APK workflow compiles Rust for selected Android ABIs with the Android NDK, integrates through JNI/NativeActivity, adds the manifest and resources, then packages, aligns, signs and verifies the APK using Android SDK tools. Kotlin/Java may serve as a thin bridge to platform APIs. This is the target architecture; full support still requires the complete backend, ABI and packaging tests, signature verification and CI.

## Language translation

```sh
cola translate routes
cola translate plan python rust
cola translate python2rust input.py [output.rs]
```

The registry contains 30 directional routes across C, Node.js, Python, Rust, Kotlin and Ruby. Only the experimental Python-to-Rust adapter is executable at this stage, and only for the restricted subset documented in `docs/first-adapter.md`; all other routes are explicitly reported as unimplemented.

## Interactive terminal interface

Run `cola tui` (alias `cola ui`) to open the aptitude-style terminal package manager. It browses registry and locally installed packages, filters results, refreshes the index, installs packages and removes them after confirmation.

Keys: `↑/↓` or `j/k` — select, `/` — search, `Tab` — all/installed, `i` — install, `d` — remove, `R` — refresh, `q` — quit.

## COLA package-manager commands

```sh
cola install <PACKAGE[@VERSION]|PATH|GIT_URL>
cola remove <PACKAGE>          # alias: uninstall
cola update [PACKAGE]          # alias: upgrade; without a name updates all
cola search <TEXT>
cola info <PACKAGE>            # alias: show
cola list                      # alias: ls
cola refresh                   # fetch current registry metadata
cola plan <PACKAGE[@VERSION]>  # preflight dependencies and host requirements
cola repo list|add|remove       # manage multiple registries
cola key list|add|remove        # trusted signing keys
cola profile list|show|install <FILE>
cola doctor                     # environment diagnostics
cola lock                       # write resolved dependency graph to rdza.lock
cola sync                       # install exact versions from rdza.lock
cola history                    # transaction history
cola download <PACKAGE[@VERSION]>
cola outdated
cola check
cola freeze
cola cache list
cola cache clean
cola run <APP> [ARGS...]
cola registry
```

download verifies an archive SHA-256 and stores it in the local cache without installing it. check verifies that installed package dependencies have compatible installed versions. freeze prints installed packages as name==version. lock resolves the current project's dependency graph and writes exact versions to rdza.lock.

## Package profiles

TOML profiles define reusable package sets:

```toml
name = "rust-dev"
description = "Rust development tools"
packages = ["rdza-core@^0.3", "odrdza-backend@^0.1"]
```

Use `cola profile list`, `cola profile show profiles/rust-dev.toml`, or `cola profile install profiles/rust-dev.toml`. The complete profile is preflighted and installed as one transaction.

## System requirements and transactional installation

A package manifest can declare host prerequisites:

```toml
[requirements]
tools = ["git", "cargo"]
runtimes = ["python3"]
libraries = ["openssl", "zlib"]
```

Before installation COLA checks executables on `PATH`, checks native libraries through `pkg-config`, downloads and verifies archive SHA-256 values, and resolves dependencies recursively. It prints an install plan in dependency-first order. The TUI asks for confirmation. If installation fails, the transaction removes newly installed packages and preserves the previous state.

`cola remove` refuses to remove a package required by another installed package. `cola doctor` checks the environment and installed-package consistency. `cola lock` exports a snapshot of installed versions to `rdza.lock`.

## Package manifest

```toml
[package]
name = "my-app"
version = "1.0.0"
description = "Example app"
kind = "application" # library | application | plugin | runtime
language = "rust"     # rust | python | node | nodejs | kotlin | c | ruby | native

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
- `crossterm` — keyboard input, colors and terminal modes for COLA TUI.
- `base64`, `ed25519-dalek` — trusted keys and Ed25519 index signature verification.

## OdRdza build backend

OdRdza is a build backend, like CMake or Make. The OdRdza.rdza file declares required tools, native system libraries, and build/clean command steps. It is auto-detected from the descriptor or can be selected explicitly with `cola build --system odrdza`.

The backend checks tools on PATH and native libraries through pkg-config. dependencies.steps can invoke native package managers such as cargo fetch, npm ci or pip before the build. Commands are started directly, without a shell, and arguments are passed separately. OdRdza does not install host system packages automatically; install those with the package manager for your platform.

## Repository signatures

COLA supports Ed25519-signed indexes. Add a trusted public key (32 bytes, Base64-encoded):

```sh
cola key add rdza-main <BASE64_PUBLIC_KEY>
```

Set this in `~/.rdza/config.toml`:

```toml
require_signatures = true
```

A signed index contains a `signature` object with `key_id` and `signature`. The signature is calculated over the canonical JSON byte representation of the `packages` array produced by `serde_json::to_vec(packages)`. Without signature enforcement, unsigned indexes are accepted with a warning; enable `require_signatures` for production use.

## Tor transport

COLA can route registry-index and package-archive downloads through a local Tor SOCKS5 proxy with remote DNS resolution:

```sh
cola transport-tor on
cola transport-tor on socks5h://127.0.0.1:9050
cola transport-tor status
cola transport-tor test
cola transport-tor off
```

Requires a running Tor service (for example a local daemon on port 9050 or Tor Browser on 9150). The setting is stored in `~/.rdza/config.toml` under `[transport]`. `COLA_TOR_PROXY` can override the proxy. COLA does not install or launch Tor automatically. TLS verification remains enabled. This transport covers HTTP(S) requests made by the COLA client; it does not tunnel Git commands launched as external processes.

## Security and limitations

COLA verifies archive SHA-256, validates archive paths and rejects symbolic/hard links. Default installation is user-scoped in `~/.rdza`; `COLA_HOME` changes the prefix.

Publisher signatures, a full lockfile-backed `cola sync` workflow, transactional rollback, reverse-dependency checks, dpkg/rpm integration and a GUI store are not implemented yet. Direct Git installs do not yet pin a commit or verify signatures.

## Build backends

COLA supports Cargo, CMake, Make, npm, Python, Gradle/Kotlin and OdRdza. OdRdza is a configurable backend described in OdRdza.rdza.

```sh
cola build                         # auto-detect
cola build --system odrdza
cola odcola deps
cola odcola configure
cola odcola build
cola odcola test
cola odcola check
cola odcola install
cola odcola package
cola odcola clean
cola odcola rebuild
```

See docs/odrdza.md for the descriptor format.

## File encryption

COLA includes age-format file encryption: `cola crypto encrypt FILE` and `cola crypto decrypt FILE.age`. Passphrases are prompted without echo, output files are never overwritten, and Unix output permissions are restricted to `0600`. File encryption is separate from Ed25519 package-index signature verification. See `docs/cola-crypto.md`.


## Cross-language translation and library interoperability

COLA registers 30 directional routes among C, Node.js, Python, Rust, Kotlin and Ruby. Each route has its own `<source>2<target>` module name. Inspect the registry with `cola translate routes`. See `docs/language-interop.md` and `translations/README.md` for the architecture and library integration policy. The route inventory does not mean all translators are implemented: a route becomes production-supported only after its parser/frontend, semantic mapping, target emitter/binding, dependency and license handling, conformance tests and CI coverage are in place. Prefer FFI/ABI, official bindings or WebAssembly to rewriting third-party libraries.


## First executable port: Python to Rust

Status: experimental and deliberately limited. Run `cola translate python2rust input.py` (stdout) or `cola translate python2rust input.py output.rs`. The current subset supports one typed function, annotated parameters and return type (`int` → `i64`, `bool` → `bool`), one `return` statement, literals, names, parentheses, unary minus and integer `+`, `-`, `*`. Unsupported constructs are rejected. See `docs/first-adapter.md`.

Semantic limitation: Python `int` is arbitrary precision, while this adapter maps it to Rust `i64`. It does not preserve calculations outside the signed 64-bit range or unbounded integer semantics. The route therefore remains experimental and must not be used where arbitrary precision is required.
