//! Własny format konfiguracji COLA/RDZA — zastępuje TOML.
//!
//! Składnia:
//!
//! ```text
//! package {
//!     name = "my-app"
//!     version = "1.0.0"
//!     private = false
//!     keywords = ["rust", "cli"]
//! }
//!
//! dependencies {
//!     some-library = "^1.2"
//! }
//! ```
//!
//! Bloki mogą się zagnieżdżać. Wartości: string, liczba, bool,
//! identyfikator (gołe słowo) i lista. Komentarze: `#` oraz `//`.

pub mod lexer;
pub mod parser;
pub mod serialize;

pub use parser::{parse, Assignment, Block, Document, Value};
pub use serialize::serialize;
