# COLA cross-language translator

COLA includes a bidirectional translator for C, Node.js (JavaScript), Python, Rust and Kotlin. All 20 directed language pairs use one shared, language-neutral statement representation rather than independent pair-specific converters.

## Command

```sh
cola translate --from python --to rust app.py
cola translate --from rust --to kotlin src/main.rs --output Main.kt
cola translate -f node -t python app.js -o app.py
```

Without `--output`, generated source is written to standard output. The input file is never overwritten.

## Portable subset in this first implementation

- simple variable declarations and assignments (`let`, `const`, `var`, Rust `let`, Kotlin `val`/`var`, basic C scalar declarations, Python assignments);
- simple print statements (`print`, `console.log`, `println!`, Kotlin `println`, and C `printf` with a plain string literal);
- return statements and line comments;
- basic literal spelling adaptation for booleans and null-like values.

The translator is deliberately conservative. It rejects statements outside this subset instead of silently passing through syntax that may change meaning. It is not a full compiler, parser, or semantics-preserving converter for arbitrary programs. Complex expressions, control flow, functions, classes, generics, pointers, macros, async code, imports and language-specific APIs require dedicated frontend/backend support and are not translated yet.

Generated code is a starting point and must be reviewed, formatted, compiled and tested with the destination language toolchain. Type inference is intentionally minimal, especially for C. Use explicit C scalar types where possible.

## Architecture and extension

Each source frontend parses supported constructs into the shared statement IR; each target backend emits the IR in its own syntax. To add a language, implement a frontend and emitter for `Lang`, then add fixtures and tests for every source/target pairing. Keep unsupported constructs as explicit errors until their semantics can be represented safely.

## Tests

`cargo test` covers language registration, representative reverse translations, rejection of unsupported syntax, C scalar declarations, and the 20 directed source/target combinations.
