# 0043 — The same programs on any core count, and how that is shown

**Status:** decided, 2026-11-21 · **Milestone:** 0.12

## Question

camcraft promises that identical inputs give byte-identical G-code on any core
count. A gate, "determinism", ran a list of tests for it. Did they show it, and
does the promise hold across Windows and Linux?

## What was found

Each test the gate named was run alone with a probe that recorded, at the
drop-cutter, the 2D booleans and offsets, the simulator's sweep and pass
ordering, which pool and which threads did the work. Rayon's global pool was
set to five threads so it could not be mistaken for a pool a test built.

| test | the two runs it compared |
|---|---|
| `run::tests::bounded_runs_are_deterministic` | 1 thread and 8 |
| `run::tests_surfaces::grouped_runs_are_deterministic` | the operation's passes on the global pool both times; only the cutting on 1 and on 8 |
| `run::tests_surfaces::grouped_scallops_are_deterministic` | the same |
| `run::tests_surfaces::grouped_contours_are_deterministic` | the same |
| `strategy::scallop::tests::is_deterministic` | 1 thread and 4 |
| `arrange::tests::is_deterministic` | 1 thread and 8 |
| `strategy::waterline`, `ramp`, `pencil`, `project`, `morph_curves` | the same global pool twice |
| `cutter::dropcutter`, `strategy::morph`, `path::ordering` | one thread twice: no parallel work at all |

A run worked out every operation that does not wait for the ones before it on
a thread of its own (`std::thread::scope`), and Rayon work started from such a
thread goes to the global pool, not to the pool a test installed. A rest
operation is worked out inline, which is why the bounded roughing really varied.

Run from the command line with `RAYON_NUM_THREADS` at 1, 4 and 16, the two
example jobs and `fixtures/jobs/ops-3d.camcraft` posted the same programs, byte
for byte, at every count: on Windows, and again on Linux (WSL's Ubuntu, glibc
2.39). So the output did not depend on the count; it was the tests that did not
show it.

Between the platforms, the rail jig's two programs and four of the sheet's five
are the same; the sheet's cut-out differs in one coordinate by a micron
(`X266.601` / `X266.602`, 8 lines of 1102), and every program of the `ops-3d` job
differs: its roughing from line 483 by a micron (`X-21.073` / `X-21.074`), its
Contour in one retract height (`Z13.295` / `Z13.293`), and its Scallop and
Parallel in where a pass goes (the Parallel fits an arc the other way round
from line 3119). The square root is exact on both, but the platforms' maths
libraries round sines, cosines, arctangents, powers, logarithms and even cube
roots differently in the last bit: over a million inputs each, every one of
those functions gave some other bits on Windows than on Linux. The STEP
kernel tessellates spheres, tori and cylinders with them, and offsets and arcs
are drawn with them, so the points a path is worked out from differ in their
last bits; a figure printed to a micron moves where it sits on a rounding
boundary, and a choice made on a hair goes the other way.

## What was decided

- **A run is given its threads** (`camcraft_core::threads::Threads`), and
  everything it does in parallel is done on them and only on them: each
  operation worked out at once is started on the run's pool
  (`Threads::scope`), and the run's own work, cutting each operation into the
  material, checking and verifying, is done in it (`Threads::install`). The
  engine uses no global pool. `Threads::all()` is one shared pool for callers
  that do not say: as many threads as `RAYON_NUM_THREADS` says where it is set
  to a number above zero, as Rayon's own pool would, and otherwise one for each
  core. It is read there and only there, once, so a machine whose builds and
  tests are held to so many threads holds its runs to them too; on Windows the
  count of cores does not see a process's affinity mask, so nothing else
  would. `Threads::new(n)` and `camcraft --threads N` ignore it; the app keeps
  one core for its window as it did. Called from one of its own threads a run works its
  operations out in turn, since waiting there for one worked out at once
  would hold a thread the work needs.
- **The run checks it.** An operation's passes are worked out on the run's
  threads or the run fails, naming it (`RunError::OffThreads`); a run says how
  many threads it worked on (`SetupResult::threads`).
- **Every test the gate runs varies the count and holds that it did.** A
  strategy's test works on one thread and on eight, asserting inside each that
  its pool has that many (`threads::same_on_one_and_eight`); a run's test runs
  the setup on one and on eight and holds that each says so
  (`run::same_on_one_and_eight`). Those with no parallel work still pass
  through both, and say so here rather than claim more.
- **Whole programs are held byte for byte.** The golden tests
  (`crates/camcraft-session/src/golden.rs`) load, run, check and post the rail
  jig, the sheet and `ops-3d` as `camcraft job --out` does, on one thread and
  on eight, and hold every program to its SHA-256 in
  `crates/camcraft-session/golden/<platform>/<job>.sha256`, the format
  `sha256sum -c` reads. `bash scripts/golden.sh --record` records them anew.
  (Amended 2026-12-27: each job is run on one thread and on eight where its
  hashes are recorded, and they are recorded only where the two agree; held to
  them it is run on eight alone, since what is as recorded is what one thread
  posted. What its tools met, which the two were compared in too, is recorded
  as one hash in `<job>.met` beside its programs'.)
  Together they take three minutes or more, so they are `#[ignore]`d: a plain
  `cargo test` and the everyday `scripts/check.sh` skip them, the full run's
  "test" gate runs them with every other ignored test, and its "determinism"
  gate fails unless every one named ran and passed. (Amended 2026-11-29: the
  gate once ran them again by name, with `cargo test -p`, which built every
  crate a second time; see CONTRIBUTING.md.)
- **The hashes are kept for each platform**, Windows and Linux, since the maths
  libraries differ as found above. `scripts/golden-linux.ps1` builds and runs
  the golden test in WSL against Linux's hashes (`-Record` to record them), and
  says which programs the two platforms post alike. On a platform with no
  folder of hashes (macOS today) the test still holds one thread and eight to
  the same bytes, says once that none are recorded there and how to record
  them, and passes; on Windows and Linux a missing or moved hash fails it.
- **The gate's list is one file**, `scripts/determinism.txt`, a crate and a test
  a line, which `check.sh` and `check.ps1` both read.

## What is promised

- On one platform, the same job gives the same programs, byte for byte, on any
  number of threads. The golden tests show it for four whole jobs, and the
  gate's other tests for each strategy they cover.
- Across platforms, the same programs are not promised. Most are the same;
  some move by a micron where a coordinate sits on a rounding boundary, and a
  pass decided on a hair can go another way. Each platform's programs are
  recorded and held on their own. Making them agree would take every
  transcendental function, the STEP kernel's included, from one library of its
  own; that is not done.
- An arranged sheet's layout is held to the same rule
  ([decision 0031](0031-arranged-sheets.md)): the same on any number of
  threads, not promised across platforms.

## Not done

- No CI runs any of this: the gates and `golden-linux.ps1` run locally.
