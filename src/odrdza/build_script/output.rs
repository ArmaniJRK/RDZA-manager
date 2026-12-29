use std::path::PathBuf;

/// Instructions emitted by a build script.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BuildScriptOutput {
    pub rustc_cfg: Vec<String>,
    pub rustc_check_cfg: Vec<String>,
    pub rustc_env: Vec<(String, String)>,
    pub link_lib: Vec<String>,
    pub link_search: Vec<String>,
    pub link_args: Vec<String>,
    pub rerun_if_changed: Vec<PathBuf>,
    pub rerun_if_env_changed: Vec<String>,
    pub warnings: Vec<String>,
    pub metadata: Vec<(String, String)>,
}

impl BuildScriptOutput {
    pub fn parse(stdout: &str) -> Self {
        let mut result = Self::default();

        for line in stdout.lines() {
            let line = line.trim();

            let directive = line
                .strip_prefix("cargo::")
                .or_else(|| line.strip_prefix("cargo:"));

            let Some(directive) = directive else {
                continue;
            };

            let Some((key, value)) = directive.split_once('=') else {
                continue;
            };

            match key {
                "rustc-cfg" => result.rustc_cfg.push(value.into()),
                "rustc-check-cfg" => result.rustc_check_cfg.push(value.into()),
                "rustc-env" => {
                    if let Some((name, value)) = value.split_once('=') {
                        result.rustc_env.push((name.into(), value.into()));
                    }
                }
                "rustc-link-lib" => result.link_lib.push(value.into()),
                "rustc-link-arg" | "rustc-link-arg-bin" | "rustc-link-arg-bins" |
                "rustc-link-arg-tests" | "rustc-link-arg-examples" | "rustc-link-arg-benches" => {
                    result.link_args.push(value.into());
                },
                "rustc-link-search" => result.link_search.push(value.into()),
                "rerun-if-changed" => {
                    result.rerun_if_changed.push(PathBuf::from(value));
                }
                "rerun-if-env-changed" => {
                    result.rerun_if_env_changed.push(value.into());
                }
                "warning" => result.warnings.push(value.into()),
                "metadata" => {
                    if let Some((name, value)) = value.split_once('=') {
                        result.metadata.push((name.into(), value.into()));
                    }
                }
                _ => {}
            }
        }

        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rustc_directives() {
        let output = BuildScriptOutput::parse(
            "cargo:rustc-cfg=ring_core\n\
             cargo::rustc-env=MODE=release\n\
             cargo:rustc-link-lib=static=ring_core\n\
             cargo:rustc-link-search=native=/tmp/out\n\
             cargo:rerun-if-changed=build.rs\n\
             cargo:rerun-if-env-changed=CC\n\
             cargo:warning=example warning\n",
        );

        assert_eq!(output.rustc_cfg, vec!["ring_core"]);
        assert_eq!(output.rustc_env, vec![("MODE".into(), "release".into())]);
        assert_eq!(output.link_lib, vec!["static=ring_core"]);
        assert_eq!(output.link_search, vec!["native=/tmp/out"]);
        assert_eq!(output.rerun_if_changed, vec![PathBuf::from("build.rs")]);
        assert_eq!(output.rerun_if_env_changed, vec!["CC"]);
        assert_eq!(output.warnings, vec!["example warning"]);
    }

    #[test]
    fn ignores_non_cargo_output() {
        let output = BuildScriptOutput::parse(
            "ordinary output\n\
             cargo:rustc-cfg=android\n\
             another ordinary line\n",
        );

        assert_eq!(output.rustc_cfg, vec!["android"]);
        assert!(output.warnings.is_empty());
    }
}
