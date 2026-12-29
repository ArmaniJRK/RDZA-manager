use std::env;
use std::process::ExitCode;

use mlotek_core::config::{load_config, LoadError};
use mlotek_core::planner::BuildPlanReport;
use mlotek_core::runner;

fn print_help() {
    println!("Mlotek — Native Rust Build Engine");
    println!();
    println!("Użycie:");
    println!("  mlotek check <plik.rdza>  Sprawdza konfigurację");
    println!("  mlotek plan <plik.rdza>   Wyświetla plan budowania");
    println!("  mlotek build <plik.rdza>  Buduje projekt");
    println!("  mlotek version            Wyświetla wersję");
    println!("  mlotek help               Wyświetla pomoc");
}

fn format_load_error(error: LoadError) -> String {
    match error {
        LoadError::Lex(e) => mlotek_core::diagnostics::format_lex_error(&e),
        LoadError::Parse(e) => mlotek_core::diagnostics::format_parse_error(&e),
        LoadError::Validation(errors) => {
            mlotek_core::diagnostics::format_validation_errors(&errors)
        }
        LoadError::Io(e) => {
            format!("Nie można odczytać pliku: {}", e)
        }
        LoadError::InvalidExtension => {
            "Nieprawidłowe rozszerzenie pliku. Oczekiwano .rdza".to_string()
        }
        LoadError::InvalidUtf8 => "Plik nie jest poprawnym tekstem UTF-8".to_string(),
    }
}

fn get_config_path(
    args: &mut impl Iterator<Item = String>,
    command: &str,
) -> Result<String, String> {
    let path = args
        .next()
        .ok_or_else(|| format!("Brak ścieżki do pliku .rdza dla {}", command))?;

    if args.next().is_some() {
        return Err(format!("Za dużo argumentów dla polecenia {}", command));
    }

    Ok(path)
}

fn run() -> Result<(), String> {
    let mut args = env::args().skip(1);

    let Some(command) = args.next() else {
        print_help();
        return Ok(());
    };

    match command.to_lowercase().as_str() {
        "check" => {
            let path = get_config_path(&mut args, "check")?;

            println!("Sprawdzanie konfiguracji: {}", path);

            let config = load_config(&path)
                .map_err(|e| format!("Błąd konfiguracji:\n{}", format_load_error(e)))?;

            println!("OK: konfiguracja jest poprawna.");

            for name in config.sections.keys() {
                println!("  Sekcja: {}", name);
            }
        }

        "build" => {
            let path = get_config_path(&mut args, "build")?;
            println!("Uruchamianie budowania: {}", path);

            let config = load_config(&path)
                .map_err(|e| format!("Błąd konfiguracji:\n{}", format_load_error(e)))?;

            runner::build(&path, &config)?;
        }
        "plan" => {
            let path = get_config_path(&mut args, "plan")?;

            println!("Tworzenie planu budowania: {}", path);

            let config = load_config(&path)
                .map_err(|e| format!("Błąd konfiguracji:\n{}", format_load_error(e)))?;

            let report = BuildPlanReport::from_config(&config)
                .map_err(|e| format!("Nie można utworzyć raportu planu: {:?}", e))?;

            let output = report
                .render()
                .map_err(|e| format!("Nie można wygenerować raportu: {:?}", e))?;
            println!();
            print!("{}", output);
            println!("Budowanie nie zostało uruchomione.");
        }

        "version" | "--version" | "-v" => {
            if args.next().is_some() {
                return Err("Za dużo argumentów dla polecenia version".to_string());
            }

            println!("Mlotek build engine {}", mlotek_core::ENGINE_VERSION);
        }

        "help" | "--help" | "-h" => {
            print_help();
        }

        _ => {
            return Err(format!("Nieznane polecenie: {}", command));
        }
    }

    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("BŁĄD: {}", error);
            ExitCode::FAILURE
        }
    }
}
