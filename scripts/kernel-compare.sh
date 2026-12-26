#!/usr/bin/env bash
# What a new pin of the STEP kernel moves (decision 0118), run by hand.
#
#   bash scripts/kernel-compare.sh                 this tree against main
#   bash scripts/kernel-compare.sh <old>           against another commit
#   bash scripts/kernel-compare.sh <old> <new>     one commit against another
#   bash scripts/kernel-compare.sh --files <dir>   a folder more, any of the above
#
# Commits are camcraft's, each with its own pin and whatever its import needed
# to build on it. Each is built in a worktree of its own, taken away after, and
# reads every STEP file of fixtures/step, and of step-conformance's corpus
# where scripts/kernel-trial.sh has fetched it into target/step-conformance.
# What it made of them is kept in target/kernel-compare by commit, so a commit
# is built once; this tree is read anew each time.
#
# It writes target/kernel-compare/table.md: for each file and tolerance the
# faces, the triangles, the furthest a face stands off its surface and strays
# from its edges, the seconds to read, whether the mesh is the same to the
# bit, and how many faces and edges have another kind, size or box under their
# number, which would move a saved pick; then each of those, and each refusal.
# "alike" counts the faces that another number's face could stand in for by
# those figures, whose place they do not prove.

set -euo pipefail
cd "$(dirname "$0")/.."
# A path cargo's tests can open, on Windows too.
here="$(pwd -W 2>/dev/null || pwd)"
out="$here/target/kernel-compare"
mkdir -p "$out"

commits=()
files="$here/fixtures/step"
for d in corpus corpus/generated; do
  [ -d "target/step-conformance/$d" ] && files="$files;$here/target/step-conformance/$d"
done
while [ $# -gt 0 ]; do
  case "$1" in
    --files) files="$files;$(cd "$2" && { pwd -W 2>/dev/null || pwd; })"; shift 2 ;;
    -*) echo "unknown option: $1" >&2; exit 2 ;;
    *) commits+=("$1"); shift ;;
  esac
done
[ ${#commits[@]} -le 2 ] || { echo "two commits at most" >&2; exit 2; }
# Another set of files is another table.
set_of="$(printf '%s' "$files" | cksum | cut -d' ' -f1)"

run() { cargo test -p camcraft-import --lib -- --include-ignored --exact "step::pin::$1"; }

# Read the files with the tree at $1, into $2.
write_down() {
  (cd "$1" && CAMCRAFT_PIN_FILES="$files" CAMCRAFT_PIN_OUT="$2" run import_written_down)
}

# The same of commit $1, unless it is there already; its file's path in $made.
of_commit() {
  local commit tree="$out/tree"
  commit="$(git rev-parse --verify "$1^{commit}")"
  made="$out/$commit-$set_of.tsv"
  [ -f "$made" ] && return
  if ! git cat-file -e "$commit:crates/camcraft-import/src/step/pin.rs" 2>/dev/null; then
    echo "$1 is older than this measurement and cannot be read by it" >&2
    exit 1
  fi
  git worktree add --detach "$tree" "$commit"
  write_down "$tree" "$made"
  git worktree remove --force "$tree"
}

of_commit "${commits[0]:-main}"
old="$made"
if [ ${#commits[@]} -eq 2 ]; then
  of_commit "${commits[1]}"
  new="$made"
else
  new="$out/this-tree.tsv"
  write_down . "$new"
fi
CAMCRAFT_PIN_OLD="$old" CAMCRAFT_PIN_NEW="$new" CAMCRAFT_PIN_TABLE="$out/table.md" \
  run imports_compared
echo "$out/table.md"
