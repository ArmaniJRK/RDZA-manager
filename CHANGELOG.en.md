# Changelog

All notable changes to RDZA are documented in this file.

## [Unreleased]

### Added
- `rdza doctor` command to diagnose build tools, liblzma, and optional application runtimes.
- `scripts/termux-smoke.sh` to validate the environment and run checks directly inside Termux.

### Security / CI
- Pinned GitHub Actions to full commit SHAs.

### Added
- Local archive installation for `.tar`, `.tar.gz`, `.tar.xz` and `.tar.zst`.
- Import of `.deb` packages into RDZA's private storage, including Debian control metadata and gzip, xz or zstd data archives.
- Limits for downloads, decompression, archive entry counts and local directory copies.
- Validation of archive paths and application entrypoints; rejection of links and special archive entries.
- Explicit `RDZA_ALLOW_PACKAGE_BUILD=1` opt-in before running Cargo build scripts from packages.

### Changed
- Added the Rust `xz2` and `zstd` dependencies.
- Hardened HTTPS downloads and temporary installation directories.
- Expanded CI to format the Rust workspace and run Clippy, tests and a release build.

### Limitations
- `.deb` import is not a replacement for `dpkg`: it does not install into system directories, run maintainer scripts or resolve system dependencies.
- Complete build backends for Python, Node.js, Kotlin and C projects are not implemented yet.
- Publisher signatures, a complete RDZA package lockfile, transactional rollback and Git commit pinning remain future work.
