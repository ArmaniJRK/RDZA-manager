use std::{
    env,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone)]
pub struct Toolchain {
    pub rustc: PathBuf,
    pub clang: PathBuf,
    pub archiver: PathBuf,
    pub linker: PathBuf,
    pub kotlinc: Option<PathBuf>,
}

fn executable_exists(path: &Path) -> bool {
    path.is_file()
}

fn find_program(name: &str) -> Option<PathBuf> {
    let path = Path::new(name);

    if path.components().count() > 1 || path.is_absolute() {
        return executable_exists(path).then(|| path.to_path_buf());
    }

    env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .map(|dir| dir.join(name))
        .find(|candidate| executable_exists(candidate))
}

fn find_configured(variable: &str, fallback: &str) -> Result<PathBuf, String> {
    let name = env::var(variable).unwrap_or_else(|_| fallback.to_owned());

    find_program(&name).ok_or_else(|| format!("cannot find tool '{name}' ({variable})"))
}

fn find_optional_configured(variable: &str, fallback: &str) -> Option<PathBuf> {
    let name = env::var(variable).unwrap_or_else(|_| fallback.to_owned());
    find_program(&name)
}

impl Toolchain {
    pub fn discover() -> Result<Self, String> {
        Ok(Self {
            rustc: find_configured("RUSTC", "rustc")?,
            clang: find_configured("CC", "clang")?,
            archiver: find_configured("AR", "llvm-ar")?,
            linker: find_configured("ODRDZA_LINKER", "clang")?,
            kotlinc: find_optional_configured("KOTLINC", "kotlinc"),
        })
    }
}
