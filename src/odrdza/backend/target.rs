use std::fmt;
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub arch: String,
    pub os: String,
    pub env: String,
    pub triple: String,
}

impl Target {
    pub fn from_triple(triple: &str) -> Self {
        let arch = triple.split('-').next().unwrap_or("unknown").to_owned();

        let (os, env) = if triple.contains("android") {
            ("android", "android")
        } else if triple.contains("linux") {
            let env = if triple.contains("musl") {
                "musl"
            } else if triple.contains("gnu") {
                "gnu"
            } else {
                "unknown"
            };
            ("linux", env)
        } else if triple.contains("windows") {
            let env = if triple.contains("msvc") {
                "msvc"
            } else {
                "gnu"
            };
            ("windows", env)
        } else if triple.contains("apple-darwin") {
            ("macos", "darwin")
        } else {
            ("unknown", "unknown")
        };

        Self {
            arch,
            os: os.into(),
            env: env.into(),
            triple: triple.into(),
        }
    }

    /// Detects the HOST triple using the exact Rust compiler selected by OdRdza.
    pub fn from_rustc(rustc: &std::path::Path) -> Result<Self, String> {
        let output = Command::new(rustc)
            .arg("-vV")
            .output()
            .map_err(|error| format!("cannot execute rustc: {error}"))?;

        if !output.status.success() {
            return Err(format!(
                "rustc -vV failed:\n{}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        let information = String::from_utf8_lossy(&output.stdout);
        let triple = information
            .lines()
            .find_map(|line| line.strip_prefix("host: "))
            .ok_or_else(|| "rustc -vV did not report a HOST target".to_owned())?;

        let target = Self::from_triple(triple);
        if !target.is_supported() {
            return Err(format!("unsupported Rust compiler HOST target: {triple}"));
        }

        Ok(target)
    }

    pub fn host() -> Self {
        let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());

        let output = Command::new(rustc).arg("-vV").output();

        if let Ok(output) = output {
            if output.status.success() {
                let information = String::from_utf8_lossy(&output.stdout);

                if let Some(triple) = information
                    .lines()
                    .find_map(|line| line.strip_prefix("host: "))
                {
                    return Self::from_triple(triple);
                }
            }
        }

        Self::from_triple("unsupported-target")
    }

    pub fn is_supported(&self) -> bool {
        matches!(self.os.as_str(), "android" | "linux" | "windows" | "macos")
            && self.arch != "unknown"
    }
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.triple)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_target_has_architecture_and_os() {
        let target = Target::host();

        assert!(!target.arch.is_empty());
        assert!(!target.os.is_empty());
        assert!(!target.triple.is_empty());
    }

    #[test]
    fn detects_host_using_selected_rustc() {
        let target = Target::from_rustc(std::path::Path::new("rustc")).unwrap();
        assert!(target.is_supported());
        assert!(!target.triple.is_empty());
    }

    #[test]
    fn detects_android_target() {
        let target = Target::from_triple("aarch64-linux-android");

        assert_eq!(target.arch, "aarch64");
        assert_eq!(target.os, "android");
        assert_eq!(target.env, "android");
        assert!(target.is_supported());
    }

    #[test]
    fn detects_linux_gnu_target() {
        let target = Target::from_triple("aarch64-unknown-linux-gnu");

        assert_eq!(target.os, "linux");
        assert_eq!(target.env, "gnu");
    }

    #[test]
    fn rejects_unknown_target() {
        let target = Target::from_triple("unsupported-target");

        assert!(!target.is_supported());
    }
}
