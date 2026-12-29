use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn temp_file(extension: &str) -> PathBuf {
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);

    std::env::temp_dir().join(format!(
        "mlotek-cli-{}-{}.{}",
        std::process::id(),
        id,
        extension
    ))
}

fn run_cli(args: &[&str]) -> Output {
    Command::new(
        std::env::var_os("MLOTEK_BIN")
            .map(PathBuf::from)
            .expect("Brak zmiennej MLOTEK_BIN"),
    )
    .args(args)
    .output()
    .expect("Nie udało się uruchomić Młotka")
}

const VALID_CONFIG: &str = r#"
project {
    name = "Mlotek"
    version = "0.1.0"
    engine = "mlotek-core"
}

build {
    target = "native"
    profile = "debug"
}
"#;

#[test]
fn accepts_valid_configuration() {
    let path = temp_file("rdza");
    fs::write(&path, VALID_CONFIG).unwrap();

    let output = run_cli(&["check", path.to_str().unwrap()]);

    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("OK: konfiguracja jest poprawna."));

    fs::remove_file(path).unwrap();
}

#[test]
fn rejects_invalid_configuration() {
    let path = temp_file("rdza");

    fs::write(
        &path,
        r#"
project {
    name = "Mlotek"
    version = "0.1.0"
}

build {
    target = "native"
    profile = "debug"
}
"#,
    )
    .unwrap();

    let output = run_cli(&["check", path.to_str().unwrap()]);

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("BŁĄD:"));

    fs::remove_file(path).unwrap();
}

#[test]
fn reports_missing_file() {
    let path = temp_file("rdza");

    let output = run_cli(&["check", path.to_str().unwrap()]);

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("BŁĄD:"));
}

#[test]
fn rejects_invalid_extension() {
    let path = temp_file("txt");
    fs::write(&path, "test").unwrap();

    let output = run_cli(&["check", path.to_str().unwrap()]);

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("BŁĄD:"));

    fs::remove_file(path).unwrap();
}

#[test]
fn rejects_unknown_command() {
    let output = run_cli(&["unknown-command"]);

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Nieznane polecenie"));
}

#[test]
fn generates_native_build_plan() {
    let path = temp_file("rdza");
    fs::write(&path, VALID_CONFIG).unwrap();

    let output = run_cli(&["plan", path.to_str().unwrap()]);
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(output.status.success());
    assert!(stdout.contains("prepare"));
    assert!(stdout.contains("resolve-dependencies"));
    assert!(stdout.contains("configure-profile-debug"));
    assert!(stdout.contains("compile-native"));
    assert!(stdout.contains("run-tests"));
    assert!(stdout.contains("package-native"));
    assert!(stdout.contains("Liczba zadań: 6"));
    assert!(stdout.contains("Budowanie nie zostało uruchomione."));

    fs::remove_file(path).unwrap();
}

#[test]
fn plan_reports_missing_file() {
    let path = temp_file("rdza");

    let output = run_cli(&["plan", path.to_str().unwrap()]);

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("BŁĄD:"));
}

#[test]
fn plan_rejects_invalid_configuration() {
    let path = temp_file("rdza");

    fs::write(
        &path,
        r#"
project {
    name = "Mlotek"
    version = "0.1.0"
}

build {
    target = "native"
    profile = "debug"
}
"#,
    )
    .unwrap();

    let output = run_cli(&["plan", path.to_str().unwrap()]);

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("BŁĄD:"));

    fs::remove_file(path).unwrap();
}

#[test]
fn plan_rejects_extra_arguments() {
    let output = run_cli(&["plan", "Mlotek.rdza", "extra"]);

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Za dużo argumentów"));
}
