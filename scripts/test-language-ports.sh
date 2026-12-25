#!/usr/bin/env sh
set -eu
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$ROOT"

echo "== Node.js port =="
if command -v node >/dev/null 2>&1 && command -v npm >/dev/null 2>&1; then
  (cd packages/communicator-node && npm test)
else
  echo "SKIP: Node.js/npm not installed"
fi

echo "== Kotlin port =="
if command -v kotlinc >/dev/null 2>&1 && command -v java >/dev/null 2>&1; then
  (cd packages/communicator-kotlin && sh run-tests.sh && sh build.sh)
else
  echo "SKIP: kotlinc/JDK not installed (JDK 17+ required)"
fi

echo "== Python -> JavaScript translator =="
if command -v python3 >/dev/null 2>&1; then
  python3 -m unittest translations.tests.test_py2js translations.tests.test_translation_ir -v
else
  echo "SKIP: Python 3 not installed"
fi
