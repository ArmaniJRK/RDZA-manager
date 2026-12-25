# COLA / RDZA / OdRdza — language ports

This directory defines the language interoperability and translation subsystem.

## Language set

The initial language set is C, Node.js, Python, Rust, Kotlin and Ruby. The directional matrix contains 30 distinct routes. Each route has a stable module name `<source>2<target>` (for example `python2rust` and `rust2python`).

## Meaning of a port

A port is a compiler/interoperability adapter, not a string-based syntax replacement. A production adapter must:

1. identify and parse the source language with a real parser/compiler frontend;
2. preserve program structure, types, control flow, errors and observable behavior;
3. map source APIs and dependencies to target APIs or explicit compatibility shims;
4. emit target source or a target-native binding, with provenance and diagnostics;
5. run conformance tests against source and target implementations.

No adapter may claim full compatibility merely because it can rewrite keywords. Unsupported constructs and semantic mismatches must be reported, not silently discarded.

## Library interoperability

Libraries should be reused before being translated. Prefer, in order: stable C ABI/FFI bindings; language-native extension APIs; WebAssembly/WASI where supported; generated RPC bindings for process isolation; source translation only when a compatible runtime/ABI is unavailable and licensing permits it. Preserve upstream license notices and dependency metadata. Never translate or bundle a library without retaining its license and provenance.

## Runtime requirements

Adapters must declare their frontend, backend, runtime/compiler requirements, supported language versions, feature coverage and limitations. Missing optional runtimes must produce actionable diagnostics; they must not be downloaded or executed implicitly during translation.

## Status

`ports.toml` is the canonical directional route inventory. Routes marked `planned` are not implemented yet. A route becomes supported only after its implementation, semantic conformance suite, dependency integration and CI job are merged.
