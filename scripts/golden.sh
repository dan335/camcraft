#!/usr/bin/env bash
# The whole programs camcraft posts for its example jobs, held to the SHA-256
# recorded for each (crates/camcraft-session/src/golden.rs, decision 0043).
#
#   bash scripts/golden.sh            hold them to the hashes recorded
#   bash scripts/golden.sh --record   record the hashes anew, for a change meant
#                                     to move the programs; say why in its commit
#
# Recording posts each job on one thread and on eight, and the two must agree byte
# for byte; holding posts it on eight. scripts/golden-linux.ps1 runs this in WSL's Linux.

set -uo pipefail
cd "$(dirname "$0")/.." || exit 1

case "${1:-}" in
  "") ;;
  --record) export CAMCRAFT_GOLDEN=record ;;
  *) echo "unknown option: $1" >&2; exit 2 ;;
esac

# They are ignored by a plain `cargo test` for the time they take.
cargo test -p camcraft-session --lib -- --include-ignored golden::
status=$?
if [ "$status" -eq 0 ] && [ "${CAMCRAFT_GOLDEN:-}" = record ]; then
  echo "recorded the hashes in crates/camcraft-session/golden/"
fi
exit "$status"
