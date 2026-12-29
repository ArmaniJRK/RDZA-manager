#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineInfo {
    pub name: String,
    pub version: String,
}

impl EngineInfo {
    pub fn current() -> Self {
        Self {
            name: crate::ENGINE_NAME.to_string(),
            version: crate::ENGINE_VERSION.to_string(),
        }
    }
}
