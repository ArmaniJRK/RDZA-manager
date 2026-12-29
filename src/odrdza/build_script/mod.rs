//! Native build-script runtime for OdRdza.
//! Build scripts execute on HOST and produce artifacts for TARGET.

pub mod compiler;
pub mod environment;
pub mod output;
pub mod runner;

pub use compiler::{compile_script, HostDependency};
pub use environment::BuildScriptEnvironment;
pub use output::BuildScriptOutput;
pub use runner::{run_script, BuildScriptExecution};

use std::path::Path;

/// Compile and execute a project build script on HOST.
pub fn run(
    root: &Path,
    rustc: &Path,
    entry: &Path,
    edition: &str,
    optimization: &str,
    package_name: &str,
    package_version: &str,
    target: &super::backend::Target,
) -> Result<BuildScriptOutput, String> {
    let host = super::backend::Target::host();
    let output_dir = root.join("target/odrdza/build-script");
    let executable = output_dir.join(if cfg!(windows) { "build-script.exe" } else { "build-script" });
    compile_script(rustc, entry, &executable, &host, &[], &[], edition)?;
    let environment = BuildScriptEnvironment::new(
        root,
        output_dir.join("out"),
        package_name,
        package_version,
        &host,
        target,
        optimization == "debug" || optimization == "0",
    );
    let execution = run_script(&executable, &environment)?;
    Ok(execution.output)
}
