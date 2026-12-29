//! Native build-script runtime for OdRdza.
//! Build scripts execute on HOST and produce artifacts for TARGET.

pub mod compiler;
pub mod environment;
pub mod output;
pub mod runner;

pub use compiler::{compile_script, HostDependency};
pub use environment::BuildScriptEnvironment;
pub use output::BuildScriptOutput;
pub use runner::{run_script, BuildScriptExecution};
