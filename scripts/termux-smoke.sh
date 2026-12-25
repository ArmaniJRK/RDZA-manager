#!/usr/bin/env bash
set -euo pipefail

echo "RDZA Termux smoke test"
if [[ "${PREFIX:-}" != *com.termux* ]] && [[ "${TERMUX_VERSION:-}" == "" ]]; then
  echo "WARNING: this does not look like a Termux shell; continuing with host checks."
fi

missing=()
for tool in rustc cargo clang pkg-config git; do
  if command -v "$tool" >/dev/null 2>&1; then
    printf '[OK] %s\n' "$tool"
  else
    printf '[MISSING] %s\n' "$tool"
    missing+=("$tool")
  fi
done

if command -v pkg-config >/dev/null 2>&1 && pkg-config --exists liblzma; then
  echo "[OK] liblzma"
else
  echo "[MISSING] liblzma development files"
  missing+=("liblzma")
fi

if (("${#missing[@]}" > 0)); then
  echo "Install prerequisites in Termux:"
  echo "  pkg update"
  echo "  pkg install rust clang pkg-config liblzma git"
  exit 1
fi

cargo fmt --all -- --check
cargo test --locked --all-targets
cargo build --locked --release
./target/release/rdza doctor
echo "RDZA Termux smoke test passed."
