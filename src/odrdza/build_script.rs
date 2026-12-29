//! Native Rust build-script execution and Cargo-compatible instruction parsing.
use std::{collections::BTreeSet, fs, path::{Path, PathBuf}, process::Command};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BuildScriptOutput {
    pub rustc_cfg: Vec<String>,
    pub rustc_env: Vec<(String, String)>,
    pub link_search: Vec<String>,
    pub link_lib: Vec<String>,
    pub link_args: Vec<String>,
    pub rerun_if_changed: Vec<PathBuf>,
    pub rerun_if_env_changed: Vec<String>,
    pub warnings: Vec<String>,
}

pub fn parse_output(stdout: &str, root: &Path) -> Result<BuildScriptOutput, String> {
    let mut result = BuildScriptOutput::default();
    let mut changed = BTreeSet::new();
    let mut envs = BTreeSet::new();
    for line in stdout.lines() {
        let line = line.trim();
        if line.is_empty() { continue; }
        let instruction = line.strip_prefix("cargo::")
            .or_else(|| line.strip_prefix("cargo:"));
        let Some(instruction) = instruction else { continue; };
        let Some((key, value)) = instruction.split_once('=') else {
            return Err(format!("invalid build-script instruction: {line}"));
        };
        match key {
            "rustc-cfg" => result.rustc_cfg.push(value.to_owned()),
            "rustc-env" => {
                let (name, value) = value.split_once('=')
                    .ok_or_else(|| format!("invalid rustc-env instruction: {line}"))?;
                if name.is_empty() { return Err("rustc-env variable name cannot be empty".into()); }
                result.rustc_env.push((name.to_owned(), value.to_owned()));
            }
            "rustc-link-search" => result.link_search.push(value.to_owned()),
            "rustc-link-lib" => result.link_lib.push(value.to_owned()),
            "rustc-link-arg" | "rustc-link-arg-bin" | "rustc-link-arg-bins" |
            "rustc-link-arg-tests" | "rustc-link-arg-examples" | "rustc-link-arg-benches" =>
                result.link_args.push(value.to_owned()),
            "rerun-if-changed" => {
                let path = root.join(value);
                if changed.insert(path.clone()) { result.rerun_if_changed.push(path); }
            }
            "rerun-if-env-changed" => {
                if envs.insert(value.to_owned()) { result.rerun_if_env_changed.push(value.to_owned()); }
            }
            "warning" => result.warnings.push(value.to_owned()),
            "metadata" => {},
            other => return Err(format!("unsupported build-script instruction '{other}'")),
        }
    }
    Ok(result)
}

pub fn run(
    root: &Path, rustc: &Path, entry: &Path, edition: &str,
    optimization: &str, package_name: &str, package_version: &str,
) -> Result<BuildScriptOutput, String> {
    if !entry.is_file() { return Err(format!("build script does not exist: {}", entry.display())); }
    let out_dir = root.join("target/odrdza/build-script/out");
    let bin_dir = root.join("target/odrdza/build-script/bin");
    fs::create_dir_all(&out_dir).map_err(|e| format!("cannot create OUT_DIR: {e}"))?;
    fs::create_dir_all(&bin_dir).map_err(|e| format!("cannot create build-script bin dir: {e}"))?;
    let executable = bin_dir.join(if cfg!(windows) { "build-script.exe" } else { "build-script" });
    let mut compile = Command::new(rustc);
    compile.arg("--edition").arg(edition).arg(entry).arg("-o").arg(&executable);
    let level = match optimization { "release" => "3", "s" | "z" | "0" | "1" | "2" | "3" => optimization, _ => "0" };
    compile.arg("-C").arg(format!("opt-level={level}"));
    let output = compile.output().map_err(|e| format!("cannot compile build.rs: {e}"))?;
    if !output.status.success() {
        return Err(format!("build.rs compilation failed: {}", String::from_utf8_lossy(&output.stderr)));
    }
    let mut command = Command::new(&executable);
    command.current_dir(root).env("OUT_DIR", &out_dir)
        .env("CARGO_MANIFEST_DIR", root)
        .env("CARGO_PKG_NAME", package_name)
        .env("CARGO_PKG_VERSION", package_version)
        .env("CARGO_PKG_VERSION_MAJOR", package_version.split('.').next().unwrap_or(package_version))
        .env("CARGO_PKG_VERSION_MINOR", package_version.split('.').nth(1).unwrap_or("0"))
        .env("CARGO_PKG_VERSION_PATCH", package_version.split('.').nth(2).unwrap_or("0"));
    let output = command.output().map_err(|e| format!("cannot run build.rs: {e}"))?;
    if !output.status.success() {
        return Err(format!("build.rs failed ({}): {}", output.status, String::from_utf8_lossy(&output.stderr)));
    }
    parse_output(&String::from_utf8_lossy(&output.stdout), root)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_build_script_directives() {
        let dir = std::env::temp_dir();
        let parsed = parse_output("cargo::rustc-cfg=feature=demo\ncargo:rustc-env=BUILD_KIND=test\ncargo:rustc-link-lib=z\ncargo:rerun-if-env-changed=CC\ncargo:warning=hello\n", &dir).unwrap();
        assert_eq!(parsed.rustc_cfg, vec!["feature=demo"]);
        assert_eq!(parsed.rustc_env, vec![("BUILD_KIND".into(), "test".into())]);
        assert_eq!(parsed.link_lib, vec!["z"]);
        assert_eq!(parsed.rerun_if_env_changed, vec!["CC"]);
        assert_eq!(parsed.warnings, vec!["hello"]);
    }
}
