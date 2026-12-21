# 0126 — A run times its stages, and the bench set measures generation speed

**Status:** decided by the owner, 2026-12-20, as step 0 of the plan to make
generation faster; built on branch `gen-timers`. No program changes.
· **Milestone:** unreleased

## Question

Generating the bowl's 3D Spiral took over ten minutes, and nobody could say
where the time went: the engine timed nothing, and the jobs the tests run
are too small to show it. Before generation is rebuilt for speed, how is a
run's time to be seen, and what is the measure a change is judged by?

## Decision

1. **The engine times its own stages, always.** A run carries a timer for
   its own stages and one for each operation, on its `Control`, and each
   operation's work reaches its timer through the `Watch` it is already
   given (`Watch::timer`), so a strategy times its stages with no new
   argument in every signature. The types are in `camcraft_geom::timer`, as
   the surface the 3D Spiral and Scallop stand on is built in that crate and
   times its own phases. Nothing a timer keeps is read by the work it
   times: a stage's time changes nothing that is made, and the held
   programs say so on Windows and on Linux. A timer by default keeps
   nothing and reads no clock, so a strategy run on its own, as the tests
   run most, costs what it did.
2. **A stage is a path, its wall time, and where its work is spread over
   threads, their time summed.** `plan/passes/solve` is within
   `plan/passes`, within `plan`. A stage is started on the thread that waits
   for it, and its wall time added when it ends; the pieces of its work
   spread over threads are each timed where they run, and summed: that sum
   over the wall time is how many threads the stage kept busy. Work done in
   many short calls, as the Adaptive's steering is, is metered: its calls
   are timed and summed on their own thread, and added once a level, so no
   call touches memory the threads share.
3. **What is timed.** The run: `prepare`, `stock`, `group by tool`, `start`,
   `verify` and its parts, and in the session `read off` with its chips
   and timing, scorecard and checks, CC112 metered apart. Each operation:
   `plan` with `pick`, `passes` (the strategy), `fixtures`, `trim`,
   `order`, `tabs`, `smooth` and `corners`; `wait`, `keep`; `cut` with
   `hold clear`, `grain` and `link and cut`; `pack`, `holding` and `stood`.
   Within `plan/passes`:
   - 3D Spiral: `ground` (`drops`, `surface` with `triangles`, `prisms`,
     `levels` (each level move a piece), `merge` and `cut`; `rings`; `cut`
     with `crossings`, `vertices`, `pieces` and `mesh`), `flats`, `split`
     (`flat`, `rest`, each a cut of the ground), `chains`, `solve` (each band
     a piece; `solve/blend` and `solve/turns` metered), `draw` (`spiral`,
     counted once a round of tightening and once more, `behind`, `tighten`,
     `smooth`) and `lay` (each stretch a piece).
   - Adaptive: `reach`, `allowed`, `rest`, `slabs` (each slab a piece),
     `slabs/again` (a slab worked a second time from where the one above
     ended), the metered `clearing/tiles`, `windows`, `steer`,
     `width_along`, `flush`, `situation_near`, `situation_everywhere`,
     `routes` and `entries`, then `order` and `write`.
   - Scallop: `ground` as above, `zones`, `rings`, `lay`, `order`.
     Parallel: `lay`, `write`. Pocket Clearing: `reach`, `levels`,
     `write`. Contour: `reach`, `levels`, `write`.
4. **Where it is read.** The command line's JSON report has every stage
   under `setups[].timings` (docs/command-line.md), and its log a line for
   the run and one for each operation with its four largest stages that
   have none within them. No flag turns it on or off.
5. **The bench set is the measure of generation speed.** Three jobs on the
   380 mm bowl (`fixtures/bench`: an Adaptive, a 3D Spiral, and both as
   one setup) and the dish and ops-3d jobs of `fixtures/jobs`, all public
   parts, run by `scripts/bench.sh` or `scripts/bench.ps1` on the release
   build. A change meant to make generation faster says what it did to the
   bench's times, on the same computer before and after. The bench takes
   over ten minutes, so no gate runs it.

## Considered

- **A profiler.** It says where the processor's time goes, function by
  function, on the computer it is run on; it does not say which of the
  run's stages a function was working for, nor how parallel a stage is,
  and an owner or a user cannot run one. The stages are what the plan
  rebuilds, so they are what is timed.
- **Timing behind a flag.** A run's stages are few, hundreds at most a
  run, and the metered calls are summed on their own thread: a flag would
  only hide the figures when they are wanted.
- **Thread-local timers.** A timer found through the thread would follow
  work stolen by a waiting thread into the wrong operation's book, as an
  operation worked out at once with others waits on the same pool; the
  timer goes with the work, on its watch.
- **The thread's own processor time.** Windows counts it in steps of
  15.6 ms, far coarser than the pieces of a stage.
