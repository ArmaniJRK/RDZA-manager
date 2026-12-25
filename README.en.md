# RDZA — package and application manager

[Polski](README.md)

RDZA is a Rust package manager inspired by apt, Pop!_Shop and pip. It handles local packages, Git sources, a remote package index, semver dependencies, and Rust, Python, Node.js, Kotlin, C and native applications.

## Build and test

```sh
cargo test
cargo build --release
```

## Interactive terminal interface

Run `rdza tui` (alias `rdza ui`) to open the aptitude-style terminal package manager. It browses registry and locally installed packages, filters results, refreshes the index, installs packages and removes them after confirmation.

Keys: `↑/↓` or `j/k` — select, `/` — search, `Tab` — all/installed, `i` — install, `d` — remove, `R` — refresh, `q` — quit.

## RDZA package-manager commands

```sh
rdza install <PACKAGE[@VERSION]|PATH|GIT_URL>
rdza remove <PACKAGE>          # alias: uninstall
rdza update [PACKAGE]          # alias: upgrade; without a name updates all
rdza search <TEXT>
rdza info <PACKAGE>            # alias: show
rdza list                      # alias: ls
rdza refresh                   # fetch current registry metadata
rdza plan <PACKAGE[@VERSION]>  # preflight dependencies and host requirements
rdza repo list|add|remove       # manage multiple registries
rdza key list|add|remove        # trusted signing keys
rdza profile list|show|install <FILE>
rdza doctor                     # environment diagnostics
rdza lock                       # write resolved dependency graph to rdza.lock
rdza sync                       # install exact versions from rdza.lock
rdza history                    # transaction history
rdza download <PACKAGE[@VERSION]>
rdza outdated
rdza check
rdza freeze
rdza cache list
rdza cache clean
rdza run <APP> [ARGS...]
rdza registry
```

download verifies an archive SHA-256 and stores it in the local cache without installing it. check verifies that installed package dependencies have compatible installed versions. freeze prints installed packages as name==version. lock resolves the current project's dependency graph and writes exact versions to rdza.lock.

## Package profiles

TOML profiles define reusable package sets:

```toml
name = "rust-dev"
description = "Rust development tools"
packages = ["rdza-core@^0.3", "odrdza-backend@^0.1"]
```

Use `rdza profile list`, `rdza profile show profiles/rust-dev.toml`, or `rdza profile install profiles/rust-dev.toml`. The complete profile is preflighted and installed as one transaction.

## System requirements and transactional installation

A package manifest can declare host prerequisites:

```toml
[requirements]
tools = ["git", "cargo"]
runtimes = ["python3"]
libraries = ["openssl", "zlib"]
```

Before installation RDZA checks executables on `PATH`, checks native libraries through `pkg-config`, downloads and verifies archive SHA-256 values, and resolves dependencies recursively. It prints an install plan in dependency-first order. The TUI asks for confirmation. If installation fails, the transaction removes newly installed packages and preserves the previous state.

`rdza remove` refuses to remove a package required by another installed package. `rdza doctor` checks the environment and installed-package consistency. `rdza lock` exports a snapshot of installed versions to `rdza.lock`.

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
- `crossterm` — keyboard input, colors and terminal modes for RDZA TUI.
- `base64`, `ed25519-dalek` — trusted keys and Ed25519 index signature verification.

## OdRdza build backend

OdRdza is a build backend, like CMake or Make. The OdRdza.rdza file declares required tools, native system libraries, and build/clean command steps. It is auto-detected from the descriptor or can be selected explicitly with `rdza build --system odrdza`.

The backend checks tools on PATH and native libraries through pkg-config. dependencies.steps can invoke native package managers such as cargo fetch, npm ci or pip before the build. Commands are started directly, without a shell, and arguments are passed separately. OdRdza does not install host system packages automatically; install those with the package manager for your platform.

## Repository signatures

RDZA supports Ed25519-signed indexes. Add a trusted public key (32 bytes, Base64-encoded):

```sh
rdza key add rdza-main <BASE64_PUBLIC_KEY>
```

Set this in `~/.rdza/config.toml`:

```toml
require_signatures = true
```

A signed index contains a `signature` object with `key_id` and `signature`. The signature is calculated over the canonical JSON byte representation of the `packages` array produced by `serde_json::to_vec(packages)`. Without signature enforcement, unsigned indexes are accepted with a warning; enable `require_signatures` for production use.

## Tor transport

RDZA can route registry-index and package-archive downloads through a local Tor SOCKS5 proxy with remote DNS resolution:

```sh
rdza transport-tor on
rdza transport-tor on socks5h://127.0.0.1:9050
rdza transport-tor status
rdza transport-tor test
rdza transport-tor off
```

Requires a running Tor service (for example a local daemon on port 9050 or Tor Browser on 9150). The setting is stored in `~/.rdza/config.toml` under `[transport]`. `RDZA_TOR_PROXY` can override the proxy. RDZA does not install or launch Tor automatically. TLS verification remains enabled. This transport covers HTTP(S) requests made by the RDZA client; it does not tunnel Git commands launched as external processes.

## Security and limitations

RDZA verifies archive SHA-256, validates archive paths and rejects symbolic/hard links. Default installation is user-scoped in `~/.rdza`; `RDZA_HOME` changes the prefix.

Publisher signatures, a full lockfile-backed `rdza sync` workflow, transactional rollback, reverse-dependency checks, dpkg/rpm integration and a GUI store are not implemented yet. Direct Git installs do not yet pin a commit or verify signatures.

## Build backends

RDZA supports Cargo, CMake, Make, npm, Python, Gradle/Kotlin and OdRdza. OdRdza is a configurable backend described in OdRdza.rdza.

```sh
rdza build                         # auto-detect
rdza build --system odrdza
rdza odrdza deps
rdza odrdza configure
rdza odrdza build
rdza odrdza test
rdza odrdza check
rdza odrdza install
rdza odrdza package
rdza odrdza clean
rdza odrdza rebuild
```

See docs/odrdza.md for the descriptor format.