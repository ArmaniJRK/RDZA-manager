#!/data/data/com.termux/files/usr/bin/bash
set -eu

ROOT="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$ROOT/build"

 rustc --edition=future \
  --crate-name zlom_shell \
  --crate-type lib \
  "$ROOT/shell/src/lib.rs" \
  -o "$ROOT/build/libzlom_shell.rlib"

test -f "$ROOT/build/libzlom_shell.rlib"
echo "ZLOM BUILD OK"
