use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::config::{Config, Value};
use crate::executor::{ExecutionReport, Executor, TaskStatus};
use crate::planner::BuildPlan;
use crate::toolchain;

fn config_string<'a>(config: &'a Config, section: &str, key: &str) -> Result<&'a str, String> {
    match config
        .section(section)
        .and_then(|section| section.properties.get(key))
    {
        Some(Value::String(value)) => Ok(value),
        _ => Err(format!(
            "Brak poprawnej wartości tekstowej: {}.{}",
            section, key
        )),
    }
}

fn project_root(config_path: &Path) -> Result<PathBuf, String> {
    let absolute_path = config_path
        .canonicalize()
        .map_err(|error| format!("Nie można ustalić ścieżki konfiguracji: {}", error))?;

    absolute_path
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| "Nie można ustalić katalogu projektu.".to_string())
}

fn output_directory(root: &Path, profile: &str) -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "Nie ustawiono zmiennej HOME.".to_string())?;
    let project = root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("project");
    Ok(home
        .join(".mlotek")
        .join("build")
        .join(project)
        .join(profile))
}

fn compile_tests(
    root: &Path,
    crate_name: &str,
    profile: &str,
    output: &Path,
) -> Result<PathBuf, String> {
    let source = root.join("src/lib.rs");

    if !source.is_file() {
        return Err("Nie znaleziono src/lib.rs — brak biblioteki z testami jednostkowymi.".into());
    }

    fs::create_dir_all(output)
        .map_err(|error| format!("Nie można utworzyć katalogu testów: {}", error))?;

    let test_binary = output.join(format!("{}-tests", crate_name));

    let mut command = Command::new("rustc");
    command
        .current_dir(root)
        .arg("--edition=2021")
        .arg("--test")
        .arg("--crate-name")
        .arg(crate_name)
        .arg("src/lib.rs")
        .arg("-o")
        .arg(&test_binary);

    if profile == "release" {
        command.arg("-C").arg("opt-level=3");
    } else {
        command.arg("-C").arg("debuginfo=2");
    }

    let result = command
        .output()
        .map_err(|error| format!("Nie można uruchomić rustc dla testów: {}", error))?;

    if !result.status.success() {
        return Err(format!(
            "Kompilacja testów nie powiodła się:\n{}{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        ));
    }

    Ok(test_binary)
}

fn run_test_binary(binary: &Path) -> Result<(), String> {
    let result = Command::new(binary)
        .arg("--nocapture")
        .output()
        .map_err(|error| format!("Nie można uruchomić testów: {}", error))?;

    print!("{}", String::from_utf8_lossy(&result.stdout));
    eprint!("{}", String::from_utf8_lossy(&result.stderr));

    if !result.status.success() {
        return Err(format!(
            "Testy zakończyły się niepowodzeniem (kod: {:?}).",
            result.status.code()
        ));
    }

    Ok(())
}

pub fn build(config_path: &str, config: &Config) -> Result<ExecutionReport, String> {
    let root = project_root(Path::new(config_path))?;
    let target = config_string(config, "build", "target")?;

    if target != "native" {
        return Err(format!(
            "Natywny runner obsługuje obecnie target=native, otrzymano: {}",
            target
        ));
    }

    let profile = config_string(config, "build", "profile")?;

    if profile != "debug" && profile != "release" {
        return Err(format!("Nieobsługiwany profil budowania: {}", profile));
    }

    let backend = match config
        .section("build")
        .and_then(|section| section.properties.get("backend"))
    {
        Some(Value::String(value)) => value.as_str(),
        None => "native",
        _ => return Err("Nieprawidłowa wartość build.backend.".into()),
    };

    if backend != "native" {
        return Err(format!(
            "Backend '{}' nie jest obsługiwany przez natywny runner. Ustaw build.backend = \"native\".",
            backend
        ));
    }

    let engine_name = config_string(config, "project", "engine")?;
    let crate_name = engine_name
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '_' {
                character.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect::<String>();

    if crate_name.is_empty() {
        return Err("Nieprawidłowa nazwa projektu.".into());
    }

    let project_name = config_string(config, "project", "name")?;
    let executable_name = project_name
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '_' {
                character.to_ascii_lowercase()
            } else {
                "_".chars().next().unwrap()
            }
        })
        .collect::<String>();

    if executable_name.is_empty() {
        return Err("Nieprawidłowa nazwa programu.".into());
    }

    let output_dir = output_directory(&root, profile)?;
    let mut compiled = None;
    let mut test_binary = None;

    let plan = BuildPlan::from_config(config)
        .map_err(|error| format!("Nie można utworzyć planu budowania: {:?}", error))?;

    println!("Projekt: {}", root.display());
    println!("Silnik: Mlotek");
    println!("Backend: native");
    println!("Kompilator: rustc");
    println!("Profil: {}", profile);
    println!("Katalog wynikowy: {}", output_dir.display());
    println!();

    let report = Executor::execute(&plan, |task| {
        println!("==> {}", task.name);

        match task.name.as_str() {
            "prepare" => {
                let version = toolchain::detect_rustc()
                    .map_err(|error| format!("Nie wykryto rustc: {}", error))?;

                if !root.join("src/lib.rs").is_file() && !root.join("src/main.rs").is_file() {
                    return Err("Projekt nie zawiera src/lib.rs ani src/main.rs.".into());
                }

                println!("Kompilator: {}", version);
                println!("Cargo: niewymagane przez backend native");
                Ok(())
            }

            "resolve-dependencies" => {
                println!("Tryb native: kompilacja bez zewnętrznego menedżera pakietów.");
                println!("Biblioteka standardowa Rust jest dostarczana przez rustc.");
                println!("Zależności zewnętrzne wymagają osobnego resolvera RDZA.");
                Ok(())
            }

            name if name.starts_with("configure-profile-") => {
                println!("Wybrany profil: {}", profile);
                fs::create_dir_all(&output_dir)
                    .map_err(|error| format!("Nie można utworzyć katalogu wynikowego: {}", error))
            }

            "compile-native" => {
                let artifacts = crate::backend::native::compile_project(
                    &root,
                    &crate_name,
                    &executable_name,
                    profile,
                    &output_dir,
                )
                .map_err(|error| error.to_string())?;

                compiled = Some(artifacts);
                Ok(())
            }

            "run-tests" => {
                let binary = compile_tests(&root, &crate_name, profile, &output_dir)?;
                test_binary = Some(binary.clone());
                run_test_binary(&binary)
            }

            "package-native" => {
                let artifacts = compiled
                    .as_ref()
                    .ok_or_else(|| "Brak wyników kompilacji.".to_string())?;

                if let Some(executable) = &artifacts.executable {
                    if !executable.is_file() {
                        return Err(format!("Nie znaleziono programu: {}", executable.display()));
                    }
                    println!("Program: {}", executable.display());
                }

                if let Some(library) = &artifacts.library {
                    if !library.is_file() {
                        return Err(format!("Nie znaleziono biblioteki: {}", library.display()));
                    }
                    println!("Biblioteka: {}", library.display());
                }

                if let Some(tests) = &test_binary {
                    if !tests.is_file() {
                        return Err("Nie znaleziono binarnego pliku testów.".into());
                    }
                    println!("Testy: {}", tests.display());
                }

                println!("Weryfikacja artefaktów zakończona.");
                Ok(())
            }

            other => Err(format!("Natywny runner nie obsługuje zadania: {}", other)),
        }
    })
    .map_err(|error| format!("Nieprawidłowy plan budowania: {:?}", error))?;

    println!();
    println!("=== PODSUMOWANIE BUDOWANIA ===");
    println!("Zakończone: {}", report.count(TaskStatus::Success));
    println!("Nieudane: {}", report.count(TaskStatus::Failed));
    println!("Pominięte: {}", report.count(TaskStatus::Skipped));

    if !report.is_success() {
        for result in &report.results {
            if let Some(message) = &result.message {
                println!("{}: {}", result.task, message);
            }
        }

        return Err("Budowanie projektu nie powiodło się.".into());
    }

    println!("Budowanie zakończone pomyślnie.");
    Ok(report)
}
