# rdza-build

The integrated build subsystem exposes:

```sh
rdza build [--system BACKEND] [--dir DIR] [-- BACKEND_ARGS...]
rdza clean [--system BACKEND] [--dir DIR]
```

Backends:
- `cargo`: release build / Cargo clean.
- `cmake`: configure and build Release.
- `make`: parallel Make build / Make clean.
- `npm`: run the package's `build` script; if absent, run its test script.
- `python`: byte-compile the source tree with Python 3.
- `gradle`: Gradle build/clean, preferring the project wrapper.
- `kotlin`: run a package-provided `build.sh`; Gradle Kotlin projects use the Gradle backend.

Detection uses project descriptors. An explicit `--system` or `[build].system` in `rdza.toml` takes precedence. The manager never installs toolchains automatically. Clean only removes known generated top-level directories and refuses symlinked cleanup targets.
