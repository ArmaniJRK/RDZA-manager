pub mod artifacts;
pub mod cache;
pub mod config;
pub mod core;
pub mod dependencies;
pub mod diagnostics;
pub mod executor;
pub mod planner;
pub mod toolchain;

pub const ENGINE_NAME: &str = "Młotek";
pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");
