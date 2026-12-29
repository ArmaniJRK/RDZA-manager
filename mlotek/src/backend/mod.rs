pub mod native;

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendKind {
    Native,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackendCapabilities {
    pub compile: bool,
    pub test: bool,
    pub package: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendError {
    pub message: String,
}

impl fmt::Display for BackendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for BackendError {}

pub trait BuildBackend {
    fn kind(&self) -> BackendKind;
    fn capabilities(&self) -> BackendCapabilities;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::native::NativeBackend;

    #[test]
    fn native_backend_is_identified_correctly() {
        assert_eq!(NativeBackend.kind(), BackendKind::Native);
    }

    #[test]
    fn native_backend_reports_current_capabilities() {
        let capabilities = NativeBackend.capabilities();
        assert!(capabilities.compile);
        assert!(!capabilities.test);
        assert!(!capabilities.package);
    }
}
