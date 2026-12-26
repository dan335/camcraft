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
   (`pack` is within `cut` since
   [0131](0131-a-cut-kept-by-where-the-tool-goes.md).)
   Within `plan/passes`:
   - 3D Spiral: `ground` (`drops`, `surface` with `triangles`, `prisms`,
     `levels` (each level move a piece), `merge` and `cut`; `rings`; `cut`
     with `crossings`, `vertices`, `pieces` and `mesh`), `flats`, `split`
     (`flat`, `rest`, each a cut of the ground), `chains`, `solve` (each band
     a piece; `solve/blend` and `solve/turns` metered), `draw` (`spiral`,
     counted once a round of tightening and once more, `behind`, `tighten`,
     `smooth`) and `lay` (each stretch a piece). Since
     [decision 0128](0128-the-tools-surface-sampled-as-coarsely-as-it-allows.md)
     the 3D Spiral's `ground/drops` has the lattice's rounds within it
     (`squares`, `even`, `cells`, and metered `node`, `move` and
     `between`), `ground` has `area`, `solve` has the blend's `delaunay`
     and `system`, `finer` and `peaks`, and `draw/fit` stands where
     `draw/tighten` did.
   - Adaptive: `reach`, `allowed`, `rest`, `slabs` (each slab a piece),
     `slabs/again` (a slab worked a second time from where the one above
     ended), the metered `clearing/tiles`, `windows`, `steer`,
     `width_along`, `flush`, `situation_near`, `situation_everywhere`,
     `routes` and `entries`, then `order` and `write`.
   - Scallop: `ground` as above, `zones`, `rings`, `lay`, `order`.
     Parallel: `lay`, `write`; a grain finish's lines, the same two within
     `lines`. Pocket Clearing: `reach`, `levels`,
     `write`. Contour: `reach`, `levels`, `write`.
4. **Where it is read.** The command line's JSON report has every stage
   under `setups[].timings` (docs/command-line.md), and its log a line for
   the run and one for each operation with its four largest stages that
   have none within them. No flag turns it on or off.
5. **Both programs allocate with mimalloc**, as measured below.
6. **The bench set is the measure of generation speed.** Three jobs on the
   380 mm bowl (`fixtures/bench`: an Adaptive, a 3D Spiral, and both as
   one setup) and the dish and ops-3d jobs of `fixtures/jobs`, all public
   parts, run by `scripts/bench.sh` or `scripts/bench.ps1` on the release
   build. A change meant to make generation faster says what it did to the
   bench's times, on the same computer before and after. The bench takes
   over ten minutes, so no gate runs it.

## Baseline

The bench as it stood when the timers landed, on this PC (the owner's
desktop, run with `--threads 12`, release build), 2026-12-21. Other
agents' builds and tests ran on it at the same time, up to three heavy
jobs at once, so a time here can be a fifth or more over the same run on
a quiet machine: the 3D Spiral took 639 s on main on 2026-12-20 with less
beside it, and 778 s on main's own build the night these were taken.
Peak memory is the largest working set seen, sampled every 200 ms.

| Job | Whole run | Peak memory | Operation | Its time |
|---|---:|---:|---|---:|
| bowl-rough | 46.8 s | 263 MB | rough (Adaptive) | 35.3 s |
| bowl-spiral | 760.0 s | 1,951 MB | spiral (3D Spiral) | 754.8 s |
| bowl-both | 764.1 s | 2,021 MB | rough | 71.4 s |
| | | | spiral | 760.9 s |
| dish | 4.8 s | 175 MB | rough | 1.9 s |
| | | | spiral | 4.5 s |
| ops-3d | 6.5 s | 171 MB | rough | 1.9 s |
| | | | scallop | 4.3 s |
| | | | parallel | 2.4 s |
| | | | contour | 1.4 s |

In bowl-both the two operations are worked out at once and share the
threads, so the rough takes twice as long and the run no longer.

Where the bowl's 3D Spiral spends its 754.8 s (wall time; *threads* is
the time of the pieces summed over the threads that did them):

| Stage | Wall | Threads |
|---|---:|---:|
| `ground` | 107.9 s | |
| `ground/drops` | 1.7 s | 20.3 s |
| `ground/surface` | 53.1 s | |
| `ground/surface/levels` | 23.7 s | 226.8 s |
| `ground/surface/merge` | 13.1 s | |
| `ground/surface/cut` | 9.7 s | |
| `ground/surface/prisms`, `triangles` | 6.1 s | |
| `ground/rings` | 22.8 s | |
| `ground/cut` | 30.1 s | |
| `ground/cut/mesh` | 18.0 s | |
| `flats` | 9.8 s | |
| `split` (`flat` 8.2 s, `rest` 29.2 s) | 37.3 s | |
| `chains` | 10.9 s | |
| `solve` | 578.2 s | 578.2 s, one band |
| `solve/blend` | | 498.1 s |
| `solve/turns` | | 77.6 s |
| `draw` | 2.4 s | |
| `lay` | 2.3 s | 27.4 s |
| `cut/link and cut` | 4.3 s | |

Three quarters of the time is the solve, and it is one band worked on one
thread: the bowl's ground is a single band, so the solve's spread over
bands spreads nothing. Within it, blending takes 498 s and choosing the
turns 78 s.

Where the bowl's Adaptive spends its 35.3 s:

| Stage | Wall | Threads |
|---|---:|---:|
| `reach` | 0.9 s | |
| `slabs` | 13.7 s | 35.8 s, 4 slabs |
| `slabs/again` | 18.2 s | 3 slabs worked again |
| `clearing/width_along` | | 19.1 s, 524,909 calls |
| `clearing/routes` | | 14.4 s, 755 calls |
| `clearing/flush` | | 8.5 s, 123,716 calls |
| `clearing/windows` | | 4.5 s, 23,606 calls |
| `clearing/situation_everywhere` | | 3.1 s, 350 calls |
| `clearing/steer` | | 2.7 s, 524,909 calls |
| `clearing/situation_near` | | 1.6 s, 1,498 calls |
| `cut/link and cut` | 2.0 s | |

Half the time is the three slabs worked a second time, one after another,
from where the slab above ended; the four worked at once keep under three
threads busy. Measuring the width of the cut along a step is the largest
part of the clearing.

**What timing costs.** Main's build (6d2c71e) and this one were run in
turn on the same jobs, twice each: bowl-rough 42.1 and 34.5 s against
81.3 and 38.0 s, then in a later round 37.0, 37.6 and 37.8 s against
37.8, 34.9 and 38.7 s; the dish 4.8 and 4.8 s against 4.8 and 5.0 s; ops-3d 6.3
and 6.3 s against 6.3 and 6.5 s; the bowl's 3D Spiral 778.4 s against
760.0 s. The differences are the machine's load, which moved a run by up
to twice; nothing of timing shows, as the 524,909 calls metered in the
rough take two clock readings each, some 30 ms in all.

**The allocator.** Both programs allocate with mimalloc (MIT) since this
record, not with the system's allocator. Built the same but for that, the
two were run in turn on the same jobs, the second round reading each
run's processor time as well as its wall time:

| Job | Runs of each | System allocator | mimalloc |
|---|---:|---:|---:|
| bowl-rough, wall | 7 | 37.8, 34.9, 38.7, 43.1, 43.3, 34.9, 33.3 s | 33.0, 32.8, 33.5, 53.1, 36.9, 32.8, 27.9 s |
| bowl-rough, processor | 4 | 68.1, 67.1, 55.7, 56.3 s (mean 61.8) | 65.8, 57.5, 52.9, 46.4 s (mean 55.7) |
| dish, processor | 4 | mean 22.6 s | mean 21.8 s |
| ops-3d, processor | 4 | mean 34.7 s | mean 34.2 s |
| bowl-spiral, wall | 2 | 754.8, 760.9 s | 707.5, 1,022.6 s |
| Peak memory, bowl-rough | | 241 to 277 MB | 431 to 457 MB |
| Peak memory, dish | | 139 to 178 MB | 224 to 281 MB |
| Peak memory, bowl-spiral | | 1,951 MB | 2,007 MB |

The Adaptive took a tenth less processor time with mimalloc in every pair,
and less wall time in six of seven, the one other run taken while the
machine was at its busiest; the dish and ops-3d, whose time is mostly
cutting into the stock, moved by less than their runs vary. The 3D
Spiral's two runs of each were too far apart under the load to say. The
cost is memory: mimalloc keeps what a thread frees for that thread to
use again, and a small run's peak grows by 100 to 190 MB, the spiral's by
3%. It was kept for the Adaptive's tenth, which no program pays for: the
held programs are the same on Windows and on Linux. Whether it helps the
3D Spiral is for a quiet machine to say.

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
