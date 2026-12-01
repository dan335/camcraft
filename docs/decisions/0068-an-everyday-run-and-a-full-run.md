# 0068 — An everyday run and a full run

**Status:** decided, 2026-11-29 · **Milestone:** 0.14.0

## Question

Most of a worker's wall time was spent waiting on builds and tests: about two
thirds of it, measured from the workers' transcripts, and the whole suite
(`scripts/check.ps1`, `bash scripts/check.sh --all`) took about twenty minutes,
run by every branch at least once and by the loop a worker runs while working
(`bash scripts/check.sh --since main`) as often. The owner agreed to speeding
up the suite itself. How can both runs take less time without dropping or
weakening a single check?

## What was measured

On the owner's PC (an i7-12700KF), each run through `.claude\heavy.ps1`: twelve
build jobs, twelve Rayon threads and twelve test threads, on the performance
cores. **One or two other workers' heavy jobs ran beside almost every
measurement**, on the same cores, so a wall time moves by tens of percent from
one run to the next; where it matters the CPU time of every process a run
started was counted too (a job object), which does not move with them.

The full run as it stood, after a line added to camcraft-core:

| gate | run 1 | run 2 |
|---|---|---|
| names, fmt, clippy | 9 s | 11 s |
| test: build | 25 s | 20 s |
| test: run | 1,287 s | 995 s |
| doc | 37 s | 13 s |
| determinism, core | 62 s (35 s of it building) | 30 s |
| determinism, session | 242 s (20 s of it building) | 209 s |
| **total** | **1,661 s** | **1,278 s** |

From a fresh worktree it took 2,254 s, of which clippy 131 s, the test build
373 s and the determinism gate's own builds 344 s.

- **The determinism gate built everything twice.** It ran its tests with
  `cargo test -p <crate>`, and cargo works out the features of a crate's
  dependencies for the crates it is asked for alone: 14 of camcraft-core's 81
  dependencies have fewer features for it than for the workspace, so every
  dependency and every workspace crate on the way was built a second time,
  and each change rebuilt both. It also ran camcraft-core's sixteen
  determinism tests a second time.
- **Three binaries are nearly all of the test run**: camcraft-session's
  library 597 to 737 s, camcraft-core's 266 to 349 s, the app's 69 to 125 s;
  nothing else took more than 21 s. Run one test at a time, each with the
  whole pool, they took 908 s, 774 s and 182 s: session's are bound by the
  processor already, twelve test threads buying them little.
- **A few tests are most of that.** 49 of those 1,309 tests took ten seconds
  or more each on their own, three quarters of the time of all of them; 23 of
  the 49 are `regression::ops_3d`'s 3D finishes, the slowest 129 s. Most run
  a whole job: import, run, checks, posting, reading the program back and the
  stock simulated after it.
- **The everyday run cost the same as the full run** for a change to
  camcraft-core, every crate above it being affected: 1,205 s and 1,221 s,
  the golden tests among what it ran.
- Links ran for about ten of the fourteen seconds a one-line change to
  camcraft-core took to rebuild the tests (seventeen of them side by side,
  the longest 3.5 s), sampled as they ran. Not acted on.

## What was decided

- **The everyday run leaves to the full run every test that takes ten
  seconds or more on its own**, and the golden tests. Each is
  `#[ignore = "slow: the full run runs it (scripts/check.sh --all)"]`. The
  rule is the time, not the kind of test, so that it can be applied to a new
  test without judgement; a test well under it but slow on another machine is
  left where it is.
- **The full run runs every ignored test but those named in
  `scripts/by-hand.txt`**: measurements, timings and pictures that no gate
  had ever run, some meant for a release build, some reading a job named in
  the environment. A test marked `#[ignore]` is so run by the full run unless
  someone names it there: forgetting to run a slow test is not possible, and
  forgetting to list a measurement shows at once as a slow or failing full
  run. (It did: a measurement landed on `main` while this was done and the
  full run would have run it.)
- **The determinism gate reads what the test gate ran** and fails unless each
  test named in `scripts/determinism.txt` is among them and passed, a name
  that matches nothing failing it as before; in the everyday run a slow one,
  ignored, is said to be left to the full run. Nothing is built or run twice.
- **The test gate runs with `--no-fail-fast`**, so a failing test in one crate
  does not keep the other crates' tests, the determinism ones among them, from
  running.
- **The full run runs the examples in the API documentation**
  (`cargo test --doc`, the "doctest" gate). The test gate's `--all-targets`
  leaves them out, and had always: the one example there is, in
  `job::migrate`, had never been run by any gate. It cost 131 s the first
  time, building what the examples are built against, and 6 s in the full
  run after that.
- Each gate's seconds are in the summary.

## What it gave

For a change to camcraft-core, the everyday run took 477 s and 375 s, from
1,205 s and 1,221 s. The full run took 1,560, 1,442, 1,368 and 1,110 s, from
1,661, 1,278, 1,472 and 2,258 s; in two runs of each, one after the other,
its CPU time was 9,691 s and 9,574 s, from 9,566 s and 9,989 s: the same work,
less the second build and the second runs, the difference lost in what ran
beside them. The full run runs every test it ran before: the same 1,714,
compared name by name.

## What was not taken

- **A per-process test runner**, which runs each test in a process of its own
  and the binaries' tests side by side. It could not be installed here: the
  permission to download or build it was refused. The most it could gain was
  measured instead, by starting every test binary at once: 783 s against
  995 s one after another, for the same CPU time, under 21 %. It would gain
  less than that, since a test in a process of its own redoes the set-up the
  tests of a binary now share (the roughing every `regression::ops_3d` job
  starts from, the app's one run of each example job, the core's shared runs
  of the dome), and the processor is already the limit.
- **Building the dependencies once for every crate's features**, which cargo
  can do with `resolver.feature-unification`; it is not stable in the cargo
  this repository builds with (1.98), which ignores it.
- A faster linker. Not tried: it would change how the release links too.
