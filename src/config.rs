use std::{collections::BTreeMap, fs, path::PathBuf};

use crate::odrdza::parse_rdza_document;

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
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .ok_or("cannot locate home directory")?;
        Ok(home.join(".rdza").join("config.rdza"))
    }

    pub fn load() -> Result<Self, String> {
        let path = Self::path()?;
        if !path.exists() {
            return Ok(Self {
                tor_proxy: "socks5h://127.0.0.1:9050".into(),
                ..Self::default()
            });
        }
        let source = fs::read_to_string(&path)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        Self::parse(&source)
    }

    pub fn parse(source: &str) -> Result<Self, String> {
        use crate::odrdza::RdzaValue as Value;

        let document = parse_rdza_document(source)?;
        let mut config = Self {
            tor_proxy: "socks5h://127.0.0.1:9050".into(),
            ..Self::default()
        };

        for block in &document.blocks {
            match block.name.as_str() {
                "registries" | "trusted_keys" => {
                    let target = if block.name == "registries" {
                        &mut config.registries
                    } else {
                        &mut config.trusted_keys
                    };
                    if !block.assignments.is_empty() {
                        return Err(format!("{}: use named child blocks", block.name));
                    }
                    for child in &block.children {
                        if !child.children.is_empty() || child.assignments.len() != 1 {
                            return Err(format!("invalid {} entry '{}'", block.name, child.name));
                        }
                        let assignment = &child.assignments[0];
                        if assignment.key != "url"
                            && assignment.key != "key"
                            && assignment.key != "value"
                        {
                            return Err(format!(
                                "invalid property in {} entry '{}'",
                                block.name, child.name
                            ));
                        }
                        let Value::String(value) = &assignment.value else {
                            return Err(format!(
                                "{} entry '{}' must contain a string",
                                block.name, child.name
                            ));
                        };
                        if target.insert(child.name.clone(), value.clone()).is_some() {
                            return Err(format!("duplicate {} entry '{}'", block.name, child.name));
                        }
                    }
                }
                "transport" => {
                    if !block.children.is_empty() {
                        return Err("transport does not accept child blocks".into());
                    }
                    for assignment in &block.assignments {
                        match (assignment.key.as_str(), &assignment.value) {
                            ("tor", Value::Bool(value)) => config.tor_enabled = *value,
                            ("proxy", Value::String(value)) => config.tor_proxy = value.clone(),
                            _ => {
                                return Err(format!(
                                    "invalid transport property '{}'",
                                    assignment.key
                                ))
                            }
                        }
                    }
                }
                "security" => {
                    if !block.children.is_empty() {
                        return Err("security does not accept child blocks".into());
                    }
                    for assignment in &block.assignments {
                        match (assignment.key.as_str(), &assignment.value) {
                            ("require_signatures", Value::Bool(value)) => {
                                config.require_signatures = *value
                            }
                            _ => {
                                return Err(format!(
                                    "invalid security property '{}'",
                                    assignment.key
                                ))
                            }
                        }
                    }
                }
                other => return Err(format!("unknown config block '{other}'")),
            }
        }

        Ok(config)
    }

    pub fn save(&self) -> Result<(), String> {
        fn quote(value: &str) -> String {
            format!("{:?}", value)
        }

        let mut output = String::new();
        output.push_str("security {\n");
        output.push_str(&format!(
            "    require_signatures = {}\n",
            self.require_signatures
        ));
        output.push_str("}\n\nregistries {\n");
        for (name, url) in &self.registries {
            output.push_str(&format!(
                "    {name} {{\n        url = {}\n    }}\n",
                quote(url)
            ));
        }
        output.push_str("}\n\ntrusted_keys {\n");
        for (id, key) in &self.trusted_keys {
            output.push_str(&format!(
                "    {id} {{\n        key = {}\n    }}\n",
                quote(key)
            ));
        }
        output.push_str("}\n\ntransport {\n");
        output.push_str(&format!("    tor = {}\n", self.tor_enabled));
        output.push_str(&format!("    proxy = {}\n", quote(&self.tor_proxy)));
        output.push_str("}\n");

        let path = Self::path()?;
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
security {
    require_signatures = true
}
registries {
    default {
        url = "https://example.org/index.json"
    }
}
trusted_keys {
    release {
        key = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="
    }
}
transport {
    tor = true
    proxy = "socks5h://127.0.0.1:9050"
}
"#,
        )
        .unwrap();

        assert!(config.require_signatures);
        assert!(config.tor_enabled);
        assert_eq!(
            config.registries.get("default").unwrap(),
            "https://example.org/index.json"
        );
        assert!(config.trusted_keys.contains_key("release"));
    }

    #[test]
    fn rejects_unknown_config_block() {
        assert!(Config::parse("unknown {}").is_err());
    }
}
