use std::{path::Path, process::Command};

use super::{environment::BuildScriptEnvironment, output::BuildScriptOutput};

#[derive(Debug, Clone)]
pub struct BuildScriptExecution {
    pub output: BuildScriptOutput,
    pub stdout: String,
    pub stderr: String,
}

/// Execute a previously compiled build script on HOST.
pub fn run_script(
    executable: &Path,
    environment: &BuildScriptEnvironment,
) -> Result<BuildScriptExecution, String> {
    if !executable.is_file() {
        return Err(format!(
            "build-script executable does not exist: {}",
            executable.display()
        ));
    }

    environment.validate_directories()?;

    let mut command = Command::new(executable);
    command.current_dir(&environment.manifest_dir);
    environment.apply(&mut command);

    let result = command
        .output()
        .map_err(|error| format!("cannot execute build script: {error}"))?;

    let stdout = String::from_utf8_lossy(&result.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&result.stderr).into_owned();

    if !result.status.success() {
        return Err(format!(
            "build script failed with status {}\nstdout:\n{}\nstderr:\n{}",
            result.status, stdout, stderr
        ));
    }

    let output = BuildScriptOutput::parse(&stdout);

    for warning in &output.warnings {
        eprintln!("[OdRdza build-script warning] {warning}");
    }

    Ok(BuildScriptExecution {
        output,
        stdout,
        stderr,
    })
}
