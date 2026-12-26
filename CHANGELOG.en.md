# Changelog

This file organizes the features and development phases of RDZA/COLA/OdRdza and the included ZŁOM prototype. It does not rewrite or reconstruct Git commit history.

## Unreleased

### COLA — CLI and package management
- Continued development of the Rust CLI program named cola within the RDZA ecosystem repository.
- Package commands: install, remove/uninstall, update/upgrade, search, info/show, list/ls, refresh, plan, repo, key, profile, doctor, lock, sync, history, download, outdated, check, freeze, cache, run and registry.
- rdza.toml package manifests with kind, language, target, entry point, dependencies and host requirements.
- Multiple HTTPS registries, semver versioning, recursive dependency resolution and the rdza.lock lockfile.
- Installation plans with preflight checks and rollback of newly installed packages when a transaction fails.
- Reverse-dependency protection, transaction history, package profiles and cache management.
- Aptitude-style TUI with search, filtering, refresh, installation and confirmed removal.

### Integrity and security
- SHA-256 archive verification before extraction and archive-path validation.
- Optional Ed25519 registry-index signatures and trusted-key management.
- Age-format passphrase-based file encryption, without overwriting existing files and with mode 0600 for new Unix files.
- Optional Tor SOCKS5 transport for COLA HTTP(S) index and archive requests.
- Tool/module audit with text or JSON reports and an explicit mode for running configured checks.

### OdRdza and build workflows
- OdRdza project-lifecycle backend configured through OdRdza.rdza.
- Actions: deps, configure, build, test, check, install, package, clean and rebuild.
- Shared build-backend selection: Cargo, CMake, Make, npm, Python, Gradle/Kotlin and OdRdza.
- Tool checks through PATH and native-library checks through pkg-config; descriptor steps launch programs directly, without a shell.

### Translation and interoperability
- Registry of 30 directional routes across C, Node.js, Python, Rust, Kotlin and Ruby.
- cola translate routes / plan commands and the <source>2<target> module naming convention.
- Experimental Python-to-Rust adapter for a restricted syntax subset, including typed functions and selected if/else constructs.
- Documentation for the intermediate representation, semantic preservation and library interoperability.
- **Status:** 30 registry entries do not mean 30 translators. Python-to-Rust is experimental; the other routes are registered but not implemented.

### Android
- Defined the Rust-first direction: Android ABIs, NDK, JNI/NativeActivity, and APK packaging/signing with Android SDK tools.
- **Status:** target architecture, not a claim that a universal APK pipeline is complete.

### ZŁOM
- Added the independent Rust shell prototype.
- Initial command parser and sender, receiver, protocol and security components.
- **Status:** prototype, not a complete system shell. The shared /swap channel remains a separate future component requiring a protocol specification.

## v0.1.2 — prerelease
- Preserved distribution materials and artifacts labelled v0.1.2.
- The repository contains an Android aarch64 binary/archive and SHA-256 checksum files.
- Release scope is described in releases/v0.1.2/RELEASE_NOTES_v0.1.2.md.

## Earlier development
- Extracted the Rust package manager into its own repository.
- Added the build module and shared build interface.
- Added Polish and English documentation and Rust CI checks.
- Gradually clarified project naming and separated RDZA, COLA and OdRdza responsibilities.

## Status terminology
- **Implemented** — code for the feature exists in the current branch.
- **Experimental** — works within a limited scope; full compatibility or production readiness must not be assumed.
- **Registered / planned** — an inventory entry, description or architectural direction exists, but implementation is incomplete.
- **Target** — intended architecture, not a current functional guarantee.

Commit history remains intact. This changelog explains it in terms of features and project phases.
