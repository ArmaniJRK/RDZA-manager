# OdRdza — native RDZA manifest format

OdRdza is RDZA's native package manifest format. It uses TOML syntax with the `.rdza` extension; the canonical filename is `OdRdza.rdza`.

```toml
[package]
name = "my-app"
version = "1.0.0"
description = "Example app"
kind = "application"
language = "rust"

[dependencies]
some-library = "^1.2"

[build]
system = "cargo"
```

Package dependencies, application metadata and build backend selection live in one OdRdza manifest. Backend values remain compatible with Cargo, CMake, Make, npm, Python and Gradle. OdRdza orchestrates these tools; it does not replace them.

## Compatibility

- New packages should use `OdRdza.rdza`.
- Existing `rdza.toml` manifests remain readable as a compatibility fallback.
- If both files exist, `OdRdza.rdza` takes precedence.
- `Cargo.toml` remains unchanged for RDZA's own Rust dependencies.

## Create a manifest

```sh
rdza odrdza init [DIR]
```

## Language

Set `RDZA_LANG=pl` for Polish or `RDZA_LANG=en` for English. English is the default.
