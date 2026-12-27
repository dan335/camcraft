#!/usr/bin/env bash
# Every gate that guards this repository, run locally.
#
# The repository has no CI: nothing runs these gates on a push or a pull
# request, so this script is the only thing standing between a mistake and main.
# It therefore checks each gate on its own exit status and reports a summary at
# the end, rather than chaining commands in a way that can report success
# without having checked anything.
#
#   bash scripts/check.sh               the crates your changes can affect
#   bash scripts/check.sh --since main  the same, for everything since `main`
#   bash scripts/check.sh --all         the full run: every crate, every test
#   bash scripts/check.sh --full        the full run, plus benchmarks (slow)
#   bash scripts/check.sh --dry-run     say what would be checked, and stop
#
# By default it checks what the uncommitted changes can affect: the crates they
# touch, and every crate that depends on one of those, found from `cargo metadata`.
# A change only in camcraft-gui checks camcraft-gui; a change in camcraft-engine
# checks it and everything built on it, but not the strategies or geom underneath it.
#
# Anything outside crates/ that is not documentation (manifests, the lockfile,
# examples, fixtures, the toolchain, this script) is read by tests or changes how
# everything builds, so it counts as changing every crate. When in doubt, --all.
#
# The everyday run (no option, or --since) leaves to the full run the tests that
# take ten seconds or more on their own: they are `#[ignore]`d, the golden ones
# among them, and only the full run runs ignored tests. It runs every one of
# them but those named in scripts/by-hand.txt, measurements and the like that
# no gate has ever run; so a test marked `#[ignore]` is run by the full run
# unless it is named there.
#
# scripts/check.ps1 is the Windows version and is always the full run.

set -uo pipefail
cd "$(dirname "$0")/.." || exit 1

SCOPE=changed
SINCE=HEAD
BENCH=0
DRY=0
while [ $# -gt 0 ]; do
  case "$1" in
    --all) SCOPE=all ;;
    --full) SCOPE=all; BENCH=1 ;;
    --since) SINCE="${2:?--since needs a git ref}"; shift ;;
    --dry-run) DRY=1 ;;
    *) echo "unknown option: $1" >&2; exit 2 ;;
  esac
  shift
done

# The files in question: committed since $SINCE, changed in the working tree, and
# new files git does not track yet.
changed_files() {
  # CHECK_FILES, one path per line, stands in for git: for testing this script.
  if [ -n "${CHECK_FILES:-}" ]; then
    printf '%s\n' "$CHECK_FILES"
    return
  fi
  {
    if [ "$SINCE" != HEAD ]; then git diff --name-only "$SINCE"...HEAD; fi
    git diff --name-only HEAD
    git ls-files --others --exclude-standard
  } | sort -u
}

# A Python that runs. On Windows `python3` can be the Store's stand-in, which
# only says Python was not found, where `python` is the real one.
run_python() {
  local p
  for p in python3 python; do
    # Asked with nothing to read, so that it neither takes the input meant
    # for the real run nor waits on it.
    if command "$p" -c '' </dev/null >/dev/null 2>&1; then
      command "$p" "$@"
      return
    fi
  done
  echo "no Python found" >&2
  return 1
}

# The workspace crates those files can affect, one per line, or ALL. Paths are
# compared as git writes them, with forward slashes, and the line ends Python
# writes on Windows are taken off.
affected() {
  changed_files | run_python -c '
import json, subprocess, sys, os
files = [l.strip() for l in sys.stdin if l.strip()]
meta = json.loads(subprocess.run(
    ["cargo", "metadata", "--format-version", "1", "--no-deps"],
    capture_output=True, text=True, check=True).stdout)
root = meta["workspace_root"]
members = {}
for p in meta["packages"]:
    members[p["name"]] = {
        "dir": os.path.relpath(os.path.dirname(p["manifest_path"]), root).replace(os.sep, "/"),
        "deps": {d["name"] for d in p["dependencies"]},
    }
def docs_only(f):
    return f.endswith(".md") or f.startswith("docs/") or f.startswith("LICENSE")
hit = set()
for f in files:
    owner = next((n for n, m in members.items() if f.startswith(m["dir"] + "/")), None)
    if owner:
        hit.add(owner)
    elif not docs_only(f):
        print("ALL")
        sys.exit()
# Everything that depends, however indirectly, on a crate that changed.
grew = True
while grew:
    grew = False
    for n, m in members.items():
        if n not in hit and m["deps"] & hit:
            hit.add(n)
            grew = True
for n in sorted(hit):
    print(n)
' | tr -d '\r'
}

PASS=()
FAIL=()

# Each gate's verdict, and how long it took.
run() {
  local name="$1" began=$SECONDS
  shift
  printf '\n\033[1m== %s ==\033[0m\n' "$name"
  if "$@"; then
    PASS+=("$name ($((SECONDS - began)) s)")
  else
    FAIL+=("$name ($((SECONDS - began)) s)")
  fi
}

if [ "$SCOPE" = all ]; then
  CRATES=ALL
else
  CRATES="$(affected)" || { echo "could not work out what changed; use --all" >&2; exit 2; }
fi

if [ "$CRATES" = ALL ]; then
  SELECT=(--workspace)
  printf '\033[1mchecking every crate\033[0m\n'
elif [ -z "$CRATES" ]; then
  SELECT=()
  printf '\033[1mno crate is affected by the changes\033[0m (docs only?); formatting only\n'
else
  SELECT=()
  for c in $CRATES; do SELECT+=(-p "$c"); done
  printf '\033[1mchecking:\033[0m %s\n' "$(echo $CRATES)"
fi
if [ "$SCOPE" = all ]; then
  printf '\033[1mthe full run:\033[0m every test, the slow ones too\n'
else
  printf '\033[1mthe everyday run:\033[0m the slow tests are left to the full run (--all)\n'
fi

if [ "$DRY" = 1 ]; then
  exit 0
fi

# camcraft names no commercial CAD or CAM product: no tracked file may hold any
# of these names as a word, in any case, comments, strings, file contents and
# fixtures alike (binary files are searched as text, so a STEP header is too).
# Checked everywhere, whatever changed. The brackets keep the pattern from
# matching this line.
names() {
  local hits code
  hits="$(git grep --text -c -i -w -E 'fusio[n]|autodes[k]|plasticit[y]')"
  code=$?
  case "$code" in
    0)
      printf '%s\n' "$hits" | sed 's/^/  /'
      printf '%d file(s) name a commercial CAD or CAM product\n' "$(printf '%s\n' "$hits" | wc -l)" >&2
      return 1
      ;;
    1) return 0 ;;  # git grep found nothing
    *) echo "git grep could not search the files" >&2; return 1 ;;
  esac
}
run "names" names

# "Stock" is the block on the machine and what is left of it; "material" is
# only what a stock or a tool is made of (CONTRIBUTING.md). No text a person
# reads may call the stock material: the code's strings, its comments and tests
# left out, and the guides, but for the decision records, docs/history.md and
# the notes of released versions, which stay as they were written. The command
# line's doc comments in args.rs are its --help, so they are searched too.
words() {
  local pattern code docs notes hits
  pattern='\b(in|into|through|touch(ed|es)?|meets?|met|meeting|reach(es)?|clears?|clearing|thin|leaves?|leaving|left|removed|rest|no|less|more|blocks? of|ring of|tiles of|stands? as|stand in) (the )?material([^_(a-z0-9]|$)|\bmaterial (left|removal|removed|as cut|beyond|above|below|before|after|starts)\b|\b(above|clear of|off|against|on|back to|beneath) the material([^_(a-z0-9]|$)'
  code="$(git grep -n -i -E "$pattern" -- 'crates/*.rs' ':!*tests.rs' ':!*tests_*.rs' ':!*/tests/*' ':!*ui_snapshots*')"
  [ $? -le 1 ] || { echo "git grep could not search the code" >&2; return 1; }
  docs="$(git grep -n -i -E "$pattern" -- README.md CONTRIBUTING.md PROGRESS.md 'docs/*.md' ':!docs/decisions/*' ':!docs/history.md')"
  [ $? -le 1 ] || { echo "git grep could not search the guides" >&2; return 1; }
  # The changelog's unreleased notes: everything above the first release.
  notes="$(sed -n '1,/^## [0-9]/p' CHANGELOG.md | grep -n -i -E "$pattern" | sed 's/^/CHANGELOG.md:/')"
  hits="$(
    printf '%s\n' "$code" | grep -v -E '^[^:]+:[0-9]+:[[:space:]]*//'
    printf '%s\n' "$code" | grep -E '^crates/camcraft-cli/src/args\.rs:[0-9]+:[[:space:]]*///'
    printf '%s\n%s\n' "$docs" "$notes"
  )"
  hits="$(printf '%s\n' "$hits" | grep -v '^$')"
  if [ -n "$hits" ]; then
    printf '%s\n' "$hits" | sed 's/^/  /'
    printf '%d line(s) call the stock material; say stock, or cutting for the time the tool cuts\n' "$(printf '%s\n' "$hits" | wc -l)" >&2
    return 1
  fi
}
run "words" words

# A merge leaves conflict markers, lines of seven <, = or > alone or before a
# space, in a file it could not join; one reached main's changelog once. No
# tracked text file may hold one.
markers() {
  local hits code
  hits="$(git grep -n -I -E '^(<{7}|={7}|>{7})([[:space:]]|$)')"
  code=$?
  case "$code" in
    0)
      printf '%s\n' "$hits" | sed 's/^/  /'
      printf '%d line(s) left by a merge that did not join\n' "$(printf '%s\n' "$hits" | wc -l)" >&2
      return 1
      ;;
    1) return 0 ;;  # git grep found nothing
    *) echo "git grep could not search the files" >&2; return 1 ;;
  esac
}
run "markers" markers

# No module may use one of a layer its own may not use (decision 0133), as
# scripts/layers.txt says them. It reads the source and builds nothing;
# checked everywhere: it takes seconds.
run "layers" run_python scripts/layers.py

# Formatting is checked everywhere: it takes a second.
run "fmt" cargo fmt --all --check

# crates/camcraft-workspace-hack must be what `cargo hakari generate` makes of
# the crates' dependencies now, and every crate must depend on it; else a
# selection of crates builds a shared dependency, SolidCraft's kernel among
# them, a second way (decision 0119). Checked everywhere: it takes seconds.
hakari() {
  if ! cargo hakari --version >/dev/null 2>&1; then
    echo "cargo-hakari is not installed: cargo install cargo-hakari --locked" >&2
    return 1
  fi
  cargo hakari generate --diff || { echo "the workspace-hack crate is out of date: run cargo hakari generate" >&2; return 1; }
  cargo hakari manage-deps --dry-run || { echo "a crate does not depend on the workspace-hack crate: run cargo hakari manage-deps" >&2; return 1; }
}
run "hakari" hakari

if [ ${#SELECT[@]} -gt 0 ]; then
  run "clippy" cargo clippy "${SELECT[@]}" --all-targets -- -D warnings

  # Every test of the crates checked; in the full run the ignored ones too, but
  # those scripts/by-hand.txt names. `--no-fail-fast`, so that a test failing in
  # one crate does not keep the rest, the determinism ones among them, from
  # running. What it prints is kept for the determinism gate.
  TEST_LOG="$(mktemp)"
  trap 'rm -f "$TEST_LOG"' EXIT
  TEST_ARGS=()
  if [ "$SCOPE" = all ]; then
    TEST_ARGS=(--include-ignored --exact)
    while read -r _ name; do
      TEST_ARGS+=(--skip "$name")
    done < <(grep -v '^#' scripts/by-hand.txt | awk 'NF')
  fi
  tests() {
    cargo test "${SELECT[@]}" --all-targets --no-fail-fast -- ${TEST_ARGS[@]+"${TEST_ARGS[@]}"} 2>&1 |
      tee "$TEST_LOG"
  }
  run "test" tests
  # The examples in the API documentation, which `--all-targets` leaves out:
  # in the full run only, a cargo command of their own.
  if [ "$SCOPE" = all ]; then
    run "doctest" cargo test "${SELECT[@]}" --doc
  fi
  run "doc" cargo doc "${SELECT[@]}" --no-deps

  # Identical inputs must produce identical results on any core count.
  #
  # This gate used to run the whole suite twice, at one thread and at eight. That
  # was expensive and did not test what it claimed: running a deterministic test at
  # two thread counts just passes twice. The evidence lives in tests that run their
  # work on one thread and on eight and compare the two, each holding that it got
  # as many as it asked for, and in the golden tests, which hold whole jobs run on
  # eight to the SHA-256 recorded where one thread and eight agreed (decision 0043). They are
  # named in scripts/determinism.txt, which check.ps1 reads too, a crate and a
  # test a line; a crate's are looked for when that crate is being checked.
  #
  # The test gate has run them, as it runs every test: this gate holds that each
  # one named is among those it ran and that it passed. A name that matches
  # nothing fails it, as five of the first six, named without their whole paths,
  # once sat here not running. In the everyday run a slow one, ignored, is left
  # to the full run, which runs them all. (They were once run a second time
  # here, with `cargo test -p`, which resolves the features of a crate's
  # dependencies for that crate alone and so built every crate again.)
  DETERMINISM_LIST="$(grep -v '^#' scripts/determinism.txt | awk 'NF')"
  DETERMINISM_HERE=" "
  for crate in $(printf '%s\n' "$DETERMINISM_LIST" | awk '!seen[$1]++ { print $1 }'); do
    if [ "$CRATES" = ALL ] || echo "$CRATES" | grep -qx "$crate"; then
      DETERMINISM_HERE+="$crate "
    fi
  done
  # Each test of a crate's library in what the test gate printed: the crate,
  # the test, and how it went (ok, FAILED, ignored); and each test of a
  # crate's test file as `-`, the file and the test (`tests/picture.rs::a`),
  # and how it went: cargo's line for a test file does not name its crate.
  lib_tests() {
    awk '
      { sub(/\r$/, "") }
      /^ *Running / {
        lib = ""; file = ""
        if ($0 ~ /Running unittests src.lib\.rs \(/) {
          p = $0; sub(/.*\(/, "", p); sub(/\).*/, "", p); gsub(/\\/, "/", p)
          n = split(p, parts, "/"); f = parts[n]
          sub(/\.exe$/, "", f); sub(/-[0-9a-f]+$/, "", f); gsub(/_/, "-", f)
          lib = f
        } else if ($0 ~ /Running tests.[^ ]+\.rs \(/) {
          file = $0; sub(/.*Running /, "", file); sub(/ \(.*/, "", file); gsub(/\\/, "/", file)
        }
        next
      }
      (lib != "" || file != "") && /^test .* \.\.\. / {
        st = $0; sub(/.* \.\.\. /, "", st); split(st, w, /[ ,]/)
        if (lib != "") print lib, $2, w[1]
        else print "-", file "::" $2, w[1]
      }
    ' "$TEST_LOG"
  }
  determinism() {
    local seen crate name status failed=0
    seen="$(lib_tests)"
    while read -r crate name; do
      case "$DETERMINISM_HERE" in *" $crate "*) ;; *) continue ;; esac
      status="$(printf '%s\n' "$seen" | awk -v c="$crate" -v n="$name" '($1 == c || ($1 == "-" && n ~ /^tests\//)) && $2 == n { print $3; exit }')"
      case "$status" in
        ok) printf '  ran  %s %s\n' "$crate" "$name" ;;
        ignored)
          if [ "$SCOPE" = all ]; then
            printf '  NOT RUN  %s %s\n' "$crate" "$name" >&2
            failed=1
          else
            printf '  slow, left to the full run  %s %s\n' "$crate" "$name"
          fi
          ;;
        "")
          printf '  MISSING  %s %s: the test gate ran no such test (a name that matches nothing, or a build that failed)\n' "$crate" "$name" >&2
          failed=1
          ;;
        *)
          printf '  %s  %s %s\n' "$status" "$crate" "$name" >&2
          failed=1
          ;;
      esac
    done <<< "$DETERMINISM_LIST"
    return "$failed"
  }
  if [ "$DETERMINISM_HERE" != " " ]; then
    run "determinism" determinism
  elif [ "$CRATES" = ALL ]; then
    # Every crate checked and no test named: the list is gone or empty.
    run "determinism" sh -c 'echo "scripts/determinism.txt names no test" >&2; exit 1'
  fi
fi

if [ "$BENCH" = "1" ]; then
  run "bench" cargo bench --workspace --no-fail-fast
fi

printf '\n\033[1m== summary ==\033[0m\n'
for p in "${PASS[@]:-}"; do [ -n "$p" ] && printf '  \033[32mpass\033[0m  %s\n' "$p"; done
for f in "${FAIL[@]:-}"; do [ -n "$f" ] && printf '  \033[31mFAIL\033[0m  %s\n' "$f"; done

if [ "${#FAIL[@]}" -gt 0 ]; then
  printf '\n%d gate(s) failed.\n' "${#FAIL[@]}"
  exit 1
fi
printf '\nAll gates passed.\n'
