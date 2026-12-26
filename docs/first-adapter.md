# First executable adapter: Python to Rust

Status: experimental, deliberately limited.

## Supported subset

- One function per input file.
- Explicit type annotations on every parameter and the return value.
- Types: Python `int` (mapped to Rust `i64`) and `bool`.
- One indented `return` statement.
- Expressions: integer/boolean literals, parameter names, parentheses, unary minus, and integer `+`, `-`, `*` with normal precedence.

## Usage

```sh
cola translate python2rust input.py
cola translate python2rust input.py output.rs
```

The adapter refuses to overwrite an existing output file. Without an output path it writes generated Rust to stdout. Generated code is marked experimental and must be reviewed and compiled/tested before use.

## Explicit non-support

Imports, classes, decorators, loops, conditionals, assignments, multiple statements, async code, dynamic typing, floats, strings, collections, exceptions, reflection, Python runtime/library APIs and multi-function modules are not translated by this first vertical slice. The adapter reports unsupported constructs rather than silently dropping behavior. This is not yet a general Python compiler or a claim of full Python-to-Rust compatibility.
