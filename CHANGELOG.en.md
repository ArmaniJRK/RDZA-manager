# Changelog

## Unreleased
- Add an experimental typed Python-to-Rust adapter supporting a restricted `if/else` with a boolean condition and matching branch return types; fix test fixtures to use actual newline characters. Unsupported syntax remains explicitly rejected, and Python `int` to Rust `i64` limitations are documented.
- Add a registry for 30 directional translation routes across C, Node.js, Python, Rust, Kotlin and Ruby, with `cola translate routes` and `cola translate plan` commands.
- Document the translation architecture and third-party library interoperability policy. Routes remain planned until parsers, semantic mappings, emitters/bindings and conformance tests are implemented.
- Accept Ruby and Node.js language identifiers in package manifests.
- Add optional Tor SOCKS5 transport for RDZA HTTP(S) downloads.
- Add optional Ed25519 registry-index signatures, trusted-key management, multiple HTTPS registries, and exact-version lockfile synchronization.
- Add named HTTPS repositories, reusable package profiles, transaction history, install locking, dependency lockfile generation, and pre-install dependency planning.
- Preflight declared system tools, runtimes and native libraries before package installation; resolve dependency plans and roll back newly installed packages on failure.
- Protect reverse dependencies and add `rdza doctor` plus `rdza lock` snapshot export.
- Require confirmation of dependency installation plans in RDZA TUI.
- Add an aptitude-style interactive terminal package manager with search, installed-only view, refresh, install and confirmed removal.
- Add OdRdza lifecycle actions: deps, configure, build, test, check, install, package, clean and rebuild.
