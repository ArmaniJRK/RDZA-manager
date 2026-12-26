# First executable adapter: Python to Rust

Status: experimental, deliberately limited.

## Supported subset

- One function per input file.
- Explicit type annotations on every parameter and the return value.
- Types: Python `int` (mapped to Rust `i64`) and `bool`. Integer values must fit in the Rust `i64` range; Python arbitrary-precision integer behavior is not preserved.
- A single `return` statement, or a restricted `if/else` where each branch contains one `return`.
- Conditions must have type `bool`; both branches must return the same type.
- Expressions: integer/boolean literals, parameter names, parentheses, unary minus, and integer `+`, `-`, `*` with normal precedence.

## Usage

```sh
cola translate python2rust input.py
cola translate python2rust input.py output.rs
```

The adapter refuses to overwrite an existing output file. Without an output path it writes generated Rust to stdout. Generated code is marked experimental and must be reviewed and compiled/tested before use. Rust reserved keywords are rejected as generated identifiers.

## Explicit non-support

Imports, classes, decorators, loops, assignments, sequential statements, async code, dynamic typing, floats, strings, collections, exceptions, reflection, Python runtime/library APIs and multi-function modules are not translated by this first vertical slice. Only the documented return and if/else-return forms are supported. The adapter reports unsupported constructs rather than silently dropping behavior. This is not yet a general Python compiler or a claim of full Python-to-Rust compatibility.

## Semantic limitations

Python integers are arbitrary precision while this adapter maps `int` to Rust `i64`. It therefore does not preserve behavior for values outside the signed 64-bit range, nor Python's unbounded integer arithmetic. This limitation is why the route remains experimental. Do not use it for production code requiring arbitrary-precision integer semantics.
