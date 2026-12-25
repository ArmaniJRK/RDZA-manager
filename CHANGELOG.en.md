# Changelog

All notable changes to RDZA are documented in this file.

## [Unreleased]

### Added
- Integrated `rdza build` and `rdza clean` commands with Cargo, CMake, Make, npm, Python, Gradle and Kotlin CLI backends.
- Imported the Kotlin/JVM and Node.js communicator ports as separate packages under `packages/`, including upstream tests.
- Vendored portable IR v1 and the working Python-to-JavaScript translator path with tests.
- Extended `rdza doctor` to detect npm and kotlinc.
- Added documentation for build backends, language packages and translation limitations.

### Security / CI
- Build cleanup refuses symlinked targets and paths outside the project root.

### Limitations
- Language ports are standalone application packages, not dependencies of the RDZA manager core.
- No Kotlin/Node/Rust/C translation directions are claimed complete beyond the implemented Python-to-JavaScript path.
