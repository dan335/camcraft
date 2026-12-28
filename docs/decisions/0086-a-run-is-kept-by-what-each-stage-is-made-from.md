# 0086 — A run is kept by what each stage is made from, written in one place

**Status:** decided, 2026-12-08 (TODO.md item 12, stages 1 and 3; stages 2
and 4 the same day); built the same day. No program moves. Since
[decision 0091](0091-layouts.md) the key called `layout` below is `ready`,
and `ground` is made from the setup's places and the layouts they hold.
Since [decision 0127](0127-everything-costly-is-kept-by-what-it-is-made-from.md)
an operation's stages are finer, working one out and linking it again are
asks of the keep by key, and the store's list of kept passes is gone; what
of this record stands is said there. · **Milestone:** 0.20.0

## Question

Whether a setup's run still stands, which of its operations a new run keeps,
and which passes it links again rather than works out afresh, was decided in
the app by comparisons written by hand ([decision 0017](0017-what-a-run-keeps.md)):
a copy of everything the run was made from (`SetupInputs`), and four sets of
comparisons over it, each choosing for itself which fields of a tool, a
machine and a setup it read. Release 0.19.0's endless regeneration came from
two of them reading the machine two ways. Each new field of a tool, a machine
or a setup had to be decided on in each of them, and nothing held them to
what the run itself read. Can whether a run stands be written once, where the
run is made, and compared as one thing?

## What is decided

**Stage keys, made in the session.** `camcraft_session::stage` reads a job,
its tools, its machine and its models for one setup and one machine, and
writes, as the fingerprint writes a job, one SHA-256 for each stage of a run,
each with its own `what`:

| Key | What it is made from |
| --- | --- |
| `ground` | what shapes every cut: the tolerance; the setup's models, stocks, orientation, work zero and fixtures; each stock's name and shape; each model as the job defines it but for where its file is, what the file said when it was loaded, and where its copies stand |
| `layout` | `ground`, the setup's name and the setup it starts from |
| `starts` | each setup it starts from, by its `read`, and the machine its run was for |
| `grid` | `ground` and the narrowest tool of any of the setup's operations: the grid its material is simulated on |
| `op[i]` | `ground`, operation `i` and its tool as it cuts; the machine as it cuts where it can change the paths, the grain where it can |
| `passes[i]` | as `op[i]` where the machine and the grain reach the passes; for a strategy that clears what was left, every operation before it, `starts` and `grid`; for an adaptive clearing, `starts`, and `grid` where there is a start |
| `after[i]` | `starts` and `grid`, then `op[0]` to `op[i]`, chained |
| `read` | `layout`, `starts`, `grid`, what the stocks are made of, the machine by name and as it cuts, the post as the checks read it, every operation |

**One writing, both ways.** A run is stamped with the keys of what it was
given (`Ran::keys`, made in `run_setup_from`); the app keeps the keys
wherever it kept `SetupInputs` (a run made, a run in flight, a run stopped or
failed, a layout, each kept operation's passes) and asks the keys of the job
as it is now against them (`SetupKeys::against`): whether the run is read
again, the first operation that changed, which operations stand, which kept
passes serve. `SetupInputs`, `Cut`, `tools_alike`, `machines_alike`,
`same_but_operations` and the paths moved with a job saved elsewhere
(`rebase`) are gone.

**What stands is what stood.** The keys hold what the comparisons held, field
for field, but in four places, each on purpose:

- A model is keyed by what its file said when it was loaded, not by the
  file's path: a job whose model's file moved, holding the same bytes,
  stands; a model loaded again from a file that changed is out of date, where
  before it was not; and while a model loads, what its file says is not
  known, so a run made from it reads out of date until it has loaded, where
  before it stood. It is not generated meanwhile, as before.
- The post is keyed as the checks read it, a built-in post by name and a
  profile file only as "a file", where an NC program writes the setup on
  that machine: a profile file changed for another no longer reads the run
  again, since nothing read of the run reads it.
- A clearing of what was left asked for the setups its setup starts from
  whole, their expressions too, where everything else asked for them as
  they cut. An expression decides nothing but through the value it writes,
  which is compared: the keys read a start one way everywhere.
- An operation after one that changed, but unchanged itself, may be said
  not to stand where the machine or the grain reach it through the one
  before; nothing after a changed operation is kept, so no run differs.

**Made once a state, not every frame.** The tree asks every frame where each
setup and operation stands. The keys of the job as it is now are made once
for each state of the job, its folder, its models as loaded (each kept, so
another loaded in its place is told apart) and its sheets' arrangements, as
first asked for, and kept until one of those changes: a frame in which
nothing changed makes none, which a test holds.

**Honest keys: two faults the comparisons had, shown and fixed.** Each was
first shown by a test that holds what the app makes after an edit to what a
run made afresh makes, paths, the material after each operation and the
checks alike (`document::tests_regen`):

- *Passes planned over a start that has since changed.* Adaptive clearing,
  3D or 2D, clears only where the material its setup starts from stands, but
  its passes were kept by what they were worked out from as if from the part
  alone; only a clearing of what was left was kept by the start too. On the
  two-sided brick, with a clearing round the brick added to the bottom and
  the top's roughing then turned off, the app relinked the bottom's clearing
  from passes worked out over the old start: 84 115 moves, where a fresh run
  makes 101 269. Core now says which operations' passes the start can change
  (`camcraft_core::run::start_shapes`), and their `passes[i]` holds `starts`.
- *Material simulated on a grid that has since changed.* A setup's material
  is simulated on a grid made fine enough for its narrowest tool, turned on
  or off, as well as for the tolerance and the stock's size; the comparisons
  did not look at it. With an operation of a 0.2 mm tool added to the
  two-sided brick's top, last and turned off, every operation before it was
  kept, its links laid over the coarser grid: 9 913 moves where a fresh run
  makes 9 911. The keys now hold a `grid` key, `ground` and the narrowest
  tool (`camcraft_core::run::narrowest_tool`, which the run itself now uses
  to choose the pitch): `after[i]` and `read` start from it, the passes of an
  operation that reads the material on it (a clearing of what was left, or a
  clearing the start shapes where there is a start) hold it, and a changed
  grid lets nothing stand, so every operation's links are laid again; the
  paths drawn are kept, as when the start changes, and the passes of the
  others too.

**One store, for the app and the command line (stage 2).** What a run keeps
of the runs before it is held in the session (`camcraft_session::store`): for
each setup, by its name, and each machine it was run for, the last run's keys
and each operation of it as made, with the material after it, as far as it
stands; and the passes of the runs made, by their `passes` key, for as many
operations as the setup has and a few more. The store says which operations
stand (`standing`), which a run keeps (`keeps`) and what a run is to do with
each (`plans`): keep it, link its passes again, work it out, or skip it. The
app holds one for each setup, beside its runs, keeps each run it shows in it
and cuts it back where it cuts its run back; the command line holds one for
each time it is run, and `run_setups` takes it, so a setup run for a second
machine takes from the first exactly as the app does. The app's plans, its
pass cache (`document/passes.rs`) and core's `plans_sharing`, which the
command line used, are gone; the command line and the app now plan alike in
two places they did not: an operation turned off in the middle of a setup
ends what a second machine keeps, and the passes of an operation the start
shapes are not shared between machines whose starts differ. No held job has
two machines, so no program moves.

A result is kept with the keys of the run that made it and asked whether it
stands as before (`SetupKeys::against`), not looked up by its `after` key
alone: looked up by `after` alone, a setup renamed would keep its run, and a
run for a second machine that starts from another setup's run for that
machine would keep nothing of the first's, both changes the store was not to
make.

**The read-off alone (stage 4).** What a run reads off its paths, the chips
and power, the scorecards, the summary and the checks, is a function of its
own (`read_off`, the tail of `run_setup_from`). Where only what it reads has
changed since the last run for the machine, what the stocks are made of, the
machine's motion or spindle, or the post (`reads_alone`: every operation
stands, the run finished, each tool is held as it was and the material left
is measured to the same limit), the app asks for its last run read again
(`read_again`), which calls it on the run's own result, every operation kept,
and makes no path and simulates nothing. Elsewhere, a wood changed to a metal
or a tool held otherwise, the run is made as before, every operation kept.

## How it is proved

- For an edit of every field of a tool, a machine and a setup in turn, and
  of a stock's shape and material, the tolerance, a model's placing, the
  grain and an NC program's work offset, exactly the keys move that the
  comparisons moved; a test held the comparisons and the keys side by side
  before the comparisons were taken out, for a run for the machine shown and
  for another.
- The keys the app makes before a run equal the keys stamped on its `Ran`,
  for every job in `fixtures/jobs` and `examples`, for each machine it is
  generated for, and for a job using each tool of the System library in turn:
  0.19.0's fault, in general form.
- The app's tests of what a run keeps pass unchanged: a material changed
  reads the run again keeping every path; a feed changed works the operation
  out and links the next again; what a tool says that cuts nothing leaves the
  run alone.
- After a start changes, and after a narrower tool comes into a setup, what
  the app makes is what a run made afresh makes: paths, the material after
  each operation and the checks (`document::tests_regen`); each test fails
  without its fix.
- No golden program moves, and no posted program's fingerprint.
- (Amended 2026-12-27: the full run holds this on the sheet and on small jobs
  made for it (`store::tests_parts`), on parts of camcraft-geom's `parts`.
  With 25 faults planted in the keys one at a time, two of the small jobs
  caught fifteen; the ten they missed no held job caught either, and the
  tests of the keys alone (`runs::stage`) catch all 25. The other eleven held
  jobs are run by hand: see CONTRIBUTING.md.)
- The store, on every held job (`store::tests::edits_hold_on_*`): each edit
  below, run keeping what a store kept of the job before it, makes the runs
  a fresh run makes, paths, the material left, what was verified and the
  checks alike; and each operation is made as the edit reaches it. What the
  stocks are made of changed: every operation kept, in each setup that starts
  from no other. The feed of the last operation of a setup no other starts
  from: it alone worked out. An operation added last with the same tool: it
  alone made. The machine's nose made wide: kept up to the first operation
  the machine changes, then linked again or worked out as the machine reaches
  its passes. The first operation of a setup another starts from changed:
  each operation of the other that the start shapes worked out, the rest
  linked again.
- The read-off alone, on the same jobs, for what the stocks are made of, the
  machine's spindle and the post changed: each run of a setup that starts
  from no other is read alone, and what it reads is what the run that keeps
  every operation reads, figure for figure: notes, warnings, checks,
  scorecards, what was verified and left, and every operation as made.
- The app's tests of what a run keeps (`document::tests`, `tests_regen`,
  `tests_keys`, `tests_starts`, `tests_sheets`) pass unchanged.

Measured (release build, one test at a time, this PC shared with other work;
`store::tests::read_alone_timed` and `what_a_store_holds`): after what the
stocks are made of changed, a run keeping every operation took 0.07 to 1.33 s
a setup's runs on the held jobs, and the read-off alone 0.03 to 1.28 s; most
of what is left is the read-off itself. On the two-sided brick, where the
second setup starts from the first and is linked again, the two runs took
6.89 s, and the first read alone 0.59 s. What the store holds beside the
runs, which it shares their paths, passes, what each tool met and the
material with: each operation's result as made, all but those, 4 to 67 KB a
held job (the most on `fixtures/jobs/passes.camcraft`, three setups; 8 KB on
the rail jig, whose runs hold 337 066 moves), where the app's pass cache held
under 1 KB.

## Not done

- **Stage 5**: narrower keys, an operation's settings split by what reads
  them (its passes, its links, its feeds), so a feed change no longer works
  its passes out again.
- A run for another machine is asked whether the setups it starts from stand
  for the machine its own run was for, as before; and a setup renamed keeps
  nothing of its run, as before. Both are left as they were.
- A setup that starts from another is not read alone when what the stocks are
  made of changes: its `starts` key holds the start's `read`, which holds the
  material, so its operations are linked again. As before.
