#!/usr/bin/env bash
set -Eeuo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/.cache/cola-zlom-target}"
mkdir -p "$CARGO_TARGET_DIR"

components=(
    protocol
    security
    sender
    receiver
    shell
)

echo "=== ZŁOM: BUILD ==="
echo "Katalog: $ROOT"

for component in "${components[@]}"; do
    manifest="$ROOT/$component/Cargo.toml"

    if [[ ! -f "$manifest" ]]; then
        echo "BŁĄD: Brak manifestu: $manifest" >&2
        exit 1
    fi

    echo
    echo "=== Budowanie: $component ==="
    cargo build --locked --manifest-path "$manifest"
done

echo
echo "=== WERYFIKACJA BINAREK ==="

for binary in sender receiver; do
    path="$CARGO_TARGET_DIR/debug/$binary"
    if [[ ! -x "$path" ]]; then
        echo "BŁĄD: Nie znaleziono wykonywalnego pliku: $path" >&2
        exit 1
    fi
    echo "OK: $path"
done

echo
echo "ZLOM BUILD OK"
