use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::{BackendCapabilities, BackendKind, BuildBackend};

pub mod compiler;

pub struct NativeBackend;

impl BuildBackend for NativeBackend {
    fn kind(&self) -> BackendKind {
        BackendKind::Native
    }

    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities {
            compile: true,
            test: false,
            package: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildArtifacts {
    pub library: Option<PathBuf>,
    pub executable: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeBuildError {
    pub message: String,
}

impl std::fmt::Display for NativeBuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for NativeBuildError {}

fn rustc_error(output: std::process::Output) -> NativeBuildError {
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);

    NativeBuildError {
        message: format!(
            "rustc zakończył kompilację błędem (kod: {:?}).\n{}{}",
            output.status.code(),
            stdout,
            stderr
        ),
    }
}

pub fn compile_project(
    root: &Path,
    crate_name: &str,
    executable_name: &str,
    profile: &str,
    output_dir: &Path,
) -> Result<BuildArtifacts, NativeBuildError> {
    if profile != "debug" && profile != "release" {
        return Err(NativeBuildError {
            message: format!("Nieobsługiwany profil: {}", profile),
        });
    }

    if crate_name.trim().is_empty() || executable_name.trim().is_empty() {
        return Err(NativeBuildError {
            message: "Nazwa crate nie może być pusta.".into(),
        });
    }

    let lib_source = root.join("src/lib.rs");
    let main_source = root.join("src/main.rs");

    let has_library = lib_source.is_file();
    let has_executable = main_source.is_file();

    if !has_library && !has_executable {
        return Err(NativeBuildError {
            message: format!(
                "Nie znaleziono src/lib.rs ani src/main.rs w {}",
                root.display()
            ),
        });
    }

    fs::create_dir_all(output_dir).map_err(|error| NativeBuildError {
        message: format!(
            "Nie można utworzyć katalogu artefaktów {}: {}",
            output_dir.display(),
            error
        ),
    })?;

    let library_path = output_dir.join(format!("lib{}.rlib", crate_name));
    let executable_path = output_dir.join(executable_name);

    let mut artifacts = BuildArtifacts {
        library: None,
        executable: None,
    };

    if has_library {
        println!("Kompilowanie biblioteki: {}", lib_source.display());

        let mut command = Command::new("rustc");
        command
            .current_dir(root)
            .arg("--edition=2021")
            .arg("--crate-type=lib")
            .arg("--crate-name")
            .arg(crate_name)
            .arg("src/lib.rs")
            .arg("-o")
            .arg(&library_path);

        if profile == "release" {
            command.arg("-C").arg("opt-level=3");
        } else {
            command.arg("-C").arg("debuginfo=2");
        }

        let output = command.output().map_err(|error| NativeBuildError {
            message: format!("Nie można uruchomić rustc: {}", error),
        })?;

        if !output.status.success() {
            return Err(rustc_error(output));
        }

        artifacts.library = Some(library_path.clone());
    }

    if has_executable {
        println!("Kompilowanie programu: {}", main_source.display());

        let mut command = Command::new("rustc");
        command
            .current_dir(root)
            .arg("--edition=2021")
            .arg("--crate-name")
            .arg(executable_name)
            .arg("src/main.rs")
            .arg("-L")
            .arg(format!("dependency={}", output_dir.display()));

        if has_library {
            command
                .arg("--extern")
                .arg(format!("{}={}", crate_name, library_path.display()));
        }

        command.arg("-o").arg(&executable_path);

        if profile == "release" {
            command.arg("-C").arg("opt-level=3");
        } else {
            command.arg("-C").arg("debuginfo=2");
        }

        let output = command.output().map_err(|error| NativeBuildError {
            message: format!("Nie można uruchomić rustc: {}", error),
        })?;

        if !output.status.success() {
            return Err(rustc_error(output));
        }

        artifacts.executable = Some(executable_path);
    }

    Ok(artifacts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::process::Command;

    fn fixture_root(name: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("mlotek-native-{}-{}", name, std::process::id()));

        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(path.join("src")).unwrap();
        path
    }

    #[test]
    fn compiles_library_before_executable() {
        let root = fixture_root("library-executable");
        let output_dir = root.join("build");

        fs::write(root.join("src/lib.rs"), "pub fn answer() -> u32 { 42 }\n").unwrap();

        fs::write(
            root.join("src/main.rs"),
            "fn main() { assert_eq!(native_fixture::answer(), 42); }\n",
        )
        .unwrap();

        let artifacts = compile_project(
            &root,
            "native_fixture",
            "native_fixture",
            "debug",
            &output_dir,
        )
        .unwrap();

        assert!(artifacts.library.as_ref().unwrap().is_file());
        assert!(artifacts.executable.as_ref().unwrap().is_file());

        let result = Command::new(artifacts.executable.unwrap())
            .output()
            .unwrap();

        assert!(
            result.status.success(),
            "Program testowy zakończył się błędem: {}",
            String::from_utf8_lossy(&result.stderr)
        );

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn rejects_unknown_profile() {
        let root = fixture_root("invalid-profile");

        let result = compile_project(
            &root,
            "fixture",
            "fixture",
            "optimized",
            &root.join("build"),
        );

        assert!(result.is_err());

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn rejects_project_without_sources() {
        let root = fixture_root("no-sources");

        let result = compile_project(&root, "fixture", "fixture", "debug", &root.join("build"));

        assert!(result.is_err());

        let _ = fs::remove_dir_all(root);
    }
}
