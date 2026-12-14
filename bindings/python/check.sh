#!/bin/bash
# Every check for the Python package, in one run (as scripts/check-all.sh is
# for the Rust crates): clippy, the native module built into the current
# venv, its type stubs against the real module, the examples' types, then
# the pytest suite (real windows, one app per process).
#
#   bindings/python/check.sh            # with the active venv's python
#   PYTHON=/path/to/python check.sh     # another (a 3.14t venv, say)
set -euo pipefail
cd "$(dirname "$0")"
PY=${PYTHON:-python}
VENV=$("$PY" -c 'import sys; print(sys.prefix)')
export MACOSX_DEPLOYMENT_TARGET=15.0

echo "== parity with the Rust API"
"$PY" parity.py --check
echo "== API.md is current"
"$PY" api_md.py --check
echo "== clippy"
cargo clippy --release -- -D warnings
echo "== build into $VENV"
env -u CONDA_PREFIX VIRTUAL_ENV="$VENV" "$VENV/bin/maturin" develop --release -q
echo "== type stubs against the module"
"$PY" -m mypy.stubtest ferrokit._ferrokit --allowlist stubtest-allow.txt
echo "== types of the package and examples"
"$PY" -m mypy --ignore-missing-imports python/ferrokit examples  # the package has the app examples
echo "== the templates, strictly (what \`ferrokit new\` writes; tests/test_types.py checks the API strictly)"
"$PY" -m mypy --strict --ignore-missing-imports python/ferrokit/templates/app/app.py python/ferrokit/templates/document/app.py
echo "== tests"
"$PY" -m pytest -q
