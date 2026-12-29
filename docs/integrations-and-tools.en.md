# External integrations, packages and tools

This document inventories integrations visible in the current RDZA-manager
repository. It distinguishes executable code, adapters, presence probes,
metadata catalogues and planned work. Mentioning a program does not mean COLA
installs, runs or replaces it.

## 1. Build systems and package ecosystems

- **Cargo / Rust** — detects `Cargo.toml` and runs
`cargo build --release` and `cargo clean`. Implemented.
- **CMake** — detects `CMakeLists.txt`, configures the `build`
directory and builds Release. Implemented.
- **Make** — detects `Makefile` / `GNUmakefile`, runs `make`;
cleanup uses `make clean`. Implemented.
- **Node.js / npm** — detects `package.json` and runs
`npm run build`. Implemented.
- **Python** — detects `pyproject.toml`, `setup.py` or
`requirements.txt`; runs `python -m build` or `compileall`. Implemented,
project-dependent.
- **Gradle / Kotlin** — detects Gradle files and wrapper;
runs `gradle build`. Implemented.
- **OdRdza** — executes the `OdRdza.rdza` recipe and its explicit
steps. Implemented as a backend.

The backend can be selected in rdza.rdza (build block, system key) or with --system.
Automatic detection looks for ecosystem-specific project files. COLA launches
programs directly, without a shell.

### Libraries and native dependencies

A package manifest may declare required host tools, runtimes and libraries.
Executables are checked through PATH and native libraries through pkg-config.
COLA does not automatically install system libraries and does not claim that
every library has a binding.

Main Rust libraries listed in Cargo.toml:

- HTTP and transport: reqwest with rustls, SOCKS and JSON.
- Serialization and configuration: serde, serde_json and COLA's own format (src/format).
- Versioning and integrity: semver, sha2.
- Archives: tar, flate2.
- Terminal UI: crossterm.
- Encoding and signatures: base64, ed25519-dalek.
- File encryption: age, rpassword.
- Tests: tempfile.

These are COLA's own dependencies, not system libraries automatically
installed for arbitrary packages.

## 2. Chimera Linux

The audit code contains optional presence probes for the apk and cbuild
commands. They can report whether Chimera Linux tools are available on the
host. They are not yet an adapter that manages Chimera repositories, installs
packages through apk, or maps RDZA dependencies to Chimera packages.

Status: tool probes are implemented; full Chimera package-manager integration
remains future work.

## 3. Maltego

integrations/maltego contains an adapter based on the official Python
maltego-transforms package. It exposes a local, passive COLA package-summary
transform. It performs no external OSINT lookups, host scanning or connections
to third-party services. The included transform requires no API keys.

Unit tests cover summary generation and rejection of empty data and control
characters.

Status: adapter code and tests exist; the integration is limited to a local
package-metadata transform.

## 4. Nikto

COLA audit can detect the nikto executable and read its version. Detection
does not start a scan. The code supports explicit execution of a configured
check module with --run and requires COLA_NIKTO_TARGET to contain an
HTTP/HTTPS URL. The configuration must explicitly include the
${COLA_NIKTO_TARGET} placeholder; the target is never guessed.

cola-modules.example.rdza does not configure a Nikto scan. The built-in probe
checks only the version. There is no automatic scanning of third-party hosts.

Status: version probing is implemented; scanning requires separate explicit
configuration and an authorized target.

## 5. Metasploit

meth/msf-metadata.json contains a Metasploit module metadata catalogue. It is
descriptive data, not an adapter that launches the framework. Its presence
does not mean COLA installs Metasploit, loads Ruby modules, runs exploits or
manages sessions.

Status: metadata catalogue present; runtime integration with the Metasploit
framework has not been confirmed.

## 6. Audit, security and cryptography

COLA code includes:

- tool availability and version checks through cola audit;
- text and JSON reports, plus --strict mode;
- additional checks run only after explicit --run;
- executable-name validation and direct process execution,
without shell command interpretation;
- SHA-256 archive verification before extraction;
- optional Ed25519 index signatures and trusted-key management;
- age-format passphrase-based file encryption;
- optional Tor SOCKS5 transport for HTTP(S) requests.

These are COLA features. They should not be confused with a full system audit,
vulnerability scanner or security certification.

## 7. Forensics and other tools — status

The current repository tree does not contain a confirmed runtime adapter for
Autopsy or The Sleuth Kit. No confirmed executable integration for
bulk_extractor, hashdeep or binwalk was found either.

Treat these tools as candidates for separate adapters, not as already
connected modules. Future adapters should declare their dependencies,
versions, licenses, tests, result reporting and analysis-scope controls.

## 8. Adding more tools

Additional probes can be declared in a local cola-modules.rdza, copied from
cola-modules.example.rdza. Each entry defines a name, program, version
arguments, optional check arguments and whether the tool is required. This
file is executable configuration: use only trusted entries and programs.

Minimal example:

```text
module {
    name = "My tool"
    program = "my-tool"
    version_args = ["--version"]
    check_args = ["--self-test"]
    required = false
}
```

Arguments are passed directly to the program and are not interpreted by a
shell. check_args are executed only with explicit --run.

## 9. Status terminology

- **Implemented** — integration code exists in the repository.
- **Tested** — a test checks the stated behavior.
- **Probe** — tool presence or version is checked; this is not
equivalent to integration of the tool's functionality.
- **Metadata** — descriptive data is present, without launching
the external program.
- **Planned** — no complete adapter exists in the current code.

Statuses apply only to the scope described for each tool.
