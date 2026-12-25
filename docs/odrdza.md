# OdRdza build backend

OdRdza is a build backend alongside Cargo, CMake, Make, npm, Python and Gradle. It is not RDZA's package manifest. The build descriptor is named OdRdza.rdza and contains the backend's tool requirements, native libraries and ordered build/clean steps.

## Example descriptor

[dependencies]
tools = ["cargo", "rustc"]
libraries = []
steps = [{ program = "cargo", args = ["fetch"] }]

[build]
steps = [
  { program = "cargo", args = ["test", "--all-targets"] },
  { program = "cargo", args = ["build", "--release"] }
]

[clean]
steps = [
  { program = "cargo", args = ["clean"] }
]

## Dependency handling

- tools: executable programs that must be available on PATH (for example cargo, cmake, make, npm, python, gradle);
- libraries: pkg-config package names for native system libraries (for example openssl, zlib, sqlite3);
- steps: dependency-manager commands run before compilation (for example cargo fetch, npm ci, python -m pip install -r requirements.txt, or ./gradlew --refresh-dependencies);
- every program used by a build or clean step is also checked;
- if libraries are declared, pkg-config/pkgconf must be installed;
- missing dependencies stop the build with an actionable error.

The RDZA manager itself uses Rust crates already declared in Cargo.toml (reqwest with rustls, serde, serde_json, toml, semver, flate2, tar and sha2); it does not need extra system libraries for those crates. OdRdza verifies project prerequisites but does not silently install host packages. Installation differs between Termux, Debian/Ubuntu, Fedora, Arch, macOS and Windows; use the relevant system package manager.

## Dependency resolution

Dependency preparation steps are declared in [dependencies]. They run before build steps and use the same safe command/argument model. OdRdza delegates language-specific packages to the matching package manager rather than duplicating Cargo, npm, pip or Gradle dependency resolution.

## Build steps

Each step has a program, an argument array, and optional working directory and environment:

{ program = "cargo", args = ["build", "--release"], cwd = ".", env = { RUST_BACKTRACE = "1" } }

Arguments are passed directly without shell expansion. Step working directories must remain inside the project tree. Steps run in order; a failing step stops the pipeline. Extra arguments passed to rdza build are appended to the final configured step.

## Commands

- rdza build (auto-detect OdRdza.rdza)
- rdza build --system odrdza
- rdza clean --system odrdza
