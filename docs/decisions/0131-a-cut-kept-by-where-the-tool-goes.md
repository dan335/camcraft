# 0131 — A cut is kept by where the tool goes

**Status:** built, 2026-12-25, on branch `cut-kept`. No program changes. It
does the first two things
[0130](0130-feeds-written-after-the-paths.md) left undone, but for a setup
cut tool by tool.
· **Milestone:** unreleased

## Question

Since 0130 a changed feed keeps an operation's own paths, and what it then
waits for is linking them over the stock, cutting the stock and reading what
the tool meets. All of that is geometry: the tool goes where it went. How is
it kept, without ever handing back a cut that no longer stands?

## Decision

1. **Linking and cutting is one more kept stage**, `cut`, asked of the keep
   of [0127](0127-everything-costly-is-kept-by-what-it-is-made-from.md) as
   the target, the paths and the passes are, and made the same way where it
   is not there: a first run and a changed feed go down one path. It holds
   the linked path, the links report, what the simulator saw, what the tool
   met along each move, which moves plunged, where the shank or holder met
   the stock, and the stock after it.
2. **The kept path holds no feed.** The path to be linked is marked first:
   each move that has a feed says which move it is (`Fed::Given`), and the
   linker's own moves say which of its feeds they go at. The linker, the
   simulator's watchers and the reading of the chips take a path whose feeds
   are of any kind, and nothing they can ask of one is a number, so the
   compiler holds that none of them reads a feed. The numbers are written
   into the marked path after the stage, every run, and what depends on them
   is worked out after that.
3. **Its key is written from content.** `Cuts`
   (`camcraft_core::run::operation::cut`) holds everything the work is made
   from but the stock: the path as it stands after the holder was kept
   clear, holes were moved to the stock and the grain was followed (where
   each move goes, its shape and role, whether it has a feed, and what its
   passes are), the tool, its flutes and the rest of it as it is watched, as
   links lift by it and as fixtures are cleared by it, the heights, the
   retraction, the setup's blocks, every link parameter, the tolerance, and
   whether chips are read. The part, its shadow and the fixtures are in it by
   the key of the part the operation meets. The work is given that and the
   stock and nothing else, and the key is written from every field of it by
   name, so a field added and not written does not compile.
   A setting that moves cuts when a feed changes (smoothing, easing by the
   grain) needs no case of its own: the path is then another path.
4. **A stock is named by what made it.** Its heights can be a quarter of a
   gigabyte, so they are never read for a key. A stock's name
   (`SetupResult::named`) is a key of the blocks, floor and grid it was built
   from, or, carried from other setups, of the names of what they left and
   how both lie; and after an operation, of the name before it, the linked
   path and the tool. A feed is in none of it.
5. **An operation kept is put back wherever the stock before it has the name
   of the stock it was cut into**, and cut again elsewhere. That replaces the
   rule that every operation before it was kept too. So with one operation
   run alone at another feed, the others are put back.

6. **The passes' reading against the grain is kept the same way**, as the
   stage `grain` (`GrainAsked`): following the grain first cuts the passes
   into a copy of the stock and reads how each stretch meets the grain, which
   costs more than linking and is geometry too. Its key is the stock's name,
   where the passes go, the tool, its flutes, which way its spindle turns and
   how the grain lies. A changed feed is handed the reading, and only the
   turning of passes, which takes no reading of the stock, and the easing of
   the feeds are done again.

## What follows

- After a changed feed, the operations after the changed one ask for the cut
  they had and are handed it: the path and the stock before it are the same.
  They are still `relinked` in the report, as their passes are written out
  again and their warnings worked out again.
- A setup that starts from one whose feed changed is kept as 0130 has it. If
  the changed operation is smoothed or uses the grain, the setup's part is
  asked for by another key, and its operations are cut again even where no
  cut moved.
- The stage's timer is `cut/link and cut` with `cut/pack`, packing the stock,
  within `cut`: `pack` was a stage of its own. Handed back, neither is there.

## What holds it

- `store::tests_kept::feeds` (camcraft-session): for every strategy, each
  feed changed alone and all at once, each run compared with one made from
  nothing: the program, the report, the warnings, what the tool met, the
  stock and its name, the checks and scorecards; and the count of cuts made,
  which is none where the tool goes where it went. A setup of two clearings,
  the second of what the first left, and a finish smoothed, cut by the grain
  and with its holder pulled away, with a setup after it, is held the same
  way, also where the stock before the finish changes and its passes do not.
- `run::tests_views` (camcraft-core): every strategy with every later setting
  changed, all asking for their cuts of one keep, and everything before the
  cut made afresh, so a setting missing from the key hands back another
  setting's cut. Left out of the key by hand, both kinds of input were found:

  - The stock before: "other stock under one path, by the grain false: the
    same stock met". The reading against the grain, its stock's name left out
    the same way: "other stock under one path, by the grain true: the first
    setup: operation 2 parts at byte 248896".
  - A link parameter, the lead's radius: "parallel with lead radius:
    operation 0: what its tool met", and the same for `radial`.

## What it does

On `fixtures/bench/bowl-both.camcraft` (an adaptive clearing, `rough`, and a
3D Spiral, `spiral`), a release build, twelve threads, three runs of each
taken in turn on a PC with other work on it, 2026-12-26, both before what a
tool meets was read many cells at a time, by
`store::tests::a_feed_changed_timed`. Seconds of the run's stage `cut`, the
least and the most of the three:

| | before | after |
|---|---|---|
| first run: `rough` | 2.46 to 4.25 | 3.58 to 5.80 |
| first run: `spiral` | 8.38 to 10.11 | 8.03 to 15.09 |
| feed of `rough` changed: `rough` | 2.56 to 4.53 | 0.03 |
| feed of `rough` changed: `spiral` | 9.03 to 20.42 | 0.04 to 0.06 |
| feed of `spiral` changed: `spiral` | 8.65 to 16.47 | 0.04 to 0.05 |

The first run spreads too widely to show a difference: both operations'
cuts together took 11.5, 12.6 and 14.1 s before and 11.6, 13.1 and 20.9 s
after, and in the 20.9 s run the planning, which this does not touch, was the
slowest of the six too. After a changed feed the longest stage left is
reading the program off (chips and timing, scorecard, checks), 1.4 to 2.1 s.

The keep holds 130 MB more after the first run, 434 MB where it held 304 MB,
and no more than that when a feed changes.

## Not done here

- Keeping the holder clear reads the stock as it stands before the passes
  are linked, and is done again after a feed change.
- A finish eased by the grain is cut where its feed changes, so a changed
  feed may cut it elsewhere: it is then another path, linked and cut again.
- A tool's flutes are kept with what the tool met, so a changed number of
  flutes cuts the stock again, and reads it against the grain again.
- A setup cut tool by tool still has no keys for its stages (0127), so a feed
  changed there works its operations out again.
- The stock an operation left is counted in the keep's limit both with its
  cut and with the operation as linked, though the two share it: the keep
  lets go sooner than it must.
