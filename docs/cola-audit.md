# COLA module verification engine

COLA now exposes `cola audit`, an extensible verifier for the local toolchain.

## Commands

- `cola audit` — detect built-in tools and report versions/status.
- `cola audit --json` — emit machine-readable JSON for CI and report collectors.
- `cola audit --strict` — treat absent optional tools as failures.
- `cola audit --run` — additionally run configured module checks.

Built-in probes cover Rust/Cargo, Git, Python, Chimera's `apk` and `cbuild`, Nikto, and the Maltego Transforms SDK. Chimera, Nikto, and Maltego are optional on hosts that do not provide them. The dedicated CI jobs remain responsible for their full environment-specific tests.

## Adding N modules

Copy `cola-modules.example.rdza` to `cola-modules.rdza` in the project directory and add one `module` block per extra tool:

```text
module {
    name = "My compiler"
    program = "my-compiler"
    version_args = ["--version"]
    check_args = ["--self-test"]
    required = false
}
```

The program field must be a PATH executable name, not a path or shell command. Arguments are passed directly to the process; no shell expansion, pipes, or interpolation occur. Configured check commands are only executed when `--run` is explicitly supplied. Treat the module file as executable configuration and only use trusted files.

Nikto's normal COLA audit probe only checks that the scanner is installed and reads its version. Actual HTTP/HTTPS scanning remains a separate explicit operation against a staging target you are authorized to test. Never place public or third-party targets in an automatic check configuration.

## Architecture

Rust is the orchestration and reporting core. Tool-specific integrations remain adapters:
- Maltego: official Python `maltego-transforms` SDK.
- Chimera: `apk` / `cbuild` environment and CI container.
- Nikto: dedicated scanner job with target validation.
- Additional tools: `cola-modules.rdza` entries.

The audit is a verifier, not a replacement for the individual tools or their full test suites.
