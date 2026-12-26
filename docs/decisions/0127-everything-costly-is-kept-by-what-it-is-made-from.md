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
     goes first. Each operation as linked is in it too (5 below) and counts
     against the bound; what a front end shows, and each setup's last run
     the store holds, are held by them as well, so the keep never lets
     those go, and letting go of the rest loses nothing shown. A process
     holds at most the bound more than it did.
     A command that runs a job once holds its operations' paths to the end
     though little can ask for them again: 33.5 MB on the bench's bowl
     Adaptive, whose passes and linked paths, 33.5 and 33.6 MB, are the
     run's own, shared with the keep. The peak working set of that run, in
     three runs of each, was 459 to 518 MB, against 422 to 466 MB before
     this record with the same allocator, and 403 to 472 MB with a keep
     that holds nothing. Not kept for such a run, they would be freed once
     its passes are made; nothing else would change but that two operations
     alike up to their passes would each work their paths out.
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
     what it covers) by what was asked before. Its key holds the part's,
     the arc tolerance, and each mesh's lift and bands (each band's height,
     radius and slack), which are all an answer reads besides the shadows:
     the tolerance reaches it only through the bands' step and the arc
     tolerance, the stock to leave only through the bands' radii and the
     lift, and the rest of the tool only through its own bands. So the
     rest of the tool is part of how a reach is made (`RestOfTool`), never
     added after an asking; a reach whose asking failed part way answers
     nothing more (`ReachError::Spent`), its shadows matching no history;
     and a level asked alone is kept as one region by its type (`Level`),
     levels asked together as theirs (`Levels`), so nothing else held under
     a key is taken for one. Tests in `strategy::reach` hold each of these,
     each failing on the code before it was put right, and hold a reach
     asked in every order of four askings, alone and together, to the very
     points of one that kept nothing, whatever the keep held before it.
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
   reaches a later stage at its default. Order, reverse and feed
   optimization first reach *passes*, and so does smoothing but for the two
   adaptive clearings, whose own paths keep clear of the stock by as much as
   smoothing may move them (decision 0129); the clearance and retract heights and
   the retraction policy first reach *linked*; a layout's tabs first reach
   *passes*, but for a clearing that plans round them. The leads, how an
   operation goes into material (the entry, the helix's diameter, the
   ramp's angle and stepdown) and how far the rest of the tool is kept
   clear first reach *linked*, but *paths* where the strategy's own paths
   read them, which its row says (`Uses::paths_read`): the leads of a
   profile, a pocket, a bore, a circular and a thread, whose leads are part
   of their passes; the entry of adaptive clearing, 3D and 2D, a profile,
   contour, a ramp and a slot, which go down helixes or ramps of their own;
   the holder of the two clearings that plan each level within the region
   the whole tool reaches. Whether the holder is kept clear at all still
   reaches every strategy's paths by another way: the machine's nose is then
   part of the tool kept off the fixtures, which a strategy's own paths read
   where they keep clear of them whole or plan round them, and the keys hold
   the machine where it can change an operation (`machine_shapes`, of the
   operation as it is). So turning the holder from off to trimmed or pulled
   away, or back, works every strategy's paths out again; its clearances,
   and a change between trimming and pulling away, do not, where the row
   says its paths do not read them. Every other setting
   reaches *paths* for now. And each stage's work is **given** what its
   settings come to as that stage sees them (`Resolved::seen_by`), so a
   stage cannot read what its key leaves out: a kept answer cannot be
   stale. A test holds the two views to each other, setting by setting,
   for every strategy. And since a stage that read what its view blanks
   would make another program, not a stale one, a second test
   (`run::tests_views`) runs every strategy with each setting that first
   reaches a later stage set well away from its default, alone and all
   together, through the stages and with every stage given all of the
   operation's settings (`Control::see_whole`, for tests only), and holds
   the moves of the two to the same bits. It holds, too, that every setting
   moves the program of some strategy, and that each strategy's program
   moves with all of them together, so that it holds something: what each
   setting moves is a table in the test.
   - And since a stage can read what its key leaves out by a way round its
     view (the operation as it is, its picks, the job, the machine), a third
     test (camcraft-session's `store::tests_kept`) runs every strategy with a
     keep, then with each of those settings changed and changed back, each
     run with the same keep, and holds every run to the bits of one made
     afresh. It holds as well what was handed back: a setting that first
     reaches *linked* is planned as linked again and makes nothing, one that
     first reaches *passes* has its target and paths handed back, and only
     one its strategy's own paths read makes them again, with one exception,
     named in the test: the holder from off, for the reason above. The two tests run the very same cases, from one file
     (`run/views_cases.rs` in camcraft-core, which the session's test
     includes).
   - Besides its settings, a stage reads of the job only its tolerance and
     its unit, which what the work warns of names lengths in; both are in
     the ground.
5. **The session's store asks the keep.** A run is planned as before
   (`SetupStore::plans`), and:
   - *work it out* is now `Plan::Make`, carrying the keep and the keys of
     the operation's target, paths and passes: the run asks the keep for
     its passes, and only where it lacks them for its target and its
     paths, and makes what it lacks. So after
     an order, smoothing or tab setting changed, the paths are handed back
     and the work begins at *passes*. The report says which: `generated`
     where its paths were made, `replanned` where they were handed back and
     its passes made, `relinked` where its passes were handed back.
   - *link again* (`Plan::Relink`) is an ask of the keep by the passes key.
     The store's own list of kept passes, and its rule for how many to
     hold, are gone. So after a link setting changed, the passes are handed
     back and only the linking is done again.
   - *keep* (`Plan::Keep`) is an ask of the keep by the operation's
     `linked` key: the setup as laid out (`ready`) and the material after
     the operation (`after[i]`), which holds the material it meets, it and
     its tool, and the machine and the grain only where they can change it.
     After a run the store puts there each operation as linked, with the
     material after it, while the material it met is what its key says: not
     after one the run left out, nor one kept after one made, as a run of
     one operation alone keeps another over what has changed before it.
     Keep, link again and work out are then one mechanism. So an edit
     undone keeps the operations as linked, where before it linked their
     passes again. What the tool met as it cut is put back with it only
     where the run reads that as the one it was kept from did; else the
     operation is cut again into the same material to read it.
   - A setup's store is made with the keep it keeps in, the session's
     (`SetupStore::new`), and the app's state of a setup with the
     document's (`SetupState::new`): there is no store that could keep in
     one of its own while the session's goes unasked, as a store asked for
     its keep before it was given the session's did.

## What of 0086 stands

Its keys (`ground`, `ready`, `starts`, `grid`, `op`, `passes`, `after`,
`read`), with the bytes they had but for the ground's, which now holds the
job's unit as well (the keys are a session's own, never written to a
file); how a run's keys are held against the
job's as it is now (`SetupKeys::against`), which the app asks every frame;
that a linked answer is kept while it and everything before it stand, and
put back with its material; reading again alone. Finer keys were added
beside them (`shape`: the ground without the tabs; each operation's
`target`, `paths`, `planned` and `linked`), none rewritten.

A linked answer is asked of the keep by its key, and two things 0086 does
on purpose are kept as it does them:

- A run of one operation alone keeps each other operation that stands in
  the last run for its machine, cut again into the material as this run
  leaves it before it, so that one operation can be looked at without
  waiting for the others. That material is not what any key says, so it
  stays outside the key: it is asked of the last run's keys held against
  now's, as before, and nothing such a run cuts over changed material is
  put in the keep. (Since [0131](0131-a-cut-kept-by-where-the-tool-goes.md)
  that material has a name, and an operation it was cut into is put back.)
- A run for one machine of a setup that starts from others keeps what a run
  for another machine linked where the setups it starts from stand for
  that machine, and starts from what they left for it. The key of what a
  setup starts from names the machine each start was run for, so the
  linked answer is asked by the key as it is now for this machine, then
  with the starts as they are now for each other machine the store keeps
  runs for (`SetupKeys::linked_starting_as`). A setup that starts from no
  other has one key for every machine the operation is not changed by.

A setup cut tool by tool has a `linked` key too, though no stage keys:
what is put under it comes only from a run cut in the order listed, whose
material each operation met is what the key says. So a run after one cut
in another order can keep, by key, what an earlier run in the order listed
linked, where 0122 had it work everything out again; the grouping then goes
round what is kept by what it reaches, as it does for a run that keeps
operations from the last.

## Why

- One mechanism has one rule for staleness: the key. The lists kept by
  hand, each with a comment saying what else must be remembered, are gone.
- A view given to the stage, not only written into its key, turns "we
  believe this stage does not read that setting" into something the held
  programs test: were it read, the program would move.
- Types for the answers of the exact questions make the rule of the
  rebuild something the compiler holds where they are used.

## Not done here

- **Feeds written last** (stage 5): since done, by
  [0130](0130-feeds-written-after-the-paths.md): a changed feed first reaches
  an operation's passes.
- The fields behind the world's questions, which two other branches are
  rebuilding.
- A setup cut tool by tool has no stage keys: its operations are worked out
  first, to find the order they are cut in, and one that clears what was
  left then clears what operations listed after it left. To give it keys:
  an operation that does not clear what was left is worked out from the
  part alone, so its target, paths and passes could be keyed as in a setup
  cut in the order listed; the order is a function of those passes, so it
  could be kept under a key written from theirs; and the keys of what
  reads the material (an operation that clears what was left, and every
  `linked` and `after`) would then be written in the order cut, which is
  known only once the order is, so in a second step after it. Nor has an
  operation that clears what was left, in a run that leaves an enabled
  operation before it out: the material it clears is then not what its key
  says. Both are worked out as before.
