use std::{collections::BTreeMap, path::PathBuf, process::Command};

use crate::odrdza::backend::Target;

/// Environment supplied to a build script.
///
/// HOST identifies the machine executing the script.
/// TARGET identifies the platform for which the project is built.
#[derive(Debug, Clone)]
pub struct BuildScriptEnvironment {
    pub manifest_dir: PathBuf,
    pub out_dir: PathBuf,
    pub package_name: String,
    pub package_version: String,
    pub host: String,
    pub target: String,
    pub debug: bool,
}

impl BuildScriptEnvironment {
    pub fn new(
        manifest_dir: impl Into<PathBuf>,
        out_dir: impl Into<PathBuf>,
        package_name: impl Into<String>,
        package_version: impl Into<String>,
        host: &Target,
        target: &Target,
        debug: bool,
    ) -> Self {
        Self {
            manifest_dir: manifest_dir.into(),
            out_dir: out_dir.into(),
            package_name: package_name.into(),
            package_version: package_version.into(),
            host: host.triple.clone(),
            target: target.triple.clone(),
            debug,
        }
    }

    pub fn variables(&self) -> BTreeMap<String, String> {
        let mut vars = BTreeMap::new();

        let version = self.package_version.split('-').next().unwrap_or("");
        let mut parts = version.split('.');
        let major = parts.next().unwrap_or("0");
        let minor = parts.next().unwrap_or("0");
        let patch = parts.next().unwrap_or("0");

        let target = Target::from_triple(&self.target);

        let endian = match target.arch.as_str() {
            "aarch64" | "arm" | "armv7" | "i386" | "i686" | "x86_64" | "riscv64" | "wasm32" => {
                "little"
            }
            "powerpc" | "powerpc64" | "s390x" => "big",
            _ => "little",
        };

        let pointer_width = match target.arch.as_str() {
            "i386" | "i486" | "i586" | "i686" | "arm" | "wasm32" => "32",
            "aarch64" | "x86_64" | "riscv64" | "powerpc64" | "s390x" | "wasm64" => "64",
            _ => "unknown",
        };

        let family = if target.os == "windows" {
            "windows"
        } else {
            "unix"
        };

        vars.insert(
            "CARGO_MANIFEST_DIR".into(),
            self.manifest_dir.to_string_lossy().into_owned(),
        );
        vars.insert(
            "OUT_DIR".into(),
            self.out_dir.to_string_lossy().into_owned(),
        );
        vars.insert("CARGO_PKG_NAME".into(), self.package_name.clone());
        vars.insert("CARGO_PKG_VERSION".into(), self.package_version.clone());
        vars.insert("CARGO_PKG_VERSION_MAJOR".into(), major.into());
        vars.insert("CARGO_PKG_VERSION_MINOR".into(), minor.into());
        vars.insert("CARGO_PKG_VERSION_PATCH".into(), patch.into());
        vars.insert("CARGO_PKG_VERSION_PRE".into(), String::new());

        vars.insert("HOST".into(), self.host.clone());
        vars.insert("TARGET".into(), self.target.clone());
        vars.insert("DEBUG".into(), self.debug.to_string());
        vars.insert(
            "PROFILE".into(),
            if self.debug { "debug" } else { "release" }.into(),
        );
        vars.insert(
            "OPT_LEVEL".into(),
            if self.debug { "0" } else { "3" }.into(),
        );

        vars.insert("CARGO_CFG_TARGET_ARCH".into(), target.arch);
        vars.insert("CARGO_CFG_TARGET_OS".into(), target.os);
        vars.insert("CARGO_CFG_TARGET_ENV".into(), target.env);
        vars.insert("CARGO_CFG_TARGET_ENDIAN".into(), endian.into());
        vars.insert(
            "CARGO_CFG_TARGET_POINTER_WIDTH".into(),
            pointer_width.into(),
        );
        vars.insert("CARGO_CFG_TARGET_FAMILY".into(), family.into());

        vars
    }

    pub fn apply(&self, command: &mut Command) {
        for (key, value) in self.variables() {
            command.env(key, value);
        }
    }

    pub fn validate_directories(&self) -> Result<(), String> {
        if !self.manifest_dir.is_dir() {
            return Err(format!(
                "build-script manifest directory does not exist: {}",
                self.manifest_dir.display()
            ));
        }

        std::fs::create_dir_all(&self.out_dir)
            .map_err(|e| format!("cannot create build-script OUT_DIR: {e}"))?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separates_host_and_target() {
        let host = Target::from_triple("aarch64-linux-android");
        let target = Target::from_triple("x86_64-unknown-linux-gnu");

        let env = BuildScriptEnvironment::new(
            ".",
            "target/build-script",
            "ring",
            "0.17.14",
            &host,
            &target,
            false,
        );

        let vars = env.variables();

        assert_eq!(vars["HOST"], "aarch64-linux-android");
        assert_eq!(vars["TARGET"], "x86_64-unknown-linux-gnu");
        assert_eq!(vars["CARGO_CFG_TARGET_ARCH"], "x86_64");
        assert_eq!(vars["CARGO_PKG_VERSION_MAJOR"], "0");
        assert_eq!(vars["CARGO_PKG_VERSION_MINOR"], "17");
        assert_eq!(vars["CARGO_PKG_VERSION_PATCH"], "14");
    }

    #[test]
    fn creates_expected_build_script_variables() {
        let host = Target::from_triple("aarch64-linux-android");
        let env =
            BuildScriptEnvironment::new(".", "target/out", "ring", "0.17.14", &host, &host, true);

        let vars = env.variables();

        assert_eq!(vars["PROFILE"], "debug");
        assert_eq!(vars["OPT_LEVEL"], "0");
        assert_eq!(vars["CARGO_CFG_TARGET_OS"], "android");
        assert_eq!(vars["CARGO_CFG_TARGET_ENDIAN"], "little");
    }
}
