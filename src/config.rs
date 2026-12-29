use std::{collections::BTreeMap, env, fs, path::PathBuf};

#[derive(Debug, Clone, Default)]
pub(crate) struct Config {
    pub registries: BTreeMap<String, String>,
    pub trusted_keys: BTreeMap<String, String>,
    pub require_signatures: bool,
    pub tor_enabled: bool,
    pub tor_proxy: String,
}

impl Config {
    pub fn path() -> Result<PathBuf, String> {
        let home = env::var_os("HOME")
            .map(PathBuf::from)
            .ok_or("cannot locate home directory")?;

        Ok(home.join(".rdza").join("config.rdza"))
    }

    pub fn load() -> Result<Self, String> {
        let path = Self::path()?;

        if !path.exists() {
            return Ok(Self::default());
        }

        let source = fs::read_to_string(&path)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;

        Self::parse(&source)
    }

    pub fn parse(source: &str) -> Result<Self, String> {
        let mut config = Self {
            tor_proxy: "socks5h://127.0.0.1:9050".into(),
            ..Self::default()
        };

        let mut section = String::new();

        for (number, raw) in source.lines().enumerate() {
            let line = raw.trim();

            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            if line.starts_with('[') && line.ends_with(']') {
                section = line[1..line.len() - 1].trim().to_string();

                if !matches!(
                    section.as_str(),
                    "registries" | "trusted_keys" | "transport"
                ) {
                    return Err(format!("config.rdza:{}: unknown section", number + 1));
                }

                continue;
            }

            let (key, value) = line
                .split_once('=')
                .ok_or_else(|| format!("config.rdza:{}: expected key = value", number + 1))?;

            let key = key.trim();
            let value = value.trim();

            match section.as_str() {
                "registries" => {
                    config
                        .registries
                        .insert(key.to_string(), Self::string(value, number)?);
                }
                "trusted_keys" => {
                    config
                        .trusted_keys
                        .insert(key.to_string(), Self::string(value, number)?);
                }
                "transport" => match key {
                    "tor" => {
                        config.tor_enabled = Self::boolean(value, number)?;
                    }
                    "proxy" => {
                        config.tor_proxy = Self::string(value, number)?;
                    }
                    _ => return Err(format!("config.rdza:{}: unknown transport key", number + 1)),
                },
                "" => match key {
                    "require_signatures" => {
                        config.require_signatures = Self::boolean(value, number)?;
                    }
                    _ => return Err(format!("config.rdza:{}: unknown root key", number + 1)),
                },
                _ => unreachable!(),
            }
        }

        Ok(config)
    }

    fn string(value: &str, line: usize) -> Result<String, String> {
        if value.len() < 2 || !value.starts_with('"') || !value.ends_with('"') {
            return Err(format!("config.rdza:{}: expected quoted string", line + 1));
        }

        Ok(value[1..value.len() - 1].to_string())
    }

    fn boolean(value: &str, line: usize) -> Result<bool, String> {
        match value {
            "true" => Ok(true),
            "false" => Ok(false),
            _ => Err(format!("config.rdza:{}: expected true or false", line + 1)),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::path()?;
        let mut output = String::new();

        output.push_str(&format!(
            "require_signatures = {}\n\n",
            self.require_signatures
        ));

        output.push_str("[registries]\n");
        for (name, url) in &self.registries {
            output.push_str(&format!("{name} = \"{url}\"\n"));
        }

        output.push_str("\n[trusted_keys]\n");
        for (id, key) in &self.trusted_keys {
            output.push_str(&format!("{id} = \"{key}\"\n"));
        }

        output.push_str("\n[transport]\n");
        output.push_str(&format!("tor = {}\n", self.tor_enabled));
        output.push_str(&format!("proxy = \"{}\"\n", self.tor_proxy));

        fs::create_dir_all(path.parent().ok_or("invalid config path")?)
            .map_err(|e| e.to_string())?;

        fs::write(&path, output).map_err(|e| format!("cannot write {}: {e}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rdza_config() {
        let config = Config::parse(
            r#"
require_signatures = true

[registries]
default = "https://example.org/index.json"

[trusted_keys]
release = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="

[transport]
tor = true
proxy = "socks5h://127.0.0.1:9050"
"#,
        )
        .unwrap();

        assert!(config.require_signatures);
        assert!(config.tor_enabled);
        assert_eq!(
            config.registries.get("default").unwrap(),
            "https://example.org/index.json"
        );
    }

    #[test]
    fn rejects_unknown_root_key() {
        assert!(Config::parse("unknown = true").is_err());
    }
}
