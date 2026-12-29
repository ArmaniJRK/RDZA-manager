//! Native OdRdza compilation backend.
//! This module does not invoke Cargo or cc-rs.

pub mod archive;
pub mod compile;
pub mod linker;
pub mod target;
pub mod toolchain;

pub use target::Target;
pub use toolchain::Toolchain;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_detection_returns_a_target() {
        let target = Target::host();
        assert!(!target.triple.is_empty());
    }

    #[test]
    fn unsupported_target_is_detected() {
        let target = Target {
            arch: "unknown".into(),
            os: "unknown".into(),
            env: "unknown".into(),
            triple: "unsupported-target".into(),
        };

        assert!(!target.is_supported());
    }

    #[test]
    fn empty_archive_is_rejected() {
        let result = archive::create_static_library(
            std::path::Path::new("unused.a"),
            &[],
            &Toolchain {
                rustc: "rustc".into(),
                clang: "clang".into(),
                archiver: "llvm-ar".into(),
                linker: "clang".into(),
                kotlinc: None,
            },
        );

        assert!(result.is_err());
    }
}
