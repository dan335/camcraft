#!/usr/bin/env bash
# How fast camcraft generates: the bench set (decision 0126), run by hand.
#
#   bash scripts/bench.sh                 every bench job, on twelve threads
#   bash scripts/bench.sh --threads 1     on one
#   bash scripts/bench.sh bowl-rough dish only the jobs named
#
# It builds the release command line, runs each job of fixtures/bench and the
# dish and ops-3d jobs of fixtures/jobs, and prints one table: each job's
# time and, where /usr/bin/time can say it, its peak memory, then each
# operation's time and its largest stages, as the run's log gives them. The
# logs and JSON documents are kept in target/bench. It takes over ten
# minutes today, so no gate runs it; scripts/bench.ps1 is the same on
# Windows. Nothing is written but into target/bench.

set -uo pipefail
cd "$(dirname "$0")/.." || exit 1

threads=12
only=()
while [ $# -gt 0 ]; do
  case "$1" in
    --threads) threads="$2"; shift 2 ;;
    -*) echo "unknown option: $1" >&2; exit 2 ;;
    *) only+=("$1"); shift ;;
  esac
done

jobs=(
  fixtures/bench/bowl-rough.camcraft
  fixtures/bench/bowl-spiral.camcraft
  fixtures/bench/bowl-both.camcraft
  fixtures/jobs/dish.camcraft
  fixtures/jobs/ops-3d.camcraft
)

cargo build --release -p camcraft-cli || exit 1
exe=target/release/camcraft
[ -x "$exe" ] || exe=target/release/camcraft.exe
out=target/bench
mkdir -p "$out"

# GNU time gives the peak resident memory; without it, none is given.
timer=()
if /usr/bin/time -f %M true >/dev/null 2>&1; then
  timer=(/usr/bin/time -f "%M" -o)
fi

rows=()
for job in "${jobs[@]}"; do
  name=$(basename "$job" .camcraft)
  if [ ${#only[@]} -gt 0 ] && [[ ! " ${only[*]} " == *" $name "* ]]; then
    continue
  fi
  echo "== $name" >&2
  began=$(date +%s.%N)
  if [ ${#timer[@]} -gt 0 ]; then
    "${timer[@]}" "$out/$name.peak" "$exe" --threads "$threads" job "$job" --json \
      >"$out/$name.json" 2>"$out/$name.log"
  else
    "$exe" --threads "$threads" job "$job" --json >"$out/$name.json" 2>"$out/$name.log"
  fi
  status=$?
  ended=$(date +%s.%N)
  took=$(awk -v a="$began" -v b="$ended" 'BEGIN { printf "%.1f", b - a }')
  peak="-"
  if [ -s "$out/$name.peak" ]; then
    peak=$(awk '{ printf "%.0f MB", $1 / 1024 }' "$out/$name.peak")
  fi
  rows+=("$(printf '%-12s %-10s %9s s  peak %s, exit %s' "$name" "(whole)" "$took" "$peak" "$status")")
  # Each operation's line of the log: "timings: 'name' 12.34 s; largest: ...".
  while IFS= read -r line; do
    op=$(sed -E "s/.*timings: '([^']*)' .*/\\1/" <<<"$line")
    secs=$(sed -E "s/.*timings: '[^']*' ([0-9.]+) s;.*/\\1/" <<<"$line")
    largest=$(sed -E 's/.*; largest: //' <<<"$line")
    rows+=("$(printf '%-12s %-10s %9s s  %s' "$name" "$op" "$secs" "$largest")")
  done < <(grep -a "timings: '" "$out/$name.log")
done

echo
printf '%-12s %-10s %11s  %s\n' job operation time "largest stages"
printf '%s\n' "${rows[@]}"
echo
echo "threads: $threads; logs and documents in $out"
