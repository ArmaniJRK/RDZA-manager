# Portable translation IR

RDZA currently vendors the first working translator path from the communicator project:

```text
Python source subset -> portable IR v1 -> JavaScript ES modules
```

Implementation:
- `ir.py` and `ir-v1.schema.json`: versioned portable intermediate representation.
- `py2js.py`: Python AST front end and command-line interface.
- `backends/javascript.py`: JavaScript ES-module backend.
- `tests/`: upstream translator and IR tests.

Run from the repository root:

```sh
python3 -m unittest translations.tests.test_py2js translations.tests.test_translation_ir -v
python3 -m translations.py2js input.py -o output.mjs
python3 -m translations.py2js input.py --emit-ir
```

This is deliberately not advertised as a general multi-language compiler. Kotlin, Node.js, Rust and C communicator ports are imported as source packages, not as translation backends. Every additional source/target pair needs a parser or front end, a lowering pass to a documented IR version, a target backend, and runtime/semantic conformance tests. Do not label a direction complete until generated output parses, runs, and passes those tests.

The supported Python subset and its semantic limitations are documented in the upstream translator README and enforced by line-numbered diagnostics. Avoid using it for security-sensitive production code without broader conformance coverage.
