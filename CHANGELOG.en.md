# Changelog

All notable changes to the COLA / RDZA project.
The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and versioning follows [SemVer](https://semver.org/).

Note: the test-release numbering (v0.1.2) and the package version in
`Cargo.toml` (0.3.0) are not unified yet.

## [Unreleased]

### Added
- A registry of 30 directed translation routes for C, Node.js, Python, Rust,
  Kotlin and Ruby, plus `cola translate routes` and `cola translate plan`.
- An experimental Python → Rust adapter: one typed function, `return`,
  limited `if/else`, explicit rejection of unsupported syntax;
  the Python `int` → Rust `i64` limitation is documented.
- Translation and library-interoperability architecture documentation
  (`docs/language-interop.md`, `docs/first-adapter.md`, `translations/`).
- Ruby and Node.js language identifiers in package manifests.
- Optional Tor SOCKS5 transport for HTTP(S) downloads (`cola transport-tor`).
- Ed25519 registry-index signatures, trusted-key management, multiple HTTPS
  registries, and exact-version lockfile synchronization.
- Named HTTPS repositories, reusable package profiles, transaction history,
  install locking, dependency lockfile generation, and pre-install
  dependency planning.
- Preflight of declared system tools, runtimes and native libraries;
  rollback of newly installed packages on install failure.
- Reverse-dependency protection, `cola doctor`, and `cola lock` snapshot export.
- An aptitude-style interactive terminal package manager (`cola tui`) with
  search, installed-only view, refresh, install, and confirmed removal.
- OdRdza lifecycle actions: deps, configure, build, test, check, install,
  package, clean and rebuild.
- Package commands: download, outdated, check, freeze and cache management;
  apt/pip-style aliases.
- age file encryption (`cola crypto encrypt/decrypt`) and toolchain audit
  (`cola audit`, including `--json`).
- Maltego integration (transforms).

## [0.1.2] - 2026-12-26

Test pre-release; Android ARM64 binary in `releases/v0.1.2/`.

### Added
- Expanded translation engine and intermediate representation (IR).
- OdRdza descriptor support: `.rdza`, `.rdz`, `.rsni`.
- Rust-first architecture for COLA, RDZA and OdRdza, and the Rust-based
  Android application build direction.

### Changed
- Synchronized the `main` branch between GitLab and GitHub
  (merge: synchronize GitLab main with COLA).

## 2026-12-25 — from RDZA to COLA

### Added
- Initial migration of the RDZA package manager into its own repository:
  `Cargo.toml`, `src/main.rs`, the `registry/index.json` registry,
  PL/EN documentation, and the GitHub Actions workflow.
- The `rdza-build` module with `rdza build` and `rdza clean` commands.
- A safe GitLab ↔ GitHub synchronization script.
- Archive-extraction hardening: path validation, rejection of symbolic and
  hard links, SHA-256 verification (the `fix/archive-security` branch).
- Single-job GitLab CI (`testy-rdza`: fmt-check, Clippy, tests, release
  build) on `main` and merge requests, with no auto-formatting and no
  pushing from CI.

### Changed
- RDZA evolved into COLA: the `COLA_HOME` prefix, `cola sync` with a
  lockfile, Ed25519 index signatures, build backends (Cargo, CMake, Make,
  npm, Python, Gradle/Kotlin, OdRdza), `cola crypto`, Maltego transforms,
  and Chimera Linux validation.
- CI hardening: checkout fixes for the SHA-256 repository, the Chimera
  toolchain, an optional Nikto scan only for an authorized staging target,
  and avoiding concurrent formatter runs.
- Android ARM64 validation and Rust formatting finalized before merging
  `fix/archive-security` into `main` (GitLab MR !4).

### Fixed
- The default registry points at the RDZA-manager repository.
- The CI formatter no longer pushes changes to branches or loops pipelines.
