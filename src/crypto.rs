use age::secrecy::SecretString;
use std::{
    fs::{self, File, OpenOptions},
    io::{self, BufReader},
    path::{Path, PathBuf},
};

fn prompt_passphrase(confirm: bool) -> Result<SecretString, String> {
    let first = rpassword::prompt_password("Passphrase (minimum 12 characters): ")
        .map_err(|e| format!("cannot read passphrase: {e}"))?;
    if first.len() < 12 {
        return Err(
            "passphrase must contain at least 12 bytes; use a long unique passphrase".into(),
        );
    }
    if confirm {
        let second = rpassword::prompt_password("Repeat passphrase: ")
            .map_err(|e| format!("cannot read passphrase confirmation: {e}"))?;
        if first != second {
            return Err("passphrases do not match".into());
        }
    }
    Ok(SecretString::from(first))
}

fn default_encrypted_path(input: &Path) -> PathBuf {
    let mut name = input.as_os_str().to_os_string();
    name.push(".age");
    PathBuf::from(name)
}

fn default_decrypted_path(input: &Path) -> PathBuf {
    if input.extension().is_some_and(|ext| ext == "age") {
        input.with_extension("")
    } else {
        let mut name = input.as_os_str().to_os_string();
        name.push(".decrypted");
        PathBuf::from(name)
    }
}

fn create_private_output(path: &Path) -> Result<File, String> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path).map_err(|e| {
        format!(
            "cannot create {} (existing files are never overwritten): {e}",
            path.display()
        )
    })
}

fn encrypt_file(input: &Path, output: &Path) -> Result<(), String> {
    let mut source =
        File::open(input).map_err(|e| format!("cannot open input {}: {e}", input.display()))?;
    let target = create_private_output(output)?;
    let result = (|| {
        let encryptor = age::Encryptor::with_user_passphrase(prompt_passphrase(true)?);
        let mut writer = encryptor
            .wrap_output(target)
            .map_err(|e| format!("cannot initialize age encryption: {e}"))?;
        io::copy(&mut source, &mut writer)
            .map_err(|e| format!("encryption failed while reading/writing: {e}"))?;
        let completed = writer
            .finish()
            .map_err(|e| format!("cannot finalize encrypted file: {e}"))?;
        completed
            .sync_all()
            .map_err(|e| format!("cannot sync encrypted file: {e}"))?;
        Ok::<(), String>(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(output);
    }
    result
}

fn decrypt_file(input: &Path, output: &Path) -> Result<(), String> {
    let source = File::open(input)
        .map_err(|e| format!("cannot open encrypted input {}: {e}", input.display()))?;
    let target = create_private_output(output)?;
    let result = (|| {
        let decryptor = age::Decryptor::new(BufReader::new(source))
            .map_err(|e| format!("not a valid age-encrypted file: {e}"))?;
        let identity = age::scrypt::Identity::new(prompt_passphrase(false)?);
        let mut reader = decryptor
            .decrypt(std::iter::once(&identity as &dyn age::Identity))
            .map_err(|e| format!("decryption failed (wrong passphrase or damaged file): {e}"))?;
        let mut output_file = target;
        io::copy(&mut reader, &mut output_file)
            .map_err(|e| format!("decryption failed (wrong passphrase or damaged file): {e}"))?;
        output_file
            .sync_all()
            .map_err(|e| format!("cannot sync decrypted file: {e}"))?;
        Ok::<(), String>(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(output);
    }
    result
}

pub fn run(args: &[String]) -> Result<(), String> {
    let action = args
        .first()
        .map(String::as_str)
        .ok_or("usage: cola crypto <encrypt|decrypt> <INPUT> [--output OUTPUT]")?;
    if action == "--help" || action == "-h" {
        println!("Usage:\n  cola crypto encrypt <INPUT> [--output OUTPUT]\n  cola crypto decrypt <INPUT.age> [--output OUTPUT]\nPassphrases are requested without echo; files are never overwritten.");
        return Ok(());
    }
    let input = args.get(1).ok_or("missing input file")?;
    let mut output = None;
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--output" | "-o" => {
                i += 1;
                output = Some(PathBuf::from(
                    args.get(i).ok_or("missing value for --output")?,
                ));
            }
            "--help" | "-h" => {
                println!("Usage:\n  cola crypto encrypt <INPUT> [--output OUTPUT]\n  cola crypto decrypt <INPUT.age> [--output OUTPUT]\nPassphrases are requested without echo; files are never overwritten.");
                return Ok(());
            }
            other => return Err(format!("unknown crypto option '{other}'")),
        }
        i += 1;
    }
    let input = PathBuf::from(input);
    let output = output.unwrap_or_else(|| match action {
        "encrypt" => default_encrypted_path(&input),
        "decrypt" => default_decrypted_path(&input),
        _ => PathBuf::new(),
    });
    if output.as_os_str().is_empty() {
        return Err(format!(
            "unknown crypto action '{action}' (expected encrypt or decrypt)"
        ));
    }
    if input == output {
        return Err("input and output paths must differ".into());
    }
    match action {
        "encrypt" => encrypt_file(&input, &output)?,
        "decrypt" => decrypt_file(&input, &output)?,
        _ => {
            return Err(format!(
                "unknown crypto action '{action}' (expected encrypt or decrypt)"
            ))
        }
    }
    println!(
        "{}: {}",
        if action == "encrypt" {
            "Encrypted"
        } else {
            "Decrypted"
        },
        output.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn age_passphrase_round_trip() {
        let passphrase = SecretString::from("correct horse battery staple 2026".to_owned());
        let recipient = age::scrypt::Recipient::new(passphrase.clone());
        let identity = age::scrypt::Identity::new(passphrase);
        let plaintext = b"COLA encrypted package metadata";
        let encrypted = age::encrypt(&recipient, plaintext).unwrap();
        let decrypted = age::decrypt(&identity, &encrypted).unwrap();
        assert_eq!(decrypted, plaintext);
    }

    #[test]
    fn wrong_passphrase_does_not_decrypt() {
        let recipient = age::scrypt::Recipient::new(SecretString::from(
            "correct horse battery staple".to_owned(),
        ));
        let identity =
            age::scrypt::Identity::new(SecretString::from("wrong horse battery staple".to_owned()));
        let encrypted = age::encrypt(&recipient, b"secret").unwrap();
        assert!(age::decrypt(&identity, &encrypted).is_err());
    }

    #[test]
    fn default_paths_are_predictable() {
        assert_eq!(
            default_encrypted_path(Path::new("archive.tar")),
            PathBuf::from("archive.tar.age")
        );
        assert_eq!(
            default_decrypted_path(Path::new("archive.tar.age")),
            PathBuf::from("archive.tar")
        );
    }
}
