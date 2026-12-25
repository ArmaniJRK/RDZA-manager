# Changelog

All notable changes to RDZA are documented in this file.

## [Unreleased]

### Added
- `rdza doctor` diagnostics for the toolchain and system dependencies.
- Support for local TAR, TAR.GZ, TAR.XZ, TAR.ZST archives and DEB payloads as private RDZA packages.

### Security
- Archive path validation and rejection of links and special entries.
- Download, extraction and input-file size limits.
- DEB payload extraction without maintainer-script execution or writes to system directories.

### CI
- Locked dependencies through `Cargo.lock` and Cargo commands using `--locked`.
- Termux smoke test and native liblzma prerequisites in CI.
