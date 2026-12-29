use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

fn run(label: &str, command: &mut Command) -> Result<(), String> {
    println!("\n==> {}", label);

    let status = command
        .status()
        .map_err(|e| format!("Nie można uruchomić {}: {}", label, e))?;

    if !status.success() {
        return Err(format!("Etap '{}' zakończył się kodem: {}", label, status));
    }

    println!("OK: {}", label);
    Ok(())
}

fn compile_library(root: &Path, out: &Path, rustc: &str) -> Result<PathBuf, String> {
    let library = out.join("libmlotek_core.rlib");

    let mut command = Command::new(rustc);
    command
        .current_dir(root)
        .arg("--edition=2021")
        .arg("--crate-name")
        .arg("mlotek_core")
        .arg("--crate-type=lib")
        .arg("mlotek/src/lib.rs")
        .arg("-o")
        .arg(&library);

    run("Kompilacja biblioteki Mlotek", &mut command)?;
    Ok(library)
}

fn compile_cli(root: &Path, out: &Path, rustc: &str, library: &Path) -> Result<PathBuf, String> {
    let executable = out.join("mlotek");

    let mut command = Command::new(rustc);
    command
        .current_dir(root)
        .arg("--edition=2021")
        .arg("mlotek/src/main.rs")
        .arg("--extern")
        .arg(format!("mlotek_core={}", library.display()))
        .arg("-L")
        .arg(format!("dependency={}", out.display()))
        .arg("-o")
        .arg(&executable);

    run("Kompilacja CLI Mlotek", &mut command)?;
    Ok(executable)
}

fn compile_library_tests(root: &Path, out: &Path, rustc: &str) -> Result<PathBuf, String> {
    let executable = out.join("mlotek-tests");

    let mut command = Command::new(rustc);
    command
        .current_dir(root)
        .arg("--edition=2021")
        .arg("--test")
        .arg("--crate-name")
        .arg("mlotek_core")
        .arg("mlotek/src/lib.rs")
        .arg("-o")
        .arg(&executable);

    run("Kompilacja testów biblioteki", &mut command)?;
    Ok(executable)
}

fn compile_cli_tests(root: &Path, out: &Path, rustc: &str) -> Result<PathBuf, String> {
    let executable = out.join("mlotek-cli-tests");

    let mut command = Command::new(rustc);
    command
        .current_dir(root)
        .arg("--edition=2021")
        .arg("--test")
        .arg("mlotek/tests/cli.rs")
        .arg("-o")
        .arg(&executable);

    run("Kompilacja testów CLI", &mut command)?;
    Ok(executable)
}

fn run_tests(
    root: &Path,
    library_tests: &Path,
    cli_tests: &Path,
    cli: &Path,
) -> Result<(), String> {
    let mut library_command = Command::new(library_tests);
    library_command.current_dir(root);
    run("Testy biblioteki Mlotek", &mut library_command)?;

    let mut cli_command = Command::new(cli_tests);
    cli_command.current_dir(root).env("MLOTEK_BIN", cli);

    run("Testy CLI Mlotek", &mut cli_command)?;

    Ok(())
}

fn execute() -> Result<(), String> {
    let root =
        env::current_dir().map_err(|e| format!("Nie można ustalić katalogu projektu: {}", e))?;

    if !root.join("mlotek/src/lib.rs").is_file() {
        return Err("Uruchom bootstrap z głównego katalogu repozytorium RDZA".to_string());
    }

    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "Brak zmiennej HOME".to_string())?;

    let out = home.join(".mlotek/bootstrap");
    fs::create_dir_all(&out)
        .map_err(|e| format!("Nie można utworzyć katalogu bootstrapu: {}", e))?;

    let rustc = env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());

    println!("Mlotek — natywny bootstrap Rust");
    println!("Źródła: {}", root.display());
    println!("Wyjście: {}", out.display());
    println!("Kompilator: {}", rustc);

    let library = compile_library(&root, &out, &rustc)?;
    let cli = compile_cli(&root, &out, &rustc, &library)?;
    let library_tests = compile_library_tests(&root, &out, &rustc)?;
    let cli_tests = compile_cli_tests(&root, &out, &rustc)?;

    run_tests(&root, &library_tests, &cli_tests, &cli)?;

    println!("\n==> Weryfikacja wersji CLI");
    let status: ExitStatus = Command::new(&cli)
        .arg("version")
        .status()
        .map_err(|e| format!("Nie można uruchomić CLI: {}", e))?;

    if !status.success() {
        return Err("Weryfikacja CLI nie powiodła się".to_string());
    }

    println!("\n========================================");
    println!("BOOTSTRAP MLOTKA: SUKCES");
    println!("CLI: {}", cli.display());
    println!("Biblioteka: {}", library.display());
    println!("Testy biblioteki i CLI zakończone poprawnie.");
    println!("========================================");

    Ok(())
}

fn main() {
    if let Err(error) = execute() {
        eprintln!("\nBOOTSTRAP MLOTKA: BŁĄD\n{}", error);
        std::process::exit(1);
    }
}
