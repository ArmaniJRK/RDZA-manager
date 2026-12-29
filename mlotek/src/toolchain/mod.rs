use std::fmt;
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolchainInfo {
    pub rustc_version: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolchainError {
    pub tool: &'static str,
    pub message: String,
}

impl fmt::Display for ToolchainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.tool, self.message)
    }
}

impl std::error::Error for ToolchainError {}

fn read_version(tool: &'static str) -> Result<String, ToolchainError> {
    let output = Command::new(tool)
        .arg("--version")
        .output()
        .map_err(|error| ToolchainError {
            tool,
            message: format!("Nie można uruchomić narzędzia: {}", error),
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(ToolchainError {
            tool,
            message: format!("Polecenie zakończyło się błędem: {}", stderr.trim()),
        });
    }

    let version = String::from_utf8_lossy(&output.stdout).trim().to_string();

    if version.is_empty() {
        return Err(ToolchainError {
            tool,
            message: "Narzędzie nie zwróciło informacji o wersji.".to_string(),
        });
    }

    Ok(version)
}

pub fn detect_rustc() -> Result<String, ToolchainError> {
    read_version("rustc")
}

pub fn detect() -> Result<ToolchainInfo, ToolchainError> {
    Ok(ToolchainInfo {
        rustc_version: detect_rustc()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_toolchain_error() {
        let error = ToolchainError {
            tool: "rustc",
            message: "brak narzędzia".to_string(),
        };

        assert_eq!(error.to_string(), "rustc: brak narzędzia");
    }

    #[test]
    fn detects_installed_rustc() {
        let version = detect_rustc().expect("rustc powinien być dostępny");
        assert!(version.starts_with("rustc "));
    }

    #[test]
    fn detects_native_toolchain() {
        let info = detect().expect("Natywny toolchain powinien być dostępny");
        assert!(info.rustc_version.starts_with("rustc "));
    }
}
