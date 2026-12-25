# Language translation and library interoperability architecture

## Responsibilities

- **COLA**: user-facing orchestration, route selection, diagnostics, dependency resolution, provenance and cache management.
- **RDZA**: package metadata, version constraints, runtime/toolchain packages, lockfiles and reproducible installation of adapter dependencies.
- **OdRdza**: build/test/package execution for adapter toolchains and translated projects. It remains a build backend, not a language translator.

## Supported language family

The first language family is C, Node.js, Python, Rust, Kotlin and Ruby. Its complete directed graph has 6 × 5 = 30 routes. Each route is named `<source>2<target>`; both directions are independent implementations and tests.

## Translation pipeline

1. Detect and validate the source language/version from explicit manifest metadata (never guess silently).
2. Resolve imports, packages, native libraries and licenses through RDZA metadata.
3. Parse source into a typed intermediate representation (IR), retaining source locations and debug/provenance information.
4. Apply source-to-IR and IR-to-target lowering passes with explicit capability checks.
5. Resolve target runtime/library bindings; prefer ABI/FFI or WebAssembly reuse over source translation for third-party libraries.
6. Emit target files plus a machine-readable translation report and dependency lock data.
7. Compile, run unit/conformance tests and compare observable behavior where tests or fixtures are available.

## Semantic guarantees

A route must declare a versioned feature profile. It must preserve integer overflow rules, numeric precision, nullability, ownership/lifetimes, exceptions/errors, async/concurrency behavior, memory/resource ownership, Unicode/string semantics, filesystem/network behavior and ABI calling conventions—or emit a blocking diagnostic where preservation is impossible. No silent lossy conversion is permitted.

## Third-party library policy

Use this priority order: (1) native binding to the original library; (2) official language binding; (3) stable C ABI/FFI; (4) WebAssembly/WASI; (5) isolated RPC/process adapter; (6) source-level port when legally and technically viable. Keep original version, license, checksums, upstream URL, ABI and transitive dependencies in the package metadata. RDZA locks exact versions. OdRdza builds adapters in declared, reproducible steps.

## Route lifecycle and acceptance

A route is not supported until it has: a parser/frontend, typed IR mapping, target emitter/binding, explicit unsupported-feature diagnostics, fixtures for representative syntax and edge cases, cross-runtime conformance tests, dependency/license handling, documentation and CI coverage. Status values: planned, experimental, supported, deprecated. Only `supported` means production-ready.

## Security

Do not execute translated code during inspection. Build/test execution must use declared OdRdza steps and an isolated build directory. Do not fetch arbitrary dependencies without RDZA resolution and integrity checks. Preserve signing and checksum verification. Treat source comments, manifests and generated code as untrusted input.
