use std::{fs, path::Path, process::Command};

use super::{target::Target, toolchain::Toolchain};

pub fn link_native(
    output: &Path,
    objects: &[std::path::PathBuf],
    libraries: &[std::path::PathBuf],
    target: &Target,
    tools: &Toolchain,
) -> Result<(), String> {
    if objects.is_empty() {
        return Err("cannot link without object files".into());
    }

    for file in objects.iter().chain(libraries.iter()) {
        if !file.is_file() {
            return Err(format!("link input does not exist: {}", file.display()));
        }
    }

    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create linker output directory: {e}"))?;
    }

    let result = Command::new(&tools.linker)
        .arg(format!("--target={}", target.triple))
        .args(objects)
        .args(libraries)
        .arg("-o")
        .arg(output)
        .output()
        .map_err(|e| format!("cannot start native linker: {e}"))?;

    if !result.status.success() {
        return Err(format!(
            "native linking failed ({}):\n{}",
            result.status,
            String::from_utf8_lossy(&result.stderr)
        ));
    }

    Ok(())
}
