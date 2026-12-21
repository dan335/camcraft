# 0127 — Everything costly is kept by what it is made from

**Status:** decided by the owner, 2026-12-20, as step 2 of the plan to make
generation faster ("the structure"); built on branch `gen-structure`. No
program changes. It replaces [0003](0003-grids-only-for-stock.md) with
the rule below, and how [0086](0086-a-run-is-kept-by-what-each-stage-is-made-from.md)'s store
decided what to link again and what to work out.
· **Milestone:** unreleased

## Question

A run worked the same things out more than once. Two operations with the
same tool on the same faces each put the part's faces in groups and each
found where the tool may be at every level. A run made again after one
setting changed kept an operation whole or made it whole again, though most
settings reach only the end of its work. And what was kept was kept in
three places, each with its own rule for when it still stood: the session's
store of runs, its list of passes, and the caches inside the strategies.
What is the one rule, and where does it live?

## The rule of the rebuild, in place of 0003

**A field finds, an exact question places, an exact check passes. No point
sent to the machine comes from a grid.**

0003 said grids are only for stock. That was right about where a path may
not come from, and too narrow about what a grid may do: the 3D Spiral, the
Scallop and the Grain Finish find where their passes go on a field sampled
over the part, and are no worse for it, because every point of every pass
is then placed by dropping the cutter on the part itself, and every move
between two placed points is checked against the part itself before it is
written. So:

- a **field** (a grid of heights, of distances, of slopes; the stock) may
  say *where to look*: where a pass goes, where material stands, what to
  order first;
- an **exact question** says *where the tool is*: the three below, asked of
  the part's own faces to the job's tolerance;
- an **exact check** says *whether a move is let through*: the same
  questions asked along it.

What 0003 forbade stays forbidden: a point of a toolpath read off a grid
cell, and smoothing added to hide one.

## Decision

1. **One keep.** `camcraft_core::keep::Keep` holds what was costly to make,
   each thing under a key written from everything it was made from
   (`keep::Writer`, SHA-256, moved from the session with the same bytes).
   Asked for a key it holds, it hands back what it holds; asked for one it
   does not, it has it made, once, and keeps it. It never changes an
   answer (decision 0043): what it hands back is what the make would have
   made, bit for bit, since the key holds all the make reads.
   - Two threads asking one key make it once: the second waits for the
     first. A thread of a Rayon pool never waits, since a pool thread that
     waits can be holding, further down its own stack, a piece of the very
     work it waits for; it makes the thing beside the other, and the first
     in is the one kept. Both are the same bits.
   - A make that fails, or a run stopped in it, leaves nothing.
   - It is bounded: 1 GiB of what it holds, by each thing's own estimate.
     Over that, what was asked for longest ago and is held by nobody else
     goes first. A run's results are not in it: they are the document's,
     held by the session's store as before, so a process holds at most the
     bound more than it did.
   - It counts, by kind, what it made, handed back and let go: what the
     tests of this record count.
2. **One world.** `camcraft_core::world::World` is a setup as laid out, and
   everything an operation reads of the part is asked of it:
   - `part(faces)`: the part as an operation's tool meets it, its faces in
     the groups the operation machines, avoids or leaves stock on. Kept by
     the ground and the grouping, so operations that group alike share one.
   - the three exact questions, each with its own type for the answer:
     **drop** (`World::drop` gives a `Seat`; `Seat::place_in` and
     `place_over` give a `Placed`: the tool resting on the part at a
     point), **level** (`World::level` gives a `LevelReach`: where the
     tool's centre may not be at a height), **clear** (`World::clear` gives
     a `KeepOut`; `KeepOut::cleared` gives a `Cleared`: a move from one
     placed point to another that meets nothing).
   - A `Placed` and a `Cleared` can only be made inside `cutter`, by the
     question: holding one is the proof it was asked. The code that lays
     passes (`strategy/lay.rs`, `ground/guided.rs`, `parallel.rs`) now
     hands these on, not bare points.
   - A level's answer is kept by the part, the tool's profile, the
     tolerance **and every level asked before it**, not by its height
     alone: the shadows at a level are built on those of the levels above
     as asked, and the region's outline can differ in its points (never in
     what it covers) by what was asked before.
   - The fields the 3D Spiral, Scallop, Grain Finish and Adaptive stand on
     stay in their own modules for now, reached through the world's part.
3. **One row for each strategy.** `StrategySpec::uses` gives a strategy's
   row. What was said of strategies in lists kept by hand in the run is now
   fields of the row: `feed_from_cut` and `along_grain` (whether the machine
   or the grain can change its moves), `turns_by_grain`, `from_start`,
   `area`, and `held` (how the rest of the tool is kept clear). The run's
   half of the row, which needs the run's types, is
   `run::operation::recipe`: the function that makes its paths and what it
   reports having made none. Both are matches that name every strategy, so
   a strategy without a row does not build.
4. **An operation is worked out in stages, each kept by its key.**
   - *target*: what it cuts, from its picks.
   - *paths*: its strategy's own paths.
   - *passes*: the paths kept to its heights and faces and clear of the
     fixtures, put in order, lifted over the tabs, smoothed, slowed at
     corners.
   - *linked*: the passes linked over the stock as it stands and cut into
     it.
   Each stage's key is written from the operation **as that stage sees
   it** (`Operation::seen_by`): the operation with every setting that first
   reaches a later stage at its default. Order, reverse, smoothing and feed
   optimization first reach *passes*; the clearance and retract heights and
   the retraction policy first reach *linked*; a layout's tabs first reach
   *passes*, but for a clearing that plans round them. Every other setting
   reaches *paths* for now. And each stage's work is **given** what its
   settings come to as that stage sees them (`Resolved::seen_by`), so a
   stage cannot read what its key leaves out: a kept answer cannot be
   stale. A test holds the two views to each other, setting by setting,
   for every strategy.
5. **The session's store asks the keep.** A run is planned as before
   (`SetupStore::plans`), and:
   - *work it out* is now `Plan::Make`, carrying the keep and the keys of
     the operation's target, paths and passes: the run asks the keep for
     each and makes what it lacks. So after an order, smoothing or tab
     setting changed, the paths are handed back and the work begins at
     *passes*.
   - *link again* (`Plan::Relink`) is an ask of the keep by the passes key.
     The store's own list of kept passes, and its rule for how many to
     hold, are gone. So after a link setting changed, the passes are handed
     back and only the linking is done again.
   - *keep* (`Plan::Keep`) is as 0086 has it.

## What of 0086 stands

Its keys (`ground`, `ready`, `starts`, `grid`, `op`, `passes`, `after`,
`read`), with the bytes they had; how a run's keys are held against the
job's as it is now (`SetupKeys::against`), which the app asks every frame;
that a linked answer is kept while it and everything before it stand, and
put back with its material; reading again alone. Finer keys were added
beside them (`shape`: the ground without the tabs; each operation's
`target`, `paths` and `planned`), none rewritten.

A linked answer is still found by holding the last run's keys against
now's, not by asking the keep for a key. Two things 0086 does cannot be
said as one key today: a run for one machine keeps what a run for another
made where the machine cannot change it, though the key of what a setup
starts from names the machine; and a run of one operation alone keeps the
others' linked paths over material that has changed. Until those are keys
of their own, the store keeps its rule for them.

## Why

- One mechanism has one rule for staleness: the key. The lists kept by
  hand, each with a comment saying what else must be remembered, are gone.
- A view given to the stage, not only written into its key, turns "we
  believe this stage does not read that setting" into something the held
  programs test: were it read, the program would move.
- Types for the answers of the exact questions make the rule of the
  rebuild something the compiler holds where they are used.

## Not done here

- **Feeds written last** (stage 5): a changed feed still makes an
  operation's paths again.
- Leads, the entry sizes and the holder clearance first reach *linked* for
  most strategies, and *paths* for those whose own paths read them; they
  are all at *paths* until each strategy's row says which.
- The fields behind the world's questions, which two other branches are
  rebuilding.
- A setup cut tool by tool has no stage keys: there an operation's passes
  are laid among the others of its tool, so its stages are not its own.
  Nor has an operation that clears what was left, in a run that leaves an
  enabled operation before it out: the material it clears is then not what
  its key says. Both are worked out as before.
- A run's report says of an operation what it said (`generated`, `linked`,
  `kept`): one whose paths were handed back and whose passes were made is
  still `generated`.
