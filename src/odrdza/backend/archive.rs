use std::{fs, path::Path, process::Command};

use super::toolchain::Toolchain;

pub fn create_static_library(
    output: &Path,
    objects: &[std::path::PathBuf],
    tools: &Toolchain,
) -> Result<(), String> {
    if objects.is_empty() {
        return Err("cannot create an archive without object files".into());
    }

    for object in objects {
        if !object.is_file() {
            return Err(format!("object file does not exist: {}", object.display()));
        }
    }

    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("cannot create archive directory: {e}"))?;
    }

    let result = Command::new(&tools.archiver)
        .arg("rcsD")
        .arg(output)
        .args(objects)
        .output()
        .map_err(|e| format!("cannot start llvm-ar: {e}"))?;

    if !result.status.success() {
        return Err(format!(
            "archive creation failed ({}):\n{}",
            result.status,
            String::from_utf8_lossy(&result.stderr)
        ));
    }

    Ok(())
}
